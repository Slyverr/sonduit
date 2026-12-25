//! Finding the host and agreeing on keys with it.

use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use sonduit_link::crypto::session::{Hello, Pairing, ReplayWindow};
use sonduit_link::protocol::packet;

use super::Receiver;
use super::sockets::open_from;
use crate::host::Route;
use crate::stream::path::Path;
use crate::stream::shared::Connection;

const HELLO_RESEND: Duration = Duration::from_millis(200);
/// How long one attempt, with its keys and socket, is tried before a fresh one.
const HELLO_LIFETIME: Duration = Duration::from_secs(3);
/// The same, when there are other addresses to move on to.
const ADDRESS_TRY: Duration = Duration::from_millis(600);

/// The connection attempt in progress.
pub(super) struct Attempt {
  hello: Hello,
  made: Instant,
  sent: Option<Instant>,
}

impl Attempt {
  pub fn new(pairing: &Pairing) -> Self {
    Self {
      hello: pairing.hello(),
      made: Instant::now(),
      sent: None,
    }
  }
}

/// The handshake of the current connection. Sent again from elsewhere, the host answers with the
/// same bytes as long as it has the session, and changes nothing.
pub(super) struct Probe {
  pub hello: Hello,
  accept: Vec<u8>,
}

impl Receiver {
  /// Looks the paired name up aside, so the addresses already known are not kept waiting.
  pub(super) fn look_up(&mut self) {
    let Some(name) = self.route.unresolved.clone() else {
      return;
    };

    let (found, looked_up) = mpsc::channel();
    let port = self.route.port;

    thread::spawn(move || {
      if let Some(server) = Route::look_up(&name, port) {
        // Nobody listens once the link is gone.
        let _ = found.send(server);
      }
    });

    self.looked_up = Some(looked_up);
  }

  /// A fresh attempt at the candidate `from`, or the next one there is a way to.
  pub(super) fn try_from(&mut self, from: usize) {
    // A new socket too: the old one keeps the address of the network it was opened on.
    if let Ok((at, socket)) = open_from(&self.route.candidates(), from) {
      (self.at, self.socket) = (at, socket);
    }

    self.attempt = Attempt::new(&self.pairing);
  }

  pub(super) fn reconnect(&mut self) {
    let lifetime = if self.route.candidates().len() > 1 {
      ADDRESS_TRY
    } else {
      HELLO_LIFETIME
    };

    if self.attempt.made.elapsed() >= lifetime {
      self.try_from(self.at + 1);
    }

    if self
      .attempt
      .sent
      .is_none_or(|at| at.elapsed() >= HELLO_RESEND)
    {
      let _ = self.socket.send(&self.attempt.hello.wire);
      self.attempt.sent = Some(Instant::now());
    }
  }

  pub(super) fn accept(&mut self, frame: &[u8]) {
    let Some(session) = self.pairing.finish(&self.attempt.hello, frame) else {
      return;
    };

    // The first frame under the new keys, which makes the host switch to them.
    let profile = self.shared.profile();
    session.seal_ctrl(&packet::keepalive(profile as u8), &mut self.wire);
    let _ = self.socket.send(&self.wire);
    self.told = profile;

    let connection = Arc::new(Connection {
      session: Arc::new(session),
      socket: Arc::clone(&self.socket),
    });

    let server = self.socket.peer_addr().ok();
    self.shared.set_server(server.map(|server| server.ip()));

    self.shared.connect(Arc::clone(&connection));
    self.connection = Some(connection);

    let attempt = std::mem::replace(&mut self.attempt, Attempt::new(&self.pairing));
    self.probe = Some(Probe {
      hello: attempt.hello,
      accept: frame.to_vec(),
    });

    if let Some(server) = server {
      let usb = self.over_usb(server);
      let path = Path {
        server,
        usb,
        paired: self.route.paired == Some(server),
        separate: false,
      };
      self.paths.connected(path, Instant::now());
      self.standbys.clear();
      self.watch_others();
    }

    self.announcing = None;

    self.audio_window = ReplayWindow::default();
    self.control_window = ReplayWindow::default();
    self.incoming.restart();

    (self.heard, self.kept_alive) = (Instant::now(), Instant::now());
    self.shared.connected.store(true, Ordering::Relaxed);
  }

  /// An `ACCEPT` on a standby: the same one as before vouches for the address, and another one
  /// means the host no longer has this session.
  pub(super) fn answered(&mut self, server: SocketAddr, frame: &[u8]) {
    let Some(probe) = &self.probe else {
      return;
    };

    if frame == probe.accept {
      self.paths.answered(server, Instant::now());
    } else if self.pairing.finish(&probe.hello, frame).is_some() {
      self.connection = None;
      self.probe = None;
    }
  }
}
