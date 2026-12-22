//! A real audio server with one paired phone, for tests to connect to.

// Each test binary uses its own part of this.
#![allow(dead_code)]

use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use bytes::Bytes;
use sonduit::security::SecurityStore;
use sonduit::stats::LinkHub;
use sonduit::udp;
use sonduit_link::keys;
use sonduit_link::session::Pairing;
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinHandle;
use tokio::time::timeout;

pub const SOON: Duration = Duration::from_secs(1);

pub struct Host {
  pub addr: SocketAddr,
  pub mic: mpsc::Receiver<Bytes>,
  pub speaker: broadcast::Sender<Bytes>,
  pub forgotten: broadcast::Sender<String>,
  pub id: String,
  phone_secret: [u8; 32],
  host_public: [u8; 32],
  security: Arc<RwLock<SecurityStore>>,
  server: JoinHandle<()>,
}

pub async fn host() -> Host {
  let (phone_secret, public) = keys::generate();
  let mut store = SecurityStore::in_memory();
  let pin = store.open_pairing(Duration::from_secs(60));
  let id = store.pair(&pin, "Phone", &hex::encode(public)).unwrap().id;
  let host_public = keys::from_hex(&store.public_key_hex()).unwrap();
  let security = Arc::new(RwLock::new(store));
  let server = serve(0, Arc::clone(&security)).await;
  Host {
    addr: server.addr,
    mic: server.mic,
    speaker: server.speaker,
    forgotten: server.forgotten,
    id,
    phone_secret,
    host_public,
    security,
    server: server.task,
  }
}

struct Server {
  addr: SocketAddr,
  mic: mpsc::Receiver<Bytes>,
  speaker: broadcast::Sender<Bytes>,
  forgotten: broadcast::Sender<String>,
  task: JoinHandle<()>,
}

async fn serve(port: u16, security: Arc<RwLock<SecurityStore>>) -> Server {
  let (mic_tx, mic) = mpsc::channel(32);
  let (speaker, _) = broadcast::channel(32);
  let (forgotten, forgotten_rx) = broadcast::channel(4);
  let sock = udp::bind(port).await.unwrap();
  let addr = SocketAddr::from(([127, 0, 0, 1], sock.local_addr().unwrap().port()));
  let task = tokio::spawn(udp::serve(
    sock,
    udp::Links {
      security,
      stats: LinkHub::new(Default::default()),
      mic_tx,
      speaker_tx: speaker.clone(),
      forgotten: forgotten_rx,
    },
  ));
  // The server subscribes to the speaker channel when it starts running.
  while speaker.receiver_count() == 0 {
    tokio::task::yield_now().await;
  }
  Server {
    addr,
    mic,
    speaker,
    forgotten,
    task,
  }
}

impl Host {
  /// The paired phone's keys.
  pub fn phone(&self) -> Pairing {
    Pairing::for_phone(self.phone_secret, self.host_public).unwrap()
  }

  /// The server goes away and comes back on the same port, as after a reboot.
  pub async fn restart(&mut self) {
    self.server.abort();
    // Waiting for the task to end is what frees the port.
    let _ = (&mut self.server).await;
    let server = serve(self.addr.port(), Arc::clone(&self.security)).await;
    (self.mic, self.speaker) = (server.mic, server.speaker);
    (self.forgotten, self.server) = (server.forgotten, server.task);
  }

  /// The next audio the virtual mic is given.
  pub async fn heard(&mut self) -> Vec<u8> {
    timeout(SOON, self.mic.recv())
      .await
      .expect("mic audio")
      .unwrap()
      .to_vec()
  }
}
