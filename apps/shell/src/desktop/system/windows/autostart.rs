//! "Start at login": an entry in the user's `Run` key, which Windows reads.

use windows_registry::{CURRENT_USER, Result};

use crate::desktop::name;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The app can be moved or replaced, so its entry follows the one last run.
pub fn follow() {
  if enabled()
    && let Err(e) = set(true)
  {
    eprintln!("{e}");
  }
}

pub fn enabled() -> bool {
  let entry = CURRENT_USER
    .open(RUN)
    .and_then(|run| run.get_string(name()));
  entry.is_ok()
}

pub fn set(on: bool) -> std::result::Result<(), String> {
  let write = || -> Result<()> {
    let run = CURRENT_USER.create(RUN)?;
    if on {
      let app = std::env::current_exe()?;
      run.set_string(name(), format!("\"{}\" --hidden", app.display()))
    } else {
      run.remove_value(name())
    }
  };
  write().map_err(|e| format!("cannot change what starts at login: {e}"))
}
