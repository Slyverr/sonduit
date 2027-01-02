//! The computer's side of the audio: the virtual mic and speaker, and the streams behind them.

mod jitter;
#[cfg(target_os = "linux")]
mod linux;
pub mod pcm;
mod streams;
#[cfg(windows)]
mod windows;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8};
use std::time::Instant;

use bytes::Bytes;
use sonduit_link::protocol::packet::SAMPLE_RATE;
use tokio::sync::{broadcast, mpsc};

pub use jitter::MicJitterBuffer;

#[cfg(target_os = "linux")]
use self::linux::Engine;
#[cfg(windows)]
use self::windows::Engine;
use crate::stats::MicStats;

/// Cycle asked from the system for both streams: 5 ms.
const QUANTUM: usize = SAMPLE_RATE as usize / 200;

pub struct AudioConfig {
  /// Name of the virtual microphone shown to apps.
  #[cfg(target_os = "linux")]
  pub mic_name: String,
  /// Name of the separate output, when there is one.
  #[cfg(target_os = "linux")]
  pub speaker_name: String,
  /// Prefix for PipeWire node names so two hosts can run side by side.
  #[cfg(target_os = "linux")]
  pub node_prefix: String,
  /// Send only what is routed to a separate output, instead of mirroring the default one.
  #[cfg(target_os = "linux")]
  pub virtual_speaker: bool,
  /// Part of the name of the output that carries the phone's mic, instead of a virtual cable that
  /// is found by itself.
  #[cfg(windows)]
  pub mic_output: Option<String>,
}

/// What only the user can put right before the sound gets through, and live capture state.
#[derive(Default)]
pub struct Setup {
  /// No virtual cable, so apps cannot record the phone's mic.
  pub no_cable: AtomicBool,
  /// The computer plays into the virtual cable, so there is no sound to pass on.
  pub cable_is_output: AtomicBool,
  /// Silence audio sent to phones while the captured desktop output is muted.
  pub follow_system_mute: AtomicBool,
  /// Whether the captured desktop output is muted right now (Linux/PipeWire).
  pub system_muted: AtomicBool,
}

/// Samples of a phone's mic, and when they arrived: how late packets come decides how much is kept
/// waiting, and the playback stream only looks every few ms.
pub type MicPacket = (Instant, Bytes);

/// The running audio side. Audio is 16-bit mono PCM at [`SAMPLE_RATE`].
pub struct AudioBridge {
  /// Phone mic into the virtual mic.
  pub mic_tx: mpsc::Sender<MicPacket>,
  /// The profile of the phone whose mic it is, as a byte.
  pub mic_profile: Arc<AtomicU8>,
  /// Desktop sound, for the phones.
  pub speaker_tx: broadcast::Sender<Bytes>,
  /// Whether some phone is there to hear it.
  pub listening: Arc<AtomicBool>,
  pub mic_stats: Arc<MicStats>,
  pub setup: Arc<Setup>,
  engine: Option<Engine>,
}

/// The other ends of what an [`AudioBridge`] holds, for the system's streams.
struct Wires {
  mic_rx: mpsc::Receiver<MicPacket>,
  mic_profile: Arc<AtomicU8>,
  speaker_tx: broadcast::Sender<Bytes>,
  /// For systems where open streams keep the computer awake, which PipeWire's do not.
  #[cfg_attr(target_os = "linux", expect(dead_code))]
  listening: Arc<AtomicBool>,
  setup: Arc<Setup>,
  stats: Arc<MicStats>,
}

impl AudioBridge {
  /// Creates the virtual devices and starts streaming.
  pub async fn start(cfg: AudioConfig) -> Result<Self, String> {
    let (mut bridge, mic_rx) = Self::unplugged(MicStats::new(SAMPLE_RATE, QUANTUM));
    let wires = Wires {
      mic_rx,
      mic_profile: Arc::clone(&bridge.mic_profile),
      speaker_tx: bridge.speaker_tx.clone(),
      listening: Arc::clone(&bridge.listening),
      setup: Arc::clone(&bridge.setup),
      stats: Arc::clone(&bridge.mic_stats),
    };
    bridge.engine = Some(Engine::start(cfg, wires).await?);
    Ok(bridge)
  }

  /// No devices and no sound: the mic is discarded and nothing is captured.
  pub fn silent() -> Self {
    let (bridge, mut mic_rx) = Self::unplugged(MicStats::default());
    tokio::spawn(async move { while mic_rx.recv().await.is_some() {} });
    bridge
  }

  fn unplugged(stats: MicStats) -> (Self, mpsc::Receiver<MicPacket>) {
    let (mic_tx, mic_rx) = mpsc::channel(64);
    let (speaker_tx, _) = broadcast::channel(32);
    let bridge = Self {
      mic_tx,
      mic_profile: Arc::default(),
      speaker_tx,
      listening: Arc::default(),
      mic_stats: Arc::new(stats),
      setup: Arc::default(),
      engine: None,
    };
    (bridge, mic_rx)
  }

  /// Stops the streams and removes the devices.
  pub async fn shutdown(&mut self) {
    if let Some(mut engine) = self.engine.take() {
      engine.stop().await;
    }
  }
}
