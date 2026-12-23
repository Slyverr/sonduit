//! When the connection moves to another of the computer's addresses. Pure policy: the clock is
//! handed in and the sockets are the receiver's business.
//!
//! The session stays; only the path under it changes. It moves sideways when the path it is on
//! fails, and by choice only towards USB tethering or back to the paired address.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

/// Silence that means the path is dead: a cable answers in a millisecond, Wi-Fi may doze.
const USB_SILENCE: Duration = Duration::from_millis(150);
const SILENCE: Duration = Duration::from_millis(400);
/// How often the computer is asked to answer once the path has gone quiet: paused audio must not
/// look like a dead path.
const QUIET_PING: Duration = Duration::from_millis(40);
/// How often each other address is probed.
const PROBE: Duration = Duration::from_secs(1);
/// The same for a USB address that answers, while the connection is not on USB.
const USB_PROBE: Duration = Duration::from_millis(200);
/// How long an answer vouches for an address.
const VERIFIED: Duration = Duration::from_millis(2500);
/// Answers in a row before moving to USB by choice.
const STEADY: u32 = 3;
/// How long the paired address answers without a miss before the connection goes back to it from
/// another that is not USB.
const RETURN: Duration = Duration::from_secs(10);
/// How long a ping has been out before its silence is believed: a thread that woke late has not
/// yet given the computer the chance to answer.
const PATIENCE: Duration = Duration::from_millis(50);
/// Without sound for this long, little is lost by noticing a dead path later, so the computer is
/// asked less often.
const IDLE: Duration = Duration::from_secs(2);
const IDLE_SILENCE: Duration = Duration::from_secs(1);
const IDLE_PING: Duration = Duration::from_millis(200);
/// Probes without an answer before the address gets a new socket.
const MISSED: u32 = 3;
/// How long USB is left alone after it failed, doubling while it keeps failing soon after being
/// moved to.
const AGAIN: Duration = Duration::from_secs(3);
const AGAIN_MOST: Duration = Duration::from_secs(30);
const SOON: Duration = Duration::from_secs(10);

/// One address of the computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Path {
  pub server: SocketAddr,
  /// Through USB tethering.
  pub usb: bool,
  /// The address given at pairing.
  pub paired: bool,
  /// Leaves this phone by another of its addresses than the path in use.
  pub separate: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
  /// Ask the computer for an answer on the path in use.
  Ping,
  Probe(SocketAddr),
  /// The address's socket may belong to a network that is gone.
  Reopen(SocketAddr),
  /// The connection goes here now; the path it was on is probed like the others.
  Move(SocketAddr),
}

struct Standby {
  path: Path,
  probed: Option<Instant>,
  waiting: bool,
  answered: Option<Instant>,
  in_a_row: u32,
  /// When the answers in a row began.
  since: Option<Instant>,
  missed: u32,
}

impl Standby {
  fn new(path: Path) -> Self {
    Self {
      path,
      probed: None,
      waiting: false,
      answered: None,
      in_a_row: 0,
      since: None,
      missed: 0,
    }
  }

  fn verified(&self, now: Instant) -> bool {
    self
      .answered
      .is_some_and(|at| now.duration_since(at) < VERIFIED)
  }
}

pub struct PathPolicy {
  active: Path,
  heard: Instant,
  pinged: Instant,
  /// When the computer was first asked to answer since it was last heard.
  asked: Option<Instant>,
  /// When sound last arrived.
  played: Instant,
  unreachable: bool,
  standbys: Vec<Standby>,
  /// When the connection last moved to USB by choice.
  upgraded: Option<Instant>,
  failed_soon: u32,
  upgrade_after: Instant,
}

impl PathPolicy {
  pub fn new(active: Path, now: Instant) -> Self {
    Self {
      active,
      heard: now,
      pinged: now,
      asked: None,
      played: now,
      unreachable: false,
      standbys: Vec::new(),
      upgraded: None,
      failed_soon: 0,
      upgrade_after: now,
    }
  }

  /// A new connection on `active`. How USB has behaved is remembered.
  pub fn connected(&mut self, active: Path, now: Instant) {
    self.active = active;
    self.heard = now;
    self.asked = None;
    self.played = now;
    self.unreachable = false;
    self.standbys.clear();
  }

  pub fn active(&self) -> Path {
    self.active
  }

  /// The computer has said which of its addresses the one in use is.
  pub fn set_usb(&mut self, usb: bool) {
    self.active.usb = usb;
  }

  /// The other addresses there are now. What is known of those that stay is kept.
  pub fn set_standbys(&mut self, paths: &[Path]) {
    let mut known = std::mem::take(&mut self.standbys);
    self.standbys = paths
      .iter()
      .map(
        |&path| match known.iter().position(|s| s.path.server == path.server) {
          Some(at) => Standby {
            path,
            ..known.swap_remove(at)
          },
          None => Standby::new(path),
        },
      )
      .collect();
  }

  /// The socket to `server` is another one now, or could not be opened: what answered on the old
  /// one says nothing about it.
  pub fn unverified(&mut self, server: SocketAddr) {
    if let Some(standby) = self.standbys.iter_mut().find(|s| s.path.server == server) {
      standby.answered = None;
      standby.in_a_row = 0;
    }
  }

  /// Whether the socket to `server` leaves by another of the phone's addresses.
  pub fn set_separate(&mut self, server: SocketAddr, separate: bool) {
    if let Some(standby) = self.standbys.iter_mut().find(|s| s.path.server == server) {
      standby.path.separate = separate;
    }
  }

  /// Sound arrived.
  pub fn played(&mut self, now: Instant) {
    self.played = now;
  }

  /// The computer was heard on the path in use.
  pub fn heard(&mut self, now: Instant) {
    self.heard = now;
    self.asked = None;
    self.unreachable = false;
  }

  /// Nothing can be sent on the path in use.
  pub fn unreachable(&mut self) {
    self.unreachable = true;
  }

  /// The computer answered a probe.
  pub fn answered(&mut self, server: SocketAddr, now: Instant) {
    if let Some(standby) = self.standbys.iter_mut().find(|s| s.path.server == server) {
      if standby.waiting {
        if standby.in_a_row == 0 {
          standby.since = Some(now);
        }
        standby.in_a_row += 1;
        standby.waiting = false;
      }
      standby.missed = 0;
      standby.answered = Some(now);
    }
  }

  /// The path in use failed, whether or not there was another to move to.
  pub fn failed(&mut self, now: Instant) {
    if !self.active.usb {
      return;
    }
    let soon = self
      .upgraded
      .take()
      .is_some_and(|at| now.duration_since(at) < SOON);
    self.failed_soon = if soon { self.failed_soon + 1 } else { 0 };
    let doubled = AGAIN * (1 << self.failed_soon.saturating_sub(1).min(4));
    self.upgrade_after = now + doubled.min(AGAIN_MOST);
  }

  /// What is due now.
  pub fn tick(&mut self, now: Instant, steps: &mut Vec<Step>) {
    steps.clear();
    let idle = now.duration_since(self.played) >= IDLE;
    let (limit, every) = if idle {
      (IDLE_SILENCE, IDLE_PING)
    } else if self.active.usb {
      (USB_SILENCE, QUIET_PING)
    } else {
      (SILENCE, QUIET_PING)
    };
    let quiet = now.duration_since(self.heard);
    let dead = quiet >= limit
      && self
        .asked
        .is_some_and(|at| now.duration_since(at) >= PATIENCE);
    // Another of the phone's networks before another address on the same one, then USB, then the
    // paired address; among equals the first, as they are in the order they are tried in.
    let best = self
      .standbys
      .iter()
      .filter(|s| s.verified(now))
      .min_by_key(|s| (!s.path.separate, !s.path.usb, !s.path.paired))
      .map(|s| s.path.server);
    if let Some(server) = best.filter(|_| self.unreachable || dead) {
      self.failed(now);
      self.take(server, now);
      steps.push(Step::Move(server));
    } else if best.is_some() && quiet >= limit * 2 / 5 && now.duration_since(self.pinged) >= every {
      self.pinged = now;
      self.asked.get_or_insert(now);
      steps.push(Step::Ping);
    } else if let Some((server, usb)) = self.chosen(now).filter(|_| quiet < limit) {
      if usb {
        self.upgraded = Some(now);
      }
      self.take(server, now);
      steps.push(Step::Move(server));
    }
    self.unreachable = false;
    self.probe(now, steps);
  }

  /// A better address to move to while the path in use works, and whether it is USB.
  fn chosen(&self, now: Instant) -> Option<(SocketAddr, bool)> {
    if self.active.usb {
      return None;
    }
    let usb = self
      .standbys
      .iter()
      .find(|s| s.path.usb && s.in_a_row >= STEADY && s.verified(now))
      .filter(|_| now >= self.upgrade_after);
    let paired = self.standbys.iter().find(|s| {
      !self.active.paired
        && s.path.paired
        && s.in_a_row > 0
        && s.since.is_some_and(|at| now.duration_since(at) >= RETURN)
        && s.verified(now)
    });
    usb.or(paired).map(|s| (s.path.server, s.path.usb))
  }

  fn probe(&mut self, now: Instant, steps: &mut Vec<Step>) {
    let on_usb = self.active.usb;
    for standby in &mut self.standbys {
      let every = if !on_usb && standby.path.usb && standby.in_a_row > 0 {
        USB_PROBE
      } else {
        PROBE
      };
      if standby
        .probed
        .is_some_and(|at| now.duration_since(at) < every)
      {
        continue;
      }
      if standby.waiting {
        standby.in_a_row = 0;
        standby.missed += 1;
        if standby.missed >= MISSED {
          standby.missed = 0;
          standby.answered = None;
          steps.push(Step::Reopen(standby.path.server));
        }
      }
      standby.probed = Some(now);
      standby.waiting = true;
      steps.push(Step::Probe(standby.path.server));
    }
  }

  /// Puts the standby at `server` in use, and the path in use among the standbys.
  fn take(&mut self, server: SocketAddr, now: Instant) {
    if let Some(standby) = self.standbys.iter_mut().find(|s| s.path.server == server) {
      let left = std::mem::replace(&mut self.active, standby.path);
      *standby = Standby::new(left);
      self.heard = now;
      self.asked = None;
    }
  }
}
