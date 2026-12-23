//! "Start at login": a desktop entry in the user's autostart folder, which the session reads.

use std::fs;
use std::path::PathBuf;

/// By name, not path: an upgrade moves the program, and a package may wrap it.
const ENTRY: &str = "[Desktop Entry]
Type=Application
Name=Sonduit
Exec=sonduit-app --hidden
Icon=sonduit
X-GNOME-Autostart-enabled=true
";

fn path() -> Option<PathBuf> {
  let config = std::env::var_os("XDG_CONFIG_HOME")
    .filter(|dir| !dir.is_empty())
    .map(PathBuf::from)
    .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
  Some(config.join("autostart/dev.sonduit.app.desktop"))
}

#[tauri::command]
pub fn start_at_login() -> bool {
  path().is_some_and(|path| path.exists())
}

#[tauri::command]
pub fn set_start_at_login(on: bool) -> Result<(), String> {
  let path = path().ok_or("there is no home folder to write to")?;
  let written = if on {
    path
      .parent()
      .map_or(Ok(()), fs::create_dir_all)
      .and_then(|()| fs::write(&path, ENTRY))
  } else if path.exists() {
    fs::remove_file(&path)
  } else {
    Ok(())
  };
  written.map_err(|e| format!("cannot change {}: {e}", path.display()))
}
