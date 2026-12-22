use sonduit_link::protocol::wire::*;

fn report() -> LinkReport {
  LinkReport {
    received: 1000,
    lost: 3,
    recovered: 2,
    jitter_us: 1500,
    buffer_us: 9000,
    target_us: 8000,
    underruns: 1,
    fixed_us: 11_000,
  }
}

#[test]
fn ping_round_trips() {
  let p = Ping {
    seq: 7,
    t0_us: 123_456_789_012,
    rtt_us: 4_200,
    report: report(),
  };
  let mut buf = Vec::new();
  encode_ping(&p, &mut buf);
  assert_eq!(buf.len(), PING_LEN);
  assert_eq!(buf[0], FRAME_PING);
  assert_eq!(decode_ping(&buf), Some(p));
}

#[test]
fn pong_round_trips() {
  let p = Pong {
    seq: 9,
    t0_us: 1,
    t1_us: 2,
    t2_us: 3,
    report: report(),
  };
  let mut buf = Vec::new();
  encode_pong(&p, &mut buf);
  assert_eq!(buf.len(), PONG_LEN);
  assert_eq!(decode_pong(&buf), Some(p));
}

#[test]
fn rejects_wrong_tag_and_short_frames() {
  let mut buf = Vec::new();
  encode_ping(
    &Ping {
      seq: 1,
      t0_us: 1,
      rtt_us: 0,
      report: report(),
    },
    &mut buf,
  );
  assert_eq!(decode_pong(&buf), None);
  assert_eq!(decode_ping(&buf[..PING_LEN - 1]), None);
  assert_eq!(decode_ping(&[]), None);
}

#[test]
fn trailing_bytes_are_ignored_so_the_format_can_grow() {
  let p = Ping {
    seq: 1,
    t0_us: 5,
    rtt_us: 0,
    report: report(),
  };
  let mut buf = Vec::new();
  encode_ping(&p, &mut buf);
  buf.extend_from_slice(&[9, 9, 9, 9]);
  assert_eq!(decode_ping(&buf), Some(p));
}

#[test]
fn tags_do_not_collide_with_audio_or_presence() {
  for used in [0x01u8, 0x02, 0x03, 0x04, 0x05, 0x06, 0xE0] {
    assert_ne!(FRAME_PING, used);
    assert_ne!(FRAME_PONG, used);
  }
}
