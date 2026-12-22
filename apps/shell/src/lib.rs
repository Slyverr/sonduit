//! The Android app behind the web screen: it pairs with a computer and keeps the link running.

mod audio;
mod commands;
mod controls;
mod stream;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .manage(commands::App::default())
    .invoke_handler(tauri::generate_handler![
      commands::platform,
      commands::paired,
      commands::pair,
      commands::forget,
      commands::connect,
      commands::disconnect,
      commands::set_audio,
      commands::status,
    ])
    .run(tauri::generate_context!())
    .expect("the app cannot start");
}
