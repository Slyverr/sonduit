//! A real audio server with one paired phone, for tests to connect to.

// Each test binary uses its own part of this.
#![allow(dead_code)]

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU8};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use bytes::Bytes;
use sonduit::addresses::Interface;
use sonduit::audio::MicPacket;
use sonduit::media::MediaLink;
use sonduit::security::{SecurityStore, TrustedPeer};
use sonduit::stats::LinkHub;
use sonduit::udp;
use sonduit_link::crypto::keys;
use sonduit_link::crypto::session::Pairing;
use sonduit_link::protocol::media::{MediaAction, NowPlaying};
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;

pub const SOON: Duration = Duration::from_secs(1);

pub struct Host {
  pub addr: SocketAddr,
  pub mic: mpsc::Receiver<MicPacket>,
  /// What the host knows of the phones' links.
  pub stats: Arc<LinkHub>,
  /// The latency profile the host was told of, as a byte.
  pub mic_profile: Arc<AtomicU8>,
  pub speaker: broadcast::Sender<Bytes>,
  /// Whether the host says that some phone is there to hear it.
  pub listening: Arc<AtomicBool>,
  pub disconnect: broadcast::Sender<String>,
  pub id: String,
  /// What the host's media players are doing.
  pub playing: watch::Sender<Option<NowPlaying>>,
  /// The reference of the host user's picture.
  pub picture: watch::Sender<String>,
  /// Media buttons the host was asked to press.
  pub pressed: mpsc::Receiver<MediaAction>,
  security: Arc<RwLock<SecurityStore>>,
  phone_secret: [u8; 32],
  host_public: [u8; 32],
  server: JoinHandle<()>,
  interfaces: Vec<Interface>,
}

/// A host on loopback, which stands in for a USB tether.
pub async fn host() -> Host {
  host_announcing(vec![Interface {
    ip: [127, 0, 0, 1].into(),
    prefix: 8,
    usb: true,
  }])
  .await
}

/// A host that says it has `interfaces`.
pub async fn host_announcing(interfaces: Vec<Interface>) -> Host {
  let (phone_secret, public) = keys::generate();
  let mut store = SecurityStore::in_memory();
  let id = store.trust("Phone", public).unwrap().id;
  let host_public = keys::from_hex(&store.public_key_hex()).unwrap();
  let security = Arc::new(RwLock::new(store));
  let server = serve(0, Arc::clone(&security), interfaces.clone()).await;
  Host {
    addr: server.addr,
    mic: server.mic,
    stats: server.stats,
    mic_profile: server.mic_profile,
    speaker: server.speaker,
    listening: server.listening,
    disconnect: server.disconnect,
    playing: server.playing,
    picture: server.picture,
    pressed: server.pressed,
    id,
    phone_secret,
    host_public,
    security,
    server: server.task,
    interfaces,
  }
}

struct Server {
  addr: SocketAddr,
  mic: mpsc::Receiver<MicPacket>,
  stats: Arc<LinkHub>,
  mic_profile: Arc<AtomicU8>,
  speaker: broadcast::Sender<Bytes>,
  listening: Arc<AtomicBool>,
  disconnect: broadcast::Sender<String>,
  playing: watch::Sender<Option<NowPlaying>>,
  picture: watch::Sender<String>,
  pressed: mpsc::Receiver<MediaAction>,
  task: JoinHandle<()>,
}

async fn serve(
  port: u16,
  security: Arc<RwLock<SecurityStore>>,
  interfaces: Vec<Interface>,
) -> Server {
  let (mic_tx, mic) = mpsc::channel(32);
  let mic_profile = Arc::default();
  let listening = Arc::default();
  let stats = LinkHub::new(Arc::default());
  let (speaker, _) = broadcast::channel(32);
  let (disconnect, disconnect_rx) = broadcast::channel(4);
  let (playing, now) = watch::channel(None);
  let (picture, picture_rx) = watch::channel(String::new());
  let (actions, pressed) = mpsc::channel(8);
  let sock = udp::bind(port).await.unwrap();
  let addr = SocketAddr::from(([127, 0, 0, 1], sock.local_addr().unwrap().port()));
  let task = tokio::spawn(udp::serve(
    sock,
    udp::Links {
      security,
      stats: Arc::clone(&stats),
      mic_tx,
      mic_profile: Arc::clone(&mic_profile),
      speaker_tx: speaker.clone(),
      listening: Arc::clone(&listening),
      disconnect: disconnect_rx,
      media: MediaLink { now, actions },
      interfaces: watch::channel(interfaces).1,
      picture: picture_rx,
    },
  ));
  // The server subscribes to the speaker channel when it starts running.
  while speaker.receiver_count() == 0 {
    tokio::task::yield_now().await;
  }
  Server {
    addr,
    mic,
    stats,
    mic_profile,
    speaker,
    listening,
    disconnect,
    playing,
    picture,
    pressed,
    task,
  }
}

impl Host {
  /// The paired phone's keys.
  pub fn phone(&self) -> Pairing {
    Pairing::for_phone(self.phone_secret, self.host_public).unwrap()
  }

  /// The pairing as the phone's app stores it. Phones find audio two ports above the address.
  pub fn paired(&self) -> sonduit_client::PairedHost {
    serde_json::from_value(serde_json::json!({
      "name": "desk",
      "address": format!("127.0.0.1:{}", self.addr.port() - 2),
      "host_key": hex::encode(self.host_public),
      "secret_key": hex::encode(self.phone_secret),
    }))
    .unwrap()
  }

  /// How many phones the host shows figures of.
  pub fn shown(&self) -> usize {
    let stats = self.stats.snapshot_json(|_| None);

    stats["peers"].as_array().unwrap().len()
  }

  /// Whether the phone is still on the host's list.
  pub fn trusts_phone(&self) -> bool {
    self.security.read().unwrap().peer(&self.id).is_some()
  }

  /// The server goes away and comes back on the same port, as after a reboot.
  pub async fn restart(&mut self) {
    self.server.abort();
    // Waiting for the task to end is what frees the port.
    let _ = (&mut self.server).await;
    let server = serve(
      self.addr.port(),
      Arc::clone(&self.security),
      self.interfaces.clone(),
    )
    .await;
    (self.mic, self.speaker) = (server.mic, server.speaker);
    (self.stats, self.mic_profile) = (server.stats, server.mic_profile);
    (self.disconnect, self.server) = (server.disconnect, server.task);
    self.listening = server.listening;
    (self.playing, self.pressed) = (server.playing, server.pressed);
  }

  /// Changes what a device may do.
  pub fn allow(&self, change: impl FnOnce(&mut TrustedPeer)) {
    assert!(self.security.write().unwrap().change(&self.id, change));
  }

  /// The next audio the virtual mic is given.
  pub async fn heard(&mut self) -> Vec<u8> {
    timeout(SOON, self.mic.recv())
      .await
      .expect("mic audio")
      .unwrap()
      .1
      .to_vec()
  }
}
