//! Windows.

use std::fs::OpenOptions;
use std::path::PathBuf;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Console::{
  CONSOLE_MODE, ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle,
  STD_OUTPUT_HANDLE, SetConsoleMode,
};
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{HSTRING, PWSTR};

use super::{colors_wanted, set};

/// `%APPDATA%`, the user's own folder.
pub fn config_dir() -> Result<PathBuf, String> {
  set("APPDATA").ok_or_else(|| "APPDATA is not set".to_string())
}

/// Files created with these are for their owner alone, as everything in `%APPDATA%` is: only the
/// user, administrators and the system may read that folder.
pub fn private_file() -> OpenOptions {
  OpenOptions::new()
}

/// The path that these bytes of a `file://` address name. It has a slash before the drive.
pub fn path_from_bytes(bytes: Vec<u8>) -> PathBuf {
  let path = String::from_utf8_lossy(&bytes);
  PathBuf::from(path.strip_prefix('/').unwrap_or(&path))
}

/// The computer's name, when it has one.
pub fn hostname() -> Option<String> {
  set("COMPUTERNAME")?.into_os_string().into_string().ok()
}

/// Where the user's picture may be, the best size first. Windows keeps one file for each size, and
/// names them in the registry; there are none until the user has chosen a picture.
pub fn account_pictures() -> Vec<PathBuf> {
  let Some(user) = user_sid() else {
    return Vec::new();
  };
  let key = HSTRING::from(format!(
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{user}"
  ));
  ["Image192", "Image208", "Image240", "Image96", "Image448"]
    .into_iter()
    .filter_map(|size| registry_text(&key, &HSTRING::from(size)))
    .map(PathBuf::from)
    .collect()
}

/// The id Windows knows the user by, as text.
fn user_sid() -> Option<String> {
  let mut token = HANDLE::default();
  // Room for the id behind the structure that points to it, aligned for that structure.
  let mut user = [0u64; 32];
  let mut text = PWSTR::null();
  // Safety: every pointer is to a local that outlives its call, with its size told where asked. The
  // structure is read only once written, and what Windows hands over is given back once.
  unsafe {
    OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
    let found = GetTokenInformation(
      token,
      TokenUser,
      Some(user.as_mut_ptr().cast()),
      size_of_val(&user) as u32,
      &mut 0,
    );
    let _ = CloseHandle(token);
    found.ok()?;

    let user = &*user.as_ptr().cast::<TOKEN_USER>();
    ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
    let sid = text.to_string().ok();
    LocalFree(Some(HLOCAL(text.0.cast())));
    sid
  }
}

/// A text of the registry that is the same for all users.
fn registry_text(key: &HSTRING, name: &HSTRING) -> Option<String> {
  let mut text = [0u16; 1024];
  let mut size = size_of_val(&text) as u32;
  // Safety: the buffer and its size outlive the call, which writes no more than that.
  unsafe {
    RegGetValueW(
      HKEY_LOCAL_MACHINE,
      key,
      name,
      RRF_RT_REG_SZ,
      None,
      Some(text.as_mut_ptr().cast()),
      Some(&mut size),
    )
    .ok()
    .ok()?;
  }
  // Told in bytes, with the zero at the end.
  let length = (size as usize / 2).saturating_sub(1);
  String::from_utf16(&text[..length]).ok()
}

/// Whether to print in color. The console shows the codes for it as text until it is asked not to,
/// and output that goes to a file is no console.
pub fn colors() -> bool {
  let mut mode = CONSOLE_MODE::default();
  // Safety: plain calls on this program's own output, with a place for the mode that outlives them.
  colors_wanted()
    && unsafe {
      GetStdHandle(STD_OUTPUT_HANDLE).is_ok_and(|output| {
        GetConsoleMode(output, &mut mode).is_ok()
          && SetConsoleMode(output, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING).is_ok()
      })
    }
}

/// Resolves on Ctrl-C or Ctrl-Break, and when the console closes or the user logs off.
pub async fn asked_to_stop() {
  use tokio::signal::windows::{ctrl_break, ctrl_close, ctrl_logoff, ctrl_shutdown};
  let (Ok(mut r#break), Ok(mut close), Ok(mut logoff), Ok(mut shutdown)) =
    (ctrl_break(), ctrl_close(), ctrl_logoff(), ctrl_shutdown())
  else {
    let _ = tokio::signal::ctrl_c().await;
    return;
  };
  tokio::select! {
    _ = tokio::signal::ctrl_c() => {}
    _ = r#break.recv() => {}
    _ = close.recv() => {}
    _ = logoff.recv() => {}
    _ = shutdown.recv() => {}
  }
}
