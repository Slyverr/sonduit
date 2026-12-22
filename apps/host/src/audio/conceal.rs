//! Covers a gap in the mic stream: the last pitch period carries on and fades out, so a late packet
//! is heard as a brief softening rather than a click into silence.

/// How long a gap is covered before it is left silent.
const FADE_MS: usize = 30;
/// How long each repetition takes to settle after the join with what came before it.
const SEAM_MS: usize = 4;

pub(super) struct Concealer {
  rate: u32,
  /// The last audio heard, as a ring ending just before `at`.
  history: Box<[i16]>,
  at: usize,
  /// The same, oldest first, as it was when the gap began.
  tail: Box<[i16]>,
  period: usize,
  /// How far the signal had moved from repeating itself, which each join has to make up.
  step: i32,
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
      step: 0,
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
      let end = self.tail.len() - 1;
      self.period = sonduit_dsp::period(&self.tail, self.rate).clamp(1, end);
      self.step = i32::from(self.tail[end]) - i32::from(self.tail[end - self.period]);
    }
    let phase = self.made % self.period;
    let repeated = i32::from(self.tail[self.tail.len() - self.period + phase]);
    // Speech never repeats exactly, so each repetition starts where the last sound ended and settles
    // onto the period: a jump between the two would click.
    let seam = (self.rate as usize * SEAM_MS / 1000).min(self.period);
    let joined = repeated + self.step * seam.saturating_sub(phase) as i32 / seam as i32;
    let left = (self.fade - self.made) as i32;
    self.made += 1;
    (joined * left / self.fade as i32).clamp(i16::MIN.into(), i16::MAX.into()) as i16
  }
}
