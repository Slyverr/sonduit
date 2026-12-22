//! The long-term X25519 keys made at pairing, stored as hex on both sides.

use chacha20poly1305::aead::OsRng;
use chacha20poly1305::aead::rand_core::RngCore;
use x25519_dalek::{PublicKey, StaticSecret};

/// A new `(secret, public)` pair.
pub fn generate() -> ([u8; 32], [u8; 32]) {
  let secret: [u8; 32] = random();
  (
    secret,
    PublicKey::from(&StaticSecret::from(secret)).to_bytes(),
  )
}

/// Unpredictable bytes from the operating system, for keys, PINs and tokens.
pub fn random<const N: usize>() -> [u8; N] {
  let mut bytes = [0u8; N];
  OsRng.fill_bytes(&mut bytes);
  bytes
}

/// A key from its stored hex form.
pub fn from_hex(value: &str) -> Option<[u8; 32]> {
  hex::decode(value.trim()).ok()?.try_into().ok()
}
