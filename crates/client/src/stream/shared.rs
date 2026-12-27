//! What the threads of a link, and the app's audio callbacks, tell each other.

use std::net::{IpAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Instant;

use sonduit_link::crypto::session::Session;
use sonduit_link::protocol::addresses::HostAddress;
use sonduit_link::protocol::media::MediaState;
use sonduit_link::protocol::wire::LinkReport;
use sonduit_tune::Profile;

/// Speaker samples to keep queued until the network has been measured (15 ms).
pub(crate) const FIRST_TARGET: usize = 720;

/// The keys of one connection and the socket it uses now. Moving to another path keeps the keys,
/// and with them the count of control frames, so no number is used twice.
pub(crate) struct Connection {
  pub session: Arc<Session>,
  pub socket: Arc<UdpSocket>,
}

/// How the link is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
  /// The host answered recently.
  pub connected: bool,
  /// The computer ended the connection: the link stays down until started again.
  pub dismissed: bool,
  /// Smoothed round trip, zero until measured.
  pub rtt_us: u32,
  /// The computer's sound as this phone receives it.
  pub down: LinkReport,
  /// The microphone as the host receives it, once it has said.
  pub up: Option<LinkReport>,
}

pub(crate) struct Shared {
  pub running: AtomicBool,
  /// `None` until the host first answers.
  connection: RwLock<Option<Arc<Connection>>>,
  /// Send each microphone packet with the one before, so a single loss costs nothing.
  pub redundant: AtomicBool,
  pub sender_parked: AtomicBool,
  /// Speaker samples that cover the usual lateness, and the worst, from the adaptive policy.
  pub target: AtomicUsize,
  pub worst: AtomicUsize,
  /// Speaker samples the output now aims to keep queued.
  pub aim: AtomicUsize,
  pub buffered: AtomicUsize,
  pub underruns: AtomicU32,
  pub connected: AtomicBool,
  pub dismissed: AtomicBool,
  profile: AtomicU8,
  /// What the output device adds, in microseconds.
  pub output_delay: AtomicU32,
  measured: Mutex<Stats>,
  /// What the computer last said is playing, and when.
  media: Mutex<Option<(MediaState, Instant)>>,
  /// The address of the current connection.
  server: Mutex<Option<IpAddr>>,
  /// Where the computer last said it can be reached.
  addresses: Mutex<Vec<HostAddress>>,
  /// The reference of the user's picture, once the computer has said.
  picture: Mutex<Option<String>>,
}

impl Default for Shared {
  fn default() -> Self {
    Self {
      running: AtomicBool::new(true),
      connection: RwLock::default(),
      redundant: AtomicBool::new(true),
      sender_parked: AtomicBool::new(false),
      target: AtomicUsize::new(FIRST_TARGET),
      worst: AtomicUsize::new(FIRST_TARGET),
      aim: AtomicUsize::new(FIRST_TARGET),
      buffered: AtomicUsize::new(0),
      underruns: AtomicU32::new(0),
      connected: AtomicBool::new(false),
      dismissed: AtomicBool::new(false),
      profile: AtomicU8::new(Profile::Auto as u8),
      output_delay: AtomicU32::new(0),
      measured: Mutex::default(),
      media: Mutex::default(),
      server: Mutex::default(),
      addresses: Mutex::default(),
      picture: Mutex::default(),
    }
  }
}

impl Shared {
  pub fn profile(&self) -> Profile {
    Profile::from_byte(self.profile.load(Ordering::Relaxed))
  }

  pub fn set_profile(&self, profile: Profile) {
    self.profile.store(profile as u8, Ordering::Relaxed);
  }

  pub fn connection(&self) -> Option<Arc<Connection>> {
    self
      .connection
      .read()
      .unwrap_or_else(PoisonError::into_inner)
      .clone()
  }

  pub fn connect(&self, connection: Arc<Connection>) {
    self.set_connection(Some(connection));
  }

  /// Ends the link for good: nothing is sent or received from here on.
  pub fn dismiss(&self) {
    self.dismissed.store(true, Ordering::Relaxed);
    self.connected.store(false, Ordering::Relaxed);
    self.set_connection(None);
    self.set_media(None);
  }

  fn set_connection(&self, connection: Option<Arc<Connection>>) {
    *self
      .connection
      .write()
      .unwrap_or_else(PoisonError::into_inner) = connection;
  }

  /// The track is as far as it must be by now.
  pub fn media(&self) -> Option<MediaState> {
    let (mut media, told) = self
      .media
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .clone()?;
    media.track = media.track.map(|track| track.after(told.elapsed()));

    Some(media)
  }

  pub fn set_media(&self, media: Option<MediaState>) {
    let told = media.map(|media| (media, Instant::now()));
    *self.media.lock().unwrap_or_else(PoisonError::into_inner) = told;
  }

  pub fn server(&self) -> Option<IpAddr> {
    *self.server.lock().unwrap_or_else(PoisonError::into_inner)
  }

  pub fn set_server(&self, server: Option<IpAddr>) {
    *self.server.lock().unwrap_or_else(PoisonError::into_inner) = server;
  }

  pub fn addresses(&self) -> Vec<HostAddress> {
    self
      .addresses
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .clone()
  }

  pub fn set_addresses(&self, addresses: Vec<HostAddress>) {
    *self
      .addresses
      .lock()
      .unwrap_or_else(PoisonError::into_inner) = addresses;
  }

  pub fn picture(&self) -> Option<String> {
    self
      .picture
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .clone()
  }

  pub fn set_picture(&self, reference: &str) {
    *self.picture.lock().unwrap_or_else(PoisonError::into_inner) = Some(reference.to_string());
  }

  pub fn measured(&self, stats: Stats) {
    *self.measured.lock().unwrap_or_else(PoisonError::into_inner) = stats;
  }

  pub fn stats(&self) -> Stats {
    let measured = *self.measured.lock().unwrap_or_else(PoisonError::into_inner);
    Stats {
      connected: self.connected.load(Ordering::Relaxed),
      dismissed: self.dismissed.load(Ordering::Relaxed),
      ..measured
    }
  }
}
