//! A running link and the audio devices feeding it.

use std::sync::Arc;

use sonduit_client::{Client, MediaAction, MediaState, PairedHost, Profile, Stats};

use super::audio::{Devices, Options};
use super::controls::Controls;

/// The choices of the Audio screen.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Tuning {
  pub profile: Profile,
  pub devices: Options,
}

pub struct Stream {
  /// Dropped first, so the callbacks stop before the link does.
  devices: Devices,
  client: Client,
  options: Options,
}

impl Stream {
  pub fn open(host: &PairedHost, controls: &Arc<Controls>, tuning: Tuning) -> Result<Self, String> {
    let (client, microphone, speaker) = host.connect()?;
    client.set_profile(tuning.profile);
    let devices = Devices::open(microphone, speaker, Arc::clone(controls), tuning.devices)?;
    Ok(Self {
      devices,
      client,
      options: tuning.devices,
    })
  }

  /// Applies what can change while running. `false` when the devices must be opened again.
  pub fn retune(&mut self, tuning: Tuning) -> bool {
    if tuning.devices != self.options {
      return false;
    }
    self.client.set_profile(tuning.profile);
    true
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
