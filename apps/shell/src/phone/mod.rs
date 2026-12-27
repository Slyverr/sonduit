//! The phone app: pairs with a computer and keeps the link and the audio devices running.

mod audio;
mod commands;
mod controls;
mod link_view;
mod listener;
mod stream;
mod testing;

pub fn run() {
  tauri::Builder::default()
    .manage(commands::App::default())
    .invoke_handler(tauri::generate_handler![
      crate::platform,
      commands::computers,
      commands::pair,
      commands::select,
      commands::forget,
      commands::connect,
      commands::disconnect,
      commands::set_audio,
      commands::set_profile,
      commands::status,
      commands::media,
      commands::cover,
      commands::announce,
    ])
    .run(tauri::generate_context!())
    .expect("the app cannot start");
}
