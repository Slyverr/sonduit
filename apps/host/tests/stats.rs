use std::sync::Arc;

use sonduit::stats::{CaptureTracker, LinkHub, MicStats};
use sonduit_link::protocol::wire::{FRAME_PONG, LinkReport, Ping, decode_pong};

const ID: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

/// An output that takes 10 ms at a time and holds 25 ms.
fn mic_stats() -> MicStats {
  let stats = MicStats::new(48_000, 480);
  stats.set_cycle(480, 1_200);
  stats
}

fn hub() -> Arc<LinkHub> {
  // 10 ms pacer frames at 48 kHz, 15 ms asked from PipeWire.
  LinkHub::new(Arc::new(mic_stats()))
}

fn ping(seq: u32) -> Ping {
  Ping {
    seq,
    t0_us: 1_000 + seq as u64,
    rtt_us: 8_000,
    report: LinkReport {
      received: 200,
      lost: 2,
      jitter_us: 1_500,
      buffer_us: 9_000,
      ..Default::default()
    },
  }
}

#[test]
fn pong_echoes_the_ping_and_reports_the_uplink() {
  let hub = hub();
  for seq in [10u32, 11, 12, 14] {
    hub.on_mic_packet(&ID, seq, 480, 1_000 * seq as u64);
  }
  let bytes = hub.on_ping(&ID, &ping(7), 50_000);
  let pong = decode_pong(&bytes).expect("decodes");
  assert_eq!(bytes[0], FRAME_PONG);
  assert_eq!((pong.seq, pong.t0_us), (7, 1_007));
  assert_eq!(pong.t1_us, 50_000);
  assert!(
    pong.t2_us >= pong.t1_us,
    "the host cannot answer before it received"
  );
  assert_eq!(pong.report.received, 4);
  assert_eq!(pong.report.lost, 1, "sequence 13 never arrived");
  assert_eq!(
    pong.report.fixed_us, 25_000,
    "10 ms frame + 15 ms PipeWire latency"
  );
}

#[test]
fn a_recovered_packet_stops_counting_as_lost() {
  let hub = hub();
  hub.on_mic_packet(&ID, 1, 480, 1_000);
  hub.on_mic_packet(&ID, 3, 480, 11_000);
  hub.on_recovered(&ID, 2);
  let pong = decode_pong(&hub.on_ping(&ID, &ping(1), 20_000)).unwrap();
  assert_eq!(
    (
      pong.report.received,
      pong.report.lost,
      pong.report.recovered
    ),
    (3, 0, 1)
  );
}

#[test]
fn mic_is_live_only_shortly_after_a_packet() {
  let hub = hub();
  assert!(!hub.mic_live(), "nothing received yet");
  // 0 means "never" in the hub, so a packet at the very first microsecond must not be 0.
  hub.on_mic_packet(&ID, 1, 480, hub.now_us().max(1));
  assert!(hub.mic_live());
}

#[test]
fn only_one_self_test_at_a_time() {
  let hub = hub();
  assert!(hub.try_begin_selftest());
  assert!(!hub.try_begin_selftest());
  hub.end_selftest();
  assert!(hub.try_begin_selftest());
}

#[test]
fn snapshot_reports_the_phone_and_the_mic_path() {
  let hub = hub();
  hub.mic.publish(960, 576, 1_200, 3, 1, 0);
  hub.on_mic_packet(&ID, 1, 480, hub.now_us());
  hub.on_ping(&ID, &ping(1), hub.now_us());
  let json = hub.snapshot_json(|id| (id == &ID).then(|| "Pixel".to_string()));
  assert_eq!(json["mic"]["fillMs"], 20.0);
  assert_eq!(json["mic"]["targetMs"], 12.0);
  assert_eq!(json["mic"]["underruns"], 3);
  assert_eq!(json["mic"]["pipelineEstMs"], 25.0);
  let peer = &json["peers"][0];
  assert_eq!(peer["name"], "Pixel");
  assert_eq!(peer["rttMs"], 8.0);
  assert_eq!(peer["downlink"]["jitterMs"], 1.5);
  assert_eq!(peer["downlink"]["lost"], 2);
  // network (half the RTT) + buffer + pipeline: 4 + 20 + 25
  assert_eq!(peer["micPathMs"], 49.0);
}

#[test]
fn a_silent_gap_between_mic_packets_is_reported_as_a_stall() {
  let hub = hub();
  for (seq, t) in [(1, 0), (2, 20_000), (3, 40_000), (4, 130_000), (5, 150_000)] {
    hub.on_mic_packet(&ID, seq, 960, t);
  }
  let json = hub.snapshot_json(|_| None);
  let peer = &json["peers"][0];
  assert_eq!(peer["uplinkMaxGapMs"], 90);
  assert_eq!(peer["uplinkStalls"], 1);
}

#[test]
fn lateness_is_counted_only_from_two_milliseconds() {
  let stats = mic_stats();
  stats.note_late(500);
  stats.note_late(2_500);
  stats.note_late(9_000);
  let s = stats.snapshot();
  assert_eq!(s.late_ticks, 2);
  assert_eq!(s.max_late_us, 9_000);
}

#[test]
fn even_capture_is_not_bursty() {
  let mut t = CaptureTracker::new(5_333);
  for _ in 0..200 {
    t.on_gap(5_333);
  }
  let s = t.snapshot();
  assert_eq!(s.burst_pct, 0);
  assert!(
    (5_200..5_400).contains(&s.interval_us),
    "interval {}",
    s.interval_us
  );
  assert!(s.jitter_us < 100);
}

#[test]
fn capture_in_blocks_of_four_shows_up_as_bursts() {
  // PipeWire hands over 4 chunks at once every 21 ms.
  let mut t = CaptureTracker::new(5_333);
  for _ in 0..50 {
    for gap in [21_300u64, 20, 20, 20] {
      t.on_gap(gap);
    }
  }
  let s = t.snapshot();
  assert_eq!(
    s.burst_pct, 75,
    "three of every four chunks arrive right behind another"
  );
  assert!(s.jitter_us > 5_000, "jitter {}", s.jitter_us);
  assert_eq!(s.max_gap_us, 21_300);
}

#[test]
fn a_restarted_recorder_is_not_a_delivery_gap() {
  let mut t = CaptureTracker::new(5_333);
  t.on_gap(5_333);
  t.on_gap(3_000_000);
  assert_eq!(t.snapshot().max_gap_us, 5_333);
}
