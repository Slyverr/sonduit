//! The long-term X25519 keys made at pairing, stored as hex on both sides.

use chacha20poly1305::aead::OsRng;
use chacha20poly1305::aead::rand_core::RngCore;
use x25519_dalek::{PublicKey, StaticSecret};

/// A new `(secret, public)` pair.
pub fn generate() -> ([u8; 32], [u8; 32]) {
  let mut secret = [0u8; 32];
  OsRng.fill_bytes(&mut secret);
  (
    secret,
    PublicKey::from(&StaticSecret::from(secret)).to_bytes(),
  )
}

/// A key from its stored hex form.
pub fn from_hex(value: &str) -> Option<[u8; 32]> {
  hex::decode(value.trim()).ok()?.try_into().ok()
}
