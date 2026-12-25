//! Counters of the mic path and of the desktop capture, written by the audio thread.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Counters published by the mic pacer thread (one writer, any number of readers).
#[derive(Default)]
pub struct MicStats {
  pub(super) sample_rate: AtomicU32,
  frame_us: AtomicU32,
  pipeline_est_us: AtomicU32,
  fill_samples: AtomicU32,
  target_samples: AtomicU32,
  jitter_us: AtomicU32,
  underruns: AtomicU32,
  trims: AtomicU32,
  overflows: AtomicU32,
  frames: AtomicU64,
  late_ticks: AtomicU32,
  max_late_us: AtomicU32,
  selftest_us: AtomicU32,
  squeezes: AtomicU32,
  // Speaker capture (how evenly PipeWire hands over desktop audio)
  cap_chunks: AtomicU64,
  cap_interval_us: AtomicU32,
  cap_jitter_us: AtomicU32,
  cap_max_gap_us: AtomicU32,
  cap_burst_pct: AtomicU32,
}

/// How the speaker capture delivers audio: evenly spaced chunks, or several at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaptureSnapshot {
  pub chunks: u64,
  pub interval_us: u32,
  pub jitter_us: u32,
  pub max_gap_us: u32,
  /// Share of chunks that arrived less than half a nominal interval after the previous one.
  pub burst_pct: u32,
}

/// Running statistics over the gaps between capture reads. One writer (the capture task).
#[derive(Debug, Default)]
pub struct CaptureTracker {
  interval_us: f64,
  jitter_us: f64,
  max_gap_us: u64,
  chunks: u64,
  bursts: u64,
  nominal_us: u64,
}

impl CaptureTracker {
  pub fn new(nominal_us: u64) -> Self {
    Self {
      nominal_us,
      ..Default::default()
    }
  }

  /// `gap_us` since the previous chunk was read.
  pub fn on_gap(&mut self, gap_us: u64) {
    self.chunks += 1;
    if gap_us < self.nominal_us / 2 {
      self.bursts += 1;
    }
    // A restarted recorder is not a delivery gap.
    if gap_us < 500_000 {
      self.max_gap_us = self.max_gap_us.max(gap_us);
      self.jitter_us += ((gap_us as f64 - self.interval_us).abs() - self.jitter_us) / 32.0;
      self.interval_us += (gap_us as f64 - self.interval_us) / 32.0;
    }
  }

  pub fn snapshot(&self) -> CaptureSnapshot {
    CaptureSnapshot {
      chunks: self.chunks,
      interval_us: self.interval_us as u32,
      jitter_us: self.jitter_us as u32,
      max_gap_us: self.max_gap_us.min(u32::MAX as u64) as u32,
      burst_pct: (self.bursts * 100).checked_div(self.chunks).unwrap_or(0) as u32,
    }
  }
}

/// Plain copy of [`MicStats`] at one instant.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MicSnapshot {
  pub frame_us: u32,
  pub pipeline_est_us: u32,
  pub fill_us: u32,
  pub target_us: u32,
  pub jitter_us: u32,
  pub underruns: u32,
  pub trims: u32,
  pub overflows: u32,
  pub frames: u64,
  pub late_ticks: u32,
  pub max_late_us: u32,
  pub selftest_us: u32,
  /// Pitch periods dropped to catch up after a backlog.
  pub squeezes: u32,
}

impl MicStats {
  /// `frame_samples` = size of one playback cycle, of which one is on its way to the virtual mic.
  pub fn new(sample_rate: u32, frame_samples: usize) -> Self {
    let s = Self::default();
    s.sample_rate.store(sample_rate.max(1), Ordering::Relaxed);
    s.set_cycle(frame_samples, frame_samples);
    s
  }

  /// The playback stream takes `frame_samples` at a time and holds `waiting` that it already took.
  pub fn set_cycle(&self, frame_samples: usize, waiting: usize) {
    let rate = u64::from(self.sample_rate.load(Ordering::Relaxed).max(1));
    let us = |samples: usize| (samples as u64 * 1_000_000 / rate) as u32;
    self.frame_us.store(us(frame_samples), Ordering::Relaxed);
    self.pipeline_est_us.store(us(waiting), Ordering::Relaxed);
  }

  #[allow(clippy::too_many_arguments)]
  pub fn publish(
    &self,
    fill: usize,
    target: usize,
    jitter_us: u32,
    underruns: u32,
    trims: u32,
    overflows: u32,
  ) {
    self.fill_samples.store(fill as u32, Ordering::Relaxed);
    self.target_samples.store(target as u32, Ordering::Relaxed);
    self.jitter_us.store(jitter_us, Ordering::Relaxed);
    self.underruns.store(underruns, Ordering::Relaxed);
    self.trims.store(trims, Ordering::Relaxed);
    self.overflows.store(overflows, Ordering::Relaxed);
    self.frames.fetch_add(1, Ordering::Relaxed);
  }

  /// How many pitch periods the jitter buffer has squeezed out so far.
  pub fn note_squeezes(&self, total: u32) {
    self.squeezes.store(total, Ordering::Relaxed);
  }

  /// A playback cycle started `late_us` after it was due.
  pub fn note_late(&self, late_us: u64) {
    if late_us >= 2_000 {
      self.late_ticks.fetch_add(1, Ordering::Relaxed);
    }
    self
      .max_late_us
      .fetch_max(late_us.min(u32::MAX as u64) as u32, Ordering::Relaxed);
  }

  pub fn publish_capture(&self, c: &CaptureSnapshot) {
    self.cap_chunks.store(c.chunks, Ordering::Relaxed);
    self.cap_interval_us.store(c.interval_us, Ordering::Relaxed);
    self.cap_jitter_us.store(c.jitter_us, Ordering::Relaxed);
    self.cap_max_gap_us.store(c.max_gap_us, Ordering::Relaxed);
    self.cap_burst_pct.store(c.burst_pct, Ordering::Relaxed);
  }

  pub fn capture(&self) -> CaptureSnapshot {
    CaptureSnapshot {
      chunks: self.cap_chunks.load(Ordering::Relaxed),
      interval_us: self.cap_interval_us.load(Ordering::Relaxed),
      jitter_us: self.cap_jitter_us.load(Ordering::Relaxed),
      max_gap_us: self.cap_max_gap_us.load(Ordering::Relaxed),
      burst_pct: self.cap_burst_pct.load(Ordering::Relaxed),
    }
  }

  pub fn set_selftest_us(&self, us: u32) {
    self.selftest_us.store(us, Ordering::Relaxed);
  }

  fn samples_to_us(&self, samples: u32) -> u32 {
    let rate = self.sample_rate.load(Ordering::Relaxed).max(1) as u64;
    (samples as u64 * 1_000_000 / rate) as u32
  }

  pub fn snapshot(&self) -> MicSnapshot {
    MicSnapshot {
      frame_us: self.frame_us.load(Ordering::Relaxed),
      pipeline_est_us: self.pipeline_est_us.load(Ordering::Relaxed),
      fill_us: self.samples_to_us(self.fill_samples.load(Ordering::Relaxed)),
      target_us: self.samples_to_us(self.target_samples.load(Ordering::Relaxed)),
      jitter_us: self.jitter_us.load(Ordering::Relaxed),
      underruns: self.underruns.load(Ordering::Relaxed),
      trims: self.trims.load(Ordering::Relaxed),
      overflows: self.overflows.load(Ordering::Relaxed),
      frames: self.frames.load(Ordering::Relaxed),
      late_ticks: self.late_ticks.load(Ordering::Relaxed),
      max_late_us: self.max_late_us.load(Ordering::Relaxed),
      selftest_us: self.selftest_us.load(Ordering::Relaxed),
      squeezes: self.squeezes.load(Ordering::Relaxed),
    }
  }
}
