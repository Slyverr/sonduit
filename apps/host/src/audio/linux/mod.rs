//! Linux: devices made by PipeWire, and two streams on its clock.

mod mute;
mod nodes;
mod pipewire;

use std::sync::Arc;
use std::time::Duration;

use sonduit_link::protocol::packet::SAMPLE_RATE;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::{info, warn};

use super::{AudioConfig, QUANTUM, Wires};

/// The stream that carries the phone's mic to [`MIC_SOURCE`].
const MIC_FEED: &str = "sonduit_mic_feed";
/// What stood between the two up to version 0.5, and showed up among the outputs. Only removed, in
/// case one is left over.
const OLD_MIC_SINK: &str = "sonduit_mic_sink";
/// The microphone that apps record from.
const MIC_SOURCE: &str = "sonduit_mic";
const SPEAKER_SINK: &str = "sonduit_speaker_sink";

/// The virtual devices apps see. By default only the microphone.
struct Devices {
  mic: String,
  speaker: Option<String>,
}

impl Devices {
  /// Creates those that are missing.
  async fn create(&self) -> Result<(), String> {
    // The phone's mic is mono: a mono device gives apps the whole signal on every channel.
    let mic = (MIC_SOURCE, Some(&self.mic), "Audio/Source/Virtual", "MONO");
    let speaker = (SPEAKER_SINK, self.speaker.as_ref(), "Audio/Sink", "FL FR");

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

/// The devices and the streams behind them.
pub struct Engine {
  devices: Arc<Devices>,
  streams: Option<pipewire::Streams>,
  /// Brings the devices back when PipeWire has been restarted.
  restorer: Option<JoinHandle<()>>,
}

impl Engine {
  pub async fn start(cfg: AudioConfig, wires: Wires) -> Result<Self, String> {
    let devices = Arc::new(Devices {
      mic: cfg.mic_name,
      speaker: cfg.virtual_speaker.then_some(cfg.speaker_name),
    });
    // Left over from a run that did not shut down.
    devices.remove().await;

    let mut engine = Self {
      devices,
      streams: None,
      restorer: None,
    };
    if let Err(e) = engine.open(wires).await {
      engine.stop().await;
      return Err(e);
    }
    Ok(engine)
  }

  async fn open(&mut self, wires: Wires) -> Result<(), String> {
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
      wires,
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
      self.devices.mic,
      self
        .devices
        .speaker
        .as_deref()
        .unwrap_or("the default output")
    );
    Ok(())
  }

  pub async fn stop(&mut self) {
    if let Some(restorer) = self.restorer.take() {
      restorer.abort();
    }
    if let Some(mut streams) = self.streams.take() {
      streams.stop();
    }
    self.devices.remove().await;
  }
}
