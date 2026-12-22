//! Streaming linear resampling, for audio devices that do not run at the rate of the link.

/// Converts a stream of samples from one rate to another, block by block, without allocating.
pub struct Resampler {
  /// Input samples per output sample.
  step: f64,
  /// Where the next output falls, in input samples from the start of the coming block; -1 is the
  /// last sample of the block before.
  position: f64,
  previous: i16,
}

impl Resampler {
  pub fn new(from_rate: u32, to_rate: u32) -> Self {
    Self {
      step: f64::from(from_rate.max(1)) / f64::from(to_rate.max(1)),
      position: 0.0,
      previous: 0,
    }
  }

  /// Passes the converted form of `input` to `out`, one sample at a time.
  pub fn process(&mut self, input: &[i16], mut out: impl FnMut(i16)) {
    let Some(&last) = input.last() else { return };
    if self.step == 1.0 {
      input.iter().for_each(|&sample| out(sample));
      return;
    }
    // Interpolating needs the sample after `index`, so stop one short of the end.
    let end = (input.len() - 1) as f64;
    while self.position < end {
      let index = self.position.floor();
      let fraction = self.position - index;
      let (from, to) = if index < 0.0 {
        (self.previous, input[0])
      } else {
        (input[index as usize], input[index as usize + 1])
      };
      out((f64::from(from) + (f64::from(to) - f64::from(from)) * fraction) as i16);
      self.position += self.step;
    }
    self.position -= input.len() as f64;
    self.previous = last;
  }
}
