//! The JSON bodies of the HTTP API, shared by the server, the command line and the phone.

use serde::{Deserialize, Serialize};
pub use sonduit_link::protocol::pairing::ApiError;

/// `GET /api/health`
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Health {
  pub name: String,
  pub device_id: String,
  pub version: String,
  /// What the user still has to put right.
  #[serde(default)]
  pub setup: Setup,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Setup {
  /// Apps cannot record phones' mics until a virtual audio cable is installed.
  pub no_cable: bool,
  /// The computer plays into that cable, so phones hear nothing.
  pub cable_is_output: bool,
  /// Whether this host can follow the desktop output's mute state (Linux/PipeWire).
  #[serde(default)]
  pub can_follow_system_mute: bool,
  /// Silence audio sent to phones while the captured desktop output is muted.
  #[serde(default)]
  pub follow_system_mute: bool,
  /// Whether the captured desktop output is muted right now (Linux/PipeWire).
  #[serde(default)]
  pub system_muted: bool,
}

/// `PATCH /api/audio`, this computer only: what is left out stays as it is.
#[derive(Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
#[serde(rename_all = "camelCase")]
pub struct AudioChanges {
  /// Silence audio sent to phones while the captured desktop output is muted.
  pub follow_system_mute: Option<bool>,
}

/// `POST /api/pair/start`, this computer only.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PairingStarted {
  pub pin: String,
  #[cfg_attr(feature = "ts", ts(type = "number"))]
  pub expires_in: u64,
  /// Addresses a phone can reach this computer at.
  pub addresses: Vec<String>,
  /// The host's hex public key, for the phone to check what it pairs with.
  pub public_key: String,
}

/// `GET /api/pair/status`, this computer only.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PairingStatus {
  pub open: bool,
  /// Name of the device that paired since pairing was last opened.
  pub paired: Option<String>,
}

/// `GET /api/devices`, this computer only.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Devices {
  pub devices: Vec<Device>,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Device {
  pub id: String,
  pub name: String,
  /// What to show it with (see [`crate::security::TrustedPeer::picture`]).
  #[serde(default)]
  pub picture: String,
  pub status: DeviceStatus,
  /// While connected: through USB tethering or not, when that can be told.
  #[serde(default)]
  pub over_usb: Option<bool>,
  /// Whether its microphone reaches the computer's apps.
  pub allow_mic: bool,
  /// Whether it gets the computer's sound.
  pub allow_speaker: bool,
  /// Whether its media buttons work.
  pub allow_media: bool,
  /// Whether it is told what is playing.
  pub show_now_playing: bool,
  pub mic_gain: f32,
  pub speaker_gain: f32,
  /// How loud its microphone is right now, 0..1.
  pub mic_level: f32,
  #[cfg_attr(feature = "ts", ts(type = "number"))]
  pub last_seen_unix: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum DeviceStatus {
  Connected,
  /// Its app is open but not streaming.
  Online,
  Offline,
}

/// `PATCH /api/devices/{id}`, this computer only: what is left out stays as it is.
#[derive(Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, optional_fields))]
#[serde(rename_all = "camelCase")]
pub struct DeviceChanges {
  /// What this computer calls it. Blank is ignored.
  pub name: Option<String>,
  /// One of another kind than [`Device::picture`] says is ignored.
  pub picture: Option<String>,
  pub allow_mic: Option<bool>,
  pub allow_speaker: Option<bool>,
  pub allow_media: Option<bool>,
  pub show_now_playing: Option<bool>,
  /// 0.1 to 2.0.
  pub mic_gain: Option<f32>,
  pub speaker_gain: Option<f32>,
}
