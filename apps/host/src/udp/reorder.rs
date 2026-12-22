//! Per-peer UDP reorder buffer.

use std::collections::VecDeque;

use bytes::Bytes;

/// Small per-peer reorder buffer so slightly out-of-order Wi-Fi UDP packets
/// are reassembled in order instead of being silently dropped.
pub struct ReorderQueue {
  initialized: bool,
  next_seq: u32,
  slots: VecDeque<(u32, Bytes)>,
}

impl Default for ReorderQueue {
  fn default() -> Self {
    Self::new()
  }
}

impl ReorderQueue {
  /// Later packets held while waiting for a missing one. The next one after that gives up on
  /// the gap, so a lost packet stalls playback for two packets (about 10 ms at 5 ms each).
  pub const MAX_SLOTS: usize = 1;
  pub const RESYNC_JUMP: i32 = 64;

  pub fn new() -> Self {
    Self {
      initialized: false,
      next_seq: 0,
      slots: VecDeque::with_capacity(Self::MAX_SLOTS + 1),
    }
  }

  /// True if `seq` has not yet been emitted (used to decide whether to recover via FEC).
  #[inline]
  pub fn needs_seq(&self, seq: u32) -> bool {
    if !self.initialized {
      return false;
    }
    let diff = seq.wrapping_sub(self.next_seq) as i32;
    (0..Self::RESYNC_JUMP).contains(&diff) && !self.slots.iter().any(|(s, _)| *s == seq)
  }

  /// Push a received `(seq, pcm)` packet and emit in-order packets via `emit`.
  pub fn push(&mut self, seq: u32, data: Bytes, mut emit: impl FnMut(Bytes)) {
    if !self.initialized {
      self.initialized = true;
      self.next_seq = seq.wrapping_add(1);
      emit(data);
      return;
    }

    let diff = seq.wrapping_sub(self.next_seq) as i32;
    if diff == 0 {
      emit(data);
      self.next_seq = self.next_seq.wrapping_add(1);
      self.flush_contiguous(&mut emit);
      return;
    }

    if diff < 0 && diff > -Self::RESYNC_JUMP {
      // Duplicate or already-emitted late packet.
      return;
    }

    if diff.unsigned_abs() >= Self::RESYNC_JUMP as u32 {
      // Sender restarted sequence counter or huge gap: resync immediately.
      self.slots.clear();
      self.next_seq = seq.wrapping_add(1);
      emit(data);
      return;
    }

    // Slightly ahead (1..RESYNC_JUMP): insert sorted if not duplicate.
    if self.slots.iter().any(|(s, _)| *s == seq) {
      return;
    }
    let mut insert_at = self.slots.len();
    for (i, (s, _)) in self.slots.iter().enumerate() {
      if (*s).wrapping_sub(seq) as i32 > 0 {
        insert_at = i;
        break;
      }
    }
    self.slots.insert(insert_at, (seq, data));

    while self.slots.len() > Self::MAX_SLOTS {
      if let Some((oldest_seq, oldest_data)) = self.slots.pop_front() {
        self.next_seq = oldest_seq.wrapping_add(1);
        emit(oldest_data);
        self.flush_contiguous(&mut emit);
      }
    }
  }

  pub fn flush_contiguous(&mut self, emit: &mut impl FnMut(Bytes)) {
    while let Some((s, _)) = self.slots.front() {
      if *s == self.next_seq {
        let (_, pkt) = self.slots.pop_front().expect("checked front");
        self.next_seq = self.next_seq.wrapping_add(1);
        emit(pkt);
      } else {
        break;
      }
    }
  }
}
