//! A phone's `HELLO`: answering it with the keys of a new session.

use std::net::SocketAddr;
use std::time::Instant;

use sonduit_link::crypto::session::{HELLO_LEN, ReplayWindow};
use sonduit_tune::Profile;

use super::{Connection, Server};

/// Handshakes a phone may have waiting for their first packet.
const MAX_UNCONFIRMED_PER_PEER: usize = 4;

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
      .values()
      .find(|c| c.peer == peer && c.hello == hello)
    {
      let _ = self.sock.send_to(&known.accept, from).await;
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
    let _ = self.sock.send_to(&accept, from).await;
    self.connections.insert(
      session.sid,
      Connection {
        peer,
        id: hex::encode(peer),
        session,
        addr: from,
        hello,
        accept,
        audio_window: ReplayWindow::default(),
        control_window: ReplayWindow::default(),
        confirmed: false,
        audio: false,
        redundant: false,
        profile: Profile::default(),
        touched: Instant::now(),
      },
    );
  }
}
