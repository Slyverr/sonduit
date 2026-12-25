//! The computer's sound, from the packets taken in to the speaker's queue.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use sonduit_dsp::ring::Producer;
use sonduit_link::quality::reorder::ReorderQueue;
use sonduit_tune::AutoTuner;

use crate::stream::monitor::Monitor;
use crate::stream::shared::Shared;

/// How long after a move packets are held for ones still on the old path, and how many.
const SETTLING: Duration = Duration::from_millis(60);
const SETTLING_DEPTH: usize = 16;
/// Out-of-date packets in a row after which the host is taken to have started counting again.
const RESTARTED: u8 = 10;

/// A speaker packet held for an older one: its number, its audio and the copy of the one before.
type Held = (u32, Vec<u8>, Vec<u8>);

pub(super) struct Incoming {
  speaker: Producer,
  shared: Arc<Shared>,
  tuner: AutoTuner,

  /// The newest speaker packet and how many older ones have arrived since.
  newest: Option<(u32, u8)>,
  /// The packets held since a move, and until when.
  settling: Option<(ReorderQueue<Held>, Instant)>,
}

impl Incoming {
  pub fn new(speaker: Producer, shared: Arc<Shared>) -> Self {
    Self {
      speaker,
      shared,
      tuner: AutoTuner::new(Instant::now()),
      newest: None,
      settling: None,
    }
  }

  /// A new connection numbers its packets from the start again.
  pub fn restart(&mut self) {
    self.newest = None;
    self.settling = None;
  }

  /// Forgets the packets held, which belong to a link that is gone.
  pub fn forget_held(&mut self) {
    self.settling = None;
  }

  /// The stream comes over another path now, which needs at least `floor` samples queued.
  pub fn moved(&mut self, floor: usize, monitor: &mut Monitor) {
    self.tuner.interrupted(Instant::now(), floor);
    self.share_targets();

    self.release(true, monitor);

    let mut held = match self.newest {
      Some((newest, _)) => ReorderQueue::starting_at(newest.wrapping_add(1)),
      None => ReorderQueue::new(),
    };
    held.set_depth(SETTLING_DEPTH, |_| {});
    self.settling = Some((held, Instant::now() + SETTLING));
  }

  /// A speaker packet, held back first if an older one may still be on the path just left.
  pub fn arrived(&mut self, seq: u32, pcm: &[u8], previous: &[u8], monitor: &mut Monitor) {
    let Some((held, _)) = &mut self.settling else {
      self.play(seq, pcm, previous, monitor);
      return;
    };

    let mut ordered = Vec::new();

    let before = seq.wrapping_sub(1);
    if !previous.is_empty() && held.needs_seq(before) {
      let copy = (before, previous.to_vec(), Vec::new());
      held.push(before, copy, |packet| ordered.push(packet));
    }

    let packet = (seq, pcm.to_vec(), previous.to_vec());
    held.push(seq, packet, |packet| ordered.push(packet));

    for (seq, pcm, previous) in ordered {
      self.play(seq, &pcm, &previous, monitor);
    }
  }

  /// Plays what was held once the time for it is over, or at once.
  pub fn release(&mut self, now: bool, monitor: &mut Monitor) {
    if !self
      .settling
      .as_ref()
      .is_some_and(|(_, until)| now || Instant::now() >= *until)
    {
      return;
    }

    if let Some((mut held, _)) = self.settling.take() {
      let mut ordered = Vec::new();
      held.flush(|packet| ordered.push(packet));

      for (seq, pcm, previous) in ordered {
        self.play(seq, &pcm, &previous, monitor);
      }
    }
  }

  /// Queues one speaker packet, and the one before it if that was lost.
  fn play(&mut self, seq: u32, pcm: &[u8], previous: &[u8], monitor: &mut Monitor) {
    monitor.on_packet(seq, pcm.len() / 2);

    let mut lost_one = false;
    if let Some((newest, late)) = self.newest {
      let ahead = seq.wrapping_sub(newest);
      if ahead == 0 || ahead >= 1 << 31 {
        if late + 1 < RESTARTED {
          self.newest = Some((newest, late + 1));
          return;
        }
      } else {
        lost_one = ahead == 2;
      }
    }

    self.newest = Some((seq, 0));

    let mut queued = pcm.len() / 2;
    if lost_one && !previous.is_empty() {
      monitor.down.on_recovered(seq.wrapping_sub(1));
      self.queue(previous);
      queued += previous.len() / 2;
    }
    self.queue(pcm);

    let underruns = self.shared.underruns.load(Ordering::Relaxed);
    self.tuner.on_packet(Instant::now(), queued, underruns);
    self.share_targets();
  }

  fn share_targets(&self) {
    let shared = &self.shared;

    shared.target.store(self.tuner.target(), Ordering::Relaxed);
    shared.worst.store(self.tuner.worst(), Ordering::Relaxed);
  }

  fn queue(&mut self, pcm: &[u8]) {
    let samples = pcm.as_chunks::<2>().0;

    self
      .speaker
      .push(samples.iter().map(|&s| i16::from_le_bytes(s)));
  }
}
