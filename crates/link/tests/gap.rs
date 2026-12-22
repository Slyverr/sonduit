use sonduit_link::quality::gap::{GapTracker, STALL_US};

#[test]
fn reports_the_longest_gap_and_counts_stalls() {
  let mut g = GapTracker::new(10_000_000);
  for t in [0, 5_000, 10_000, 40_000, 45_000] {
    g.on_arrival(t);
  }
  assert_eq!(g.max_us(), 30_000);
  assert_eq!(g.stalls(), 0);
  g.on_arrival(45_000 + STALL_US);
  assert_eq!(g.max_us(), STALL_US);
  assert_eq!(g.stalls(), 1);
}

#[test]
fn the_previous_window_still_counts_so_a_stall_is_not_forgotten_at_once() {
  let mut g = GapTracker::new(1_000_000);
  g.on_arrival(0);
  g.on_arrival(80_000);
  g.on_arrival(1_100_000); // window rolls; the 80 ms gap is now "previous"
  g.on_arrival(1_105_000);
  assert_eq!(
    g.max_us(),
    1_020_000,
    "the gap across the roll is the biggest"
  );
}

#[test]
fn a_switched_off_stream_is_not_a_stall() {
  let mut g = GapTracker::default();
  g.on_arrival(0);
  g.on_arrival(5_000);
  g.on_arrival(5_000 + 30_000_000);
  assert_eq!(g.stalls(), 0);
  assert_eq!(
    g.max_us(),
    0,
    "history from before the pause is dropped, the pause itself is not counted"
  );
}

#[test]
fn old_windows_are_forgotten() {
  let mut g = GapTracker::new(1_000_000);
  g.on_arrival(0);
  g.on_arrival(70_000);
  for i in 1..=50u64 {
    g.on_arrival(70_000 + i * 100_000 / 2 + 1_000_000);
  }
  assert!(g.max_us() < 70_000 + 1, "got {}", g.max_us());
}
