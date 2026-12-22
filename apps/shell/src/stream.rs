//! A running link and the audio devices feeding it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use sonduit_client::{Client, PairedHost, Stats};

use crate::audio::Devices;

/// What the user has switched on. Read by the audio callbacks.
pub struct Switches {
  pub microphone: AtomicBool,
  pub speaker: AtomicBool,
}

impl Default for Switches {
  fn default() -> Self {
    Self {
      microphone: AtomicBool::new(true),
      speaker: AtomicBool::new(true),
    }
  }
}

impl Switches {
  pub fn set(&self, microphone: bool, speaker: bool) {
    self.microphone.store(microphone, Ordering::Relaxed);
    self.speaker.store(speaker, Ordering::Relaxed);
  }
}

pub struct Stream {
  /// Dropped first, so the callbacks stop before the link does.
  devices: Devices,
  client: Client,
}

impl Stream {
  pub fn open(host: &PairedHost, switches: &Arc<Switches>) -> Result<Self, String> {
    let (client, microphone, speaker) = host.connect()?;
    let devices = Devices::open(microphone, speaker, Arc::clone(switches))?;
    Ok(Self { devices, client })
  }

  pub fn stats(&self) -> Stats {
    self.client.stats()
  }

  /// A device was taken away.
  pub fn lost(&self) -> bool {
    self.devices.lost()
  }
}
