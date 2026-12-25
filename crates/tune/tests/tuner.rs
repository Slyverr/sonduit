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
  // Five seconds, as it settles by 2 ms a second.
  let (tgt, _) = feed(&mut t, t0, 1000, 5, 0);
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

/// A packet `ms` late, and the ones held up behind it all at once.
fn stall(t: &mut AutoTuner, now: Instant, ms: u64) -> Instant {
  let now = now + Duration::from_millis(ms);
  for _ in 0..ms / 5 {
    t.on_packet(now, 240, 0);
  }
  now
}

#[test]
fn a_lone_stall_is_covered_by_the_worst_and_then_forgotten() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);
  let (base, now) = feed(&mut t, t0, 14_000, 5, 0);

  let now = stall(&mut t, now, 95);
  assert!(t.worst() >= 90 * 48, "worst {}", t.worst());
  assert!(t.target() <= base + 48, "{base} -> {}", t.target());

  // Half a minute later it is still held.
  let held = t.worst();
  let (_, now) = feed(&mut t, now, 6000, 5, 0);
  assert_eq!(t.worst(), held);

  let (_, _) = feed(&mut t, now, 30_000, 5, 0);
  assert!(t.worst() < held / 2, "{held} -> {}", t.worst());
}

#[test]
fn audio_lost_in_a_stall_counts_once() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);
  let (base, now) = feed(&mut t, t0, 14_000, 5, 0);

  // 100 ms that never come: later packets stay behind for good, yet are on time.
  let now = now + Duration::from_millis(100);
  let (_, now) = feed(&mut t, now, 1000, 5, 0);
  let (after, _) = feed(&mut t, now, 1000, 5, 0);
  assert!(after <= base + 48, "{base} -> {after}");
}

#[test]
fn stalls_that_keep_coming_back_raise_the_target() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);
  let (base, mut now) = feed(&mut t, t0, 14_000, 5, 0);

  for _ in 0..4 {
    now = stall(&mut t, now, 40);
    (_, now) = feed(&mut t, now, 1000, 5, 0);
  }
  assert!(t.target() >= base + 30 * 48, "{base} -> {}", t.target());

  let (after, _) = feed(&mut t, now, 30_000, 5, 0);
  assert!(after <= base + 48, "{base} -> {after}");
}

#[test]
fn packets_in_an_even_rhythm_need_no_more_than_the_rhythm() {
  let t0 = Instant::now();
  let mut t = AutoTuner::new(t0);

  // Two packets of 5 ms every 10 ms.
  let mut now = t0;
  for _ in 0..2000 {
    now += Duration::from_millis(10);
    t.on_packet(now, 240, 0);
    t.on_packet(now, 240, 0);
  }
  assert!(t.target() <= 8 * 48, "target {}", t.target());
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
