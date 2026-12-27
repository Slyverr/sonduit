//! The picture of the computer's user, told to each paired phone on the encrypted control stream, as
//! a tag followed by a reference to its sealed copy (see [`crate::crypto::cover`]). Nothing follows
//! the tag when there is no picture.

use crate::protocol::packet::HOST_PICTURE;

pub fn encode_picture(reference: &str, out: &mut Vec<u8>) {
  out.clear();
  out.push(HOST_PICTURE);
  out.extend_from_slice(reference.as_bytes());
}

pub fn decode_picture(plain: &[u8]) -> Option<&str> {
  match plain.split_first() {
    Some((&HOST_PICTURE, reference)) => std::str::from_utf8(reference).ok(),
    _ => None,
  }
}
