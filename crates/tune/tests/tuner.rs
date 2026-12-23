use std::time::{Duration, Instant};

use sonduit_tune::*;

fn feed(t: &mut AutoTuner, start: Instant, n: u32, gap_ms: u64, uru: u32) -> (usize, Instant) {
  let mut now = start;
  let mut tgt = 0;
  for _ in 0..n {
    now += Duration::from_millis(gap_ms);
    tgt = t.on_packet(now, (gap_ms as usize) * 48, uru);
  }
  (tgt, now)
}

#[test]
fn clean_link_settles_near_floor() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);
  let (tgt, _) = feed(&mut t, t0, 400, 5, 0);
  assert!(tgt <= MIN_TARGET + 48, "target {tgt}");
}

#[test]
fn underruns_raise_then_decay() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);
  let (base, now) = feed(&mut t, t0, 200, 5, 0);
  let (raised, now) = feed(&mut t, now, 1, 5, 1);
  assert!(raised >= base + PENALTY_STEP - 1, "{base} -> {raised}");
  let (raised2, now) = feed(&mut t, now, 1, 5, 2);
  assert!(raised2 > raised);
  // 60 s clean: penalty must decay back.
  let (after, _) = feed(&mut t, now, 12_000, 5, 2);
  assert!(after < raised2, "{raised2} -> {after}");
  assert!(after <= base + 96, "{base} -> {after}");
}

#[test]
fn jittery_link_raises_target_and_is_capped() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);
  let mut now = t0;
  let mut tgt = 0;
  for i in 0..600 {
    now += Duration::from_millis(if i % 2 == 0 { 1 } else { 14 });
    tgt = t.on_packet(now, 240, 0);
  }
  assert!(tgt > 600, "target {tgt}");
  assert!(tgt <= MAX_TARGET);
}

#[test]
fn penalty_is_bounded() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);
  let (_, now) = feed(&mut t, t0, 10, 5, 0);
  let mut now = now;
  for k in 1..50 {
    now += Duration::from_millis(5);
    t.on_packet(now, 240, k);
  }
  assert!(t.target() <= MAX_TARGET);
  assert!(max_cap_for(t.target()) <= 13_440);
}

#[test]
fn a_stall_is_covered_at_once_remembered_then_forgotten() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);
  let (base, now) = feed(&mut t, t0, 400, 5, 0);
  let late = now + Duration::from_millis(95);
  let covered = t.on_packet(late, 240, 0);
  assert!(covered >= 90 * 48, "target {covered}");
  // Half a minute later it is still held.
  let (held, now) = feed(&mut t, late, 6000, 5, 0);
  assert_eq!(held, covered);
  let (after, _) = feed(&mut t, now, 100_000, 5, 0);
  assert!(after <= base + 96, "{base} -> {after}");
}

#[test]
fn a_stopped_sender_is_not_a_stall() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);
  let (base, now) = feed(&mut t, t0, 400, 5, 0);
  let after = t.on_packet(now + Duration::from_secs(2), 240, 0);
  assert!(after <= base + 48, "{base} -> {after}");
}

#[test]
fn a_change_of_path_is_not_held_against_the_link() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);
  let (base, now) = feed(&mut t, t0, 400, 5, 0);

  // 200 ms without a packet and one underrun, both from the path that failed.
  let now = now + Duration::from_millis(200);
  t.interrupted(now, 0);
  let (after, now) = feed(&mut t, now, 1, 5, 1);
  assert!(after <= base, "{base} -> {after}");

  // Moving to a slower kind of link starts with room for it.
  t.interrupted(now, 720);
  assert!(t.target() >= 720);
}
