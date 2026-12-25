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
use tracing::info;

pub use jitter::MicJitterBuffer;

use crate::stats::MicStats;

/// Cycle asked from PipeWire for both streams: 5 ms.
const QUANTUM: usize = SAMPLE_RATE as usize / 200;
/// Receives the phone's mic and feeds the virtual mic. Internal: apps do not see it.
const MIC_SINK: &str = "sonduit_mic_sink";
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
  nodes: Vec<&'static str>,
  streams: Option<pipewire::Streams>,
}

impl AudioBridge {
  /// Creates the virtual devices and starts streaming.
  pub async fn start(cfg: AudioConfig) -> Result<Self, String> {
    // Left over from a run that did not shut down.
    for node in [MIC_SINK, MIC_SOURCE, SPEAKER_SINK] {
      nodes::destroy(node).await;
    }
    let (mic_tx, mic_rx) = mpsc::channel(64);
    let (speaker_tx, _) = broadcast::channel(32);
    let mut bridge = Self {
      mic_tx,
      mic_profile: Arc::default(),
      speaker_tx,
      mic_stats: Arc::new(MicStats::new(SAMPLE_RATE, QUANTUM, 0)),
      nodes: Vec::new(),
      streams: None,
    };
    if let Err(e) = bridge.open(cfg, mic_rx).await {
      bridge.shutdown().await;
      return Err(e);
    }
    Ok(bridge)
  }

  async fn open(&mut self, cfg: AudioConfig, mic_rx: mpsc::Receiver<Bytes>) -> Result<(), String> {
    // The phone's mic is mono: mono devices give apps the whole signal on every channel.
    nodes::create(MIC_SINK, "Sonduit Mic Bus", "Audio/Sink", "MONO").await?;
    self.nodes.push(MIC_SINK);
    nodes::create(MIC_SOURCE, &cfg.mic_name, "Audio/Source/Virtual", "MONO").await?;
    self.nodes.push(MIC_SOURCE);
    if cfg.virtual_speaker {
      nodes::create(SPEAKER_SINK, &cfg.speaker_name, "Audio/Sink", "FL FR").await?;
      self.nodes.push(SPEAKER_SINK);
    }
    // Give PipeWire and the session manager a moment to register the nodes.
    tokio::time::sleep(Duration::from_millis(200)).await;
    nodes::link(MIC_SINK, MIC_SOURCE).await?;

    let streams = pipewire::start(
      pipewire::StreamConfig {
        sample_rate: SAMPLE_RATE,
        quantum: QUANTUM,
        mic_sink: MIC_SINK.to_string(),
        capture_target: cfg.virtual_speaker.then(|| SPEAKER_SINK.to_string()),
      },
      mic_rx,
      Arc::clone(&self.mic_profile),
      self.speaker_tx.clone(),
      Arc::clone(&self.mic_stats),
    )?;
    self.streams = Some(streams);
    let speaker = if cfg.virtual_speaker {
      cfg.speaker_name.as_str()
    } else {
      "the default output"
    };
    info!(
      "Audio ready: mic \"{}\", speaker from {speaker}",
      cfg.mic_name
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
      nodes: Vec::new(),
      streams: None,
    }
  }

  /// Stops the streams and removes the devices.
  pub async fn shutdown(&mut self) {
    if let Some(mut streams) = self.streams.take() {
      streams.stop();
    }
    for node in self.nodes.drain(..) {
      nodes::destroy(node).await;
    }
  }
}
