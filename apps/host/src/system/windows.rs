//! Windows.

use std::fs::OpenOptions;
use std::path::PathBuf;

use super::set;

/// `%APPDATA%`, the user's own folder.
pub fn config_dir() -> Result<PathBuf, String> {
  set("APPDATA").ok_or_else(|| "APPDATA is not set".to_string())
}

/// Files created with these are for their owner alone, as everything in `%APPDATA%` is: only the
/// user, administrators and the system may read that folder.
pub fn private_file() -> OpenOptions {
  OpenOptions::new()
}

/// The path that these bytes of a `file://` address name. It has a slash before the drive.
pub fn path_from_bytes(bytes: Vec<u8>) -> PathBuf {
  let path = String::from_utf8_lossy(&bytes);
  PathBuf::from(path.strip_prefix('/').unwrap_or(&path))
}

/// The computer's name, when it has one.
pub fn hostname() -> Option<String> {
  set("COMPUTERNAME")?.into_os_string().into_string().ok()
}

/// Resolves on Ctrl-C or Ctrl-Break, and when the console closes or the user logs off.
pub async fn asked_to_stop() {
  use tokio::signal::windows::{ctrl_break, ctrl_close, ctrl_logoff, ctrl_shutdown};
  let (Ok(mut r#break), Ok(mut close), Ok(mut logoff), Ok(mut shutdown)) =
    (ctrl_break(), ctrl_close(), ctrl_logoff(), ctrl_shutdown())
  else {
    let _ = tokio::signal::ctrl_c().await;
    return;
  };
  tokio::select! {
    _ = tokio::signal::ctrl_c() => {}
    _ = r#break.recv() => {}
    _ = close.recv() => {}
    _ = logoff.recv() => {}
    _ = shutdown.recv() => {}
  }
}
