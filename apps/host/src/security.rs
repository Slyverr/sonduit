//! The host's identity and the devices it trusts, kept in one file only its owner can read.

use std::collections::{HashMap, VecDeque};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sonduit_link::crypto::exchange::{HostExchange, OwedReply};
use sonduit_link::crypto::keys;
use sonduit_link::crypto::session::Pairing;
use sonduit_link::protocol::pairing::PairRequest;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::system;

/// Wrong PINs accepted before the pairing window closes.
const MAX_PIN_ATTEMPTS: u8 = 5;
/// Exchanges a phone may have begun and not finished; past this the oldest is dropped.
const MAX_EXCHANGES: usize = 16;
/// The longest picture of a device, as text. A little over what 128 x 128 pixels can take.
const MAX_PICTURE: usize = 100_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustedPeer {
  /// Start of the hash of the device's public key.
  pub id: String,
  pub name: String,
  /// What the computer shows it with: `icon:` and a name the screens know, a small image as a
  /// `data:` address, or nothing for the usual icon.
  #[serde(default)]
  pub picture: String,
  /// Hex X25519 public key.
  pub pub_key: String,
  /// No longer used. Kept because versions before 0.7.1 do not read a file without it.
  pub token: String,
  #[serde(default = "yes")]
  pub allow_mic: bool,
  #[serde(default = "yes")]
  pub allow_speaker: bool,
  /// Whether its media buttons work.
  #[serde(default = "yes")]
  pub allow_media: bool,
  /// Whether it is told what is playing.
  #[serde(default = "yes")]
  pub show_now_playing: bool,
  /// Volume applied to this device's microphone before it reaches apps.
  #[serde(default = "unity")]
  pub mic_gain: f32,
  /// Volume applied to the sound sent to this device.
  #[serde(default = "unity")]
  pub speaker_gain: f32,
  #[serde(default)]
  pub last_seen_unix: u64,
}

fn yes() -> bool {
  true
}

fn unity() -> f32 {
  1.0
}

#[derive(Serialize, Deserialize)]
struct StateFile {
  identity_secret: String,
  #[serde(default)]
  trusted_peers: Vec<TrustedPeer>,
  #[serde(default)]
  follow_system_mute: bool,
}

struct PairingWindow {
  pin: String,
  expires_at: Instant,
  failed: u8,
  /// The exchanges begun, by name. Each is good for one guess at the PIN.
  exchanges: VecDeque<(String, HostExchange)>,
}

/// Why a device could not pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairError {
  Closed,
  WrongPin,
  TooManyAttempts,
  BadKey,
  /// Not a message of the exchange, or of one that is over.
  BadExchange,
}

impl std::fmt::Display for PairError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str(match self {
      PairError::Closed => "pairing is not open: run `sonduit pair` on the computer",
      PairError::WrongPin => "wrong PIN",
      PairError::TooManyAttempts => "too many wrong PINs: pairing closed",
      PairError::BadKey => "invalid device key",
      PairError::BadExchange => "pairing was interrupted: try again",
    })
  }
}

/// Writes the state file on a thread of its own. The audio task needs the store for every packet, so
/// whoever holds the store must not wait for the disk.
struct Writer {
  /// `None` once the store is going away.
  states: Option<mpsc::Sender<Save>>,
  thread: Option<JoinHandle<()>>,
}

struct Save {
  json: Vec<u8>,
  /// Told how it went, when somebody waits for it.
  done: Option<mpsc::Sender<std::io::Result<()>>>,
}

impl Writer {
  fn start(path: PathBuf) -> Self {
    let (states, queue) = mpsc::channel::<Save>();
    let thread = thread::spawn(move || {
      for save in queue {
        let written = write_private(&path, &save.json);

        if let Some(done) = save.done {
          let _ = done.send(written);
        } else if let Err(e) = written {
          tracing::warn!("could not save {}: {e}", path.display());
        }
      }
    });

    Self {
      states: Some(states),
      thread: Some(thread),
    }
  }

  fn send(&self, json: Vec<u8>, done: Option<mpsc::Sender<std::io::Result<()>>>) {
    if let Some(states) = &self.states {
      let _ = states.send(Save { json, done });
    }
  }
}

/// Everything sent is written before the store is gone.
impl Drop for Writer {
  fn drop(&mut self) {
    self.states = None;

    if let Some(thread) = self.thread.take() {
      let _ = thread.join();
    }
  }
}

pub struct SecurityStore {
  /// `None` keeps everything in memory.
  path: Option<PathBuf>,
  writer: Option<Writer>,
  secret: StaticSecret,
  peers: HashMap<String, TrustedPeer>,
  /// Phones go silent while the computer's output is muted.
  follow_system_mute: bool,
  pairings: HashMap<[u8; 8], Pairing>,
  window: Option<PairingWindow>,
  /// Who paired during the latest window.
  last_paired: Option<String>,
}

impl SecurityStore {
  fn with_secret(path: Option<PathBuf>, secret: [u8; 32]) -> Self {
    Self {
      writer: path.clone().map(Writer::start),
      path,
      secret: StaticSecret::from(secret),
      peers: HashMap::new(),
      follow_system_mute: false,
      pairings: HashMap::new(),
      window: None,
      last_paired: None,
    }
  }

  /// A new identity that is never written to disk.
  pub fn in_memory() -> Self {
    Self::with_secret(None, keys::random())
  }

  /// Reads the state file, or creates it with a new identity when there is none. A file that
  /// cannot be read or parsed is an error: replacing it would silently unpair every device.
  pub fn load(path: PathBuf) -> Result<Self, String> {
    let text = match std::fs::read_to_string(&path) {
      Ok(text) => text,
      Err(e) if e.kind() == ErrorKind::NotFound => {
        let store = Self::with_secret(Some(path), keys::random());
        store.save()?;
        return Ok(store);
      }
      Err(e) => return Err(format!("could not read {}: {e}", path.display())),
    };
    let damaged = |what: &str| {
      format!(
        "{} is damaged ({what}); move it away to start over",
        path.display()
      )
    };
    let file: StateFile = serde_json::from_str(&text).map_err(|e| damaged(&e.to_string()))?;
    let secret = keys::from_hex(&file.identity_secret).ok_or_else(|| damaged("identity key"))?;
    let mut store = Self::with_secret(Some(path.clone()), secret);
    store.follow_system_mute = file.follow_system_mute;
    for peer in file.trusted_peers {
      let pairing = store
        .derive_pairing(&peer.pub_key)
        .ok_or_else(|| damaged("device key"))?;
      store.pairings.insert(pairing.peer_id(), pairing);
      store.peers.insert(peer.id.clone(), peer);
    }
    Ok(store)
  }

  /// `sonduit/state.json` in the user's configuration folder.
  pub fn default_path() -> Result<PathBuf, String> {
    Ok(system::config_dir()?.join("sonduit").join("state.json"))
  }

  /// The state file's contents.
  fn json(&self) -> Vec<u8> {
    let mut trusted_peers: Vec<_> = self.peers.values().cloned().collect();
    trusted_peers.sort_by(|a, b| a.id.cmp(&b.id));
    let file = StateFile {
      identity_secret: hex::encode(self.secret.to_bytes()),
      trusted_peers,
      follow_system_mute: self.follow_system_mute,
    };

    serde_json::to_vec_pretty(&file).expect("the state is plain data")
  }

  /// Saves and waits for it: for what must not be lost once the caller has been told.
  pub fn save(&self) -> Result<(), String> {
    let (Some(path), Some(writer)) = (&self.path, &self.writer) else {
      return Ok(());
    };
    let (done, written) = mpsc::channel();
    writer.send(self.json(), Some(done));

    written
      .recv()
      .unwrap_or_else(|_| Err(std::io::Error::other("the writer has stopped")))
      .map_err(|e| format!("could not save {}: {e}", path.display()))
  }

  /// Saves in the background, for changes made while audio runs.
  fn save_soon(&self) {
    if let Some(writer) = &self.writer {
      writer.send(self.json(), None);
    }
  }

  fn save_or_warn(&self) {
    if let Err(e) = self.save() {
      tracing::warn!("{e}");
    }
  }

  fn derive_pairing(&self, peer_pub_hex: &str) -> Option<Pairing> {
    Pairing::for_host(&self.secret, keys::from_hex(peer_pub_hex)?)
  }

  pub fn follow_system_mute(&self) -> bool {
    self.follow_system_mute
  }

  pub fn set_follow_system_mute(&mut self, on: bool) {
    self.follow_system_mute = on;
    self.save_soon();
  }

  pub fn public_key_hex(&self) -> String {
    hex::encode(PublicKey::from(&self.secret).to_bytes())
  }

  pub fn device_id(&self) -> String {
    device_id(&PublicKey::from(&self.secret).to_bytes())
  }

  /// Opens pairing for `ttl` and returns the six-digit PIN a device must present.
  pub fn open_pairing(&mut self, ttl: Duration) -> String {
    let pin = format!("{:06}", u32::from_le_bytes(keys::random()) % 1_000_000);
    self.window = Some(PairingWindow {
      pin: pin.clone(),
      expires_at: Instant::now() + ttl,
      failed: 0,
      exchanges: VecDeque::new(),
    });
    self.last_paired = None;
    pin
  }

  pub fn is_pairing_open(&self) -> bool {
    self
      .window
      .as_ref()
      .is_some_and(|w| Instant::now() < w.expires_at)
  }

  /// The window, if it is still open.
  fn open_window(&mut self) -> Result<&mut PairingWindow, PairError> {
    if !self.is_pairing_open() {
      self.window = None;
    }
    self.window.as_mut().ok_or(PairError::Closed)
  }

  /// Begins an exchange with a device that sent `message`: its name and the answer to it.
  pub fn begin_exchange(&mut self, message: &[u8]) -> Result<(String, Vec<u8>), PairError> {
    let public = PublicKey::from(&self.secret).to_bytes();
    let window = self.open_window()?;
    let (exchange, answer) =
      HostExchange::answer(&window.pin, message, &public).ok_or(PairError::BadExchange)?;
    let name = hex::encode(keys::random::<16>());

    if window.exchanges.len() >= MAX_EXCHANGES {
      window.exchanges.pop_front();
    }
    window.exchanges.push_back((name.clone(), exchange));

    Ok((name, answer))
  }

  /// Trusts the device that sealed its request in `exchange`, if it knows the PIN. The window
  /// closes on success.
  pub fn pair(
    &mut self,
    exchange: &str,
    sealed: &[u8],
  ) -> Result<(TrustedPeer, OwedReply), PairError> {
    let window = self.open_window()?;
    let at = window
      .exchanges
      .iter()
      .position(|(name, _)| name == exchange)
      .ok_or(PairError::BadExchange)?;
    // Taken out whatever comes of it, so nobody guesses twice in one exchange.
    let (_, exchange) = window.exchanges.remove(at).ok_or(PairError::BadExchange)?;

    let Some((request, reply)) = exchange.open(sealed) else {
      window.failed += 1;
      if window.failed < MAX_PIN_ATTEMPTS {
        return Err(PairError::WrongPin);
      }
      self.window = None;
      return Err(PairError::TooManyAttempts);
    };
    let request: PairRequest =
      serde_json::from_slice(&request).map_err(|_| PairError::BadExchange)?;
    let public = keys::from_hex(&request.public_key).ok_or(PairError::BadKey)?;
    let peer = self.trust(&request.name, public)?;
    self.window = None;
    self.last_paired = Some(peer.id.clone());

    Ok((peer, reply))
  }

  /// Puts a device on the list. Only for one that has proved it may be there.
  pub fn trust(&mut self, name: &str, public: [u8; 32]) -> Result<TrustedPeer, PairError> {
    let pairing = Pairing::for_host(&self.secret, public).ok_or(PairError::BadKey)?;
    let peer = TrustedPeer {
      id: device_id(&public),
      name: clean_name(name).unwrap_or_else(|| "Paired device".to_string()),
      picture: String::new(),
      pub_key: hex::encode(public),
      token: hex::encode(keys::random::<32>()),
      allow_mic: true,
      allow_speaker: true,
      allow_media: true,
      show_now_playing: true,
      mic_gain: 1.0,
      speaker_gain: 1.0,
      last_seen_unix: unix_now(),
    };
    self.pairings.insert(pairing.peer_id(), pairing);
    self.peers.insert(peer.id.clone(), peer.clone());
    self.save_or_warn();
    Ok(peer)
  }

  /// The device that paired since pairing was last opened.
  pub fn last_paired(&self) -> Option<&TrustedPeer> {
    self.peers.get(self.last_paired.as_ref()?)
  }

  pub fn peers(&self) -> impl Iterator<Item = &TrustedPeer> {
    self.peers.values()
  }

  pub fn peer(&self, id: &str) -> Option<&TrustedPeer> {
    self.peers.get(id)
  }

  /// The key material of a paired device, by the id it sends in its `HELLO`.
  pub fn pairing(&self, id: &[u8; 8]) -> Option<&Pairing> {
    self.pairings.get(id)
  }

  /// Changes a device's name, picture, what it may do or how loud it is, keeping volumes in range. A
  /// blank name leaves the one it has, as does a picture of another kind.
  /// `false` when there is no device with this id.
  pub fn change(&mut self, id: &str, change: impl FnOnce(&mut TrustedPeer)) -> bool {
    let Some(peer) = self.peers.get_mut(id) else {
      return false;
    };
    let (name, picture) = (peer.name.clone(), peer.picture.clone());
    change(peer);
    peer.name = clean_name(&peer.name).unwrap_or(name);
    if !is_picture(&peer.picture) {
      peer.picture = picture;
    }

    for gain in [&mut peer.mic_gain, &mut peer.speaker_gain] {
      // Never silent: that is what the permissions are for.
      *gain = if gain.is_finite() {
        gain.clamp(0.1, 2.0)
      } else {
        1.0
      };
    }
    self.save_soon();
    true
  }

  /// Ends the current pairing window, if any.
  pub fn close_pairing(&mut self) {
    self.window = None;
  }

  /// Stops trusting a device. `false` when there was none with this id.
  pub fn forget(&mut self, id: &str) -> bool {
    let Some(peer) = self.peers.remove(id) else {
      return false;
    };
    if let Some(public) = keys::from_hex(&peer.pub_key) {
      self
        .pairings
        .remove(&sonduit_link::crypto::session::peer_id(&public));
    }
    self.save_or_warn();
    true
  }

  /// Notes that a device was just heard from. Written to disk with the next change.
  pub fn mark_seen(&mut self, id: &str) {
    if let Some(peer) = self.peers.get_mut(id) {
      peer.last_seen_unix = unix_now();
    }
  }
}

/// A name short enough to show, or `None` when it is blank.
fn clean_name(name: &str) -> Option<String> {
  let name: String = name.trim().chars().take(40).collect();
  (!name.is_empty()).then_some(name)
}

/// Whether `picture` is one a device may have. The screens show it as it is, so nothing that could
/// make them fetch something passes.
fn is_picture(picture: &str) -> bool {
  if let Some(icon) = picture.strip_prefix("icon:") {
    return (1..=20).contains(&icon.len()) && icon.bytes().all(|b| b.is_ascii_lowercase());
  }
  let image = ["webp", "png", "jpeg"]
    .iter()
    .find_map(|kind| picture.strip_prefix(&format!("data:image/{kind};base64,")));
  match image {
    Some(image) => {
      picture.len() <= MAX_PICTURE
        && image
          .bytes()
          .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
    }
    None => picture.is_empty(),
  }
}

fn device_id(public: &[u8; 32]) -> String {
  hex::encode(&Sha256::digest(public)[..8])
}

/// Replaces `path` in one step with a file only its owner can read: it holds the host's private
/// key and every device token.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
  if let Some(parent) = path.parent() {
    std::fs::create_dir_all(parent)?;
  }
  let tmp = path.with_extension("tmp");
  let mut options = system::private_file();
  options.write(true).create(true).truncate(true);
  options.open(&tmp)?.write_all(bytes)?;
  std::fs::rename(&tmp, path)
}

fn unix_now() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |d| d.as_secs())
}
