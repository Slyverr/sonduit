//! Covers a gap in the mic stream: the last pitch period carries on and fades out, so a late packet
//! is heard as a brief softening rather than a click into silence.

/// How long a gap is covered before it is left silent.
const FADE_MS: usize = 30;

pub(super) struct Concealer {
  rate: u32,
  /// The last audio heard, as a ring ending just before `at`.
  history: Box<[i16]>,
  at: usize,
  /// The same, oldest first, as it was when the gap began.
  tail: Box<[i16]>,
  period: usize,
  /// Samples made up since the last real one; `fade` once there is nothing left to say.
  made: usize,
  fade: usize,
}

impl Concealer {
  pub fn new(rate: u32) -> Self {
    let fade = rate as usize * FADE_MS / 1000;
    Self {
      rate,
      history: vec![0; sonduit_dsp::needed(rate)].into_boxed_slice(),
      at: 0,
      tail: vec![0; sonduit_dsp::needed(rate)].into_boxed_slice(),
      period: 1,
      // Nothing heard yet, so nothing to carry on.
      made: fade,
      fade,
    }
  }

  /// Takes note of a sample that was played.
  #[inline]
  pub fn heard(&mut self, sample: i16) {
    self.history[self.at] = sample;
    self.at = (self.at + 1) % self.history.len();
    self.made = 0;
  }

  /// Whether a gap still has something to be covered with.
  pub fn active(&self) -> bool {
    self.made < self.fade
  }

  /// The next sample of a gap.
  pub fn next(&mut self) -> i16 {
    if !self.active() {
      return 0;
    }
    if self.made == 0 {
      let (newer, older) = self.history.split_at(self.at);
      self.tail[..older.len()].copy_from_slice(older);
      self.tail[older.len()..].copy_from_slice(newer);
      self.period = sonduit_dsp::period(&self.tail, self.rate).clamp(1, self.tail.len());
    }
    let sample = self.tail[self.tail.len() - self.period + self.made % self.period];
    let left = (self.fade - self.made) as i32;
    self.made += 1;
    (i32::from(sample) * left / self.fade as i32) as i16
  }
}
