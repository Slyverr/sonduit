//! The desktop app: a window for the host running on this computer. Closing it leaves a tray
//! icon, and starting it again shows the window of the app already running. It starts the host
//! when none is running, and quitting stops the one it started.

mod host;
mod system;
mod tray;

use std::thread;

use tauri::{AppHandle, Manager, RunEvent, Theme, WebviewWindow, WindowEvent};

use self::system::{autostart, instance};

/// Optional variant label, e.g. `Next` when `SONDUIT_VARIANT=Next`.
pub fn variant() -> Option<String> {
  std::env::var("SONDUIT_VARIANT")
    .ok()
    .filter(|variant| !variant.is_empty())
}

/// What this copy of the app is called. `SONDUIT_VARIANT=Next` makes a build under development
/// "Sonduit Next", which runs beside the installed one.
pub fn name() -> String {
  match variant() {
    Some(variant) => format!("Sonduit {variant}"),
    None => "Sonduit".to_string(),
  }
}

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
      autostart::follow();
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
        let _ = window.set_title(&name());
      }
      Ok(())
    })
    .on_window_event(|window, event| match event {
      WindowEvent::CloseRequested { api, .. } => {
        hide(window.app_handle());
        api.prevent_close();
      }
      WindowEvent::Focused(true) => tray::window_changed(window.app_handle(), true),
      _ => {}
    })
    .invoke_handler(tauri::generate_handler![
      crate::platform,
      host::host_url,
      host::start_host,
      start_at_login,
      set_start_at_login,
      tray::always_on_top,
      tray::set_always_on_top,
      open_url,
      set_title_bar,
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
    tray::window_changed(app, true);
  }
}

/// Leaves only the tray icon.
fn hide(app: &AppHandle) {
  if let Some(window) = app.get_webview_window("main") {
    let _ = window.hide();
    tray::window_changed(app, false);
  }
}

/// The window is there to be seen, if perhaps behind others.
fn is_open(app: &AppHandle) -> bool {
  app.get_webview_window("main").is_some_and(|window| {
    window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
  })
}

/// Opens a web link in the user's browser.
#[tauri::command]
fn open_url(url: String) {
  if url.starts_with("https://") || url.starts_with("http://") {
    system::open_url(&url);
  }
}

/// Colors the title bar like the app: `dark`, `light`, or `auto` for the system's theme.
#[tauri::command]
fn set_title_bar(window: WebviewWindow, theme: &str) {
  let theme = match theme {
    "dark" => Some(Theme::Dark),
    "light" => Some(Theme::Light),
    _ => None,
  };
  system::set_title_bar(&window, theme);
}

#[tauri::command]
fn start_at_login() -> bool {
  autostart::enabled()
}

#[tauri::command]
fn set_start_at_login(on: bool) -> Result<(), String> {
  autostart::set(on)
}
