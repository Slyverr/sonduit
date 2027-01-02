//! The two native PipeWire streams: phone mic -> the virtual mic, and desktop audio -> the phones.
//!
//! Both are driven by PipeWire's own graph clock: playback asks the jitter buffer for exactly the samples of
//! the current cycle, so there is no pipe, pacer thread or second clock between them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use bytes::Bytes;
use pipewire as pw;
use pw::properties::properties;
use pw::spa;
use tokio::sync::{broadcast, mpsc};
use tracing::{info, warn};

use super::Wires;
use super::mute;
use crate::audio::Setup;
use crate::audio::streams::{MicFeed, SpeakerTap};
use crate::stats::MicStats;

pub struct StreamConfig {
  pub sample_rate: u32,
  /// Cycle length asked from PipeWire for both streams, in samples.
  pub quantum: usize,
  /// Node name of the stream that carries the phone's mic. It is linked to nothing by itself.
  pub mic_feed: String,
  /// Human-readable description of the mic feed stream.
  pub mic_feed_desc: String,
  /// Node name of the stream that captures desktop audio.
  pub capture_node: String,
  /// Human-readable description of the speaker capture stream.
  pub capture_desc: String,
  /// Sink to capture; `None` follows the default output.
  pub capture_target: Option<String>,
}

/// Running streams. Dropping the handle does not stop them; call [`Streams::stop`].
pub struct Streams {
  quit: pw::channel::Sender<()>,
  stopping: Arc<AtomicBool>,
  thread: Option<JoinHandle<()>>,
}

impl Streams {
  pub fn stop(&mut self) {
    self.stopping.store(true, Ordering::Relaxed);
    let _ = self.quit.send(());
    if let Some(t) = self.thread.take() {
      let _ = t.join();
    }
  }
}

struct Shared {
  cfg: StreamConfig,
  /// Outlives a reconnect to the PipeWire daemon.
  mic: Arc<Mutex<MicFeed>>,
  speaker_tx: broadcast::Sender<Bytes>,
  setup: Arc<Setup>,
  stats: Arc<MicStats>,
  reconnected: mpsc::UnboundedSender<()>,
}

/// Connect both streams on their own thread. Returns once the first connection succeeded or failed.
/// `reconnected` hears of every later one: PipeWire was restarted and has forgotten the devices.
pub fn start(
  cfg: StreamConfig,
  wires: Wires,
  reconnected: mpsc::UnboundedSender<()>,
) -> Result<Streams, String> {
  let Wires {
    mic_rx,
    mic_profile,
    speaker_tx,
    setup,
    stats,
    ..
  } = wires;
  let shared = Shared {
    cfg,
    mic: Arc::new(Mutex::new(MicFeed::new(
      mic_rx,
      mic_profile,
      Arc::clone(&stats),
    ))),
    speaker_tx,
    setup,
    stats,
    reconnected,
  };
  let (quit, mut quit_rx) = pw::channel::channel::<()>();
  let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);
  let stopping = Arc::new(AtomicBool::new(false));
  let stop = Arc::clone(&stopping);
  let thread = std::thread::Builder::new()
    .name("sonduit-pipewire".to_string())
    .spawn(move || {
      pw::init();
      let mut ready = Some(ready_tx);
      while !stop.load(Ordering::Relaxed) {
        let (rx, result) = run(&shared, quit_rx, &mut ready);
        quit_rx = rx;
        if let Err(e) = result {
          // The first failure is the caller's to report; later ones are retried.
          if let Some(tx) = ready.take() {
            let _ = tx.send(Err(e));
            return;
          }
          warn!("PipeWire streams stopped: {e}; reconnecting...");
        }
        if !stop.load(Ordering::Relaxed) {
          std::thread::sleep(Duration::from_millis(500));
        }
      }
    })
    .map_err(|e| format!("failed to spawn the PipeWire thread: {e}"))?;

  ready_rx
    .recv()
    .map_err(|_| "the PipeWire thread exited during start-up".to_string())??;
  Ok(Streams {
    quit,
    stopping,
    thread: Some(thread),
  })
}

/// One connection to the daemon: returns when asked to quit or when the connection or a stream fails.
fn run(
  shared: &Shared,
  quit_rx: pw::channel::Receiver<()>,
  ready: &mut Option<std::sync::mpsc::SyncSender<Result<(), String>>>,
) -> (pw::channel::Receiver<()>, Result<(), String>) {
  let mainloop = match pw::main_loop::MainLoopRc::new(None) {
    Ok(l) => l,
    Err(e) => return (quit_rx, Err(format!("main loop: {e}"))),
  };
  let quitter = mainloop.clone();
  let attached = quit_rx.attach(mainloop.loop_(), move |()| quitter.quit());
  let result = connect_and_run(shared, &mainloop, ready);
  (attached.deattach(), result)
}

fn connect_and_run(
  shared: &Shared,
  mainloop: &pw::main_loop::MainLoopRc,
  ready: &mut Option<std::sync::mpsc::SyncSender<Result<(), String>>>,
) -> Result<(), String> {
  let cfg = &shared.cfg;
  let context = pw::context::ContextRc::new(mainloop, None).map_err(|e| format!("context: {e}"))?;
  let core = context
    .connect_rc(None)
    .map_err(|e| format!("connect: {e}"))?;
  let failure = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));

  let (on_error, quitter) = (failure.clone(), mainloop.clone());
  let _core_listener = core
    .add_listener_local()
    .error(move |id, _seq, res, message| {
      // Id 0 is the connection itself; errors on other objects do not end it.
      if id == 0 {
        on_error.replace(Some(format!("core error {res}: {message}")));
        quitter.quit();
      }
    })
    .register();

  let latency = format!("{}/{}", cfg.quantum, cfg.sample_rate);

  let playback = pw::stream::StreamRc::new(
    core.clone(),
    "sonduit-mic-feed",
    properties! {
        "media.type" => "Audio",
        "media.category" => "Playback",
        "node.name" => cfg.mic_feed.as_str(),
        "node.description" => cfg.mic_feed_desc.as_str(),
        "media.role" => "Communication",
        "node.latency" => latency.as_str(),
    },
  )
  .map_err(|e| format!("playback stream: {e}"))?;

  let mic = Arc::clone(&shared.mic);
  let quantum = cfg.quantum;
  let (on_error, quitter) = (failure.clone(), mainloop.clone());
  let _playback_listener = playback
    .add_local_listener_with_user_data(())
    .state_changed(move |_, (), _, new| {
      if let pw::stream::StreamState::Error(e) = new {
        on_error.replace(Some(format!("mic playback: {e}")));
        quitter.quit();
      }
    })
    .process(move |stream, ()| {
      let Some(mut buffer) = stream.dequeue_buffer() else {
        return;
      };
      let requested = buffer.requested() as usize;
      let Some(data) = buffer.datas_mut().first_mut() else {
        return;
      };
      let Some(out) = data.data() else { return };
      let wanted = if requested > 0 { requested } else { quantum };
      // Only this callback takes the lock while the stream runs.
      let Ok(mut mic) = mic.try_lock() else { return };
      let frame = mic.next(wanted.min(out.len() / 2));
      for (dst, s) in out.as_chunks_mut::<2>().0.iter_mut().zip(frame.iter()) {
        *dst = s.to_le_bytes();
      }
      let chunk = data.chunk_mut();
      *chunk.offset_mut() = 0;
      *chunk.stride_mut() = 2;
      *chunk.size_mut() = (frame.len() * 2) as u32;
    })
    .register()
    .map_err(|e| format!("playback listener: {e}"))?;

  let mut capture_props = properties! {
      "media.type" => "Audio",
      "media.category" => "Capture",
      "node.name" => cfg.capture_node.as_str(),
      "node.description" => cfg.capture_desc.as_str(),
      "node.latency" => latency.as_str(),
      "stream.capture.sink" => "true",
      // Without any output to listen to, wait for one: the microphone works all the same.
      "node.linger" => "true",
  };
  if let Some(target) = &cfg.capture_target {
    capture_props.insert("target.object", target.as_str());
  }
  let capture = pw::stream::StreamRc::new(core.clone(), "sonduit-speaker-capture", capture_props)
    .map_err(|e| format!("capture stream: {e}"))?;

  let tap = SpeakerTap::new(
    shared.speaker_tx.clone(),
    Arc::clone(&shared.stats),
    Arc::clone(&shared.setup),
    cfg.quantum,
  );
  let _mute_watch = match mute::watch(&core, cfg.capture_target.clone(), Arc::clone(&shared.setup))
  {
    Ok(watcher) => Some(watcher),
    Err(e) => {
      warn!("Could not watch system mute state: {e}");
      None
    }
  };
  let (on_error, quitter) = (failure.clone(), mainloop.clone());
  let _capture_listener = capture
    .add_local_listener_with_user_data(tap)
    .state_changed(move |_, _, _, new| {
      if let pw::stream::StreamState::Error(e) = new {
        on_error.replace(Some(format!("desktop capture: {e}")));
        quitter.quit();
      }
    })
    .process(|stream, tap| {
      let Some(mut buffer) = stream.dequeue_buffer() else {
        return;
      };
      let Some(data) = buffer.datas_mut().first_mut() else {
        return;
      };
      let (offset, size) = (data.chunk().offset() as usize, data.chunk().size() as usize);
      let Some(bytes) = data.data().and_then(|d| d.get(offset..offset + size)) else {
        return;
      };
      if !bytes.is_empty() {
        tap.push(bytes);
      }
    })
    .register()
    .map_err(|e| format!("capture listener: {e}"))?;

  let mono = audio_format(cfg.sample_rate, &[spa::sys::SPA_AUDIO_CHANNEL_MONO])?;
  let stereo = audio_format(
    cfg.sample_rate,
    &[
      spa::sys::SPA_AUDIO_CHANNEL_FL,
      spa::sys::SPA_AUDIO_CHANNEL_FR,
    ],
  )?;
  let flags = pw::stream::StreamFlags::MAP_BUFFERS | pw::stream::StreamFlags::RT_PROCESS;
  for (stream, direction, format, flags) in [
    // Not connected by the session manager, so the phone's mic can never land on the speakers.
    (&playback, spa::utils::Direction::Output, &mono, flags),
    (
      &capture,
      spa::utils::Direction::Input,
      &stereo,
      flags | pw::stream::StreamFlags::AUTOCONNECT,
    ),
  ] {
    let pod = spa::pod::Pod::from_bytes(format).ok_or("invalid audio format pod")?;
    stream
      .connect(direction, None, flags, &mut [pod])
      .map_err(|e| format!("stream connect: {e}"))?;
  }

  if let Some(tx) = ready.take() {
    let _ = tx.send(Ok(()));
  } else {
    info!("PipeWire streams reconnected");
    let _ = shared.reconnected.send(());
  }
  mainloop.run();
  failure.take().map_or(Ok(()), Err)
}

/// The `EnumFormat` pod for s16le at `sample_rate` with one channel per position.
fn audio_format(sample_rate: u32, positions: &[u32]) -> Result<Vec<u8>, String> {
  let mut info = spa::param::audio::AudioInfoRaw::new();
  info.set_format(spa::param::audio::AudioFormat::S16LE);
  info.set_rate(sample_rate);
  info.set_channels(positions.len() as u32);
  let mut layout = [0; spa::param::audio::MAX_CHANNELS];
  layout[..positions.len()].copy_from_slice(positions);
  info.set_position(layout);
  let object = spa::pod::Object {
    type_: spa::utils::SpaTypes::ObjectParamFormat.as_raw(),
    id: spa::param::ParamType::EnumFormat.as_raw(),
    properties: info.into(),
  };
  spa::pod::serialize::PodSerializer::serialize(
    std::io::Cursor::new(Vec::new()),
    &spa::pod::Value::Object(object),
  )
  .map(|(cursor, _)| cursor.into_inner())
  .map_err(|e| format!("could not build the audio format: {e}"))
}
