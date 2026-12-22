//! The JSON bodies of the HTTP API, shared by the server, the command line and the phone.

use serde::{Deserialize, Serialize};
pub use sonduit_link::pairing::{ApiError, PairRequest, Paired};

/// `GET /api/health`
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
  pub name: String,
  pub device_id: String,
  pub version: String,
}

/// `POST /api/pair/start`, this computer only.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingStarted {
  pub pin: String,
  pub expires_in: u64,
  /// Addresses a phone can reach this computer at.
  pub addresses: Vec<String>,
}

/// `GET /api/pair/status`, this computer only.
#[derive(Debug, Serialize, Deserialize)]
pub struct PairingStatus {
  pub open: bool,
  /// Name of the device that paired since pairing was last opened.
  pub paired: Option<String>,
}

/// `GET /api/devices`, this computer only.
#[derive(Debug, Serialize, Deserialize)]
pub struct Devices {
  pub devices: Vec<Device>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
  pub id: String,
  pub name: String,
  pub last_seen_unix: u64,
}
