//! Puts the packets of one stream back in order when they overtake each other on the way.

use std::collections::VecDeque;

/// Holds packets that arrived early while an older one may still be on its way.
pub struct ReorderQueue<T> {
  initialized: bool,
  next_seq: u32,
  depth: usize,
  slots: VecDeque<(u32, T)>,
}

impl<T> Default for ReorderQueue<T> {
  fn default() -> Self {
    Self::new()
  }
}

impl<T> ReorderQueue<T> {
  /// Later packets held while waiting for a missing one. The next one after that gives up on
  /// the gap, so a lost packet stalls playback for two packets (about 10 ms at 5 ms each).
  pub const MAX_SLOTS: usize = 1;
  pub const RESYNC_JUMP: i32 = 64;

  pub fn new() -> Self {
    Self {
      initialized: false,
      next_seq: 0,
      depth: Self::MAX_SLOTS,
      slots: VecDeque::with_capacity(Self::MAX_SLOTS + 1),
    }
  }

  /// A queue for a stream that is already running and expects `next_seq`.
  pub fn starting_at(next_seq: u32) -> Self {
    Self {
      initialized: true,
      next_seq,
      ..Self::new()
    }
  }

  /// How many early packets may be held, for a while when the path changes and the two differ in
  /// delay. A packet further ahead than a deepened queue is not waiting for anything still on
  /// its way, so it ends the wait at once.
  pub fn set_depth(&mut self, depth: usize, mut emit: impl FnMut(T)) {
    self.depth = depth;
    while self.slots.len() > self.depth {
      self.give_up(&mut emit);
    }
  }

  /// Lets everything held go, in order.
  pub fn flush(&mut self, mut emit: impl FnMut(T)) {
    while !self.slots.is_empty() {
      self.give_up(&mut emit);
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

  /// Push a received `(seq, data)` packet and emit in-order packets via `emit`.
  pub fn push(&mut self, seq: u32, data: T, mut emit: impl FnMut(T)) {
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

    if self.depth > Self::MAX_SLOTS && diff as usize > self.depth {
      self.flush(&mut emit);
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

    while self.slots.len() > self.depth {
      self.give_up(&mut emit);
    }
  }

  pub fn flush_contiguous(&mut self, emit: &mut impl FnMut(T)) {
    while let Some((s, _)) = self.slots.front() {
      if *s != self.next_seq {
        break;
      }
      if let Some((_, packet)) = self.slots.pop_front() {
        self.next_seq = self.next_seq.wrapping_add(1);
        emit(packet);
      }
    }
  }

  /// Stops waiting for what is missing before the oldest held packet.
  fn give_up(&mut self, emit: &mut impl FnMut(T)) {
    if let Some((seq, data)) = self.slots.pop_front() {
      self.next_seq = seq.wrapping_add(1);
      emit(data);
      self.flush_contiguous(emit);
    }
  }
}
