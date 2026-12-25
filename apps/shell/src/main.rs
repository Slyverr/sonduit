// Without this, Windows opens a console window next to the app's own.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
  // WebKitGTK fails to draw on some Wayland compositors and with NVIDIA's buffers. Both settings
  // can still be overridden from the environment.
  #[cfg(target_os = "linux")]
  for (name, value) in [
    ("GDK_BACKEND", "x11"),
    ("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
  ] {
    if std::env::var_os(name).is_none() {
      // Safety: nothing else is running yet that could read the environment.
      unsafe { std::env::set_var(name, value) };
    }
  }

  // An AppImage's launcher fixes the theme it finds at the start, and the app would then not notice
  // the system changing it.
  #[cfg(target_os = "linux")]
  if std::env::var_os("APPDIR").is_some_and(|dir| !dir.is_empty()) {
    // Safety: as above.
    unsafe { std::env::remove_var("GTK_THEME") };
  }

  sonduit_app_lib::run()
}
