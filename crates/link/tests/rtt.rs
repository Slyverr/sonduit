use sonduit_link::quality::rtt::RttEstimator;

#[test]
fn host_processing_time_is_removed() {
  let mut r = RttEstimator::new();
  // client: send 1000, receive 21_000 (20 ms on the client clock); host held it 4 ms.
  let rtt = r.on_pong(1_000, 500_000, 504_000, 21_000).unwrap();
  assert_eq!(rtt, 16_000);
  assert_eq!(r.srtt_us(), 16_000);
}

#[test]
fn impossible_timestamps_are_rejected() {
  let mut r = RttEstimator::new();
  assert_eq!(r.on_pong(10, 0, 5, 5), None, "reply before request");
  assert_eq!(r.on_pong(0, 10, 5, 100), None, "host clock went backwards");
  assert_eq!(r.samples(), 0);
}

#[test]
fn min_and_percentile_track_the_window() {
  let mut r = RttEstimator::new();
  for i in 0..100u64 {
    let rtt = if i == 50 {
      40_000
    } else {
      3_000 + (i % 5) * 100
    };
    r.on_pong(0, 0, 0, rtt);
  }
  assert_eq!(r.min_us(), 3_000);
  assert_eq!(r.max_us(), 40_000);
  assert!(
    r.p95_us() <= 3_400,
    "one spike must not move p95: {}",
    r.p95_us()
  );
}

#[test]
fn smoothing_converges_and_jitter_reflects_spread() {
  let mut r = RttEstimator::new();
  for _ in 0..200 {
    r.on_pong(0, 0, 0, 5_000);
  }
  assert!((r.srtt_us() as i64 - 5_000).abs() < 10);
  assert!(r.jitter_us() < 10);
  for i in 0..200u64 {
    r.on_pong(0, 0, 0, if i % 2 == 0 { 3_000 } else { 9_000 });
  }
  assert!(r.jitter_us() > 1_500, "{}", r.jitter_us());
}
