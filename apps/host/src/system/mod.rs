//! Small things every system does its own way. Each has a module with the same functions.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use self::unix::*;
#[cfg(windows)]
pub use self::windows::*;

/// Whether the user lets programs print in color: https://no-color.org
fn colors_wanted() -> bool {
  set("NO_COLOR").is_none()
}

/// The value of an environment variable that is set to something.
fn set(name: &str) -> Option<std::path::PathBuf> {
  std::env::var_os(name)
    .filter(|value| !value.is_empty())
    .map(std::path::PathBuf::from)
}
