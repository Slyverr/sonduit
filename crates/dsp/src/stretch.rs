//! Drops one pitch period from speech or music without a click, so a jitter buffer that has built up a
//! backlog (after a network stall) can catch up smoothly instead of cutting audio out.
//!
//! The caller owns the ring buffer. It copies [`needed`] samples from the read position into a slice,
//! asks [`period`] how long one period is, and writes the [`crossfade`] of the two periods back over
//! the second one, then moves its read position forward by the period. The stream the listener hears
//! is the first period faded into the second, followed by the rest: one period shorter and continuous.

/// Shortest period searched (about 500 Hz).
const MIN_MS: usize = 2;
/// Longest period searched (about 83 Hz, a low male voice).
const MAX_MS: usize = 12;
/// How much of the signal is compared when judging a period.
const WINDOW_MS: usize = 4;
/// Below this mean amplitude the signal is treated as silence and any period will do.
const SILENCE_MEAN_ABS: i64 = 40;

fn samples(rate: u32, ms: usize) -> usize {
  (rate as usize * ms / 1000).max(1)
}

/// Samples the caller must copy out for [`period`] and [`crossfade`] to work with.
pub fn needed(rate: u32) -> usize {
  2 * samples(rate, MAX_MS)
}

/// Length of one period at the start of `src` (at least [`needed`] samples).
pub fn period(src: &[i16], rate: u32) -> usize {
  let min_p = samples(rate, MIN_MS);
  let max_p = samples(rate, MAX_MS);
  let w = samples(rate, WINDOW_MS);
  if src.len() < max_p + w {
    return min_p.max(samples(rate, 5)).min(src.len() / 2);
  }
  let mean_abs = src[..w].iter().map(|&s| (s as i64).abs()).sum::<i64>() / w as i64;
  if mean_abs < SILENCE_MEAN_ABS {
    return samples(rate, 5).clamp(min_p, max_p);
  }
  let mut search = Search::new(src, min_p, max_p, w);
  search.run((rate as usize / 16_000).max(1))
}

/// Lags that fit the on-stack score cache: the whole search range up to 192 kHz.
const MAX_LAGS: usize = 2048;
/// Coarse scores this close to the coarse maximum have their neighbours searched too.
const REFINE_MARGIN: f64 = 0.3;

/// Normalised correlation of the window at the start of `src` with the window one lag later,
/// computed on demand and cached. Lives on the stack: this runs on real-time audio threads.
struct Search<'a> {
  src: &'a [i16],
  min_p: usize,
  lags: usize,
  w: usize,
  /// Energy of the fixed window.
  xx: i64,
  /// Energy of the window at lag `at`, slid to each lag as it is scored.
  yy: i64,
  at: usize,
  /// NaN until scored.
  scores: [f64; MAX_LAGS],
}

fn square(s: i16) -> i64 {
  s as i64 * s as i64
}

fn energy(s: &[i16]) -> i64 {
  s.iter().map(|&v| square(v)).sum()
}

impl<'a> Search<'a> {
  fn new(src: &'a [i16], min_p: usize, max_p: usize, w: usize) -> Self {
    Self {
      src,
      min_p,
      lags: (max_p - min_p + 1).min(MAX_LAGS),
      w,
      xx: energy(&src[..w]),
      yy: energy(&src[min_p..min_p + w]),
      at: min_p,
      scores: [f64::NAN; MAX_LAGS],
    }
  }

  fn score(&mut self, i: usize) -> f64 {
    if !self.scores[i].is_nan() {
      return self.scores[i];
    }
    let (src, w, p) = (self.src, self.w, self.min_p + i);
    while self.at < p {
      self.yy += square(src[self.at + w]) - square(src[self.at]);
      self.at += 1;
    }
    while self.at > p {
      self.at -= 1;
      self.yy += square(src[self.at]) - square(src[self.at + w]);
    }
    let xy: i64 = src[..w]
      .iter()
      .zip(&src[p..p + w])
      .map(|(&x, &y)| i64::from(i32::from(x) * i32::from(y)))
      .sum();
    let denom = ((self.xx as f64) * (self.yy as f64)).sqrt();
    self.scores[i] = if denom > 0.0 { xy as f64 / denom } else { 0.0 };
    self.scores[i]
  }

  /// Scores every `step`-th lag, then every lag around the promising ones.
  fn run(&mut self, step: usize) -> usize {
    let mut coarse = f64::MIN;
    for i in (0..self.lags).step_by(step) {
      coarse = coarse.max(self.score(i));
    }
    let mut best = coarse;
    for c in (0..self.lags).step_by(step) {
      if self.scores[c] >= coarse - REFINE_MARGIN {
        for i in c.saturating_sub(step - 1)..(c + step).min(self.lags) {
          best = best.max(self.score(i));
        }
      }
    }
    // The shortest period that is nearly as good as the best one: a multiple of the real period
    // would remove more audio than needed. Unscored lags are NaN and never match.
    let mut i = self
      .scores
      .iter()
      .position(|&s| s >= best - 0.02)
      .unwrap_or(0);
    while i + 1 < self.lags && self.score(i + 1) > self.scores[i] {
      i += 1; // climb to the top of that peak
    }
    self.min_p + i
  }
}

/// Fades the first period into the second: `out[i]` goes from `src[i]` to `src[p + i]`.
pub fn crossfade(src: &[i16], p: usize, out: &mut [i16]) {
  assert!(src.len() >= 2 * p && out.len() >= p, "needs two periods");
  for i in 0..p {
    let t = (i as f32 + 1.0) / (p as f32 + 1.0);
    let v = src[i] as f32 * (1.0 - t) + src[p + i] as f32 * t;
    out[i] = v.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
  }
}
