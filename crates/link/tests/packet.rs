use sonduit_link::protocol::packet::{Direction, MAX_LEN, encode_audio, parse_audio};

#[test]
fn audio_round_trips_with_and_without_the_previous_packet() {
  let mut wire = Vec::new();
  for direction in [Direction::Mic, Direction::Speaker] {
    for previous in [&[][..], &[9, 8, 7, 6]] {
      encode_audio(direction, 0x0102_0304, &[1, 2, 3, 4], previous, &mut wire);
      let packet = parse_audio(&mut wire).expect("what was encoded");
      assert_eq!((packet.direction, packet.seq), (direction, 0x0102_0304));
      assert_eq!(
        (&*packet.pcm, &*packet.previous),
        (&[1u8, 2, 3, 4][..], previous)
      );
    }
  }
}

#[test]
fn the_previous_packet_is_dropped_when_it_would_not_fit_one_datagram() {
  let mut wire = Vec::new();
  let pcm = vec![0u8; MAX_LEN / 2 + 10];
  encode_audio(Direction::Speaker, 1, &pcm, &pcm, &mut wire);
  let packet = parse_audio(&mut wire).expect("plain packet");
  assert_eq!((packet.pcm.len(), packet.previous.len()), (pcm.len(), 0));
}

#[test]
fn truncated_and_foreign_packets_are_refused() {
  let mut wire = Vec::new();
  encode_audio(Direction::Mic, 1, &[1, 2, 3, 4], &[5, 6], &mut wire);
  // A length field that points past the end, a header cut short, another tag, nothing at all.
  let mut lying = wire.clone();
  lying[5] = 200;
  assert!(parse_audio(&mut lying).is_none());
  assert!(parse_audio(&mut wire[..6]).is_none());
  assert!(parse_audio(&mut [0x10, 0, 0, 0, 0, 0]).is_none());
  assert!(parse_audio(&mut []).is_none());
}
