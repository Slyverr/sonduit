//! The desktop app: a window for the host running on this computer. Closing it leaves a tray
//! icon, and starting it again shows the window of the app already running.

mod host;
mod instance;
mod tray;

use tauri::{AppHandle, Manager, WindowEvent};

pub fn run() {
  let Some(instance) = instance::claim() else {
    return;
  };
  let mut instance = Some(instance);
  tauri::Builder::default()
    .setup(move |app| {
      let handle = app.handle().clone();
      if let Some(instance) = instance.take() {
        instance.on_start(move || show(&handle));
      }
      tray::create(app)?;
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
      tray::always_on_top,
      tray::set_always_on_top,
      open_url,
    ])
    .run(tauri::generate_context!())
    .expect("the app cannot start");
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
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
  }
}
