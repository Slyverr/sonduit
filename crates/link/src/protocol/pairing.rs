//! What a phone and a host say over HTTP to pair. The sealed parts are explained in
//! [`crate::crypto::exchange`].

use serde::{Deserialize, Serialize};

/// The host's HTTP port unless told otherwise; audio uses [`crate::protocol::packet::AUDIO_PORT_OFFSET`] above it.
pub const DEFAULT_PORT: u16 = 8765;
/// Where a phone sends its [`Greeting`].
pub const EXCHANGE_PATH: &str = "/api/pair/exchange";
/// Where a phone sends its [`SealedRequest`].
pub const FINISH_PATH: &str = "/api/pair/finish";
/// Where phones before 0.7.1 sent the PIN, readable by anyone on the network. Never accepted.
pub const PLAIN_PATH: &str = "/api/pair/complete";

/// The phone opens an exchange.
#[derive(Debug, Serialize, Deserialize)]
pub struct Greeting {
  /// Hex SPAKE2 message.
  pub message: String,
}

/// The host's answer to a [`Greeting`].
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
  /// Names this exchange in the [`SealedRequest`].
  pub exchange: String,
  /// Hex SPAKE2 message.
  pub message: String,
  /// The host's hex X25519 public key. Only the reply that opens proves it.
  pub public_key: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SealedRequest {
  pub exchange: String,
  /// Hex, a [`PairRequest`] inside.
  pub sealed: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SealedReply {
  /// Hex, a [`Paired`] inside.
  pub sealed: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRequest {
  pub name: String,
  /// The device's hex X25519 public key.
  pub public_key: String,
}

/// What a device learns from pairing.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Paired {
  pub host_name: String,
}

/// The body of every refusal.
#[derive(Debug, Serialize, Deserialize)]
pub struct ApiError {
  pub error: String,
}
