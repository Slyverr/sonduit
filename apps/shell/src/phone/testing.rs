//! What trying the app on a phone needs: a switch for a failure that cannot be caused from outside,
//! a reading of what the microphone captures, and what has troubled playback. Only the `testing` feature compiles any of it;
//! otherwise these calls do nothing.

pub use imp::{captured, devices_fail, played, report};

#[cfg(feature = "testing")]
mod imp {
  use std::ffi::{CStr, CString, c_char, c_int};
  use std::sync::atomic::{AtomicU32, Ordering};
  use std::sync::{Mutex, PoisonError};
  use std::time::{Duration, Instant};

  /// The loudest sample captured since the last report.
  static PEAK: AtomicU32 = AtomicU32::new(0);

  // Asked of Android directly: starting `getprop` and `log` this often troubles what is measured.
  unsafe extern "C" {
    fn __system_property_get(name: *const c_char, value: *mut c_char) -> c_int;
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
  }

  fn write(tag: &CStr, line: &str) {
    const INFO: c_int = 4;

    let Ok(text) = CString::new(line) else { return };
    // Safety: both are nul-terminated and outlive the call.
    unsafe { __android_log_write(INFO, tag.as_ptr(), text.as_ptr()) };
  }

  /// `adb shell setprop debug.sonduit.fail 1` makes the audio devices fail, as when Android takes
  /// them away and will not give them back.
  pub fn devices_fail() -> bool {
    /// The room Android asks for, `PROP_VALUE_MAX`.
    const LONGEST: usize = 92;

    let mut value: [c_char; LONGEST] = [0; LONGEST];
    // Safety: the name ends in a nul, and `value` has the room the call may fill.
    unsafe { __system_property_get(c"debug.sonduit.fail".as_ptr(), value.as_mut_ptr()) };

    // Safety: the call leaves a nul-terminated string, an empty one for a switch never set.
    unsafe { CStr::from_ptr(value.as_ptr()) }.to_bytes() == b"1"
  }

  /// Notes what the microphone captured, before the switch and the volume. Runs on the audio
  /// thread, so it only keeps a number.
  pub fn captured(frames: &[i16]) {
    let peak = frames.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    PEAK.fetch_max(peak.into(), Ordering::Relaxed);
  }

  /// Underruns, splices and cuts of the playback buffer, and the device's own glitches.
  static PLAYED: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];

  /// Notes the playback counts. Runs on the audio thread, so it only keeps numbers.
  pub fn played([underruns, splices, cuts]: [u32; 3], xruns: u32) {
    for (kept, now) in PLAYED.iter().zip([underruns, splices, cuts, xruns]) {
      kept.store(now, Ordering::Relaxed);
    }
  }

  /// Writes the captured peak and the playback counts to the phone's log once a second: `adb logcat -s sonduit-test`.
  pub fn report() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if last.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
      return;
    }
    *last = Some(Instant::now());
    let [underruns, splices, cuts, xruns] = PLAYED.each_ref().map(|n| n.load(Ordering::Relaxed));
    let line = format!(
      "captured peak {} underruns {underruns} splices {splices} cuts {cuts} xruns {xruns}",
      PEAK.swap(0, Ordering::Relaxed)
    );
    write(c"sonduit-test", &line);
  }
}

#[cfg(not(feature = "testing"))]
mod imp {
  pub fn devices_fail() -> bool {
    false
  }

  pub fn captured(_: &[i16]) {}

  pub fn played(_: [u32; 3], _: u32) {}

  pub fn report() {}
}
