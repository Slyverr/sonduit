//! Where the computer can be reached, told to each paired phone on the encrypted control stream,
//! as a tag followed by JSON.

use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

use crate::protocol::packet::HOST_ADDRESSES;

/// The most addresses told or kept.
pub const MAX_ADDRESSES: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostAddress {
  pub ip: Ipv4Addr,
  /// Reached through a USB tethering interface.
  pub usb: bool,
}

pub fn encode_addresses(addresses: &[HostAddress], out: &mut Vec<u8>) {
  out.clear();
  out.push(HOST_ADDRESSES);
  // Writing plain data to memory cannot fail.
  let _ = serde_json::to_writer(out, addresses);
}

pub fn decode_addresses(plain: &[u8]) -> Option<Vec<HostAddress>> {
  match plain.split_first() {
    Some((&HOST_ADDRESSES, json)) => {
      let mut addresses: Vec<HostAddress> = serde_json::from_slice(json).ok()?;
      addresses.truncate(MAX_ADDRESSES);
      Some(addresses)
    }
    _ => None,
  }
}
