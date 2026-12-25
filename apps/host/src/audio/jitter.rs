//! The jitter buffer between the phone's mic packets and the virtual mic.

use std::time::{Duration, Instant};

use sonduit_dsp::conceal::Concealer;
use sonduit_tune::{Lateness, Profile, eased};

const JITTER_RING_CAP: usize = 16_384; // power-of-2 (~341ms @ 48kHz)
const JITTER_RING_MASK: usize = JITTER_RING_CAP - 1;

/// Seconds of playback before an underrun counts as feedback (the phone's mic is still starting up before that).
const PENALTY_GRACE_SECS: u64 = 3;
/// Kept on top of what the arrivals ask for.
const MARGIN_MS: usize = 2;
/// Longest pitch period the squeezer looks for (ms); sizes its scratch space.
const MAX_PERIOD_MS: usize = 12;
/// Parts of a second over which a backlog must last to count: packets arriving in a bunch are not one.
const LASTING_PER_SECOND: usize = 10;

/// Adaptive jitter buffer for the phone's mic: the target covers how late packets usually come,
/// a slow servo absorbs the drift between the two sound cards' clocks, a lasting backlog is worked off
/// by dropping whole pitch periods, and a gap is covered by the last one.
pub struct MicJitterBuffer {
  ring: Box<[i16]>,
  r: usize,
  w: usize,
  min_prebuffer: usize,
  max_prebuffer: usize,
  target_samples: usize,
  max_cap_samples: usize,
  lateness: Lateness,
  profile: Profile,
  /// Samples that cover the lateness the profile does not spare.
  covered: usize,
  /// Samples the output takes per read; the target never drops below it.
  block: usize,
  sample_rate: u32,
  started: bool,
  /// Set after an underrun: playback resumes at half the target (a shorter gap) instead of the full one.
  rebuffering: bool,
  /// Extra target after underruns (underrun feedback): +4 ms each, capped, decays 1 ms per 8 s of clean play.
  penalty_samples: usize,
  penalty_decay_at: Option<Instant>,
  /// Samples played since the stream first started; the first seconds (start-up gaps) never count as feedback.
  played_samples: u64,
  /// Pitch periods dropped to work off a backlog (see `catch_up`), and the output since the last one.
  squeezes: u32,
  since_squeeze: usize,
  scratch: Vec<i16>,
  /// The least queued over the current stretch of output and the one before, and how far the current
  /// one has got.
  low: usize,
  low_before: usize,
  low_age: usize,
  concealer: Concealer,
  needs_fade_in: bool,
  last_sample: i16,
  // RFC 3550 arrival jitter, for display
  last_arrival: Option<Instant>,
  jitter_us: f64,
  // Silent PI clock-drift servo
  err_filt: f64,
  read_phase: f64,
  // Diagnostics
  underruns: u32,
  trims: u32,
  overflows: u32,
}

impl MicJitterBuffer {
  pub fn new(sample_rate: u32) -> Self {
    let sr = sample_rate.max(8000) as usize;
    let min_prebuffer = ((sr * 6) / 1000).max(256); // 6 ms floor (USB / clean LAN)
    let max_prebuffer = sr / 1000 * Profile::default().mic_most_ms();
    let initial_target = ((sr * 12) / 1000).clamp(min_prebuffer, max_prebuffer);
    let max_cap = (initial_target * 2 + (sr * 40) / 1000).min((sr * 120) / 1000);
    Self {
      ring: vec![0_i16; JITTER_RING_CAP].into_boxed_slice(),
      r: 0,
      w: 0,
      min_prebuffer,
      max_prebuffer,
      target_samples: initial_target,
      max_cap_samples: max_cap,
      lateness: Lateness::new(Instant::now()),
      profile: Profile::default(),
      covered: initial_target,
      block: 0,
      sample_rate: sr as u32,
      started: false,
      rebuffering: false,
      penalty_samples: 0,
      penalty_decay_at: None,
      played_samples: 0,
      squeezes: 0,
      since_squeeze: 0,
      scratch: vec![0_i16; sonduit_dsp::needed(sr as u32) + sr * MAX_PERIOD_MS / 1000],
      low: usize::MAX,
      low_before: 0,
      low_age: 0,
      concealer: Concealer::new(sr as u32),
      needs_fade_in: false,
      last_sample: 0,
      last_arrival: None,
      jitter_us: 2000.0,
      err_filt: 0.0,
      read_phase: 0.0,
      underruns: 0,
      trims: 0,
      overflows: 0,
    }
  }

  /// How the phone wants delay traded against gaps.
  pub fn set_profile(&mut self, profile: Profile) {
    self.profile = profile;
    self.max_prebuffer = self.sample_rate as usize / 1000 * profile.mic_most_ms();
  }

  /// Times the buffer ran dry while playing (each one re-buffers).
  pub fn underruns(&self) -> u32 {
    self.underruns
  }

  /// Times a burst was trimmed to keep the latency down.
  pub fn trims(&self) -> u32 {
    self.trims
  }

  /// Pitch periods squeezed out to catch up with a backlog.
  pub fn squeezes(&self) -> u32 {
    self.squeezes
  }

  /// Times the ring itself was full and the oldest audio was dropped.
  pub fn overflows(&self) -> u32 {
    self.overflows
  }

  /// Smoothed inter-arrival jitter (µs).
  pub fn jitter_us(&self) -> u32 {
    self.jitter_us as u32
  }

  #[inline]
  pub fn len(&self) -> usize {
    self.w.wrapping_sub(self.r)
  }

  #[inline]
  pub fn is_empty(&self) -> bool {
    self.len() == 0
  }

  #[inline]
  pub fn target_samples(&self) -> usize {
    self.target_samples
  }

  pub fn push_s16le(&mut self, bytes: &[u8]) {
    self.push_s16le_at(bytes, Instant::now());
  }

  pub fn push_s16le_at(&mut self, bytes: &[u8], now: Instant) {
    let samples = bytes.len() / 2;
    if samples == 0 {
      return;
    }

    // Underrun feedback fades out while the stream stays clean.
    if self.penalty_samples > 0 {
      let step = Duration::from_secs(8);
      let due = *self.penalty_decay_at.get_or_insert(now + step);
      if now >= due {
        self.penalty_samples = self
          .penalty_samples
          .saturating_sub(self.sample_rate as usize / 1000);
        self.penalty_decay_at = Some(now + step);
      }
    }

    let rate = f64::from(self.sample_rate);
    let audio_us = samples as f64 * 1_000_000.0 / rate;
    let second_ended = self.lateness.on_packet(now, audio_us);

    // Each read takes a block at once, on top of what lateness drains.
    let late_us = f64::from(self.lateness.covering_us(self.profile.spared()));
    let late = (late_us * rate / 1_000_000.0) as usize;
    let margin = self.sample_rate as usize / 1000 * MARGIN_MS;
    self.covered = eased(self.covered, late + self.block + margin, second_ended);
    self.retarget();

    if let Some(prev) = self.last_arrival {
      let actual_us = now.duration_since(prev).as_micros() as f64;
      if actual_us < 150_000.0 {
        let off = (actual_us - audio_us).abs();
        self.jitter_us = (self.jitter_us + (off - self.jitter_us) / 16.0).clamp(0.0, 25_000.0);
      }
    }
    self.last_arrival = Some(now);

    // Hard capacity clamp to ring size.
    let free = JITTER_RING_CAP.saturating_sub(self.len());
    let to_write = samples.min(JITTER_RING_CAP);
    if to_write > free {
      let drop_n = to_write - free;
      self.overflows = self.overflows.saturating_add(1);
      self.r = self.r.wrapping_add(drop_n);
      self.needs_fade_in = true;
      self.read_phase = 0.0;
    }

    // Bulk copy on little-endian hosts (zero per-sample byte-swap loop).
    let src_bytes = &bytes[..to_write * 2];
    #[cfg(target_endian = "little")]
    {
      let w_idx = self.w & JITTER_RING_MASK;
      let first = to_write.min(JITTER_RING_CAP - w_idx);
      let second = to_write - first;
      // Safety: `first + second == to_write`, both regions are disjoint inside `self.ring`.
      unsafe {
        std::ptr::copy_nonoverlapping(
          src_bytes.as_ptr(),
          self.ring.as_mut_ptr().add(w_idx) as *mut u8,
          first * 2,
        );
        if second > 0 {
          std::ptr::copy_nonoverlapping(
            src_bytes.as_ptr().add(first * 2),
            self.ring.as_mut_ptr() as *mut u8,
            second * 2,
          );
        }
      }
      self.w = self.w.wrapping_add(to_write);
    }
    #[cfg(not(target_endian = "little"))]
    {
      for pair in src_bytes.as_chunks::<2>().0 {
        self.ring[self.w & JITTER_RING_MASK] = i16::from_le_bytes(*pair);
        self.w = self.w.wrapping_add(1);
      }
    }

    // Soft latency trim if a large burst exceeds adaptive max_cap.
    if self.len() > self.max_cap_samples {
      let keep = self.target_samples + (self.sample_rate as usize / 100);
      let drop_n = self.len().saturating_sub(keep);
      self.trims = self.trims.saturating_add(1);
      self.r = self.r.wrapping_add(drop_n);
      self.needs_fade_in = true;
      self.read_phase = 0.0;
      self.err_filt = 0.0;
    }
  }

  /// Sets the target from what lateness needs and what underruns have added.
  fn retarget(&mut self) {
    self.target_samples = (self.covered + self.penalty_samples)
      .clamp(self.min_prebuffer, self.max_prebuffer)
      .max(self.block);

    // Room for a stall's backlog: it is worked off by squeezing, only a bigger one is cut.
    let ms = self.sample_rate as usize / 1000;
    self.max_cap_samples = (self.target_samples * 2 + 40 * ms).min(120 * ms);
  }

  /// Follows how little has been queued lately: what stays above the target is a real backlog.
  fn watch_backlog(&mut self, played: usize) {
    self.low = self.low.min(self.len());
    self.low_age += played;
    if self.low_age >= self.sample_rate as usize / LASTING_PER_SECOND {
      self.low_before = self.low;
      self.low = self.len();
      self.low_age = 0;
    }
  }

  /// Works a backlog off by dropping one pitch period at a time (at most once per 10 ms of output), so
  /// the listener hears slightly faster audio instead of a cut. Only runs well above the target.
  fn catch_up(&mut self) {
    let rate = self.sample_rate;
    let step = rate as usize / 100;
    let lasting = self.low.min(self.low_before).min(self.len());
    if self.since_squeeze < step || lasting <= self.target_samples + step {
      return;
    }
    let need = sonduit_dsp::needed(rate);
    if self.len() < need || self.scratch.len() < need + rate as usize * MAX_PERIOD_MS / 1000 {
      return;
    }
    for i in 0..need {
      self.scratch[i] = self.ring[self.r.wrapping_add(i) & JITTER_RING_MASK];
    }
    let p = sonduit_dsp::period(&self.scratch[..need], rate);
    if p == 0 || 2 * p > need {
      return;
    }
    let (src, rest) = self.scratch.split_at_mut(need);
    sonduit_dsp::crossfade(&src[..2 * p], p, &mut rest[..p]);
    for (i, &sample) in rest[..p].iter().enumerate() {
      self.ring[self.r.wrapping_add(p + i) & JITTER_RING_MASK] = sample;
    }
    self.r = self.r.wrapping_add(p);
    self.squeezes = self.squeezes.saturating_add(1);
    self.since_squeeze = 0;
    self.err_filt = 0.0;
  }

  /// Pop `out.len()` samples into `out`. Returns `true` if audio (or fade-out tail) was written.
  pub fn pop_frame(&mut self, out: &mut [i16]) -> bool {
    // With a large PipeWire quantum, a target below one read would underrun on every read.
    self.block = out.len();
    self.target_samples = self.target_samples.max(self.block);
    if !self.started {
      // The first start waits for the full target; after an underrun the stream is known to be live,
      // so half of it is enough, which shortens the silence a late packet causes.
      let need = if self.rebuffering {
        (self.target_samples / 2).max(self.min_prebuffer / 2)
      } else {
        self.target_samples
      };
      if self.len() < need {
        if !self.concealer.active() {
          out.fill(0);
          self.last_sample = 0;
          return false;
        }
        for slot in out.iter_mut() {
          self.last_sample = self.concealer.cover();
          *slot = self.last_sample;
        }
        return true;
      }
      self.started = true;
      self.rebuffering = false;
      self.needs_fade_in = true;
      self.err_filt = 0.0;
      self.read_phase = 0.0;
    }

    self.watch_backlog(out.len());
    self.catch_up();

    // Silent PI drift servo: imperceptibly adjusts playback rate (±0.15%) to keep fill near target.
    let fill = self.len() as f64;
    let err = fill - self.target_samples as f64;
    self.err_filt += (err - self.err_filt) * 0.02;
    let ratio = (1.0 + self.err_filt * 0.000_001_5).clamp(0.9985, 1.0015);

    self.played_samples = self.played_samples.saturating_add(out.len() as u64);
    self.since_squeeze = self.since_squeeze.saturating_add(out.len());
    let fade_from = self.last_sample;
    let mut underrun = false;
    let mut fade_count = 0usize;

    let exact_rate = (ratio - 1.0).abs() < 0.000_05 && self.read_phase == 0.0;
    if exact_rate {
      for slot in out.iter_mut() {
        if self.r != self.w {
          let s = self.ring[self.r & JITTER_RING_MASK];
          self.r = self.r.wrapping_add(1);
          self.last_sample = s;
          *slot = s;
          self.concealer.heard(s);
          fade_count += 1;
        } else {
          underrun = true;
          self.last_sample = self.concealer.cover();
          *slot = self.last_sample;
        }
      }
    } else {
      for slot in out.iter_mut() {
        let avail = self.len();
        if avail >= 2 {
          let s0 = self.ring[self.r & JITTER_RING_MASK] as f64;
          let s1 = self.ring[self.r.wrapping_add(1) & JITTER_RING_MASK] as f64;
          let val =
            (s0 + (s1 - s0) * self.read_phase).clamp(i16::MIN as f64, i16::MAX as f64) as i16;
          self.last_sample = val;
          *slot = val;
          self.concealer.heard(val);
          fade_count += 1;
          self.read_phase += ratio;
          let advance = self.read_phase.floor() as usize;
          if advance > 0 {
            self.r = self.r.wrapping_add(advance.min(avail));
            self.read_phase -= advance as f64;
          }
        } else if avail == 1 {
          let s = self.ring[self.r & JITTER_RING_MASK];
          self.r = self.r.wrapping_add(1);
          self.read_phase = 0.0;
          self.last_sample = s;
          *slot = s;
          self.concealer.heard(s);
          fade_count += 1;
        } else {
          underrun = true;
          self.last_sample = self.concealer.cover();
          *slot = self.last_sample;
        }
      }
    }

    if self.needs_fade_in && fade_count > 0 {
      let ramp_len = fade_count.min(64);
      let denom = (ramp_len + 1) as i32;
      for (i, slot) in out.iter_mut().take(ramp_len).enumerate() {
        let t = (i + 1) as i32;
        let blended = ((fade_from as i32) * (denom - t) + (*slot as i32) * t) / denom;
        *slot = blended.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
      }
      self.needs_fade_in = false;
    }

    if underrun {
      self.underruns = self.underruns.saturating_add(1);
      self.started = false;
      self.rebuffering = true;
      self.low = usize::MAX;
      self.low_before = 0;
      self.low_age = 0;
      if self.played_samples > self.sample_rate as u64 * PENALTY_GRACE_SECS {
        let step = self.sample_rate as usize / 1000 * self.profile.mic_penalty_ms();
        self.penalty_samples =
          (self.penalty_samples + step).min(self.sample_rate as usize * 20 / 1000);
        self.penalty_decay_at = None;
        self.target_samples = (self.target_samples + step).min(self.max_prebuffer);
      }
    }
    true
  }
}
