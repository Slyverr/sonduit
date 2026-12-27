//! A running link and the audio devices feeding it.

use std::sync::Arc;

use std::net::IpAddr;

use sonduit_client::{Client, HostAddress, MediaAction, MediaState, PairedHost, Profile, Stats};

use super::audio::Devices;
use super::controls::Controls;
use super::testing;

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
  /// The computer's id, and where it can be reached as last stored.
  host: String,
  stored: Vec<HostAddress>,
}

impl Stream {
  pub fn open(
    host: &PairedHost,
    controls: &Arc<Controls>,
    profile: Profile,
  ) -> Result<Self, OpenError> {
    let (client, microphone, speaker) = host.connect().map_err(OpenError::Link)?;
    client.set_profile(profile);
    if testing::devices_fail() {
      return Err(OpenError::Devices("failed for testing".into()));
    }
    let devices =
      Devices::open(microphone, speaker, Arc::clone(controls)).map_err(OpenError::Devices)?;
    Ok(Self {
      devices,
      client,
      host: host.id().to_string(),
      stored: host.addresses().to_vec(),
    })
  }

  pub fn set_profile(&self, profile: Profile) {
    self.client.set_profile(profile);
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

  /// The computer's id and the reference of its user's picture, once it has said.
  pub fn picture(&self) -> Option<(String, String)> {
    Some((self.host.clone(), self.client.picture()?))
  }

  /// The address the computer answers at.
  pub fn server(&self) -> Option<IpAddr> {
    self.client.server()
  }

  pub fn over_usb(&self) -> Option<bool> {
    self.client.over_usb()
  }

  /// Opens the devices that were taken away again. The link goes on meanwhile.
  pub fn reopen_devices(&mut self) -> Result<(), String> {
    if testing::devices_fail() {
      return Err("failed for testing".into());
    }
    self.devices.reopen()
  }

  /// A device was taken away.
  pub fn lost(&self) -> bool {
    self.devices.lost() || testing::devices_fail()
  }
}
