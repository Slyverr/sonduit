//! What is playing, on its way to the phones, and their buttons on the way back.

use std::net::SocketAddr;

use sonduit_link::crypto::session::Session;
use sonduit_link::protocol::media::{MediaState, NowPlaying, decode_action, encode_state};
use tokio::net::UdpSocket;

use crate::media::MediaLink;

pub(super) struct Media {
  link: MediaLink,
  plain: Vec<u8>,
  wire: Vec<u8>,
}

/// What a device may know and do.
#[derive(Clone, Copy)]
pub(super) struct Permissions {
  pub control: bool,
  pub see: bool,
  pub mic: bool,
  pub speaker: bool,
}

impl Media {
  pub fn new(link: MediaLink) -> Self {
    Self {
      link,
      plain: Vec::new(),
      wire: Vec::new(),
    }
  }

  /// Resolves when the track or its state changes. Pends for good once nothing follows the players.
  pub async fn changed(&mut self) {
    if self.link.now.changed().await.is_err() {
      std::future::pending::<()>().await;
    }
  }

  /// Tells one phone what it may know.
  pub async fn send(
    &mut self,
    sock: &UdpSocket,
    session: &Session,
    addr: SocketAddr,
    allowed: Permissions,
  ) {
    let track: Option<NowPlaying> = if allowed.see {
      self.link.now.borrow().clone()
    } else {
      None
    };
    let state = MediaState {
      can_control: allowed.control,
      can_see: allowed.see,
      track,
      mic_blocked: !allowed.mic,
      speaker_blocked: !allowed.speaker,
    };
    encode_state(&state, &mut self.plain);
    session.seal_ctrl(&self.plain, &mut self.wire);
    // Lost frames are made up for by the next one.
    let _ = sock.send_to(&self.wire, addr).await;
  }

  /// Passes on a button, if the frame is one and the device may press it.
  pub fn press(&self, plain: &[u8], allowed: Permissions) {
    if allowed.control
      && let Some(action) = decode_action(plain)
    {
      // A full queue means the players are not keeping up: the press is dropped.
      let _ = self.link.actions.try_send(action);
    }
  }
}
