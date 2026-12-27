//! The one socket every phone shares, marking each packet as its phone can receive it.

use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};

use sonduit_link::socket;
use tokio::net::UdpSocket;

/// Where a phone is, and whether what goes there is marked as voice.
#[derive(Clone, Copy)]
pub(super) struct Destination {
  pub addr: SocketAddr,
  pub voice: bool,
}

pub(super) struct Outlet {
  sock: UdpSocket,
  /// How the socket marks packets now.
  voice: AtomicBool,
}

impl Outlet {
  /// `sock` as [`super::bind`] made it, which marks packets as voice.
  pub fn new(sock: UdpSocket) -> Self {
    Self {
      sock,
      voice: AtomicBool::new(true),
    }
  }

  pub async fn receive(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
    self.sock.recv_from(buf).await
  }

  /// A send that fails is a lost packet: the next one, or the phone's next handshake, makes up
  /// for it.
  pub async fn send(&self, frame: &[u8], to: Destination) {
    if self.voice.swap(to.voice, Ordering::Relaxed) != to.voice {
      socket::prioritize(&self.sock, to.voice);
    }
    let _ = self.sock.send_to(frame, to.addr).await;
  }
}
