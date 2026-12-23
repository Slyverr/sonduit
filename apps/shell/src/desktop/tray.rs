//! The tray icon: the host's state at a glance, and the way back to the window.

use std::thread;
use std::time::Duration;

use tauri::menu::{CheckMenuItem, CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager, State, Wry, include_image};

use super::{host, instance, show};

const REFRESH: Duration = Duration::from_secs(3);

/// The menu's tick, which is also the record of the setting.
pub struct AlwaysOnTop(CheckMenuItem<Wry>);

fn state_line(connected: Option<usize>) -> String {
  match connected {
    None => "Host not running".to_string(),
    Some(0) => "Waiting for a device".to_string(),
    Some(1) => "1 device connected".to_string(),
    Some(count) => format!("{count} devices connected"),
  }
}

pub fn create(app: &mut App) -> tauri::Result<()> {
  let state = MenuItemBuilder::new("Sonduit").enabled(false).build(app)?;
  let open = MenuItemBuilder::with_id("open", "Open Sonduit").build(app)?;
  let pin = CheckMenuItemBuilder::with_id("pin", "Always on Top")
    .checked(false)
    .build(app)?;
  let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
  let menu = MenuBuilder::new(app)
    .item(&state)
    .separator()
    .items(&[&open, &pin])
    .separator()
    .item(&quit)
    .build()?;
  app.manage(AlwaysOnTop(pin.clone()));

  let tray = TrayIconBuilder::new()
    // A build under development is told apart by its colours.
    .icon(if instance::name() == "Sonduit" {
      include_image!("icons/tray-icon.png")
    } else {
      include_image!("icons/tray-icon-next.png")
    })
    .tooltip("Sonduit")
    .menu(&menu)
    .show_menu_on_left_click(false)
    .on_menu_event(move |app, event| match event.id().as_ref() {
      "open" => show(app),
      "pin" => keep_on_top(app, pin.is_checked().unwrap_or(false)),
      "quit" => app.exit(0),
      _ => {}
    })
    .on_tray_icon_event(|tray, event| {
      if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
      } = event
      {
        show(tray.app_handle());
      }
    })
    .build(app)?;

  thread::spawn(move || {
    let mut shown = String::new();
    loop {
      let line = state_line(host::connected_devices());
      if line != shown {
        let _ = state.set_text(&line);
        let _ = tray.set_tooltip(Some(format!("{} · {line}", instance::name())));
        shown = line;
      }
      thread::sleep(REFRESH);
    }
  });
  Ok(())
}

fn keep_on_top(app: &AppHandle, on_top: bool) {
  if let Some(window) = app.get_webview_window("main") {
    let _ = window.set_always_on_top(on_top);
  }
}

#[tauri::command]
pub fn always_on_top(pin: State<'_, AlwaysOnTop>) -> bool {
  pin.0.is_checked().unwrap_or(false)
}

#[tauri::command]
pub fn set_always_on_top(app: AppHandle, pin: State<'_, AlwaysOnTop>, on_top: bool) {
  let _ = pin.0.set_checked(on_top);
  keep_on_top(&app, on_top);
}
