//! A running link and the audio devices feeding it.

use std::sync::Arc;

use sonduit_client::{Client, MediaAction, MediaState, PairedHost, Stats};

use super::audio::Devices;
use super::controls::Controls;

pub struct Stream {
  /// Dropped first, so the callbacks stop before the link does.
  devices: Devices,
  client: Client,
}

impl Stream {
  pub fn open(host: &PairedHost, controls: &Arc<Controls>) -> Result<Self, String> {
    let (client, microphone, speaker) = host.connect()?;
    let devices = Devices::open(microphone, speaker, Arc::clone(controls))?;
    Ok(Self { devices, client })
  }

  pub fn stats(&self) -> Stats {
    self.client.stats()
  }

  pub fn media(&self) -> Option<MediaState> {
    self.client.media()
  }

  pub fn press(&self, action: MediaAction) {
    self.client.press(action);
  }

  /// A device was taken away.
  pub fn lost(&self) -> bool {
    self.devices.lost()
  }
}
