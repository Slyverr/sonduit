//! One app per user: a second start asks the first to show itself, over a socket in the
//! runtime directory.

use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::thread;

pub struct Instance(Option<UnixListener>);

/// What this copy of the app is called. `SONDUIT_VARIANT=Next` makes a build under development
/// "Sonduit Next", which runs beside the installed one.
pub fn name() -> String {
  match std::env::var("SONDUIT_VARIANT") {
    Ok(variant) if !variant.is_empty() => format!("Sonduit {variant}"),
    _ => "Sonduit".to_string(),
  }
}

fn socket_path() -> PathBuf {
  std::env::var_os("XDG_RUNTIME_DIR")
    .filter(|dir| !dir.is_empty())
    .map_or_else(std::env::temp_dir, PathBuf::from)
    .join(format!(
      "{}-app.sock",
      name().to_lowercase().replace(' ', "-")
    ))
}

/// `None` when the app is already running; it has then been asked to show its window.
pub fn claim() -> Option<Instance> {
  let path = socket_path();
  if UnixStream::connect(&path).is_ok() {
    return None;
  }
  // Left behind by an app that did not quit cleanly.
  let _ = std::fs::remove_file(&path);
  // Without the socket the app still runs; it only cannot tell a second start apart.
  Some(Instance(UnixListener::bind(&path).ok()))
}

impl Instance {
  /// Calls `show` for each later start.
  pub fn on_start(self, show: impl Fn() + Send + 'static) {
    let Some(listener) = self.0 else {
      return;
    };
    thread::spawn(move || {
      for _ in listener.incoming().flatten() {
        show();
      }
    });
  }
}
