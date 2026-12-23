//! Encrypted UDP sessions: fresh keys for every connection, authenticated by the pairing keys.
//!
//! Pairing gives both sides each other's X25519 public key. A connection then starts with one round trip:
//!
//! - `HELLO`  phone -> host: `E2 | peer_id[8] | e_phone[32] | tag[16]`
//! - `ACCEPT` host -> phone: `E3 | e_host[32] | tag[16]` (smaller than HELLO, so no amplification)
//! - data, both ways: `E4` audio or `E5` control, then `sid[8] | seq u32 | ciphertext | tag[16]`
//!
//! `e_*` are one-time X25519 keys. Session keys mix the pairing secret, both one-time keys and their shared
//! secret, so sequence numbers may restart at any value in each session without ever repeating a nonce, and
//! recorded traffic stays private even if a pairing key leaks later.

use std::sync::atomic::{AtomicU32, Ordering};

use chacha20poly1305::aead::{AeadInOut, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce, Tag};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

use crate::crypto::keys;

pub const FRAME_HELLO: u8 = 0xE2;
pub const FRAME_ACCEPT: u8 = 0xE3;
pub const FRAME_AUDIO: u8 = 0xE4;
pub const FRAME_CTRL: u8 = 0xE5;
/// `type | sid | seq` in front of every data frame.
pub const HEADER_LEN: usize = 1 + 8 + 4;
pub const TAG_LEN: usize = 16;
pub const OVERHEAD: usize = HEADER_LEN + TAG_LEN;
pub const HELLO_LEN: usize = 1 + 8 + 32 + TAG_LEN;
pub const ACCEPT_LEN: usize = 1 + 32 + TAG_LEN;

fn hash(parts: &[&[u8]]) -> [u8; 32] {
  let mut h = Sha256::new();
  for part in parts {
    h.update(part);
  }
  h.finalize().into()
}

/// The short id a phone is known by: the start of the hash of its public key.
pub fn peer_id(phone_pub: &[u8; 32]) -> [u8; 8] {
  let mut id = [0u8; 8];
  id.copy_from_slice(&Sha256::digest(phone_pub)[..8]);
  id
}

fn random_secret() -> StaticSecret {
  StaticSecret::from(keys::random::<32>())
}

/// A tag over `header` with a key that authenticates exactly this one message.
fn handshake_tag(key: [u8; 32], header: &[u8]) -> Tag {
  ChaCha20Poly1305::new((&key).into())
    .encrypt_inout_detached(&Nonce::default(), header, (&mut [][..]).into())
    .expect("an empty handshake payload always seals")
}

fn handshake_ok(key: [u8; 32], header: &[u8], tag: &[u8]) -> bool {
  Tag::try_from(tag).is_ok_and(|tag| {
    ChaCha20Poly1305::new((&key).into())
      .decrypt_inout_detached(&Nonce::default(), header, (&mut [][..]).into(), &tag)
      .is_ok()
  })
}

/// What pairing established between one phone and one host. Cheap to keep, never used on the wire directly.
#[derive(Clone)]
pub struct Pairing {
  shared: [u8; 32],
  phone_pub: [u8; 32],
  host_pub: [u8; 32],
}

/// A `HELLO` the phone has sent and is waiting to have answered. Resend `wire` as is on loss.
pub struct Hello {
  secret: StaticSecret,
  public: [u8; 32],
  pub wire: [u8; HELLO_LEN],
}

impl Pairing {
  /// The phone's side: its own secret and the host's public key.
  pub fn for_phone(phone_secret: [u8; 32], host_pub: [u8; 32]) -> Option<Self> {
    let secret = StaticSecret::from(phone_secret);
    let phone_pub = PublicKey::from(&secret).to_bytes();
    let shared = secret.diffie_hellman(&PublicKey::from(host_pub));
    shared.was_contributory().then(|| Self {
      shared: shared.to_bytes(),
      phone_pub,
      host_pub,
    })
  }

  /// The host's side: its own secret and the phone's public key.
  pub fn for_host(host_secret: &StaticSecret, phone_pub: [u8; 32]) -> Option<Self> {
    let host_pub = PublicKey::from(host_secret).to_bytes();
    let shared = host_secret.diffie_hellman(&PublicKey::from(phone_pub));
    shared.was_contributory().then(|| Self {
      shared: shared.to_bytes(),
      phone_pub,
      host_pub,
    })
  }

  pub fn peer_id(&self) -> [u8; 8] {
    peer_id(&self.phone_pub)
  }

  fn key(&self, label: &[u8], rest: &[&[u8]]) -> [u8; 32] {
    let mut parts: Vec<&[u8]> = vec![label, &self.shared, &self.phone_pub, &self.host_pub];
    parts.extend_from_slice(rest);
    hash(&parts)
  }

  pub fn hello(&self) -> Hello {
    let secret = random_secret();
    let public = PublicKey::from(&secret).to_bytes();
    let mut wire = [0u8; HELLO_LEN];
    wire[0] = FRAME_HELLO;
    wire[1..9].copy_from_slice(&self.peer_id());
    wire[9..41].copy_from_slice(&public);
    let tag = handshake_tag(self.key(b"sonduit-v2-hello", &[&public]), &wire[..41]);
    wire[41..].copy_from_slice(&tag);
    Hello {
      secret,
      public,
      wire,
    }
  }

  /// Host: check a `HELLO` from this phone and answer it with a new session.
  pub fn accept(&self, hello: &[u8]) -> Option<([u8; ACCEPT_LEN], Session)> {
    if hello.len() != HELLO_LEN || hello[0] != FRAME_HELLO || hello[1..9] != self.peer_id() {
      return None;
    }
    let e_phone: [u8; 32] = hello[9..41].try_into().ok()?;
    if !handshake_ok(
      self.key(b"sonduit-v2-hello", &[&e_phone]),
      &hello[..41],
      &hello[41..],
    ) {
      return None;
    }
    let secret = random_secret();
    let e_host = PublicKey::from(&secret).to_bytes();
    let ephemeral = secret.diffie_hellman(&PublicKey::from(e_phone));
    if !ephemeral.was_contributory() {
      return None;
    }
    let mut wire = [0u8; ACCEPT_LEN];
    wire[0] = FRAME_ACCEPT;
    wire[1..33].copy_from_slice(&e_host);
    let tag = handshake_tag(
      self.key(b"sonduit-v2-accept", &[&e_phone, &e_host]),
      &wire[..33],
    );
    wire[33..].copy_from_slice(&tag);
    Some((
      wire,
      self.session(&e_phone, &e_host, ephemeral.as_bytes(), false),
    ))
  }

  /// Phone: turn the host's `ACCEPT` of `hello` into the session.
  pub fn finish(&self, hello: &Hello, accept: &[u8]) -> Option<Session> {
    if accept.len() != ACCEPT_LEN || accept[0] != FRAME_ACCEPT {
      return None;
    }
    let e_host: [u8; 32] = accept[1..33].try_into().ok()?;
    let key = self.key(b"sonduit-v2-accept", &[&hello.public, &e_host]);
    if !handshake_ok(key, &accept[..33], &accept[33..]) {
      return None;
    }
    let ephemeral = hello.secret.diffie_hellman(&PublicKey::from(e_host));
    ephemeral
      .was_contributory()
      .then(|| self.session(&hello.public, &e_host, ephemeral.as_bytes(), true))
  }

  fn session(
    &self,
    e_phone: &[u8; 32],
    e_host: &[u8; 32],
    ephemeral: &[u8; 32],
    phone: bool,
  ) -> Session {
    let derive = |label: &[u8]| self.key(label, &[e_phone, e_host, ephemeral]);
    let to_host = ChaCha20Poly1305::new((&derive(b"sonduit-v2-c2s")).into());
    let to_phone = ChaCha20Poly1305::new((&derive(b"sonduit-v2-s2c")).into());
    let mut sid = [0u8; 8];
    sid.copy_from_slice(&derive(b"sonduit-v2-sid")[..8]);
    let (seal, open) = if phone {
      (to_host, to_phone)
    } else {
      (to_phone, to_host)
    };
    Session {
      sid,
      seal,
      open,
      ctrl_seq: AtomicU32::new(0),
    }
  }
}

/// An opened data frame.
pub struct Opened<'a> {
  pub control: bool,
  pub seq: u32,
  pub plain: &'a mut [u8],
}

/// The keys of one connection, for one side.
pub struct Session {
  pub sid: [u8; 8],
  seal: ChaCha20Poly1305,
  open: ChaCha20Poly1305,
  ctrl_seq: AtomicU32,
}

/// The session id a data frame claims, without checking it.
pub fn frame_sid(frame: &[u8]) -> Option<[u8; 8]> {
  if frame.len() < OVERHEAD || !matches!(frame[0], FRAME_AUDIO | FRAME_CTRL) {
    return None;
  }
  frame[1..9].try_into().ok()
}

fn nonce(kind: u8, seq: u32) -> Nonce {
  let mut n = [0u8; 12];
  n[0] = kind;
  n[4..8].copy_from_slice(&seq.to_le_bytes());
  Nonce::from(n)
}

impl Session {
  /// Seal an audio frame. The caller must never pass the same `seq` twice in one session.
  pub fn seal_audio(&self, seq: u32, plain: &[u8], out: &mut Vec<u8>) {
    self.seal_frame(FRAME_AUDIO, seq, plain, out);
  }

  /// Seal a control frame under the session's own counter.
  pub fn seal_ctrl(&self, plain: &[u8], out: &mut Vec<u8>) {
    let seq = self.ctrl_seq.fetch_add(1, Ordering::Relaxed);
    self.seal_frame(FRAME_CTRL, seq, plain, out);
  }

  fn seal_frame(&self, kind: u8, seq: u32, plain: &[u8], out: &mut Vec<u8>) {
    out.clear();
    out.reserve(OVERHEAD + plain.len());
    out.push(kind);
    out.extend_from_slice(&self.sid);
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(plain);
    let (header, payload) = out.split_at_mut(HEADER_LEN);
    let tag = self
      .seal
      .encrypt_inout_detached(&nonce(kind, seq), header, payload.into())
      .expect("a datagram is far below the AEAD length limit");
    out.extend_from_slice(&tag);
  }

  /// Decrypt `frame` in place. `None` for anything not sealed by the other side of this session.
  pub fn open_in_place<'a>(&self, frame: &'a mut [u8]) -> Option<Opened<'a>> {
    if frame_sid(frame)? != self.sid {
      return None;
    }
    let kind = frame[0];
    let seq = u32::from_le_bytes(frame[9..13].try_into().ok()?);
    let end = frame.len() - TAG_LEN;
    let (body, tag) = frame.split_at_mut(end);
    let (header, payload) = body.split_at_mut(HEADER_LEN);
    let tag = Tag::try_from(&*tag).ok()?;
    self
      .open
      .decrypt_inout_detached(&nonce(kind, seq), header, (&mut *payload).into(), &tag)
      .ok()?;
    Some(Opened {
      control: kind == FRAME_CTRL,
      seq,
      plain: payload,
    })
  }
}

/// Sliding window that accepts each sequence number once. Old or repeated numbers are refused.
#[derive(Default)]
pub struct ReplayWindow {
  newest: Option<u32>,
  /// Bit `n` = `newest - n` was seen.
  seen: u128,
}

impl ReplayWindow {
  /// The highest sequence number accepted.
  pub fn newest(&self) -> Option<u32> {
    self.newest
  }

  pub fn accept(&mut self, seq: u32) -> bool {
    let Some(newest) = self.newest else {
      (self.newest, self.seen) = (Some(seq), 1);
      return true;
    };
    let ahead = seq.wrapping_sub(newest);
    if ahead != 0 && ahead < 1 << 31 {
      self.seen = if ahead < 128 {
        (self.seen << ahead) | 1
      } else {
        1
      };
      self.newest = Some(seq);
      return true;
    }
    let behind = newest.wrapping_sub(seq);
    if behind >= 128 || self.seen & (1 << behind) != 0 {
      return false;
    }
    self.seen |= 1 << behind;
    true
  }
}
