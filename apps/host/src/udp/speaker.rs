//! The desktop's sound on its way to the phones.

use std::net::SocketAddr;

use sonduit_link::crypto::session::Session;
use sonduit_link::protocol::packet::{Direction, encode_audio};
use tokio::net::UdpSocket;

use crate::audio::pcm;

/// Numbering and reused buffers of the downlink.
#[derive(Default)]
pub(super) struct Speaker {
  seq: u32,
  previous: Vec<u8>,
  scaled: Vec<u8>,
  scaled_previous: Vec<u8>,
  plain: Vec<u8>,
  wire: Vec<u8>,
}

/// One phone that is to get the frame.
pub(super) struct Listener<'a> {
  pub session: &'a Session,
  pub addr: SocketAddr,
  pub gain: f32,
  /// It asked for the previous frame to be sent along.
  pub redundant: bool,
}

impl Speaker {
  pub async fn send<'a>(
    &mut self,
    sock: &UdpSocket,
    frame: &[u8],
    listeners: impl Iterator<Item = Listener<'a>>,
  ) {
    let seq = self.seq;
    let mut sent = false;
    for listener in listeners {
      sent = true;
      let previous: &[u8] = if listener.redundant {
        &self.previous
      } else {
        &[]
      };
      // Each device has its own volume, so it gets its own copy of the samples.
      self.scaled.clear();
      self.scaled.extend_from_slice(frame);
      pcm::apply_gain(&mut self.scaled, listener.gain);
      self.scaled_previous.clear();
      self.scaled_previous.extend_from_slice(previous);
      pcm::apply_gain(&mut self.scaled_previous, listener.gain);

      encode_audio(
        Direction::Speaker,
        seq,
        &self.scaled,
        &self.scaled_previous,
        &mut self.plain,
      );
      listener
        .session
        .seal_audio(seq, &self.plain, &mut self.wire);
      // A send that fails is a lost packet; the phone's next handshake recovers a dead link.
      let _ = sock.send_to(&self.wire, listener.addr).await;
    }
    if sent {
      self.seq = self.seq.wrapping_add(1);
    }
    self.previous.clear();
    self.previous.extend_from_slice(frame);
  }

  /// Frames were skipped: the next one has nothing to carry along.
  pub fn gap(&mut self) {
    self.previous.clear();
  }
}
