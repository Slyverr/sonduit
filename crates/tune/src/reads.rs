//! What an output that takes its audio unevenly needs queued.
//!
//! Bluetooth stalls for tens of milliseconds and then takes several blocks at once. The packets
//! say nothing about that, so it is measured where the audio is read.

use std::time::Instant;

use crate::lateness::Lateness;
use crate::profile::Profile;
use crate::{SAMPLE_RATE, eased};

/// Allocates nothing, so it is safe in an audio callback.
pub struct ReadTuner {
  lateness: Lateness,
  /// Samples that cover how early reads usually come, and the worst.
  usual: usize,
  worst: usize,
}

impl ReadTuner {
  pub fn new(now: Instant) -> Self {
    Self {
      lateness: Lateness::new(now),
      usual: 0,
      worst: 0,
    }
  }

  /// Feed the samples one read takes.
  pub fn on_read(&mut self, now: Instant, samples: usize) {
    let audio_us = samples as f64 * 1_000_000.0 / SAMPLE_RATE;
    let second_ended = self.lateness.on_read(now, audio_us);

    self.usual = eased(
      self.usual,
      self.lateness.covering(Profile::Auto),
      second_ended,
    );
    self.worst = eased(
      self.worst,
      self.lateness.covering(Profile::Stable),
      second_ended,
    );
  }

  /// To keep queued on top of what the network needs.
  pub fn usual(&self) -> usize {
    self.usual
  }

  /// What covers the earliest read of the last minute too.
  pub fn worst(&self) -> usize {
    self.worst
  }
}
