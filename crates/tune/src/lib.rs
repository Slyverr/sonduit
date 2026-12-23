//! Adaptive speaker pre-buffer ("Auto" profile).
//!
//! Pure policy, no audio/IO dependencies, so it is unit-testable on any host.
//! Target = floor + 3x RFC 3550 inter-arrival jitter + an underrun penalty:
//! each underrun raises headroom immediately, and headroom decays back slowly
//! once the link has been clean for a while (fast up, slow down). A stall, a packet far later
//! than the jitter explains, is covered whole and remembered for a minute: they come back.

use std::time::{Duration, Instant};

const SAMPLE_RATE: f64 = 48_000.0;
/// 6 ms floor (USB / clean LAN).
pub const MIN_TARGET: usize = 288;
/// 120 ms ceiling, reached only after stalls.
pub const MAX_TARGET: usize = 5760;
/// A packet this late is a stall, not jitter.
const STALL_US: f64 = 25_000.0;
/// Later than this the sender stopped, which no buffer is for.
const PAUSE_US: f64 = 500_000.0;
/// Kept on top of a stall, for what the output device takes at once.
const STALL_MARGIN: usize = 1440;
/// How long after a change of path an underrun is still put down to it.
const EXCUSE: Duration = Duration::from_millis(300);
const STALL_HELD: Duration = Duration::from_secs(60);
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
  /// What it takes to cover the worst recent stall, in samples.
  stall: usize,
  stalled: Instant,
  last_underruns: u32,
  /// Until when running dry is put down to a change of path.
  excused: Option<Instant>,
  last_arrival: Option<Instant>,
  last_event: Instant,
  last_decay: Instant,
}

impl AutoTuner {
  pub fn new(now: Instant) -> Self {
    Self {
      jitter_us: 2000.0,
      penalty: 0,
      stall: 0,
      stalled: now,
      last_underruns: 0,
      excused: None,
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
      let late_us = actual_us - expected_us;
      if late_us < STALL_US {
        self.jitter_us =
          (self.jitter_us + (late_us.abs() - self.jitter_us) / 16.0).clamp(0.0, 25_000.0);
      } else if late_us < PAUSE_US {
        let needed = (late_us * SAMPLE_RATE / 1_000_000.0) as usize + STALL_MARGIN;
        if needed >= self.stall {
          self.stall = needed.min(MAX_TARGET);
          self.stalled = now;
        }
      }
    }
    self.last_arrival = Some(now);

    if self.stall > 0
      && now.duration_since(self.stalled) >= STALL_HELD
      && now.duration_since(self.last_decay) >= DECAY_EVERY
    {
      self.stall = self.stall.saturating_sub(DECAY_STEP);
      self.last_decay = now;
    }

    let excused = self.excused.is_some_and(|until| now < until);
    if underruns_total != self.last_underruns && excused {
      self.last_underruns = underruns_total;
      self.excused = None;
    } else if underruns_total != self.last_underruns {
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

  /// The stream moved to another path: the break it left says nothing about the new one, so the
  /// time since the last packet and the next underrun are not held against it. The target is
  /// raised to `floor` at least, and comes down as after an underrun.
  pub fn interrupted(&mut self, now: Instant, floor: usize) {
    self.last_arrival = None;
    self.excused = Some(now + EXCUSE);
    let short = floor.saturating_sub(self.target());
    if short > 0 {
      self.penalty += short;
      (self.last_event, self.last_decay) = (now, now);
    }
  }

  pub fn target(&self) -> usize {
    let jitter_samples = (self.jitter_us * SAMPLE_RATE / 1_000_000.0) as usize;
    (MIN_TARGET + jitter_samples * 3 + self.penalty)
      .max(self.stall)
      .clamp(MIN_TARGET, MAX_TARGET)
  }
}

/// Latency cap paired with a target: cut what is left beyond ~2x target + 40 ms. A smaller backlog is
/// worked off by squeezing out pitch periods (see `sonduit-dsp`), which is inaudible; a cut is not.
pub fn max_cap_for(target: usize) -> usize {
  (target * 2 + 1920).clamp(2880, 13_440)
}
