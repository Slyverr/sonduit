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

/// Default PipeWire node prefix.
const DEFAULT_PREFIX: &str = "sonduit";
/// What stood between the feed and source up to version 0.5, and showed up among the outputs. Only
/// removed for the default instance, in case one is left over.
const OLD_MIC_SINK: &str = "sonduit_mic_sink";

/// The virtual devices apps see. By default only the microphone.
struct Devices {
  prefix: String,
  mic_source: String,
  mic_feed: String,
  speaker_sink: String,
  capture_node: String,
  mic: String,
  speaker: Option<String>,
}

impl Devices {
  fn new(prefix: String, mic: String, speaker: Option<String>) -> Self {
    let prefix = if prefix.is_empty() {
      DEFAULT_PREFIX.to_string()
    } else {
      prefix
        .chars()
        .map(|c| {
          if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            c.to_ascii_lowercase()
          } else {
            '_'
          }
        })
        .collect()
    };
    Self {
      mic_source: format!("{prefix}_mic"),
      mic_feed: format!("{prefix}_mic_feed"),
      speaker_sink: format!("{prefix}_speaker_sink"),
      capture_node: format!("{prefix}_speaker_capture"),
      prefix,
      mic,
      speaker,
    }
  }

  /// Creates those that are missing.
  async fn create(&self) -> Result<(), String> {
    // The phone's mic is mono: a mono device gives apps the whole signal on every channel.
    let mic = (
      self.mic_source.as_str(),
      Some(&self.mic),
      "Audio/Source/Virtual",
      "MONO",
    );
    let speaker = (
      self.speaker_sink.as_str(),
      self.speaker.as_ref(),
      "Audio/Sink",
      "FL FR",
    );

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
    for node in [self.mic_source.as_str(), self.speaker_sink.as_str()] {
      nodes::destroy(node).await;
    }
    if self.prefix == DEFAULT_PREFIX {
      nodes::destroy(OLD_MIC_SINK).await;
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
    let devices = Arc::new(Devices::new(
      cfg.node_prefix,
      cfg.mic_name,
      cfg.virtual_speaker.then_some(cfg.speaker_name),
    ));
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
        mic_feed: self.devices.mic_feed.clone(),
        mic_feed_desc: format!("{} feed", self.devices.mic),
        capture_node: self.devices.capture_node.clone(),
        capture_desc: format!(
          "{} speaker capture",
          self
            .devices
            .mic
            .strip_suffix(" Mic")
            .unwrap_or(&self.devices.mic)
        ),
        capture_target: self
          .devices
          .speaker
          .is_some()
          .then(|| self.devices.speaker_sink.clone()),
      },
      wires,
      reconnected,
    )?;
    self.streams = Some(streams);
    nodes::link(&self.devices.mic_feed, &self.devices.mic_source).await?;

    let devices = Arc::clone(&self.devices);
    self.restorer = Some(tokio::spawn(async move {
      while again.recv().await.is_some() {
        let restored = match devices.create().await {
          Ok(()) => nodes::link(&devices.mic_feed, &devices.mic_source).await,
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
