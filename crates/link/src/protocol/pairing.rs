//! What a phone and a host say over HTTP to pair.

use serde::{Deserialize, Serialize};

/// The host's HTTP port unless told otherwise; audio uses [`crate::protocol::packet::AUDIO_PORT_OFFSET`] above it.
pub const DEFAULT_PORT: u16 = 8765;
/// Where a phone sends its [`PairRequest`].
pub const PAIR_PATH: &str = "/api/pair/complete";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRequest {
  pub name: String,
  /// The PIN the computer shows.
  pub pin: String,
  /// The device's hex X25519 public key.
  pub public_key: String,
}

/// What a device learns from pairing.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Paired {
  pub device_id: String,
  pub host_name: String,
  /// The host's hex X25519 public key.
  pub public_key: String,
  pub token: String,
}

/// The body of every refusal.
#[derive(Debug, Serialize, Deserialize)]
pub struct ApiError {
  pub error: String,
}
