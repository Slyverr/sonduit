//! The host on this computer: where it is, starting it when it is not running, and a summary
//! for the tray.

use std::env::consts::EXE_SUFFIX;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::process::Child;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use sonduit_client::http;
use sonduit_link::protocol::pairing::DEFAULT_PORT;

use super::system;

/// Offset from `DEFAULT_PORT` for variant builds (e.g. `SONDUIT_VARIANT=Next`) so they do not
/// collide with an installed host running on the default port.
const VARIANT_PORT_OFFSET: u16 = 10;

/// The host's port: `SONDUIT_PORT` when set, otherwise `DEFAULT_PORT + 10` for a variant build,
/// else `DEFAULT_PORT`.
fn port() -> u16 {
  std::env::var("SONDUIT_PORT")
    .ok()
    .and_then(|port| port.parse().ok())
    .unwrap_or_else(|| {
      if super::variant().is_some() {
        DEFAULT_PORT + VARIANT_PORT_OFFSET
      } else {
        DEFAULT_PORT
      }
    })
}

fn config_dir() -> Option<PathBuf> {
  #[cfg(windows)]
  {
    std::env::var_os("APPDATA")
      .filter(|dir| !dir.is_empty())
      .map(PathBuf::from)
  }
  #[cfg(not(windows))]
  {
    std::env::var_os("XDG_CONFIG_HOME")
      .filter(|dir| !dir.is_empty())
      .map(PathBuf::from)
      .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
  }
}

fn hostname() -> String {
  #[cfg(windows)]
  {
    std::env::var("COMPUTERNAME")
      .ok()
      .filter(|s| !s.is_empty())
      .unwrap_or_else(|| "Sonduit".to_string())
  }
  #[cfg(not(windows))]
  {
    std::fs::read_to_string("/etc/hostname")
      .ok()
      .map(|s| s.trim().to_string())
      .filter(|s| !s.is_empty())
      .or_else(|| std::env::var("HOSTNAME").ok().filter(|s| !s.is_empty()))
      .unwrap_or_else(|| "Sonduit".to_string())
  }
}

fn serve_args() -> Vec<String> {
  let mut args = vec![
    "--port".to_string(),
    port().to_string(),
    "serve".to_string(),
  ];
  if let Some(variant) = super::variant() {
    let slug = variant.to_lowercase().replace([' ', '-'], "_");
    if let Some(config) = config_dir() {
      args.extend([
        "--state".to_string(),
        config
          .join(format!("sonduit-{slug}"))
          .join("state.json")
          .display()
          .to_string(),
      ]);
    }
    args.extend(["--name".to_string(), format!("{} ({variant})", hostname())]);
    #[cfg(target_os = "linux")]
    args.extend([
      "--node-prefix".to_string(),
      format!("sonduit_{slug}"),
      "--mic-name".to_string(),
      format!("Sonduit {variant} Mic"),
      "--speaker-name".to_string(),
      format!("Sonduit {variant} Speaker"),
    ]);
  }
  args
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
        .args(serve_args())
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
    system::stop(&mut child);
    let _ = child.wait();
  }
}

/// The host's program: the one next to this app, else the one on the path.
fn program() -> PathBuf {
  let name = format!("sonduit{EXE_SUFFIX}");
  std::env::current_exe()
    .ok()
    .map(|app| app.with_file_name(&name))
    .filter(|host| host.is_file())
    .unwrap_or_else(|| PathBuf::from(name))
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
