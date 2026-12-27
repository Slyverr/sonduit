//! A phone's `HELLO`: answering it with the keys of a new session.

use std::net::SocketAddr;
use std::time::Instant;

use sonduit_link::crypto::session::{HELLO_LEN, ReplayWindow};
use sonduit_tune::Profile;

use super::outlet::Destination;
use super::{Connection, Server};

/// Answers a phone may ask for again before it is taken not to receive packets marked as voice, which
/// some Wi-Fi networks drop. More than one, as any packet can get lost.
const UNHEARD_ANSWERS: u32 = 2;
/// Handshakes a phone may have waiting for their first packet.
const MAX_UNCONFIRMED_PER_PEER: usize = 4;

impl Connection {
  /// Where to send to this phone.
  pub(super) fn destination(&self) -> Destination {
    Destination {
      addr: self.addr,
      voice: self.unheard < UNHEARD_ANSWERS,
    }
  }
}

impl Server {
  pub(super) async fn handshake(&mut self, frame: &[u8], from: SocketAddr) {
    if frame.len() != HELLO_LEN {
      return;
    }
    let (Ok(peer), Ok(hello)) = (
      <[u8; 8]>::try_from(&frame[1..9]),
      <[u8; 32]>::try_from(&frame[9..41]),
    ) else {
      return;
    };
    if let Some(known) = self
      .connections
      .values_mut()
      .find(|c| c.peer == peer && c.hello == hello)
    {
      // Once confirmed, it is asked for only to see whether another address works.
      if !known.confirmed {
        known.unheard += 1;
      }
      let to = Destination {
        addr: from,
        ..known.destination()
      };
      self.outlet.send(&known.accept, to).await;
      return;
    }
    let answer = self
      .security
      .read()
      .expect("the trust store lock is never poisoned")
      .pairing(&peer)
      .and_then(|pairing| pairing.accept(frame));
    let Some((accept, session)) = answer else {
      return;
    };

    let waiting = self
      .connections
      .iter()
      .filter(|(_, c)| c.peer == peer && !c.confirmed);
    if waiting.clone().count() >= MAX_UNCONFIRMED_PER_PEER
      && let Some(oldest) = waiting.min_by_key(|(_, c)| c.touched).map(|(sid, _)| *sid)
    {
      self.connections.remove(&oldest);
    }
    let connection = Connection {
      peer,
      id: hex::encode(peer),
      addr: from,
      hello,
      accept,
      unheard: 0,
      audio_window: ReplayWindow::default(),
      control_window: ReplayWindow::default(),
      confirmed: false,
      audio: false,
      redundant: false,
      profile: Profile::default(),
      touched: Instant::now(),
      session,
    };
    self.outlet.send(&accept, connection.destination()).await;
    self.connections.insert(connection.session.sid, connection);
  }
}
