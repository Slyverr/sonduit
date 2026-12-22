//! The host on this computer: where it is, and a summary for the tray.

use std::net::{Ipv4Addr, SocketAddr};

use sonduit_client::http;
use sonduit_link::protocol::pairing::DEFAULT_PORT;

/// The host's port: the usual one, unless `SONDUIT_PORT` says otherwise.
fn port() -> u16 {
  std::env::var("SONDUIT_PORT")
    .ok()
    .and_then(|port| port.parse().ok())
    .unwrap_or(DEFAULT_PORT)
}

#[tauri::command]
pub fn host_url() -> String {
  format!("http://127.0.0.1:{}", port())
}

/// How many devices are connected, `None` when the host is not running.
pub fn connected_devices() -> Option<usize> {
  let server = SocketAddr::from((Ipv4Addr::LOCALHOST, port()));
  let answer = http::get(server, &server.to_string(), "/api/devices").ok()?;
  if answer.status != 200 {
    return None;
  }
  let body: serde_json::Value = serde_json::from_slice(&answer.body).ok()?;
  let devices = body.get("devices")?.as_array()?;
  Some(
    devices
      .iter()
      .filter(|device| device["status"] == "connected")
      .count(),
  )
}
