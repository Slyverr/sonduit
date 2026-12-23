//! The addresses a paired computer may answer at, and the order they are tried in.

use std::net::{IpAddr, SocketAddr};

use sonduit_link::protocol::addresses::{HostAddress, MAX_ADDRESSES};

use super::paired::resolve;

/// The most USB addresses kept after the computer stops naming them.
const REMEMBERED_USB: usize = 2;

/// The list to keep once the computer has said `said`. It names only the interfaces it has now, so
/// the latest USB addresses it no longer names stay: the cable may be plugged in again.
pub(super) fn merge(known: &[HostAddress], said: &[HostAddress]) -> Vec<HostAddress> {
  let remembered: Vec<_> = known
    .iter()
    .filter(|old| old.usb && said.iter().all(|new| new.ip != old.ip))
    .take(REMEMBERED_USB)
    .collect();
  said
    .iter()
    .take(MAX_ADDRESSES - remembered.len())
    .chain(remembered)
    .copied()
    .collect()
}

/// Where a computer's audio server may be. An address counts only once a handshake there succeeds
/// with the computer's stored key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
  /// The address given at pairing; `None` while its name has not resolved.
  pub paired: Option<SocketAddr>,
  /// The name given at pairing, when it is still to be looked up: that can take seconds, which
  /// the learned addresses need not wait for.
  pub unresolved: Option<String>,
  /// The audio port, the same at every address.
  pub port: u16,
  /// What the computer last said it can be reached at.
  pub learned: Vec<HostAddress>,
}

impl Route {
  /// Takes in what the computer says it can be reached at.
  pub fn learn(&mut self, said: &[HostAddress]) {
    self.learned = merge(&self.learned, said);
  }

  /// Looks the paired name up, which blocks.
  pub(crate) fn look_up(name: &str, port: u16) -> Option<SocketAddr> {
    let mut server = resolve(name).ok()?;
    server.set_port(port);
    Some(server)
  }

  /// The same route with the paired name looked up, when that works.
  pub(super) fn resolved(mut self) -> Self {
    if let Some(name) = self.unresolved.take() {
      self.paired = Self::look_up(&name, self.port);
    }
    self
  }

  /// USB tethering first, then the address given at pairing, then the others.
  pub fn candidates(&self) -> Vec<SocketAddr> {
    let learned = |usb: bool| {
      self
        .learned
        .iter()
        .filter(move |address| address.usb == usb)
        .map(|address| SocketAddr::new(IpAddr::V4(address.ip), self.port))
    };
    let mut found = Vec::new();
    for server in learned(true).chain(self.paired).chain(learned(false)) {
      if !found.contains(&server) {
        found.push(server);
      }
    }
    found
  }
}

impl From<SocketAddr> for Route {
  fn from(server: SocketAddr) -> Self {
    Self {
      paired: Some(server),
      unresolved: None,
      port: server.port(),
      learned: Vec::new(),
    }
  }
}
