//! The encrypted audio server: session handshakes, the phones' mic and control packets, and the
//! speaker downlink. One task owns every connection, so nothing is locked between packets except
//! the trust store, briefly.

mod handshake;
mod media;
mod mic;
mod outlet;
pub mod reorder;
mod speaker;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use bytes::Bytes;
use sonduit_link::crypto::session::{
  ACCEPT_LEN, FRAME_AUDIO, FRAME_CTRL, FRAME_HELLO, ReplayWindow, Session, frame_sid,
};
use sonduit_link::protocol::addresses::encode_addresses;
use sonduit_link::protocol::packet::{self, Direction, parse_audio};
use sonduit_link::protocol::picture::encode_picture;
use sonduit_link::protocol::wire::{FRAME_PING, decode_ping};
use sonduit_tune::Profile;
use tokio::net::UdpSocket;
use tokio::sync::{broadcast, mpsc, watch};
use tracing::info;

use self::media::{Media, Permissions};
use self::mic::Mic;
use self::outlet::Outlet;
use self::speaker::{Listener, Speaker};
use crate::addresses::{self, Interface};
use crate::audio::MicPacket;
use crate::media::MediaLink;
use crate::security::SecurityStore;
use crate::stats::LinkHub;

/// A handshake whose keys were never used is forgotten after this.
const UNCONFIRMED_TTL: Duration = Duration::from_secs(5);
const IDLE_TTL: Duration = Duration::from_secs(10);
/// How often phones are told what is playing, changed or not.
const MEDIA_REFRESH: Duration = Duration::from_secs(1);

/// What the audio server is wired to.
pub struct Links {
  pub security: Arc<RwLock<SecurityStore>>,
  pub stats: Arc<LinkHub>,
  /// Mic audio, to the virtual mic.
  pub mic_tx: mpsc::Sender<MicPacket>,
  /// The profile of the phone that holds the virtual mic.
  pub mic_profile: Arc<AtomicU8>,
  /// Desktop sound, to the phones.
  pub speaker_tx: broadcast::Sender<Bytes>,
  /// Kept true while some phone streams.
  pub listening: Arc<AtomicBool>,
  /// Ids of devices whose connections are to end.
  pub disconnect: broadcast::Receiver<String>,
  /// The desktop's media players.
  pub media: MediaLink,
  /// The computer's network interfaces, as they are now.
  pub interfaces: watch::Receiver<Vec<Interface>>,
  /// The reference of the user's picture, empty without one.
  pub picture: watch::Receiver<String>,
}

/// Binds the audio port, tuned for voice.
pub async fn bind(port: u16) -> std::io::Result<UdpSocket> {
  let sock = UdpSocket::bind(("0.0.0.0", port)).await?;
  sonduit_link::socket::tune(&sock);
  Ok(sock)
}

struct Connection {
  peer: [u8; 8],
  id: String,
  session: Session,
  addr: SocketAddr,
  /// The phone's one-time key and our answer, so a resent `HELLO` gets the same `ACCEPT`.
  hello: [u8; 32],
  accept: [u8; ACCEPT_LEN],
  /// How many times it was asked for again before the phone used the keys.
  unheard: u32,
  audio_window: ReplayWindow,
  control_window: ReplayWindow,
  /// A frame opened under these keys: only then may the connection replace or register anything.
  confirmed: bool,
  /// Carries the phone's audio stream, so it gets the speaker downlink.
  audio: bool,
  redundant: bool,
  profile: Profile,
  touched: Instant,
}

struct Server {
  outlet: Outlet,
  security: Arc<RwLock<SecurityStore>>,
  stats: Arc<LinkHub>,
  listening: Arc<AtomicBool>,
  /// By session id.
  connections: HashMap<[u8; 8], Connection>,
  seen: HashMap<[u8; 8], Instant>,
  mic: Mic,
  speaker: Speaker,
  media: Media,
  interfaces: watch::Receiver<Vec<Interface>>,
  picture: watch::Receiver<String>,
  wire: Vec<u8>,
}

/// Serves phones on `sock` until the desktop audio ends.
pub async fn serve(sock: UdpSocket, links: Links) {
  let mut disconnect = links.disconnect;
  let mut speaker_rx = links.speaker_tx.subscribe();
  let mut server = Server {
    outlet: Outlet::new(sock),
    security: links.security,
    stats: links.stats,
    listening: links.listening,
    connections: HashMap::new(),
    seen: HashMap::new(),
    mic: Mic::new(links.mic_tx, links.mic_profile),
    speaker: Speaker::default(),
    media: Media::new(links.media),
    interfaces: links.interfaces,
    picture: links.picture,
    wire: Vec::with_capacity(2048),
  };
  let mut prune = tokio::time::interval(Duration::from_secs(2));
  let mut media_refresh = tokio::time::interval(MEDIA_REFRESH);
  let mut buf = [0u8; 4096];
  loop {
    tokio::select! {
      packet = server.outlet.receive(&mut buf) => {
        if let Ok((len, from)) = packet {
          server.receive(&mut buf[..len], from).await;
        }
      }
      frame = speaker_rx.recv() => match frame {
        Ok(frame) => server.send_speaker(&frame).await,
        Err(broadcast::error::RecvError::Lagged(_)) => server.speaker.gap(),
        Err(broadcast::error::RecvError::Closed) => break,
      },
      Ok(id) = disconnect.recv() => server.disconnect(&id).await,
      () = server.media.changed() => server.send_media(None).await,
      _ = media_refresh.tick() => {
        server.send_media(None).await;
        server.introduce(None).await;
      }
      _ = prune.tick() => server.end(|_, c| {
        c.touched.elapsed() >= if c.confirmed { IDLE_TTL } else { UNCONFIRMED_TTL }
      }),
    }
    let listening = server.connections.values().any(|c| c.audio);
    server.listening.store(listening, Ordering::Relaxed);
  }
}

impl Server {
  async fn receive(&mut self, frame: &mut [u8], from: SocketAddr) {
    match frame.first() {
      Some(&FRAME_HELLO) => self.handshake(frame, from).await,
      Some(&FRAME_AUDIO | &FRAME_CTRL) => self.data(frame, from).await,
      // Anything else, unencrypted packets included, is dropped.
      _ => {}
    }
  }

  async fn data(&mut self, frame: &mut [u8], from: SocketAddr) {
    let received_us = self.stats.now_us();
    let Some(sid) = frame_sid(frame) else { return };
    let Some(conn) = self.connections.get_mut(&sid) else {
      return;
    };
    let Some(opened) = conn.session.open_in_place(frame) else {
      return;
    };
    let window = if opened.control {
      &mut conn.control_window
    } else {
      &mut conn.audio_window
    };
    let Some(&tag) = opened.plain.first() else {
      return;
    };
    if !window.accept(opened.seq) {
      return;
    }
    // A late frame from the path the phone has left does not turn the downlink back to it.
    let newest = window.newest() == Some(opened.seq);
    let (control, plain) = (opened.control, opened.plain);
    conn.confirmed = true;
    if newest && conn.addr != from {
      conn.addr = from;
      if conn.audio {
        self.mic.moved(conn.peer);
      }
    }
    conn.touched = Instant::now();
    if control
      && tag == packet::KEEPALIVE
      && let Some(&profile) = plain.get(2)
    {
      conn.profile = Profile::from_byte(profile);
    }
    let (peer, profile) = (conn.peer, conn.profile);

    let streaming = if control {
      tag == packet::KEEPALIVE
    } else {
      matches!(tag, packet::MIC_PCM | packet::MIC_PCM_FEC)
    };
    if streaming {
      conn.redundant |= tag == packet::MIC_PCM_FEC || (control && plain.get(1) == Some(&1));
      if !conn.audio {
        conn.audio = true;
        info!("Audio connection from {from} ({})", conn.id);
        // One audio stream per phone: the new connection replaces the old one and its counters.
        self
          .connections
          .retain(|other, c| *other == sid || c.peer != peer || !c.audio);
        self.mic.restart(&peer);
        self.send_media(Some(sid)).await;
        self.introduce(Some(sid)).await;
      }
    }
    self.mark_seen(peer);

    if control {
      if tag == packet::PRESENCE {
        let id = hex::encode(peer);
        self.stats.on_presence(&id);
        if self.stats.take_connect_request(&id)
          && let Some(conn) = self.connections.get(&sid)
        {
          conn
            .session
            .seal_ctrl(&[packet::CONNECT_REQUEST], &mut self.wire);
          self.outlet.send(&self.wire, conn.destination()).await;
        }
      } else if tag == packet::DISCONNECT {
        self.end(|other, _| *other == sid);
        // Its app is still open; it will say so itself from now on.
        self.stats.on_presence(&hex::encode(peer));
      } else if tag == packet::UNPAIR {
        self.unpair(peer);
      } else if tag == packet::MEDIA_ACTION
        && let Some(allowed) = self.permissions(&hex::encode(peer))
      {
        self.media.press(plain, allowed);
      } else if tag == FRAME_PING
        && let Some(ping) = decode_ping(plain)
        && let Some(conn) = self.connections.get(&sid)
      {
        let pong = self.stats.on_ping(&peer, &ping, received_us);
        let over_usb = addresses::over_usb(&self.interfaces.borrow(), from.ip());
        self.stats.set_over_usb(&peer, over_usb);
        conn.session.seal_ctrl(&pong, &mut self.wire);
        self.outlet.send(&self.wire, conn.destination()).await;
      }
      return;
    }
    let Some(audio) = parse_audio(plain).filter(|a| a.direction == Direction::Mic) else {
      return;
    };
    let gain = {
      let store = self
        .security
        .read()
        .expect("the trust store lock is never poisoned");
      store
        .peer(&hex::encode(peer))
        .filter(|p| p.allow_mic)
        .map(|p| p.mic_gain)
    };
    if let Some(gain) = gain {
      self
        .mic
        .receive((peer, profile), audio, gain, &self.stats, received_us);
    }
  }

  fn permissions(&self, id: &str) -> Option<Permissions> {
    let store = self
      .security
      .read()
      .expect("the trust store lock is never poisoned");
    store.peer(id).map(|p| Permissions {
      control: p.allow_media,
      see: p.show_now_playing,
      mic: p.allow_mic,
      speaker: p.allow_speaker,
    })
  }

  /// Tells every streaming phone, or only the one on connection `only`, what is playing.
  async fn send_media(&mut self, only: Option<[u8; 8]>) {
    let listening: Vec<_> = self
      .connections
      .iter()
      .filter(|(sid, c)| c.audio && only.is_none_or(|only| only == **sid))
      .filter_map(|(sid, c)| Some((*sid, self.permissions(&c.id)?)))
      .collect();
    for (sid, allowed) in listening {
      if let Some(conn) = self.connections.get(&sid) {
        self
          .media
          .send(&self.outlet, &conn.session, conn.destination(), allowed)
          .await;
      }
    }
  }

  /// Tells every streaming phone, or only the one on connection `only`, where this computer can
  /// be reached and its user's picture. Sent over and over, so a change or a lost frame is made up
  /// for.
  async fn introduce(&mut self, only: Option<[u8; 8]>) {
    let mut plain = Vec::new();
    let offered = addresses::offered(&self.interfaces.borrow());
    if !offered.is_empty() {
      encode_addresses(&offered, &mut plain);
      self.tell(&plain, only).await;
    }

    encode_picture(&self.picture.borrow(), &mut plain);
    self.tell(&plain, only).await;
  }

  /// Sends a control message to every streaming phone, or only the one on connection `only`.
  async fn tell(&mut self, plain: &[u8], only: Option<[u8; 8]>) {
    for (sid, conn) in &self.connections {
      if conn.audio && only.is_none_or(|only| only == *sid) {
        conn.session.seal_ctrl(plain, &mut self.wire);
        self.outlet.send(&self.wire, conn.destination()).await;
      }
    }
  }

  /// Drops the connections that are `over`, and what was measured of a phone left without any: its
  /// last figures would otherwise stay on show.
  fn end(&mut self, over: impl Fn(&[u8; 8], &Connection) -> bool) {
    let mut ended = Vec::new();
    self.connections.retain(|sid, c| {
      let over = over(sid, c);
      if over && c.audio {
        ended.push(c.peer);
      }
      !over
    });

    for peer in ended {
      if !self.connections.values().any(|c| c.audio && c.peer == peer) {
        self.stats.remove(&peer);
      }
    }
  }

  /// Forgets a phone that asked to be, along with its connections.
  fn unpair(&mut self, peer: [u8; 8]) {
    let id = hex::encode(peer);
    let forgotten = self
      .security
      .write()
      .expect("the trust store lock is never poisoned")
      .forget(&id);
    if forgotten {
      info!("Device {id} removed itself");
      self.connections.retain(|_, c| c.peer != peer);
      self.stats.remove(&peer);
    }
  }

  /// Tells a phone to stop and drops its connections.
  async fn disconnect(&mut self, id: &str) {
    for conn in self.connections.values().filter(|c| c.id == id) {
      conn
        .session
        .seal_ctrl(&[packet::DISCONNECT], &mut self.wire);
      // Sent a few times, as nothing answers it and a lost one would let the phone come back.
      for _ in 0..3 {
        self.outlet.send(&self.wire, conn.destination()).await;
      }
      self.stats.remove(&conn.peer);
    }
    self.connections.retain(|_, c| c.id != id);
  }

  fn mark_seen(&mut self, peer: [u8; 8]) {
    if self
      .seen
      .get(&peer)
      .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
    {
      return;
    }
    self
      .security
      .write()
      .expect("the trust store lock is never poisoned")
      .mark_seen(&hex::encode(peer));
    self.seen.insert(peer, Instant::now());
  }

  /// One frame of desktop audio to every connected phone that may hear it.
  async fn send_speaker(&mut self, frame: &[u8]) {
    let listeners: Vec<Listener<'_>> = {
      let store = self
        .security
        .read()
        .expect("the trust store lock is never poisoned");
      self
        .connections
        .values()
        .filter(|c| c.audio)
        .filter_map(|c| {
          let peer = store.peer(&c.id).filter(|p| p.allow_speaker)?;
          Some(Listener {
            session: &c.session,
            to: c.destination(),
            gain: peer.speaker_gain,
            redundant: c.redundant,
          })
        })
        .collect()
    };
    self
      .speaker
      .send(&self.outlet, frame, listeners.into_iter())
      .await;
  }
}
