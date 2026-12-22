//! The reading side of a speaker's jitter buffer: hands a fixed amount of audio to every output
//! callback, however unevenly the packets arrive.
//!
//! It holds back until enough is queued, steers the fill level towards the target by playing at
//! most 0.15% fast or slow, works a backlog off one pitch period at a time, and cuts only what
//! is beyond the limit. Running dry fades out instead of clicking.

use crate::ring::Consumer;
use crate::stretch;

/// The highest sample rate the fixed-size work buffers are made for.
const MAX_RATE: u32 = 48_000;
/// [`stretch::needed`] at [`MAX_RATE`].
const SQUEEZE: usize = 1152;
/// Samples over which a jump in the signal is smoothed.
const RAMP: usize = 64;

pub struct Playout {
  queue: Consumer,
  rate: u32,
  playing: bool,
  /// Set by running dry: playing resumes at half the target, which makes the gap shorter.
  rebuffering: bool,
  /// Smoothed distance from the target, in samples.
  fill_error: f64,
  /// Fraction of a sample already played, while playing slightly fast or slow.
  phase: f64,
  since_squeeze: usize,
  last: i16,
  underruns: u32,
}

impl Playout {
  /// `rate` is in samples per second, at most 48 000.
  pub fn new(queue: Consumer, rate: u32) -> Self {
    assert!(rate <= MAX_RATE, "unsupported sample rate {rate}");
    Self {
      queue,
      rate,
      playing: false,
      rebuffering: false,
      fill_error: 0.0,
      phase: 0.0,
      since_squeeze: 0,
      last: 0,
      underruns: 0,
    }
  }

  /// Samples queued.
  pub fn buffered(&self) -> usize {
    self.queue.len()
  }

  /// How often the queue has run dry.
  pub fn underruns(&self) -> u32 {
    self.underruns
  }

  /// Fills `out` with the next samples. `target` is how many to keep queued and `limit` the
  /// backlog beyond which the oldest are cut.
  pub fn fill(&mut self, out: &mut [i16], target: usize, limit: usize) {
    let mut jumped = false;
    // A limit below the target would cut the queue before playing could ever start.
    let limit = limit.max(target);
    let backlog = self.queue.len();
    if backlog > limit {
      self.queue.skip(backlog - limit);
      jumped = true;
    }

    if !self.playing {
      let need = if self.rebuffering {
        (target / 2).max(128)
      } else {
        target
      };
      if self.queue.len() < need {
        out.fill(0);
        return;
      }
      (self.playing, self.rebuffering) = (true, false);
      jumped = true;
    }
    if jumped {
      (self.fill_error, self.phase) = (0.0, 0.0);
    }

    self.squeeze(out.len(), target);
    let from = self.last;
    let played = self.play(out, target);

    if jumped {
      let ramp = played.min(RAMP);
      let steps = ramp as i32 + 1;
      for (i, sample) in out[..ramp].iter_mut().enumerate() {
        let t = i as i32 + 1;
        *sample = ((i32::from(from) * (steps - t) + i32::from(*sample) * t) / steps) as i16;
      }
    }
  }

  /// Works a backlog off by dropping one pitch period, at most once per 10 ms of output: the
  /// listener hears slightly faster audio instead of a cut.
  fn squeeze(&mut self, output: usize, target: usize) {
    self.since_squeeze = self.since_squeeze.saturating_add(output);
    let interval = self.rate as usize / 100;
    let needed = stretch::needed(self.rate).min(SQUEEZE);
    let queued = self.queue.len();
    if self.since_squeeze < interval || queued <= target + interval || queued < needed {
      return;
    }
    let mut window = [0; SQUEEZE];
    for (i, sample) in window[..needed].iter_mut().enumerate() {
      *sample = self.queue.at(i);
    }
    let period = stretch::period(&window[..needed], self.rate);
    if period == 0 || 2 * period > needed {
      return;
    }
    let mut blend = [0; SQUEEZE / 2];
    stretch::crossfade(&window[..2 * period], period, &mut blend[..period]);
    self.queue.overwrite(period, &blend[..period]);
    self.queue.skip(period);
    self.since_squeeze = 0;
    self.fill_error = 0.0;
  }

  /// Copies the queue to `out` and returns how many of its samples came from the queue.
  fn play(&mut self, out: &mut [i16], target: usize) -> usize {
    let queued = self.queue.len();
    // The senders' clocks differ a little from the output's; follow them inaudibly.
    self.fill_error += (queued as f64 - target as f64 - self.fill_error) * 0.02;
    let speed = (1.0 + self.fill_error * 0.000_001_5).clamp(0.9985, 1.0015);
    let exact = (speed - 1.0).abs() < 0.000_05 && self.phase == 0.0;

    let (mut read, mut played) = (0, 0);
    for sample in out.iter_mut() {
      let left = queued - read;
      if left == 0 {
        self.last = ((i32::from(self.last) * 217) >> 8) as i16;
      } else if exact || left == 1 {
        self.last = self.queue.at(read);
        self.phase = 0.0;
        read += 1;
        played += 1;
      } else {
        let from = f64::from(self.queue.at(read));
        let to = f64::from(self.queue.at(read + 1));
        self.last = (from + (to - from) * self.phase) as i16;
        self.phase += speed;
        let advance = self.phase as usize;
        read += advance.min(left);
        self.phase -= advance as f64;
        played += 1;
      }
      *sample = self.last;
    }
    self.queue.skip(read);

    if played < out.len() {
      (self.playing, self.rebuffering) = (false, true);
      self.underruns += 1;
    }
    played
  }
}
