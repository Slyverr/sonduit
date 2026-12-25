//! The two native PipeWire streams: phone mic -> the virtual mic, and desktop audio -> the phones.
//!
//! Both are driven by PipeWire's own graph clock: playback asks the jitter buffer for exactly the samples of
//! the current cycle, so there is no pipe, pacer thread or second clock between them.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use bytes::Bytes;
use pipewire as pw;
use pw::properties::properties;
use pw::spa;
use sonduit_tune::Profile;
use tokio::sync::{broadcast, mpsc};
use tracing::{info, warn};

use super::{MicJitterBuffer, pcm};
use crate::stats::{CaptureTracker, MicStats};

/// Largest speaker frame sent to the phones: with the piggybacked previous frame it still fits one datagram.
const CAPTURE_CHUNK_SAMPLES: usize = 256;
/// Largest block handed to the playback stream in one cycle (PipeWire's default maximum quantum).
const MAX_PLAYBACK_SAMPLES: usize = 8192;

pub struct StreamConfig {
  pub sample_rate: u32,
  /// Cycle length asked from PipeWire for both streams, in samples.
  pub quantum: usize,
  /// Node name of the stream that carries the phone's mic. It is linked to nothing by itself.
  pub mic_feed: String,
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

/// State that outlives a reconnect to the PipeWire daemon.
struct Playback {
  rx: mpsc::Receiver<Bytes>,
  jitter: MicJitterBuffer,
  frame: Vec<i16>,
  last_cycle: Option<Instant>,
}

struct Shared {
  cfg: StreamConfig,
  playback: Arc<Mutex<Playback>>,
  mic_profile: Arc<AtomicU8>,
  speaker_tx: broadcast::Sender<Bytes>,
  stats: Arc<MicStats>,
  reconnected: mpsc::UnboundedSender<()>,
}

/// Connect both streams on their own thread. Returns once the first connection succeeded or failed.
/// `reconnected` hears of every later one: PipeWire was restarted and has forgotten the devices.
pub fn start(
  cfg: StreamConfig,
  mic_rx: mpsc::Receiver<Bytes>,
  mic_profile: Arc<AtomicU8>,
  speaker_tx: broadcast::Sender<Bytes>,
  stats: Arc<MicStats>,
  reconnected: mpsc::UnboundedSender<()>,
) -> Result<Streams, String> {
  let playback = Playback {
    rx: mic_rx,
    jitter: MicJitterBuffer::new(cfg.sample_rate),
    frame: vec![0; MAX_PLAYBACK_SAMPLES],
    last_cycle: None,
  };
  let shared = Shared {
    cfg,
    playback: Arc::new(Mutex::new(playback)),
    mic_profile,
    speaker_tx,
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
        "node.description" => "Sonduit mic feed",
        "media.role" => "Communication",
        "node.latency" => latency.as_str(),
    },
  )
  .map_err(|e| format!("playback stream: {e}"))?;

  let state = Arc::clone(&shared.playback);
  let profile = Arc::clone(&shared.mic_profile);
  let stats = Arc::clone(&shared.stats);
  let rate = cfg.sample_rate.max(1) as u64;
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
      let n = wanted.min(out.len() / 2).min(MAX_PLAYBACK_SAMPLES);
      // Only this callback takes the lock while the stream runs.
      let Ok(mut p) = state.try_lock() else { return };
      let Playback {
        rx,
        jitter,
        frame,
        last_cycle,
      } = &mut *p;
      jitter.set_profile(Profile::from_byte(profile.load(Ordering::Relaxed)));
      while let Ok(chunk) = rx.try_recv() {
        jitter.push_s16le(&chunk);
      }
      let frame = &mut frame[..n];
      if !jitter.pop_frame(frame) {
        frame.fill(0);
      }
      for (dst, s) in out.as_chunks_mut::<2>().0.iter_mut().zip(frame.iter()) {
        *dst = s.to_le_bytes();
      }
      let chunk = data.chunk_mut();
      *chunk.offset_mut() = 0;
      *chunk.stride_mut() = 2;
      *chunk.size_mut() = (n * 2) as u32;

      let now = Instant::now();
      if let Some(prev) = last_cycle.replace(now) {
        let nominal = Duration::from_micros(n as u64 * 1_000_000 / rate);
        stats.note_late(now.duration_since(prev).saturating_sub(nominal).as_micros() as u64);
      }
      stats.publish(
        jitter.len(),
        jitter.target_samples(),
        jitter.jitter_us(),
        jitter.underruns(),
        jitter.trims(),
        jitter.overflows(),
      );
      stats.note_squeezes(jitter.squeezes());
    })
    .register()
    .map_err(|e| format!("playback listener: {e}"))?;

  let mut capture_props = properties! {
      "media.type" => "Audio",
      "media.category" => "Capture",
      "node.name" => "sonduit_speaker_capture",
      "node.description" => "Sonduit speaker capture",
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

  let speaker_tx = shared.speaker_tx.clone();
  let stats = Arc::clone(&shared.stats);
  let nominal_us = cfg.quantum as u64 * 1_000_000 / cfg.sample_rate.max(1) as u64;
  let (on_error, quitter) = (failure.clone(), mainloop.clone());
  let _capture_listener = capture
    .add_local_listener_with_user_data((CaptureTracker::new(nominal_us), None::<Instant>))
    .state_changed(move |_, _, _, new| {
      if let pw::stream::StreamState::Error(e) = new {
        on_error.replace(Some(format!("desktop capture: {e}")));
        quitter.quit();
      }
    })
    .process(move |stream, (tracker, last)| {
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
      if bytes.is_empty() {
        return;
      }
      // Stereo in, so that neither channel of the desktop's sound is lost; phones get mono.
      for chunk in bytes.chunks(CAPTURE_CHUNK_SAMPLES * 4) {
        let _ = speaker_tx.send(Bytes::from(pcm::downmix(chunk)));
      }
      let now = Instant::now();
      if let Some(prev) = last.replace(now) {
        tracker.on_gap(now.duration_since(prev).as_micros() as u64);
        if tracker.snapshot().chunks % 64 == 0 {
          stats.publish_capture(&tracker.snapshot());
        }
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
