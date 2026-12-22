//! The phone app: pairs with a computer and keeps the link and the audio devices running.

mod audio;
mod commands;
mod controls;
mod link_view;
mod stream;

pub fn run() {
  tauri::Builder::default()
    .manage(commands::App::default())
    .invoke_handler(tauri::generate_handler![
      crate::platform,
      commands::paired,
      commands::pair,
      commands::forget,
      commands::connect,
      commands::disconnect,
      commands::set_audio,
      commands::set_tuning,
      commands::status,
      commands::media,
      commands::announce,
    ])
    .run(tauri::generate_context!())
    .expect("the app cannot start");
}
