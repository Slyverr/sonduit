//! The app around the web screens: on Android it is the phone's side of the link, on Linux a
//! window and tray icon for the host running on the same computer.

#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(target_os = "android")]
mod phone;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  #[cfg(target_os = "android")]
  phone::run();
  #[cfg(not(target_os = "android"))]
  desktop::run();
}

/// Which of the two sets of screens to show.
#[tauri::command]
fn platform() -> &'static str {
  if cfg!(target_os = "android") {
    "android"
  } else {
    "desktop"
  }
}
