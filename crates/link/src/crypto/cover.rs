//! Covers kept in files on the computer. The phone gets a one-time key over the encrypted control
//! stream and fetches the sealed file over plain HTTP, so only its size shows on the network.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};

use crate::crypto::keys;

/// Where the host serves a sealed cover, followed by its token.
pub const COVER_PATH: &str = "/api/cover/";
/// What a track's art starts with when it is such a reference.
const PREFIX: &str = "cover:";
/// Larger files are not offered.
pub const MAX_COVER: usize = 2 * 1024 * 1024;

/// What a phone needs to fetch and open one sealed cover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverRef {
  pub token: String,
  key: [u8; 32],
}

impl CoverRef {
  /// The reference as a track's art.
  pub fn to_art(&self) -> String {
    format!("{PREFIX}{}:{}", self.token, hex::encode(self.key))
  }

  /// `None` for art that is not a reference, such as a web address.
  pub fn from_art(art: &str) -> Option<Self> {
    let (token, key) = art.strip_prefix(PREFIX)?.split_once(':')?;
    // The token goes into a request line.
    let plain = !token.is_empty() && token.bytes().all(|b| b.is_ascii_alphanumeric());
    Some(Self {
      token: plain.then(|| token.to_string())?,
      key: keys::from_hex(key)?,
    })
  }

  /// Seals `file` under a new key, never used for anything else.
  pub fn seal(file: &[u8]) -> Option<(Self, Vec<u8>)> {
    let reference = Self {
      token: hex::encode(keys::random::<16>()),
      key: keys::random(),
    };
    let sealed = ChaCha20Poly1305::new((&reference.key).into())
      .encrypt(&Nonce::default(), file)
      .ok()?;
    Some((reference, sealed))
  }

  pub fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
    ChaCha20Poly1305::new((&self.key).into())
      .decrypt(&Nonce::default(), sealed)
      .ok()
  }
}
