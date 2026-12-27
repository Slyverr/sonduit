//! What the desktop app asks of the system it runs on. Each has a module with the same functions:
//!
//! - `command`: a program outside the app.
//! - `open_url`: a web link in the user's browser.
//! - `set_title_bar`: the theme of the window's title bar.
//! - `can_keep_on_top`: whether a window may stay above the others. Asked on the main thread.
//! - `stop`: ending the host this app started.
//! - `autostart`: starting at login.
//! - `instance`: telling a second start of the app from the first.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use self::linux::*;
#[cfg(windows)]
pub use self::windows::*;
