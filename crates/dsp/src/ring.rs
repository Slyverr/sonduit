//! A lock-free queue of samples from one writer to one reader, for handing audio to and from
//! real-time callbacks: neither end ever blocks or allocates.
//!
//! [`ring`] returns the two ends. Each is used through `&mut`, so there is exactly one of each.

use std::sync::Arc;
use std::sync::atomic::{AtomicI16, AtomicUsize, Ordering};

/// The read and write positions sit on their own cache lines: they belong to different threads.
#[repr(align(64))]
#[derive(Default)]
struct Position(AtomicUsize);

struct Shared {
  /// A power of two long, so a position maps to a slot with a mask even after it wraps.
  slots: Box<[AtomicI16]>,
  read: Position,
  write: Position,
}

impl Shared {
  fn slot(&self, position: usize) -> &AtomicI16 {
    &self.slots[position & (self.slots.len() - 1)]
  }
}

/// The writing end of a [`ring`].
pub struct Producer(Arc<Shared>);

/// The reading end of a [`ring`].
pub struct Consumer(Arc<Shared>);

/// A queue that holds at least `capacity` samples.
pub fn ring(capacity: usize) -> (Producer, Consumer) {
  let shared = Arc::new(Shared {
    slots: (0..capacity.next_power_of_two())
      .map(|_| AtomicI16::new(0))
      .collect(),
    read: Position::default(),
    write: Position::default(),
  });
  (Producer(Arc::clone(&shared)), Consumer(shared))
}

impl Producer {
  /// Appends as many samples as there is room for and returns how many; the rest are dropped.
  pub fn push(&mut self, samples: impl IntoIterator<Item = i16>) -> usize {
    let ring = &*self.0;
    let write = ring.write.0.load(Ordering::Relaxed);
    let used = write.wrapping_sub(ring.read.0.load(Ordering::Acquire));
    let mut count = 0;
    for sample in samples.into_iter().take(ring.slots.len() - used) {
      ring
        .slot(write.wrapping_add(count))
        .store(sample, Ordering::Relaxed);
      count += 1;
    }
    ring
      .write
      .0
      .store(write.wrapping_add(count), Ordering::Release);
    count
  }
}

impl Consumer {
  /// Samples waiting to be read.
  pub fn len(&self) -> usize {
    let read = self.0.read.0.load(Ordering::Relaxed);
    self.0.write.0.load(Ordering::Acquire).wrapping_sub(read)
  }

  pub fn is_empty(&self) -> bool {
    self.len() == 0
  }

  /// The sample `offset` places ahead, which stays queued. `offset` must be below [`Self::len`].
  pub fn at(&self, offset: usize) -> i16 {
    let read = self.0.read.0.load(Ordering::Relaxed);
    self
      .0
      .slot(read.wrapping_add(offset))
      .load(Ordering::Relaxed)
  }

  /// Replaces queued samples from `offset` on; they must all be below [`Self::len`].
  pub fn overwrite(&mut self, offset: usize, samples: &[i16]) {
    let read = self.0.read.0.load(Ordering::Relaxed);
    for (i, &sample) in samples.iter().enumerate() {
      self
        .0
        .slot(read.wrapping_add(offset + i))
        .store(sample, Ordering::Relaxed);
    }
  }

  /// Drops up to `count` samples.
  pub fn skip(&mut self, count: usize) {
    let count = count.min(self.len());
    let read = self.0.read.0.load(Ordering::Relaxed);
    self
      .0
      .read
      .0
      .store(read.wrapping_add(count), Ordering::Release);
  }

  /// Moves the oldest samples into `out` and returns how many there were.
  pub fn pop(&mut self, out: &mut [i16]) -> usize {
    let count = self.len().min(out.len());
    for (i, slot) in out[..count].iter_mut().enumerate() {
      *slot = self.at(i);
    }
    self.skip(count);
    count
  }
}
