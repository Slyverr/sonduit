//! Audio threads run ahead of ordinary ones where the system allows it.

/// Raises the priority of the calling thread. Without the permission it stays as it was.
#[cfg(unix)]
pub(crate) fn raise() {
  const PRIO_PROCESS: i32 = 0;
  const URGENT_AUDIO: i32 = -16;
  unsafe extern "C" {
    fn setpriority(which: i32, who: u32, priority: i32) -> i32;
  }
  // Safety: takes plain integers; `who` 0 is the calling thread.
  unsafe { setpriority(PRIO_PROCESS, 0, URGENT_AUDIO) };
}

/// Raises the priority of the calling thread.
#[cfg(windows)]
pub(crate) fn raise() {
  const TIME_CRITICAL: i32 = 15;
  unsafe extern "system" {
    fn GetCurrentThread() -> isize;
    fn SetThreadPriority(thread: isize, priority: i32) -> i32;
  }
  // Safety: takes plain integers; the handle stands for the calling thread and needs no closing.
  unsafe { SetThreadPriority(GetCurrentThread(), TIME_CRITICAL) };
}
