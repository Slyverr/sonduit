//! The phones' mic packets on their way to the virtual mic.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use bytes::Bytes;
use sonduit_link::protocol::packet::AudioPacket;
use sonduit_tune::Profile;
use tokio::sync::mpsc;

use super::reorder::ReorderQueue;
use crate::audio::{MicPacket, pcm};
use crate::stats::LinkHub;

/// How long the phone that holds the virtual mic may be silent before another one takes it.
const HOLD: Duration = Duration::from_millis(500);
/// How long a phone that changed path has its packets held for ones still on the old path, and
/// how many.
const SETTLING: Duration = Duration::from_millis(100);
const SETTLING_DEPTH: usize = 8;

pub(super) struct Mic {
  tx: mpsc::Sender<MicPacket>,
  profile: Arc<AtomicU8>,
  queues: HashMap<[u8; 8], ReorderQueue>,
  /// The phones that changed path lately, and until when that counts.
  settling: HashMap<[u8; 8], Instant>,
  owner: Option<([u8; 8], Instant)>,
}

impl Mic {
  pub fn new(tx: mpsc::Sender<MicPacket>, profile: Arc<AtomicU8>) -> Self {
    Self {
      tx,
      profile,
      queues: HashMap::new(),
      settling: HashMap::new(),
      owner: None,
    }
  }

  /// A new connection numbers its packets from the start again.
  pub fn restart(&mut self, peer: &[u8; 8]) {
    self.queues.remove(peer);
    self.settling.remove(peer);
  }

  /// The phone now sends from another address: packets on the two paths may overtake each other.
  pub fn moved(&mut self, peer: [u8; 8]) {
    self.settling.insert(peer, Instant::now() + SETTLING);
    let queue = self.queues.entry(peer).or_default();
    // Deepening lets nothing go.
    queue.set_depth(SETTLING_DEPTH, |_| {});
  }

  /// Puts one packet, at the device's volume, in order and on to the virtual mic.
  pub fn receive(
    &mut self,
    (peer, profile): ([u8; 8], Profile),
    packet: AudioPacket<'_>,
    gain: f32,
    stats: &LinkHub,
    received_us: u64,
  ) {
    pcm::apply_gain(packet.pcm, gain);
    pcm::apply_gain(packet.previous, gain);
    stats.on_mic_level(&peer, pcm::rms(packet.pcm));
    stats.on_mic_packet(&peer, packet.seq, packet.pcm.len(), received_us);

    // Two phones at once would interleave into noise: the first keeps the mic until it goes quiet.
    if self
      .owner
      .is_some_and(|(owner, last)| owner != peer && last.elapsed() < HOLD)
    {
      return;
    }
    self.owner = Some((peer, Instant::now()));
    self.profile.store(profile as u8, Ordering::Relaxed);

    let queue = self.queues.entry(peer).or_default();
    let tx = &self.tx;
    // A full queue means the audio side has stalled: dropping is the only thing that helps.
    let mut deliver = |ordered| {
      let _ = tx.try_send((Instant::now(), ordered));
    };
    if self
      .settling
      .get(&peer)
      .is_some_and(|until| Instant::now() >= *until)
    {
      self.settling.remove(&peer);
      queue.set_depth(ReorderQueue::MAX_SLOTS, &mut deliver);
    }
    let previous_seq = packet.seq.wrapping_sub(1);
    if !packet.previous.is_empty() && queue.needs_seq(previous_seq) {
      stats.on_recovered(&peer, previous_seq);
      queue.push(
        previous_seq,
        Bytes::copy_from_slice(packet.previous),
        &mut deliver,
      );
    }
    queue.push(packet.seq, Bytes::copy_from_slice(packet.pcm), &mut deliver);
  }
}
