//! The desktop app: a window for the host running on this computer. Closing it leaves a tray
//! icon, and starting it again shows the window of the app already running. It starts the host
//! when none is running, and quitting stops the one it started.

mod autostart;
mod host;
mod instance;
mod system;
mod tray;

use std::thread;

use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

pub fn run() {
  let Some(instance) = instance::claim() else {
    return;
  };
  let mut instance = Some(instance);
  // Started at login: only the tray icon, no window.
  let hidden = std::env::args().any(|arg| arg == "--hidden");
  tauri::Builder::default()
    .manage(host::Service::default())
    .setup(move |app| {
      let handle = app.handle().clone();
      autostart::follow_appimage();
      if hidden && let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
      }
      let starter = app.handle().clone();
      thread::spawn(move || {
        // The window says when this fails, and offers to try again.
        let _ = starter.state::<host::Service>().start();
      });
      if let Some(instance) = instance.take() {
        instance.on_start(move || show(&handle));
      }
      tray::create(app)?;
      if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title(&instance::name());
      }
      Ok(())
    })
    .on_window_event(|window, event| {
      if let WindowEvent::CloseRequested { api, .. } = event {
        let _ = window.hide();
        api.prevent_close();
      }
    })
    .invoke_handler(tauri::generate_handler![
      crate::platform,
      host::host_url,
      host::start_host,
      autostart::start_at_login,
      autostart::set_start_at_login,
      tray::always_on_top,
      tray::set_always_on_top,
      open_url,
    ])
    .build(tauri::generate_context!())
    .expect("the app cannot start")
    .run(|app, event| {
      if matches!(event, RunEvent::Exit) {
        app.state::<host::Service>().stop();
      }
    });
}

fn show(app: &AppHandle) {
  if let Some(window) = app.get_webview_window("main") {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
  }
}

/// Opens a web link in the user's browser.
#[tauri::command]
fn open_url(url: String) {
  if url.starts_with("https://") || url.starts_with("http://") {
    // A desktop without xdg-open has no browser to open it with.
    let _ = system::command("xdg-open").arg(url).spawn();
  }
}
