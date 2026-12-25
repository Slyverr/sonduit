//! One app per user: a second start asks the first to show itself, through an event they share.

use std::thread;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
use windows::core::HSTRING;

use crate::desktop::name;

/// The event, kept until the app ends.
pub struct Instance(Option<Event>);

struct Event(HANDLE);

// Safety: an event belongs to the process and may be used from any of its threads.
unsafe impl Send for Event {}

/// `None` when the app is already running; it has then been asked to show its window.
pub fn claim() -> Option<Instance> {
  // `Local` is the user's own session.
  let event = HSTRING::from(format!(r"Local\{} show", name()));
  // Safety: the name outlives the call.
  let Ok(event) = (unsafe { CreateEventW(None, false, false, &event) }) else {
    // Without it the app still runs; it only cannot tell a second start apart.
    return Some(Instance(None));
  };
  // Safety: asks for the outcome of the call above, on the same thread.
  if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
    // Safety: the event is open.
    let _ = unsafe { SetEvent(event) };
    return None;
  }
  Some(Instance(Some(Event(event))))
}

impl Instance {
  /// Calls `show` for each later start.
  pub fn on_start(self, show: impl Fn() + Send + 'static) {
    let Some(event) = self.0 else {
      return;
    };
    thread::spawn(move || {
      let event = event;
      // Safety: the event is never closed.
      while unsafe { WaitForSingleObject(event.0, INFINITE) } == WAIT_OBJECT_0 {
        show();
      }
    });
  }
}
