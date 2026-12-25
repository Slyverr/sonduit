//! What a system's audio streams do with the samples, whichever system it is.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use bytes::Bytes;
use sonduit_link::protocol::packet::SAMPLE_RATE;
use sonduit_tune::Profile;
use tokio::sync::{broadcast, mpsc};

use super::{MicJitterBuffer, MicPacket, pcm};
use crate::stats::{CaptureTracker, MicStats};

/// Largest speaker frame sent to the phones: with the piggybacked previous frame it still fits one datagram.
const CAPTURE_CHUNK_SAMPLES: usize = 256;
/// Largest block handed to the playback stream in one cycle (PipeWire's default maximum quantum).
const MAX_PLAYBACK_SAMPLES: usize = 8192;

/// The phone's mic, given out in the blocks the playback stream asks for.
pub(super) struct MicFeed {
  rx: mpsc::Receiver<MicPacket>,
  profile: Arc<AtomicU8>,
  stats: Arc<MicStats>,
  jitter: MicJitterBuffer,
  frame: Vec<i16>,
  last_cycle: Option<Instant>,
}

impl MicFeed {
  pub fn new(rx: mpsc::Receiver<MicPacket>, profile: Arc<AtomicU8>, stats: Arc<MicStats>) -> Self {
    Self {
      rx,
      profile,
      stats,
      jitter: MicJitterBuffer::new(SAMPLE_RATE),
      frame: vec![0; MAX_PLAYBACK_SAMPLES],
      last_cycle: None,
    }
  }

  /// Whether the phone sent something that was not taken yet.
  #[cfg(windows)]
  pub fn waiting(&self) -> bool {
    !self.rx.is_empty()
  }

  /// The output takes `period` samples at a time and keeps `waiting` in its buffer.
  #[cfg(windows)]
  pub fn plays_into(&self, period: usize, waiting: usize) {
    self.stats.set_cycle(period, waiting);
  }

  /// Lets go of what the phone sent.
  #[cfg(windows)]
  pub fn discard(&mut self) {
    while self.rx.try_recv().is_ok() {}
  }

  /// The next `wanted` samples, or as many as one block may hold.
  pub fn next(&mut self, wanted: usize) -> &[i16] {
    let n = wanted.min(MAX_PLAYBACK_SAMPLES);
    let profile = Profile::from_byte(self.profile.load(Ordering::Relaxed));
    self.jitter.set_profile(profile);
    while let Ok((arrived, chunk)) = self.rx.try_recv() {
      self.jitter.push_s16le_at(&chunk, arrived);
    }
    if !self.jitter.pop_frame(&mut self.frame[..n]) {
      self.frame[..n].fill(0);
    }

    let now = Instant::now();
    if let Some(prev) = self.last_cycle.replace(now) {
      let nominal = Duration::from_micros(n as u64 * 1_000_000 / u64::from(SAMPLE_RATE));
      let late = now.duration_since(prev).saturating_sub(nominal);
      self.stats.note_late(late.as_micros() as u64);
    }
    self.stats.publish(
      self.jitter.len(),
      self.jitter.target_samples(),
      self.jitter.jitter_us(),
      self.jitter.underruns(),
      self.jitter.trims(),
      self.jitter.overflows(),
    );
    self.stats.note_squeezes(self.jitter.squeezes());
    &self.frame[..n]
  }
}

/// The desktop's sound, passed on to the phones as it is captured.
pub(super) struct SpeakerTap {
  tx: broadcast::Sender<Bytes>,
  stats: Arc<MicStats>,
  tracker: CaptureTracker,
  last: Option<Instant>,
}

impl SpeakerTap {
  /// `nominal` is how much sound one capture cycle brings, in samples.
  pub fn new(tx: broadcast::Sender<Bytes>, stats: Arc<MicStats>, nominal: usize) -> Self {
    let nominal_us = nominal as u64 * 1_000_000 / u64::from(SAMPLE_RATE);
    Self {
      tx,
      stats,
      tracker: CaptureTracker::new(nominal_us),
      last: None,
    }
  }

  /// Another stream begins: the time since the last one is no gap.
  #[cfg(windows)]
  pub fn restart(&mut self) {
    self.last = None;
  }

  /// Interleaved 16-bit stereo, so that neither channel of the desktop's sound is lost; phones get
  /// mono.
  pub fn push(&mut self, stereo: &[u8]) {
    for chunk in stereo.chunks(CAPTURE_CHUNK_SAMPLES * 4) {
      let _ = self.tx.send(Bytes::from(pcm::downmix(chunk)));
    }

    let now = Instant::now();
    if let Some(prev) = self.last.replace(now) {
      self
        .tracker
        .on_gap(now.duration_since(prev).as_micros() as u64);
      if self.tracker.snapshot().chunks.is_multiple_of(64) {
        self.stats.publish_capture(&self.tracker.snapshot());
      }
    }
  }
}
