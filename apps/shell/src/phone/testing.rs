//! What trying the app on a phone needs: a switch for a failure that cannot be caused from outside,
//! and a reading of what the microphone captures. Only the `testing` feature compiles any of it;
//! otherwise these calls do nothing.

pub use imp::{captured, devices_fail, report};

#[cfg(feature = "testing")]
mod imp {
  use std::process::Command;
  use std::sync::atomic::{AtomicU32, Ordering};
  use std::sync::{Mutex, PoisonError};
  use std::time::{Duration, Instant};

  /// The loudest sample captured since the last report.
  static PEAK: AtomicU32 = AtomicU32::new(0);

  /// `adb shell setprop debug.sonduit.fail 1` makes the audio devices fail, as when Android takes
  /// them away and will not give them back.
  pub fn devices_fail() -> bool {
    // Asked on every status, and asking starts a program: the answer is kept for a moment.
    static KNOWN: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, fail)) = *known
      && at.elapsed() < Duration::from_millis(500)
    {
      return fail;
    }
    let fail = Command::new("getprop")
      .arg("debug.sonduit.fail")
      .output()
      .is_ok_and(|o| o.stdout.starts_with(b"1"));
    *known = Some((Instant::now(), fail));
    fail
  }

  /// Notes what the microphone captured, before the switch and the volume. Runs on the audio
  /// thread, so it only keeps a number.
  pub fn captured(frames: &[i16]) {
    let peak = frames.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    PEAK.fetch_max(peak.into(), Ordering::Relaxed);
  }

  /// Writes the captured peak to the phone's log once a second: `adb logcat -s sonduit-test`.
  pub fn report() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if last.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
      return;
    }
    *last = Some(Instant::now());
    let line = format!("captured peak {}", PEAK.swap(0, Ordering::Relaxed));
    let _ = Command::new("log")
      .args(["-t", "sonduit-test", &line])
      .status();
  }
}

#[cfg(not(feature = "testing"))]
mod imp {
  pub fn devices_fail() -> bool {
    false
  }

  pub fn captured(_: &[i16]) {}

  pub fn report() {}
}
