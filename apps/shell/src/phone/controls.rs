//! What the user sets and what the meters show, shared with the audio callbacks. Everything is an
//! atomic, so the real-time threads never wait.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Gains are fixed-point numbers with this many fraction bits.
const FRACTION: u32 = 16;
const UNITY: u32 = 1 << FRACTION;
/// Maximum gain change per sample (~5 ms across unity at 48 kHz) so ducking does not click.
const MAX_GAIN_STEP: u32 = UNITY / 240;
const MIN_GAIN: f32 = 0.1;
const MAX_GAIN: f32 = 2.0;
/// The peak sample that fills the meter; speech rarely comes near full scale.
const FULL_METER: f32 = 24_000.0;

/// One direction of audio: the microphone or the speaker.
pub struct Channel {
  on: AtomicBool,
  gain: AtomicU32,
  /// Gain currently being applied by the audio thread, ramping toward `gain`.
  applied: AtomicU32,
  /// The loudest sample since the meter was last read.
  peak: AtomicU32,
}

impl Default for Channel {
  fn default() -> Self {
    Self {
      on: AtomicBool::new(true),
      gain: AtomicU32::new(UNITY),
      applied: AtomicU32::new(UNITY),
      peak: AtomicU32::new(0),
    }
  }
}

impl Channel {
  pub fn set(&self, on: bool, gain: f32) {
    let gain = gain.clamp(MIN_GAIN, MAX_GAIN);
    self.on.store(on, Ordering::Relaxed);
    self
      .gain
      .store((gain * UNITY as f32).round() as u32, Ordering::Relaxed);
  }

  pub fn on(&self) -> bool {
    self.on.load(Ordering::Relaxed)
  }

  /// Applies the volume (or fades to silence when off), ramping smoothly to avoid clicks.
  pub fn amplify(&self, samples: &mut [i16]) {
    let target = if self.on.load(Ordering::Relaxed) {
      self.gain.load(Ordering::Relaxed)
    } else {
      0
    };
    let mut current = self.applied.load(Ordering::Relaxed);
    if current == 0 && target == 0 {
      samples.fill(0);
      return;
    }
    let mut peak = 0;
    for sample in samples {
      if current < target {
        current = current.saturating_add(MAX_GAIN_STEP).min(target);
      } else if current > target {
        current = current.saturating_sub(MAX_GAIN_STEP).max(target);
      }
      let louder = (i64::from(*sample) * i64::from(current)) >> FRACTION;
      *sample = louder.clamp(i16::MIN.into(), i16::MAX.into()) as i16;
      peak = peak.max(sample.unsigned_abs());
    }
    self.applied.store(current, Ordering::Relaxed);
    self.peak.fetch_max(peak.into(), Ordering::Relaxed);
  }

  /// How loud it has been since the last call, 0 to 1.
  pub fn take_level(&self) -> f32 {
    (self.peak.swap(0, Ordering::Relaxed) as f32 / FULL_METER).min(1.0)
  }
}

#[derive(Default)]
pub struct Controls {
  pub microphone: Channel,
  pub speaker: Channel,
  /// The microphone is not wanted: it is closed, so that Android does not show it as in use. A
  /// pause by smart audio leaves it open, to notice when the sound comes back.
  pub microphone_closed: AtomicBool,
  /// The microphone is to be opened without the echo canceller.
  pub microphone_raw: AtomicBool,
  /// The microphone has given nothing but zeros for a while, as a silenced recording does.
  pub microphone_silent: AtomicBool,
  /// What the devices add, as Android last reported it, in microseconds.
  pub microphone_delay: AtomicU32,
  pub speaker_delay: AtomicU32,
}
