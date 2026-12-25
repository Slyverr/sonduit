//! How much audio to keep queued, on either end of the link.
//!
//! Pure policy, no audio/IO dependencies, so it is unit-testable on any host.
//!
//! - [`Lateness`]: how late packets have come over the last minute.
//! - [`AutoTuner`]: the speaker's buffer, from that and from how often it ran dry.
//! - [`Profile`]: the user's choice between little delay and steady sound.

mod lateness;
mod profile;

use std::time::{Duration, Instant};

pub use self::lateness::Lateness;
pub use self::profile::Profile;

const SAMPLE_RATE: f64 = 48_000.0;

/// 6 ms floor (USB / clean LAN).
pub const MIN_TARGET: usize = 288;
/// 120 ms ceiling, reached only after stalls.
pub const MAX_TARGET: usize = 5760;
/// What is queued until the first arrivals have been seen, 12 ms.
const FIRST: usize = 576;
/// Kept on top of what the arrivals ask for, 2 ms.
const MARGIN: usize = 96;
/// Kept on top of the worst stall, for what the output device takes at once.
const STALL_MARGIN: usize = 1440;
/// The buffer grows at once and shrinks by this much a second, 2 ms.
const SHRINK: usize = 96;

/// +4 ms per underrun, up to +20 ms.
pub const PENALTY_STEP: usize = 192;
pub const PENALTY_MAX: usize = 960;
/// Decay 1 ms every 2 s once clean for 6 s.
const CLEAN_BEFORE_DECAY: Duration = Duration::from_secs(6);
const DECAY_EVERY: Duration = Duration::from_secs(2);
const DECAY_STEP: usize = 48;
/// How long after a change of path an underrun is still put down to it.
const EXCUSE: Duration = Duration::from_millis(300);

/// The speaker's pre-buffer: what recent arrivals needed, plus headroom after each underrun that
/// decays once the link has been clean for a while (fast up, slow down).
pub struct AutoTuner {
  lateness: Lateness,
  /// Samples that cover the usual lateness, and the worst.
  usual: usize,
  worst: usize,

  penalty: usize,
  last_underruns: u32,
  last_event: Instant,
  last_decay: Instant,
  /// Until when running dry is put down to a change of path.
  excused: Option<Instant>,
}

impl AutoTuner {
  pub fn new(now: Instant) -> Self {
    Self {
      lateness: Lateness::new(now),
      usual: FIRST,
      worst: FIRST,

      penalty: 0,
      last_underruns: 0,
      last_event: now,
      last_decay: now,
      excused: None,
    }
  }

  /// Feed the samples one packet brought; returns the pre-buffer target in samples (48 kHz).
  pub fn on_packet(&mut self, now: Instant, samples: usize, underruns_total: u32) -> usize {
    let audio_us = samples as f64 * 1_000_000.0 / SAMPLE_RATE;
    let second_ended = self.lateness.on_packet(now, audio_us);

    let usual = self.covering(Profile::Auto) + MARGIN;
    let worst = self.covering(Profile::Stable) + STALL_MARGIN;
    self.usual = eased(self.usual, usual, second_ended);
    self.worst = eased(self.worst, worst, second_ended);

    self.watch_underruns(now, underruns_total);

    self.target()
  }

  fn covering(&self, profile: Profile) -> usize {
    let us = self.lateness.covering_us(profile.spared());

    (f64::from(us) * SAMPLE_RATE / 1_000_000.0) as usize
  }

  fn watch_underruns(&mut self, now: Instant, total: u32) {
    let ran_dry = total != self.last_underruns;
    self.last_underruns = total;

    if ran_dry && self.excused.is_some_and(|until| now < until) {
      self.excused = None;
    } else if ran_dry {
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
  }

  /// The stream moved to another path: what was seen of the old one, and the break it left, say
  /// nothing about the new one. The target is raised to `floor` at least, and comes down as after
  /// an underrun.
  pub fn interrupted(&mut self, now: Instant, floor: usize) {
    self.lateness.forget(now);
    self.usual = self.usual.min(FIRST);
    self.worst = self.worst.min(FIRST);
    self.excused = Some(now + EXCUSE);

    let short = floor.saturating_sub(self.target());
    if short > 0 {
      self.penalty += short;
      (self.last_event, self.last_decay) = (now, now);
    }
  }

  /// What the network usually needs: a stall that does not keep coming back is let through.
  pub fn target(&self) -> usize {
    (self.usual + self.penalty).clamp(MIN_TARGET, MAX_TARGET)
  }

  /// What covers the longest stall of the last minute too.
  pub fn worst(&self) -> usize {
    (self.worst + self.penalty).clamp(MIN_TARGET, MAX_TARGET)
  }
}

/// `held` on its way to `wanted`: up at once, down a little each second.
pub fn eased(held: usize, wanted: usize, second_ended: bool) -> usize {
  if second_ended {
    wanted.max(held.saturating_sub(SHRINK))
  } else {
    wanted.max(held)
  }
}

/// Latency cap paired with a target: cut what is left beyond ~2x target + 40 ms. A smaller backlog is
/// worked off by squeezing out pitch periods (see `sonduit-dsp`), which is inaudible; a cut is not.
pub fn max_cap_for(target: usize) -> usize {
  (target * 2 + 1920).clamp(2880, 13_440)
}
