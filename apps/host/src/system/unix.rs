//! Linux, and what other Unix systems share with it.

use std::ffi::OsString;
use std::fs::OpenOptions;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use super::{colors_wanted, set};

/// `$XDG_CONFIG_HOME`, or `~/.config`.
pub fn config_dir() -> Result<PathBuf, String> {
  set("XDG_CONFIG_HOME")
    .or_else(|| set("HOME").map(|home| home.join(".config")))
    .ok_or_else(|| "neither XDG_CONFIG_HOME nor HOME is set".to_string())
}

/// Files created with these are for their owner alone.
pub fn private_file() -> OpenOptions {
  let mut options = OpenOptions::new();
  options.mode(0o600);
  options
}

/// The path that these bytes of a `file://` address name.
pub fn path_from_bytes(bytes: Vec<u8>) -> PathBuf {
  PathBuf::from(OsString::from_vec(bytes))
}

/// The computer's name, when it has one.
pub fn hostname() -> Option<String> {
  let name = std::fs::read_to_string("/etc/hostname").ok()?;
  Some(name.trim().to_string()).filter(|name| !name.is_empty())
}

/// Where the user's picture may be, the likeliest first: the one set in the desktop's settings, then
/// the files that login screens have long read.
pub fn account_pictures() -> Vec<PathBuf> {
  let settings = set("USER").map(|user| PathBuf::from("/var/lib/AccountsService/icons").join(user));
  let home = set("HOME");
  let faces = [".face", ".face.icon"]
    .into_iter()
    .filter_map(|name| Some(home.as_ref()?.join(name)));
  settings.into_iter().chain(faces).collect()
}

/// Whether to print in color.
pub fn colors() -> bool {
  colors_wanted()
}

/// Resolves on Ctrl-C or on SIGTERM, which is what `kill` and systemd send.
pub async fn asked_to_stop() {
  use tokio::signal::unix::{SignalKind, signal};
  let Ok(mut terminate) = signal(SignalKind::terminate()) else {
    let _ = tokio::signal::ctrl_c().await;
    return;
  };
  tokio::select! {
    _ = tokio::signal::ctrl_c() => {}
    _ = terminate.recv() => {}
  }
}
