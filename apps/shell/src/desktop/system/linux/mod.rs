//! Linux. An AppImage's launcher points the library, program and data paths into the AppImage, which
//! the system's own programs must not inherit.

pub mod autostart;
pub mod instance;

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::{Child, Command};

use gdkx11::X11Screen;
use gdkx11::gdk::{Atom, Screen};
use gdkx11::glib::object::Cast;
use tauri::{Theme, WebviewWindow};

/// Lists of folders, from which the AppImage's own are taken out.
const LISTS: [&str; 3] = ["LD_LIBRARY_PATH", "PATH", "XDG_DATA_DIRS"];
/// Set by the AppImage's GTK hook, for the app alone.
const GTK: [&str; 9] = [
  "GDK_PIXBUF_MODULE_FILE",
  "GIO_MODULE_DIR",
  "GI_TYPELIB_PATH",
  "GSETTINGS_SCHEMA_DIR",
  "GTK_DATA_PREFIX",
  "GTK_EXE_PREFIX",
  "GTK_IM_MODULE_FILE",
  "GTK_PATH",
  "GTK_THEME",
];

/// A command that runs as it would outside the app.
pub fn command(program: impl AsRef<OsStr>) -> Command {
  let mut command = Command::new(program);
  let Some(appdir) = env::var_os("APPDIR").filter(|dir| !dir.is_empty()) else {
    return command;
  };
  for name in LISTS {
    let Some(list) = env::var_os(name) else {
      continue;
    };
    match outside(&list, Path::new(&appdir)) {
      Some(kept) => command.env(name, kept),
      None => command.env_remove(name),
    };
  }
  for name in GTK {
    command.env_remove(name);
  }
  command
}

pub fn open_url(url: &str) {
  // A desktop without xdg-open has no browser to open it with.
  let _ = command("xdg-open").arg(url).spawn();
}

/// The desktop environment draws the title bar, in its own theme.
pub fn set_title_bar(_window: &WebviewWindow, _theme: Option<Theme>) {}

/// Some window managers, such as Hyprland, leave this to the user and ignore apps that ask.
pub fn can_keep_on_top() -> bool {
  Screen::default()
    .and_then(|screen| screen.downcast::<X11Screen>().ok())
    .is_some_and(|screen| screen.supports_net_wm_hint(&Atom::intern("_NET_WM_STATE_ABOVE")))
}

/// Asked, not killed: the host removes its audio devices on the way out.
pub fn stop(child: &mut Child) {
  let asked = Command::new("kill").arg(child.id().to_string()).status();
  if !asked.is_ok_and(|status| status.success()) {
    let _ = child.kill();
  }
}

/// The folders of a list that are not inside `appdir`, `None` when none is left.
fn outside(list: &OsStr, appdir: &Path) -> Option<OsString> {
  let kept =
    env::split_paths(list).filter(|dir| !dir.as_os_str().is_empty() && !dir.starts_with(appdir));
  env::join_paths(kept).ok().filter(|kept| !kept.is_empty())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_appimage_folders_are_left_out() {
    let appdir = Path::new("/tmp/app");
    let list = OsStr::new("/tmp/app/usr/lib/:/usr/lib::/tmp/apple");
    assert_eq!(outside(list, appdir), Some("/usr/lib:/tmp/apple".into()));
    assert_eq!(outside(OsStr::new("/tmp/app/usr/bin:"), appdir), None);
  }
}
