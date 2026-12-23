use std::net::Ipv4Addr;

use sonduit_link::protocol::addresses::{
  HostAddress, MAX_ADDRESSES, decode_addresses, encode_addresses,
};

fn address(last: u8, usb: bool) -> HostAddress {
  HostAddress {
    ip: Ipv4Addr::new(10, 0, 0, last),
    usb,
  }
}

#[test]
fn addresses_survive_the_wire_and_the_list_is_capped() {
  let sent: Vec<_> = (0..10).map(|i| address(i, i == 0)).collect();
  let mut frame = Vec::new();
  encode_addresses(&sent, &mut frame);
  assert_eq!(
    decode_addresses(&frame),
    Some(sent[..MAX_ADDRESSES].to_vec())
  );
}

#[test]
fn other_frames_and_damaged_ones_are_not_addresses() {
  assert_eq!(decode_addresses(&[]), None);
  let mut frame = Vec::new();
  encode_addresses(&[address(1, true)], &mut frame);
  assert_eq!(decode_addresses(&frame[..frame.len() - 1]), None);
  frame[0] ^= 0xff;
  assert_eq!(decode_addresses(&frame), None);
}
