//! How late packets come: the worst of each second, over the last minute.
//!
//! What a jitter buffer has to hold is how far it is drained below its average before the next
//! packet comes. That is known exactly from the arrivals, unlike from their mean jitter, which says
//! too much of a steady rhythm and too little of a rare delay.
//!
//! An output that takes its audio unevenly drains the buffer the same way, by reading early.

use std::time::{Duration, Instant};

use crate::{Profile, SAMPLE_RATE};

/// Seconds remembered.
const SECONDS: usize = 60;
const SECOND: Duration = Duration::from_secs(1);
/// After this long without a packet the sender had stopped, which no buffer is for.
const PAUSE: Duration = Duration::from_millis(500);
/// Packets this late for this long are not catching up: what was missing is lost, and the later ones
/// are on time by a new measure.
const BEHIND_US: f64 = 20_000.0;
const LOST: Duration = Duration::from_millis(100);
/// The weight of one packet in the average.
const WEIGHT: f64 = 1.0 / 64.0;

/// Allocates nothing, so it is safe in an audio callback.
pub struct Lateness {
  /// When the first packet since the last pause came, and how much audio has come since.
  started: Option<Instant>,
  received_us: f64,
  last: Instant,

  /// How far arrivals run behind the audio in them, on average. Only its changes mean something.
  average_us: f64,
  /// Since when every packet has been late.
  behind_since: Option<Instant>,

  /// The worst of each second, the one going on included, as a ring.
  worst_us: [u32; SECONDS],
  at: usize,
  seen: usize,
  second: Instant,
}

impl Lateness {
  pub fn new(now: Instant) -> Self {
    Self {
      started: None,
      received_us: 0.0,
      last: now,

      average_us: 0.0,
      behind_since: None,

      worst_us: [0; SECONDS],
      at: 0,
      seen: 1,
      second: now,
    }
  }

  /// Takes in a packet holding `audio_us` of sound. `true` when a second has ended.
  pub fn on_packet(&mut self, now: Instant, audio_us: f64) -> bool {
    // The queue is lowest just before the packet, half a packet under where it is on average.
    self.on_audio(now, audio_us, 1.0, audio_us / 2.0)
  }

  /// Takes in a read of `audio_us` of sound by the output: here late means that it came early.
  /// `true` when a second has ended.
  pub fn on_read(&mut self, now: Instant, audio_us: f64) -> bool {
    self.on_audio(now, audio_us, -1.0, 0.0)
  }

  /// `direction` is positive when time without audio drains the queue, negative when audio does.
  fn on_audio(&mut self, now: Instant, audio_us: f64, direction: f64, below_us: f64) -> bool {
    let ended = now.duration_since(self.second) >= SECOND;
    if ended {
      self.second = now;
      self.at = (self.at + 1) % SECONDS;
      self.seen = (self.seen + 1).min(SECONDS);
      self.worst_us[self.at] = 0;
    }

    let paused = now.duration_since(self.last) >= PAUSE;
    self.last = now;

    let Some(started) = self.started.filter(|_| !paused) else {
      self.started = Some(now);
      self.received_us = audio_us;
      self.average_us = 0.0;
      self.behind_since = None;
      return ended;
    };

    let elapsed_us = now.duration_since(started).as_micros() as f64;
    let behind_us = (elapsed_us - self.received_us) * direction;
    self.received_us += audio_us;

    let late_us = behind_us - self.average_us + below_us;

    if late_us < BEHIND_US {
      self.behind_since = None;
    } else if now.duration_since(*self.behind_since.get_or_insert(now)) >= LOST {
      self.behind_since = None;
      self.average_us = behind_us;
      return ended;
    }
    self.average_us += (behind_us - self.average_us) * WEIGHT;

    let worst = &mut self.worst_us[self.at];
    *worst = (*worst).max(late_us.max(0.0) as u32);
    ended
  }

  /// Forgets everything: the packets come another way now.
  pub fn forget(&mut self, now: Instant) {
    *self = Self::new(now);
  }

  /// The samples that cover what `profile` asks for.
  pub(crate) fn covering(&self, profile: Profile) -> usize {
    let us = self.covering_us(profile.spared());

    (f64::from(us) * SAMPLE_RATE / 1_000_000.0) as usize
  }

  /// The delay that covers the last minute but for its `spared` worst seconds. With less than a
  /// minute seen, proportionally fewer are spared.
  pub fn covering_us(&self, spared: usize) -> u32 {
    let mut worst = self.worst_us;
    let spared = spared * self.seen / SECONDS;

    *worst.select_nth_unstable_by(spared, |a, b| b.cmp(a)).1
  }
}
