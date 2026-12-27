//! The tray icon: the host's state at a glance, and the way back to the window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use tauri::menu::{CheckMenuItem, CheckMenuItemBuilder, MenuBuilder, MenuItem, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager, State, Wry, include_image};

use super::{hide, host, is_open, name, show};

const REFRESH: Duration = Duration::from_secs(3);

/// The menu's tick, which is also the record of the setting.
pub struct AlwaysOnTop(CheckMenuItem<Wry>);

/// The item that opens the window, or hides it while it is open.
struct OpenItem {
  item: MenuItem<Wry>,
  /// What it says now, so that an open menu is not redrawn for nothing.
  open: AtomicBool,
}

fn state_line(connected: Option<usize>) -> String {
  match connected {
    None => "Host not running".to_string(),
    Some(0) => "Waiting for a device".to_string(),
    Some(1) => "1 device connected".to_string(),
    Some(count) => format!("{count} devices connected"),
  }
}

fn open_label(open: bool) -> &'static str {
  if open { "Hide Sonduit" } else { "Open Sonduit" }
}

/// Makes the menu say what choosing its first item does now. Just after showing or hiding, `open`
/// is what was asked for: the window itself only tells a moment later.
pub fn window_changed(app: &AppHandle, open: bool) {
  if let Some(shown) = app.try_state::<OpenItem>()
    && shown.open.swap(open, Ordering::Relaxed) != open
  {
    let _ = shown.item.set_text(open_label(open));
  }
}

pub fn create(app: &mut App) -> tauri::Result<()> {
  let state = MenuItemBuilder::new("Sonduit").enabled(false).build(app)?;
  let is_open_now = is_open(app.handle());
  let open = MenuItemBuilder::with_id("open", open_label(is_open_now)).build(app)?;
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
  app.manage(OpenItem {
    item: open,
    open: AtomicBool::new(is_open_now),
  });

  let tray = TrayIconBuilder::new()
    // A build under development is told apart by its colours.
    .icon(if name() == "Sonduit" {
      include_image!("icons/tray-icon.png")
    } else {
      include_image!("icons/tray-icon-next.png")
    })
    .tooltip("Sonduit")
    .menu(&menu)
    .show_menu_on_left_click(false)
    .on_menu_event(move |app, event| match event.id().as_ref() {
      "open" if is_open(app) => hide(app),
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

  let app = app.handle().clone();
  thread::spawn(move || {
    let mut shown = String::new();
    loop {
      // Not every system tells when a window is minimized.
      window_changed(&app, is_open(&app));
      let line = state_line(host::connected_devices());
      if line != shown {
        let _ = state.set_text(&line);
        let _ = tray.set_tooltip(Some(format!("{} · {line}", name())));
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
