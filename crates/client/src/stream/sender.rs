//! The thread that sends the microphone.

use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use sonduit_dsp::ring::Consumer;
use sonduit_link::protocol::packet::{Direction, encode_audio};

use crate::stream::priority;
use crate::stream::shared::Shared;

/// The largest packet any profile asks for, so the previous one still fits in beside it.
const MOST: usize = 320;
/// The longest sleep, should a wake-up be missed.
const IDLE: Duration = Duration::from_millis(4);

pub(crate) fn run(mut queue: Consumer, shared: &Shared) {
  priority::raise();
  let mut samples = [0; MOST];
  let (mut pcm, mut previous) = (Vec::new(), Vec::new());
  let (mut plain, mut wire) = (Vec::new(), Vec::new());
  // Never restarts, so no number is used twice with the same keys.
  let mut seq = 1_u32;

  while shared.running.load(Ordering::Acquire) {
    let packet = shared.profile().packet().min(MOST);
    let count = queue.pop(&mut samples[..packet]);
    if count == 0 {
      // A swap, so audio queued just before it is seen by the check after it.
      shared.sender_parked.swap(true, Ordering::SeqCst);
      if queue.is_empty() {
        thread::park_timeout(IDLE);
      }
      shared.sender_parked.store(false, Ordering::SeqCst);
      continue;
    }
    pcm.clear();
    pcm.extend(samples[..count].iter().flat_map(|s| s.to_le_bytes()));
    // Until the host has answered there is nothing to encrypt with: the audio is dropped.
    if let Some(connection) = shared.connection() {
      let copy: &[u8] = if shared.redundant.load(Ordering::Relaxed) {
        &previous
      } else {
        &[]
      };
      encode_audio(Direction::Mic, seq, &pcm, copy, &mut plain);
      connection.session.seal_audio(seq, &plain, &mut wire);
      // A send that fails is a lost packet.
      let _ = connection.socket.send(&wire);
    }
    seq = seq.wrapping_add(1);
    std::mem::swap(&mut pcm, &mut previous);
  }
}
