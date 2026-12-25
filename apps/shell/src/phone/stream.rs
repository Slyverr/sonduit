//! A running link and the audio devices feeding it.

use std::sync::Arc;

use std::net::IpAddr;

use sonduit_client::{Client, HostAddress, MediaAction, MediaState, PairedHost, Profile, Stats};

use super::audio::{Devices, Options};
use super::controls::Controls;
use super::testing;

/// The choices of the Audio screen.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Tuning {
  pub profile: Profile,
  pub devices: Options,
}

/// Why a stream could not be opened.
pub enum OpenError {
  /// The link to the computer could not be set up.
  Link(String),
  /// Android would not give the microphone or the speaker.
  Devices(String),
}

impl From<OpenError> for String {
  fn from(error: OpenError) -> Self {
    match error {
      OpenError::Link(why) | OpenError::Devices(why) => why,
    }
  }
}

pub struct Stream {
  /// Dropped first, so the callbacks stop before the link does.
  devices: Devices,
  client: Client,
  options: Options,
  /// The computer's id, and where it can be reached as last stored.
  host: String,
  stored: Vec<HostAddress>,
}

impl Stream {
  pub fn open(
    host: &PairedHost,
    controls: &Arc<Controls>,
    tuning: Tuning,
  ) -> Result<Self, OpenError> {
    let (client, microphone, speaker) = host.connect().map_err(OpenError::Link)?;
    client.set_profile(tuning.profile);
    if testing::devices_fail() {
      return Err(OpenError::Devices("failed for testing".into()));
    }
    let devices = Devices::open(microphone, speaker, Arc::clone(controls), tuning.devices)
      .map_err(OpenError::Devices)?;
    Ok(Self {
      devices,
      client,
      options: tuning.devices,
      host: host.id().to_string(),
      stored: host.addresses().to_vec(),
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

  /// Opens, closes or reopens the microphone to match the controls.
  pub fn apply_microphone(&mut self) {
    self.devices.apply_microphone();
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

  /// The computer's id and addresses, when it has said others than those stored.
  pub fn new_addresses(&mut self) -> Option<(String, Vec<HostAddress>)> {
    let said = self.client.addresses();
    if said.is_empty() || said == self.stored {
      return None;
    }
    self.stored.clone_from(&said);
    Some((self.host.clone(), said))
  }

  /// The address the computer answers at.
  pub fn server(&self) -> Option<IpAddr> {
    self.client.server()
  }

  pub fn over_usb(&self) -> Option<bool> {
    self.client.over_usb()
  }

  /// A device was taken away.
  pub fn lost(&self) -> bool {
    self.devices.lost() || testing::devices_fail()
  }
}
