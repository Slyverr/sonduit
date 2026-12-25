//! Keeping an eye on the host's other addresses, and moving the connection between them.

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Instant;

use sonduit_link::protocol::addresses::HostAddress;

use super::Receiver;
use super::sockets::open;
use crate::stream::path::{Path, Step};
use crate::stream::shared::{Connection, FIRST_TARGET};

impl Receiver {
  /// Does what the path policy finds due.
  pub(super) fn steer(&mut self) {
    let mut steps = std::mem::take(&mut self.steps);
    self.paths.tick(Instant::now(), &mut steps);

    for &step in &steps {
      match step {
        Step::Ping => self.ping(),
        Step::Probe(server) => self.send_probe(server),
        Step::Reopen(server) => {
          self.standbys.retain(|&(other, _)| other != server);
          self.open_standby(server);
        }
        Step::Move(server) => self.move_to(server),
      }
    }

    self.steps = steps;
  }

  fn send_probe(&mut self, server: SocketAddr) {
    if !self.standbys.iter().any(|&(other, _)| other == server) {
      self.open_standby(server);
    }

    if let Some(probe) = &self.probe
      && let Some((_, socket)) = self.standbys.iter().find(|&&(other, _)| other == server)
    {
      let _ = socket.send(&probe.hello.wire);
    }
  }

  /// Opens a new socket to another address, when there is a way there.
  fn open_standby(&mut self, server: SocketAddr) -> Option<Arc<UdpSocket>> {
    self.paths.unverified(server);
    let socket = open(server).ok()?;

    let separate = self.leaves_apart(&socket);
    self.paths.set_separate(server, separate);

    self.standbys.push((server, Arc::clone(&socket)));

    Some(socket)
  }

  /// Whether `socket` leaves by another of the phone's addresses than the one in use.
  fn leaves_apart(&self, socket: &UdpSocket) -> bool {
    let local = |socket: &UdpSocket| socket.local_addr().ok().map(|a| a.ip());

    local(socket).is_some_and(|from| Some(from) != local(&self.socket))
  }

  /// Takes the connection, keys and all, to another address.
  fn move_to(&mut self, server: SocketAddr) {
    let Some(at) = self.standbys.iter().position(|&(other, _)| other == server) else {
      return;
    };
    let Some(connection) = self.connection.clone() else {
      return;
    };

    let (_, socket) = self.standbys.swap_remove(at);
    let left = std::mem::replace(&mut self.socket, socket);
    if let Ok(server) = left.peer_addr() {
      self.standbys.push((server, left));
    }

    let candidates = self.route.candidates();
    self.at = candidates.iter().position(|&c| c == server).unwrap_or(0);

    let connection = Arc::new(Connection {
      session: Arc::clone(&connection.session),
      socket: Arc::clone(&self.socket),
    });
    self.connection = Some(Arc::clone(&connection));

    // Told of the new path before the microphone uses it.
    self.announcing = Some((Instant::now(), 0));
    self.announce();
    self.shared.set_server(Some(server.ip()));
    self.shared.connect(connection);

    let floor = if self.paths.active().usb {
      0
    } else {
      FIRST_TARGET
    };
    self.incoming.moved(floor, &mut self.monitor);

    self.watch_others();
  }

  /// Takes in where the computer says it can be reached.
  pub(super) fn learned(&mut self, addresses: Vec<HostAddress>) {
    let known = self.route.learned.clone();
    self.route.learn(&addresses);
    self.shared.set_addresses(addresses);

    let in_use = self.over_usb(self.paths.active().server);
    self.paths.set_usb(in_use);

    // A socket opened before the change may leave by a network that is gone.
    if known != self.route.learned {
      self.standbys.clear();
      self.watch_others();
    }
  }

  /// Keeps a socket to every address but the one in use.
  pub(super) fn watch_others(&mut self) {
    let in_use = self.paths.active().server;

    let mut others = self.route.candidates();
    others.retain(|&server| server != in_use);

    self.standbys.retain(|(server, _)| others.contains(server));

    let mut paths = Vec::new();
    for server in others {
      let known = self
        .standbys
        .iter()
        .find(|&&(other, _)| other == server)
        .map(|(_, socket)| Arc::clone(socket));

      // There may be no way there yet; each probe tries again.
      let socket = known.or_else(|| self.open_standby(server));

      paths.push(Path {
        server,
        usb: self.over_usb(server),
        paired: self.route.paired == Some(server),
        separate: socket.is_some_and(|socket| self.leaves_apart(&socket)),
      });
    }

    self.paths.set_standbys(&paths);
  }

  pub(super) fn over_usb(&self, server: SocketAddr) -> bool {
    self
      .route
      .learned
      .iter()
      .any(|address| address.usb && IpAddr::V4(address.ip) == server.ip())
  }
}
