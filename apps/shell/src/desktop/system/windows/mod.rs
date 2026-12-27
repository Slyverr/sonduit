//! Windows.

pub mod autostart;
pub mod instance;

use std::ffi::OsStr;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};

use tauri::{Theme, WebviewWindow};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

/// A command that opens no console window of its own.
pub fn command(program: impl AsRef<OsStr>) -> Command {
  let mut command = Command::new(program);
  command.creation_flags(CREATE_NO_WINDOW.0);
  command
}

pub fn open_url(url: &str) {
  // Safety: the strings outlive the call, and no window is named.
  unsafe {
    ShellExecuteW(
      None,
      w!("open"),
      &HSTRING::from(url),
      None,
      None,
      SW_SHOWNORMAL,
    )
  };
}

pub fn set_title_bar(window: &WebviewWindow, theme: Option<Theme>) {
  // Only looks: a title bar in the other theme works just as well.
  let _ = window.set_theme(theme);
}

pub fn can_keep_on_top() -> bool {
  true
}

/// The host leaves nothing behind here, and Windows has no way to ask a program without a window.
pub fn stop(child: &mut Child) {
  let _ = child.kill();
}
