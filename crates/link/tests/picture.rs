use sonduit_link::protocol::picture::{decode_picture, encode_picture};

#[test]
fn a_reference_survives_the_wire_and_so_does_having_none() {
  let mut frame = Vec::new();
  for reference in ["cover:12ab:34cd", ""] {
    encode_picture(reference, &mut frame);
    assert_eq!(decode_picture(&frame), Some(reference));
  }
}

#[test]
fn other_frames_and_damaged_ones_are_not_pictures() {
  assert_eq!(decode_picture(&[]), None);
  let mut frame = Vec::new();
  encode_picture("cover:12ab:34cd", &mut frame);
  frame[1] = 0xff;
  assert_eq!(decode_picture(&frame), None);
  frame[0] ^= 0xff;
  assert_eq!(decode_picture(&frame), None);
}
