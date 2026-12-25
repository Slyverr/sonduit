//! The computer's side of the audio: the virtual mic and speaker, and the streams behind them.

mod jitter;
mod nodes;
pub mod pcm;
mod pipewire;

use std::sync::Arc;
use std::sync::atomic::AtomicU8;
use std::time::Duration;

use bytes::Bytes;
use sonduit_link::protocol::packet::SAMPLE_RATE;
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinHandle;
use tracing::{info, warn};

pub use jitter::MicJitterBuffer;

use crate::stats::MicStats;

/// Cycle asked from PipeWire for both streams: 5 ms.
const QUANTUM: usize = SAMPLE_RATE as usize / 200;
/// The stream that carries the phone's mic to [`MIC_SOURCE`].
const MIC_FEED: &str = "sonduit_mic_feed";
/// What stood between the two up to version 0.5, and showed up among the outputs. Only removed, in
/// case one is left over.
const OLD_MIC_SINK: &str = "sonduit_mic_sink";
/// The microphone that apps record from.
const MIC_SOURCE: &str = "sonduit_mic";
const SPEAKER_SINK: &str = "sonduit_speaker_sink";

pub struct AudioConfig {
  /// Name of the virtual microphone shown to apps.
  pub mic_name: String,
  /// Name of the separate output, when there is one.
  pub speaker_name: String,
  /// Send only what is routed to a separate output, instead of mirroring the default one.
  pub virtual_speaker: bool,
}

/// The running audio side. Audio is 16-bit mono PCM at [`SAMPLE_RATE`].
pub struct AudioBridge {
  /// Phone mic into the virtual mic.
  pub mic_tx: mpsc::Sender<Bytes>,
  /// The profile of the phone whose mic it is, as a byte.
  pub mic_profile: Arc<AtomicU8>,
  /// Desktop sound, for the phones.
  pub speaker_tx: broadcast::Sender<Bytes>,
  pub mic_stats: Arc<MicStats>,
  devices: Arc<Devices>,
  streams: Option<pipewire::Streams>,
  /// Brings the devices back when PipeWire has been restarted.
  restorer: Option<JoinHandle<()>>,
}

/// The virtual devices apps see. By default only the microphone.
#[derive(Default)]
struct Devices {
  mic: Option<String>,
  speaker: Option<String>,
}

impl Devices {
  /// Creates those that are missing.
  async fn create(&self) -> Result<(), String> {
    // The phone's mic is mono: a mono device gives apps the whole signal on every channel.
    let mic = (MIC_SOURCE, &self.mic, "Audio/Source/Virtual", "MONO");
    let speaker = (SPEAKER_SINK, &self.speaker, "Audio/Sink", "FL FR");

    for (node, name, class, channels) in [mic, speaker] {
      if let Some(name) = name
        && !nodes::exists(node).await
      {
        nodes::create(node, name, class, channels).await?;
      }
    }
    Ok(())
  }

  async fn remove(&self) {
    for node in [MIC_SOURCE, SPEAKER_SINK, OLD_MIC_SINK] {
      nodes::destroy(node).await;
    }
  }
}

impl AudioBridge {
  /// Creates the virtual devices and starts streaming.
  pub async fn start(cfg: AudioConfig) -> Result<Self, String> {
    let devices = Arc::new(Devices {
      mic: Some(cfg.mic_name),
      speaker: cfg.virtual_speaker.then_some(cfg.speaker_name),
    });
    // Left over from a run that did not shut down.
    devices.remove().await;

    let (mic_tx, mic_rx) = mpsc::channel(64);
    let (speaker_tx, _) = broadcast::channel(32);
    let mut bridge = Self {
      mic_tx,
      mic_profile: Arc::default(),
      speaker_tx,
      mic_stats: Arc::new(MicStats::new(SAMPLE_RATE, QUANTUM, 0)),
      devices,
      streams: None,
      restorer: None,
    };
    if let Err(e) = bridge.open(mic_rx).await {
      bridge.shutdown().await;
      return Err(e);
    }
    Ok(bridge)
  }

  async fn open(&mut self, mic_rx: mpsc::Receiver<Bytes>) -> Result<(), String> {
    self.devices.create().await?;
    // Give PipeWire and the session manager a moment to register the nodes.
    tokio::time::sleep(Duration::from_millis(200)).await;

    let (reconnected, mut again) = mpsc::unbounded_channel();
    let streams = pipewire::start(
      pipewire::StreamConfig {
        sample_rate: SAMPLE_RATE,
        quantum: QUANTUM,
        mic_feed: MIC_FEED.to_string(),
        capture_target: self
          .devices
          .speaker
          .is_some()
          .then(|| SPEAKER_SINK.to_string()),
      },
      mic_rx,
      Arc::clone(&self.mic_profile),
      self.speaker_tx.clone(),
      Arc::clone(&self.mic_stats),
      reconnected,
    )?;
    self.streams = Some(streams);
    nodes::link(MIC_FEED, MIC_SOURCE).await?;

    let devices = Arc::clone(&self.devices);
    self.restorer = Some(tokio::spawn(async move {
      while again.recv().await.is_some() {
        let restored = match devices.create().await {
          Ok(()) => nodes::link(MIC_FEED, MIC_SOURCE).await,
          failed => failed,
        };
        if let Err(e) = restored {
          warn!("Could not bring the virtual devices back: {e}");
        }
      }
    }));

    info!(
      "Audio ready: mic \"{}\", speaker from {}",
      self.devices.mic.as_deref().unwrap_or_default(),
      self
        .devices
        .speaker
        .as_deref()
        .unwrap_or("the default output")
    );
    Ok(())
  }

  /// No devices and no sound: the mic is discarded and nothing is captured.
  pub fn silent() -> Self {
    let (mic_tx, mut mic_rx) = mpsc::channel(64);
    let (speaker_tx, _) = broadcast::channel(32);
    tokio::spawn(async move { while mic_rx.recv().await.is_some() {} });
    Self {
      mic_tx,
      mic_profile: Arc::default(),
      speaker_tx,
      mic_stats: Arc::new(MicStats::default()),
      devices: Arc::default(),
      streams: None,
      restorer: None,
    }
  }

  /// Stops the streams and removes the devices.
  pub async fn shutdown(&mut self) {
    if let Some(restorer) = self.restorer.take() {
      restorer.abort();
    }
    if let Some(mut streams) = self.streams.take() {
      streams.stop();
    }
    if self.devices.mic.is_some() {
      self.devices.remove().await;
    }
  }
}
