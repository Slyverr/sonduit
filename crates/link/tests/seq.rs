use sonduit_link::quality::seq::{Arrival, SeqTracker};

const FRAME: u32 = 5_333;

#[test]
fn in_order_stream_has_no_loss_and_no_jitter() {
  let mut t = SeqTracker::new();
  for i in 0..200u32 {
    assert_eq!(
      t.on_packet(i, i as u64 * FRAME as u64, FRAME),
      Arrival::Fresh
    );
  }
  assert_eq!(t.received(), 200);
  assert_eq!(t.lost(), 0);
  assert_eq!(t.jitter_us(), 0);
  assert_eq!(t.loss_ratio(), 0.0);
}

#[test]
fn gaps_count_as_lost_until_the_late_packet_arrives() {
  let mut t = SeqTracker::new();
  t.on_packet(10, 0, FRAME);
  t.on_packet(11, 1, FRAME);
  t.on_packet(14, 2, FRAME); // 12 and 13 missing
  assert_eq!(t.lost(), 2);
  assert_eq!(t.on_packet(12, 3, FRAME), Arrival::Reordered);
  assert_eq!(t.lost(), 1);
  assert_eq!(t.reordered(), 1);
  assert_eq!(t.received(), 4);
}

#[test]
fn duplicates_are_detected_and_not_double_counted() {
  let mut t = SeqTracker::new();
  t.on_packet(1, 0, FRAME);
  t.on_packet(2, 1, FRAME);
  assert_eq!(t.on_packet(2, 2, FRAME), Arrival::Duplicate);
  assert_eq!(t.on_packet(1, 3, FRAME), Arrival::Duplicate);
  assert_eq!(t.received(), 2);
  assert_eq!(t.duplicates(), 2);
}

#[test]
fn fec_recovery_fills_exactly_one_hole_once() {
  let mut t = SeqTracker::new();
  t.on_packet(1, 0, FRAME);
  t.on_packet(3, 1, FRAME); // 2 lost
  assert_eq!(t.lost(), 1);
  assert!(t.on_recovered(2));
  assert_eq!(t.lost(), 0);
  assert_eq!(t.recovered(), 1);
  assert!(!t.on_recovered(2), "already filled");
  assert!(!t.on_recovered(3), "not missing");
}

#[test]
fn survives_sequence_wraparound() {
  let mut t = SeqTracker::new();
  let start = u32::MAX - 2;
  for i in 0..8u32 {
    t.on_packet(start.wrapping_add(i), i as u64 * FRAME as u64, FRAME);
  }
  assert_eq!(t.received(), 8);
  assert_eq!(t.lost(), 0);
}

#[test]
fn sender_restart_resyncs_and_keeps_totals() {
  let mut t = SeqTracker::new();
  for i in 0..10u32 {
    t.on_packet(i, i as u64 * FRAME as u64, FRAME);
  }
  t.on_packet(5_000_000, 1_000_000, FRAME); // sender restarted its counter
  t.on_packet(5_000_001, 1_005_333, FRAME);
  assert_eq!(t.resyncs(), 1);
  assert_eq!(t.received(), 12);
  assert_eq!(t.lost(), 0);
}

#[test]
fn jitter_follows_arrival_spread_not_the_stream_clock() {
  let mut steady = SeqTracker::new();
  let mut noisy = SeqTracker::new();
  let mut now = 0u64;
  for i in 0..400u32 {
    steady.on_packet(i, i as u64 * FRAME as u64, FRAME);
    // +-3 ms of wobble around the nominal spacing
    now = i as u64 * FRAME as u64 + if i % 2 == 0 { 0 } else { 3_000 };
    noisy.on_packet(i, now, FRAME);
  }
  let _ = now;
  assert_eq!(steady.jitter_us(), 0);
  assert!(
    noisy.jitter_us() > 1_500 && noisy.jitter_us() < 4_000,
    "{}",
    noisy.jitter_us()
  );
}

#[test]
fn pauses_are_not_counted_as_jitter() {
  let mut t = SeqTracker::new();
  t.on_packet(1, 0, FRAME);
  t.on_packet(2, 2_000_000, FRAME); // 2 s of silence suppression
  assert_eq!(t.jitter_us(), 0);
}
