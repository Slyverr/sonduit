//! The host on this computer: where it is, starting it when it is not running, and a summary
//! for the tray.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use sonduit_client::http;
use sonduit_link::protocol::pairing::DEFAULT_PORT;

use super::system;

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

/// The host this app started, if it started one.
#[derive(Default)]
pub struct Service(Mutex<Option<Child>>);

impl Service {
  /// Starts the host unless one already answers, and waits until it does.
  pub fn start(&self) -> Result<(), String> {
    if connected_devices().is_some() {
      return Ok(());
    }
    let mut child = self.0.lock().unwrap_or_else(PoisonError::into_inner);
    // One still coming up is not started twice.
    if child
      .as_mut()
      .is_none_or(|c| !matches!(c.try_wait(), Ok(None)))
    {
      let started = system::command(program())
        .args(["--port", &port().to_string(), "serve"])
        .spawn()
        .map_err(|e| format!("cannot start the host: {e}"))?;
      *child = Some(started);
    }
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(5) {
      if connected_devices().is_some() {
        return Ok(());
      }
      if let Some(Ok(Some(status))) = child.as_mut().map(Child::try_wait) {
        return Err(format!("the host stopped: {status}"));
      }
      thread::sleep(Duration::from_millis(100));
    }
    Err("the host does not answer".to_string())
  }

  /// Stops the host this app started. Another one is left alone.
  pub fn stop(&self) {
    let Some(mut child) = self.0.lock().unwrap_or_else(PoisonError::into_inner).take() else {
      return;
    };
    // Asked, not killed: it removes its audio devices on the way out.
    let asked = Command::new("kill").arg(child.id().to_string()).status();
    if !asked.is_ok_and(|status| status.success()) {
      let _ = child.kill();
    }
    let _ = child.wait();
  }
}

/// The host's program: the one next to this app, else the one on the path.
fn program() -> PathBuf {
  std::env::current_exe()
    .ok()
    .map(|app| app.with_file_name("sonduit"))
    .filter(|host| host.is_file())
    .unwrap_or_else(|| PathBuf::from("sonduit"))
}

#[tauri::command(async)]
pub fn start_host(service: tauri::State<'_, Service>) -> Result<(), String> {
  service.start()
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
