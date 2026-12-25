//! What the host expects at regular intervals: keepalives and pings.

use std::io;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use sonduit_link::protocol::packet;
use sonduit_link::protocol::wire::PING_INTERVAL_MS;

use super::Receiver;
use crate::stream::shared::{Connection, Stats};

const KEEPALIVE: Duration = Duration::from_secs(2);
/// The keepalives that tell the host of a new path, this far apart, in case one is lost.
const ANNOUNCE: u32 = 3;
const ANNOUNCE_EVERY: Duration = Duration::from_millis(20);

impl Receiver {
  /// Sends what the host expects at regular intervals.
  pub(super) fn keep_alive(&mut self) {
    if self.connection.is_none() {
      return;
    }

    self.announce();

    // A change of profile is told at once.
    if self.kept_alive.elapsed() >= KEEPALIVE || self.told != self.shared.profile() {
      self.keepalive();
    }

    if self.pinged.elapsed() >= Duration::from_millis(PING_INTERVAL_MS) {
      self.ping();
    }
  }

  /// Sends the next of the keepalives that follow a move, each sealed anew, then a ping.
  pub(super) fn announce(&mut self) {
    let Some((since, sent)) = self.announcing else {
      return;
    };

    if since.elapsed() < ANNOUNCE_EVERY * sent {
      return;
    }

    self.keepalive();

    let sent = sent + 1;
    self.announcing = (sent < ANNOUNCE).then_some((since, sent));

    if self.announcing.is_none() {
      self.ping();
    }
  }

  pub(super) fn ping(&mut self) {
    let Some(connection) = self.connection.clone() else {
      return;
    };

    let report = self.monitor.report(
      self.shared.buffered.load(Ordering::Relaxed),
      self.shared.aim.load(Ordering::Relaxed),
      self.shared.underruns.load(Ordering::Relaxed),
      self.shared.output_delay.load(Ordering::Relaxed),
    );

    self.monitor.ping(report, &mut self.control);

    connection.session.seal_ctrl(&self.control, &mut self.wire);
    self.send(&connection);

    self.shared.measured(Stats {
      connected: true,
      rtt_us: self.monitor.rtt.srtt_us(),
      down: report,
      up: self.monitor.up,
      ..Stats::default()
    });

    self.pinged = Instant::now();
  }

  fn keepalive(&mut self) {
    let Some(connection) = self.connection.clone() else {
      return;
    };

    let profile = self.shared.profile();
    connection
      .session
      .seal_ctrl(&packet::keepalive(profile as u8), &mut self.wire);
    self.send(&connection);
    self.told = profile;

    self.kept_alive = Instant::now();
  }

  /// Sends on the path in use, noting when there is no way to.
  fn send(&mut self, connection: &Connection) {
    if let Err(e) = connection.socket.send(&self.wire)
      && matches!(
        e.kind(),
        io::ErrorKind::NetworkUnreachable
          | io::ErrorKind::InvalidInput
          | io::ErrorKind::AddrNotAvailable
      )
    {
      self.paths.unreachable();
    }
  }
}
