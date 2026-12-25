//! Which outputs there are, and hearing of it when that changes.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use wasapi::{Device, DeviceEnumerator, DeviceEventCallbacks, DeviceEventRegistration, Direction};

use super::Result;

/// VB-CABLE's driver, which is in the name of its output. What is played there, apps record from
/// "CABLE Output". The output's own name is another one while the cable is being installed.
const CABLE: &str = "VB-Audio Virtual Cable";
/// Newer cables have a second output, "CABLE In 16ch", which leads to the same place.
const PLAIN: &str = "CABLE Input";

pub struct Devices {
  enumerator: DeviceEnumerator,
  /// Part of the name of the output that carries the mic, when the user chose one.
  mic_output: Option<String>,
  changed: Arc<AtomicBool>,
  /// Tells `changed`, for as long as it is kept.
  _events: DeviceEventRegistration,
}

impl Devices {
  pub fn new(mic_output: Option<String>) -> Result<Self> {
    let enumerator = DeviceEnumerator::new()?;
    let changed = Arc::new(AtomicBool::new(false));

    let mut callbacks = DeviceEventCallbacks::new();
    let tell = || {
      let changed = Arc::clone(&changed);
      move || changed.store(true, Ordering::Relaxed)
    };
    let (default, added, removed, state) = (tell(), tell(), tell(), tell());
    callbacks.set_default_device_callback(move |_, _, _| default());
    callbacks.set_device_added_callback(move |_| added());
    callbacks.set_device_removed_callback(move |_| removed());
    callbacks.set_device_state_callback(move |_, _| state());
    let events = enumerator.register_notification_callback(callbacks)?;

    Ok(Self {
      enumerator,
      mic_output,
      changed,
      _events: events,
    })
  }

  /// Whether a device came, went or became the default since [`Self::settle`].
  pub fn changed(&self) -> bool {
    self.changed.load(Ordering::Relaxed)
  }

  /// Called before looking the devices up.
  pub fn settle(&self) {
    self.changed.store(false, Ordering::Relaxed);
  }

  /// What the user hears the computer through. `None` without any output.
  pub fn default_output(&self) -> Option<Device> {
    self.enumerator.get_default_device(Direction::Render).ok()
  }

  /// The output that carries the phone's mic to apps: of several, the cable's plain one.
  pub fn mic_output(&self) -> Result<Option<Device>> {
    let outputs = self.enumerator.get_device_collection(Direction::Render)?;
    let mut found = None;
    for output in &outputs {
      let output = output?;
      if !self.carries_mic(&output)? {
        continue;
      }
      if output.get_friendlyname()?.starts_with(PLAIN) {
        return Ok(Some(output));
      }
      found.get_or_insert(output);
    }
    Ok(found)
  }

  /// Whether what is played there ends up in the microphone that apps record.
  pub fn carries_mic(&self, output: &Device) -> Result<bool> {
    let wanted = self.mic_output.as_deref().unwrap_or(CABLE);
    let name = output.get_friendlyname()?;
    Ok(name.to_lowercase().contains(&wanted.to_lowercase()))
  }
}
