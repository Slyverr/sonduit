//! Adaptive speaker pre-buffer ("Auto" profile).
//!
//! Pure policy, no audio/IO dependencies, so it is unit-testable on any host.
//! Target = floor + 3x RFC 3550 inter-arrival jitter + an underrun penalty:
//! each underrun raises headroom immediately, and headroom decays back slowly
//! once the link has been clean for a while (fast up, slow down).

use std::time::{Duration, Instant};

const SAMPLE_RATE: f64 = 48_000.0;
/// 6 ms floor (USB / clean LAN).
pub const MIN_TARGET: usize = 288;
/// 50 ms ceiling (spiky Wi-Fi).
pub const MAX_TARGET: usize = 2400;
/// +4 ms per underrun, up to +20 ms.
pub const PENALTY_STEP: usize = 192;
pub const PENALTY_MAX: usize = 960;
/// Decay 1 ms every 2 s once clean for 6 s.
const CLEAN_BEFORE_DECAY: Duration = Duration::from_secs(6);
const DECAY_EVERY: Duration = Duration::from_secs(2);
const DECAY_STEP: usize = 48;

pub struct AutoTuner {
  jitter_us: f64,
  penalty: usize,
  last_underruns: u32,
  last_arrival: Option<Instant>,
  last_event: Instant,
  last_decay: Instant,
}

impl AutoTuner {
  pub fn new(now: Instant) -> Self {
    Self {
      jitter_us: 2000.0,
      penalty: 0,
      last_underruns: 0,
      last_arrival: None,
      last_event: now,
      last_decay: now,
    }
  }

  /// Feed one received packet; returns the pre-buffer target in samples (48 kHz).
  pub fn on_packet(&mut self, now: Instant, samples: usize, underruns_total: u32) -> usize {
    if let Some(prev) = self.last_arrival
      && samples > 0
    {
      let actual_us = now.duration_since(prev).as_micros() as f64;
      let expected_us = samples as f64 * 1_000_000.0 / SAMPLE_RATE;
      if actual_us < 150_000.0 {
        let d = (actual_us - expected_us).abs();
        self.jitter_us = (self.jitter_us + (d - self.jitter_us) / 16.0).clamp(0.0, 25_000.0);
      }
    }
    self.last_arrival = Some(now);

    if underruns_total != self.last_underruns {
      self.last_underruns = underruns_total;
      self.penalty = (self.penalty + PENALTY_STEP).min(PENALTY_MAX);
      self.last_event = now;
      self.last_decay = now;
    } else if self.penalty > 0
      && now.duration_since(self.last_event) >= CLEAN_BEFORE_DECAY
      && now.duration_since(self.last_decay) >= DECAY_EVERY
    {
      self.penalty = self.penalty.saturating_sub(DECAY_STEP);
      self.last_decay = now;
    }

    self.target()
  }

  pub fn target(&self) -> usize {
    let jitter_samples = (self.jitter_us * SAMPLE_RATE / 1_000_000.0) as usize;
    (MIN_TARGET + jitter_samples * 3 + self.penalty).clamp(MIN_TARGET, MAX_TARGET)
  }
}

/// Latency cap paired with a target: cut what is left beyond ~2x target + 40 ms. A smaller backlog is
/// worked off by squeezing out pitch periods (see `sonduit-dsp`), which is inaudible; a cut is not.
pub fn max_cap_for(target: usize) -> usize {
  (target * 2 + 1920).clamp(2880, 9600)
}
