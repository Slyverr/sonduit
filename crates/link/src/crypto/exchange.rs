//! Pairing over a network nobody has to trust, with only a short PIN in common.
//!
//! SPAKE2 turns the PIN into a strong key without sending anything the PIN could be worked out from.
//! Somebody in the middle, or posing as either side, gets one guess per exchange and learns only
//! whether it was right. What follows is sealed with keys made from that one and from everything
//! said before:
//!
//! - phone -> host: a SPAKE2 message
//! - host -> phone: a SPAKE2 message and the host's public key
//! - phone -> host: the request, sealed. It proves the phone knows the PIN.
//! - host -> phone: the reply, sealed. It proves the host does, and that its key is its own.
//!
//! Every key seals one message, which the types see to: each step takes the one before it.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity, Password, Spake2};

const TAG_LEN: usize = 32;

fn identities() -> (Identity, Identity) {
  (
    Identity::new(b"sonduit-pair-v1-phone"),
    Identity::new(b"sonduit-pair-v1-host"),
  )
}

fn mac(key: &[u8], parts: &[&[u8]]) -> Hmac<Sha256> {
  let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("HMAC takes any key");
  for part in parts {
    mac.update(part);
  }
  mac
}

/// The keys of one message.
struct Seal {
  cipher: [u8; 32],
  tag: [u8; 32],
}

impl Seal {
  fn seal(self, after: &[u8], plain: &[u8]) -> Vec<u8> {
    let mut sealed = ChaCha20Poly1305::new((&self.cipher).into())
      .encrypt(&Nonce::default(), plain)
      .expect("a pairing message is far below the AEAD length limit");
    let tag = mac(&self.tag, &[after, &sealed]).finalize().into_bytes();
    sealed.extend_from_slice(&tag);
    sealed
  }

  /// The tag is what tells a right PIN from a wrong one, and comes first: a ChaCha20-Poly1305
  /// message can be made to open under many keys, which would test as many PINs at once.
  fn open(self, after: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    let (sealed, tag) = sealed.split_at_checked(sealed.len().checked_sub(TAG_LEN)?)?;
    mac(&self.tag, &[after, sealed]).verify_slice(tag).ok()?;
    ChaCha20Poly1305::new((&self.cipher).into())
      .decrypt(&Nonce::default(), sealed)
      .ok()
  }
}

/// The keys for the request and for the reply. The messages and the public key have fixed lengths,
/// so run together they can only be read one way.
fn seals(shared: &[u8], phone: &[u8], host: &[u8], host_public: &[u8; 32]) -> (Seal, Seal) {
  let key = |label: &[u8]| -> [u8; 32] {
    mac(shared, &[phone, host, host_public, label])
      .finalize()
      .into_bytes()
      .into()
  };
  let seal = |cipher, tag| Seal {
    cipher: key(cipher),
    tag: key(tag),
  };
  (
    seal(b"request-cipher", b"request-tag"),
    seal(b"reply-cipher", b"reply-tag"),
  )
}

/// The request's tag, which the reply is bound to.
fn tag_of(sealed: &[u8]) -> Vec<u8> {
  sealed[sealed.len().saturating_sub(TAG_LEN)..].to_vec()
}

/// The phone, waiting for the host's message.
pub struct PhoneExchange {
  state: Spake2<Ed25519Group>,
  message: Vec<u8>,
}

impl PhoneExchange {
  pub fn start(pin: &str) -> Self {
    let (phone, host) = identities();
    let (state, message) = Spake2::start_a(&Password::new(pin), &phone, &host);
    Self { state, message }
  }

  /// What the host is sent first.
  pub fn message(&self) -> &[u8] {
    &self.message
  }

  /// Seals `request` for the host that sent `message` and `host_public`. `None` when `message`
  /// is not one.
  pub fn request(
    self,
    message: &[u8],
    host_public: &[u8; 32],
    request: &[u8],
  ) -> Option<(Vec<u8>, AwaitedReply)> {
    let shared = self.state.finish(message).ok()?;
    let (seal, reply) = seals(&shared, &self.message, message, host_public);
    let sealed = seal.seal(&[], request);
    let after = tag_of(&sealed);
    Some((sealed, AwaitedReply { seal: reply, after }))
  }
}

/// The phone, waiting for the host's reply.
pub struct AwaitedReply {
  seal: Seal,
  after: Vec<u8>,
}

impl AwaitedReply {
  /// `None` unless the host knows the PIN and nothing was changed on the way.
  pub fn open(self, sealed: &[u8]) -> Option<Vec<u8>> {
    self.seal.open(&self.after, sealed)
  }
}

/// The host, waiting for the phone's request.
pub struct HostExchange {
  request: Seal,
  reply: Seal,
}

impl HostExchange {
  /// Answers a phone's first message with the host's. `None` when `message` is not one.
  pub fn answer(pin: &str, message: &[u8], host_public: &[u8; 32]) -> Option<(Self, Vec<u8>)> {
    let (phone, host) = identities();
    let (state, answer) = Spake2::<Ed25519Group>::start_b(&Password::new(pin), &phone, &host);
    let shared = state.finish(message).ok()?;
    let (request, reply) = seals(&shared, message, &answer, host_public);
    Some((Self { request, reply }, answer))
  }

  /// `None` unless the phone knows the PIN and nothing was changed on the way.
  pub fn open(self, sealed: &[u8]) -> Option<(Vec<u8>, OwedReply)> {
    let request = self.request.open(&[], sealed)?;
    let owed = OwedReply {
      seal: self.reply,
      after: tag_of(sealed),
    };
    Some((request, owed))
  }
}

/// The host, about to reply.
pub struct OwedReply {
  seal: Seal,
  after: Vec<u8>,
}

impl OwedReply {
  pub fn seal(self, reply: &[u8]) -> Vec<u8> {
    self.seal.seal(&self.after, reply)
  }
}
