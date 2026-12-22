//! The JSON bodies of the HTTP API, shared by the server, the command line and the phone.

use serde::{Deserialize, Serialize};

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

/// `POST /api/pair/complete`
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRequest {
  pub name: String,
  pub pin: String,
  /// The device's hex X25519 public key.
  pub public_key: String,
}

/// What a device keeps after pairing.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Paired {
  pub device_id: String,
  pub host_name: String,
  /// The host's hex X25519 public key.
  pub public_key: String,
  pub token: String,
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

/// The body of every refusal.
#[derive(Debug, Serialize, Deserialize)]
pub struct ApiError {
  pub error: String,
}
