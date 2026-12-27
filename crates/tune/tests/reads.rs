use std::time::{Duration, Instant};

use sonduit_tune::*;

/// 5 ms at 48 kHz.
const BLOCK: usize = 240;

/// `rounds` of a read every 5 ms, each followed by a stall of `stall_ms` that is made up at once.
fn feed(reads: &mut ReadTuner, start: Instant, rounds: u32, stall_ms: u64) -> Instant {
  let mut now = start;
  for _ in 0..rounds {
    for _ in 0..40 {
      now += Duration::from_millis(5);
      reads.on_read(now, BLOCK);
    }

    now += Duration::from_millis(stall_ms);
    for _ in 0..stall_ms / 5 {
      reads.on_read(now, BLOCK);
    }
  }
  now
}

#[test]
fn even_reads_need_nothing_more() {
  let t0 = Instant::now();
  let mut reads = ReadTuner::new(t0);

  feed(&mut reads, t0, 300, 0);
  assert_eq!((reads.usual(), reads.worst()), (0, 0));
}

#[test]
fn blocks_taken_at_once_are_covered_and_then_forgotten() {
  let t0 = Instant::now();
  let mut reads = ReadTuner::new(t0);

  // Four blocks every 20 ms: the last of them comes 15 ms before its time.
  let mut now = t0;
  for _ in 0..3000 {
    now += Duration::from_millis(20);
    for _ in 0..4 {
      reads.on_read(now, BLOCK);
    }
  }
  let ms = reads.usual() / 48;
  assert!((6..=15).contains(&ms), "{ms} ms");

  feed(&mut reads, now, 500, 0);
  assert_eq!(reads.usual(), 0);
}

#[test]
fn a_lone_stall_only_counts_as_the_worst() {
  let t0 = Instant::now();
  let mut reads = ReadTuner::new(t0);

  let now = feed(&mut reads, t0, 300, 0);
  let now = feed(&mut reads, now, 1, 40);
  assert!(reads.worst() > 0);
  assert_eq!(reads.usual(), 0);

  feed(&mut reads, now, 500, 0);
  assert_eq!(reads.worst(), 0);
}

#[test]
fn an_output_that_stops_and_starts_again_needs_nothing_more() {
  let t0 = Instant::now();
  let mut reads = ReadTuner::new(t0);

  let now = feed(&mut reads, t0, 50, 0);
  feed(&mut reads, now + Duration::from_secs(2), 50, 0);
  assert_eq!((reads.usual(), reads.worst()), (0, 0));
}
