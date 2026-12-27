//! The thread that keeps the connection and receives the computer's sound.
//!
//! - [`sockets`]: opening them to the host's addresses.
//! - [`handshake`]: finding the host and agreeing on keys.
//! - [`paths`]: watching its other addresses and moving between them.
//! - [`upkeep`]: keepalives and pings.
//! - [`incoming`]: the sound itself, up to the speaker's queue.

mod handshake;
mod incoming;
mod paths;
mod sockets;
mod upkeep;

use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use sonduit_dsp::ring::Producer;
use sonduit_link::crypto::session::{FRAME_ACCEPT, Pairing, ReplayWindow};
use sonduit_link::protocol::addresses::decode_addresses;
use sonduit_link::protocol::media::decode_state;
use sonduit_link::protocol::packet::{self, Direction, parse_audio};
use sonduit_link::protocol::picture::decode_picture;
use sonduit_link::quality::fec::FecPolicy;
use sonduit_link::socket;
use sonduit_tune::Profile;

use self::handshake::{Attempt, Probe};
use self::incoming::Incoming;
pub(crate) use self::sockets::{open, open_from, unconnected};
use crate::host::Route;
use crate::stream::monitor::Monitor;
use crate::stream::path::{Path, PathPolicy, Step};
use crate::stream::priority;
use crate::stream::shared::{Connection, Shared};

/// Without a packet from the host for this long, the phone connects again.
const HOST_SILENCE: Duration = Duration::from_millis(1500);
/// How often the thread wakes without traffic, which bounds how late a dead path is noticed and
/// how long a disconnect takes.
const TICK: Duration = Duration::from_millis(20);

pub(crate) struct Receiver {
  shared: Arc<Shared>,
  pairing: Pairing,

  // Where the host is.
  route: Route,
  /// Which of the route's candidates the socket was opened to.
  at: usize,
  /// Where the answer to looking the paired name up arrives.
  looked_up: Option<mpsc::Receiver<SocketAddr>>,

  // The connection.
  socket: Arc<UdpSocket>,
  attempt: Attempt,
  connection: Option<Arc<Connection>>,
  audio_window: ReplayWindow,
  control_window: ReplayWindow,
  heard: Instant,

  // Its other paths.
  /// A socket to each other address, for probing and for what is still on its way.
  standbys: Vec<(SocketAddr, Arc<UdpSocket>)>,
  probe: Option<Probe>,
  paths: PathPolicy,
  steps: Vec<Step>,
  /// Since when the host is being told of a new path, and how many times it has been.
  announcing: Option<(Instant, u32)>,

  // How it is doing.
  kept_alive: Instant,
  /// The profile the host was last told of.
  told: Profile,
  pinged: Instant,
  monitor: Monitor,
  redundancy: FecPolicy,

  incoming: Incoming,

  // Reused buffers.
  control: Vec<u8>,
  wire: Vec<u8>,
}

impl Receiver {
  pub fn new(
    route: Route,
    at: usize,
    socket: Arc<UdpSocket>,
    pairing: Pairing,
    speaker: Producer,
    shared: Arc<Shared>,
  ) -> Self {
    let now = Instant::now();
    let server = socket
      .peer_addr()
      .unwrap_or_else(|_| (Ipv4Addr::UNSPECIFIED, 0).into());
    let path = Path {
      server,
      usb: false,
      paired: false,
      separate: false,
    };

    Self {
      incoming: Incoming::new(speaker, Arc::clone(&shared)),
      attempt: Attempt::new(&pairing),
      shared,
      pairing,

      route,
      at,
      looked_up: None,

      socket,
      connection: None,
      audio_window: ReplayWindow::default(),
      control_window: ReplayWindow::default(),
      heard: now,

      standbys: Vec::new(),
      probe: None,
      paths: PathPolicy::new(path, now),
      steps: Vec::new(),
      announcing: None,

      kept_alive: now,
      told: Profile::default(),
      pinged: now,
      monitor: Monitor::new(),
      redundancy: FecPolicy::default(),

      control: Vec::new(),
      wire: Vec::new(),
    }
  }

  pub fn run(mut self) {
    priority::raise();
    self.look_up();

    let mut buf = [0; 4096];
    while self.shared.running.load(Ordering::Acquire)
      && !self.shared.dismissed.load(Ordering::Relaxed)
    {
      let silent = self.connection.is_none() || self.heard.elapsed() >= HOST_SILENCE;
      let lost = self.shared.connected.swap(!silent, Ordering::Relaxed) && silent;

      // A link that dropped is looked for again from the best address down.
      if lost {
        self.paths.failed(Instant::now());
        // The name may answer differently on the network there is now.
        self.look_up();
        if self.route.candidates().len() > 1 {
          self.try_from(0);
        }
      }

      if let Some(server) = self
        .looked_up
        .as_ref()
        .and_then(|found| found.try_recv().ok())
      {
        self.route.paired = Some(server);
        if !silent {
          self.watch_others();
        }
      }

      if silent {
        self.standbys.clear();
        self.probe = None;
        self.announcing = None;
        self.incoming.forget_held();
        self.reconnect();
      }

      self.keep_alive();
      self.listen(&mut buf);

      // After reading, so that packets waiting to be read are not taken for silence.
      if self.probe.is_some() && !self.shared.dismissed.load(Ordering::Relaxed) {
        self.steer();
      }

      self.incoming.release(false, &mut self.monitor);
    }
  }

  /// Waits a moment for something to arrive on any path and takes it in.
  fn listen(&mut self, buf: &mut [u8]) {
    let sockets: Vec<_> = std::iter::once(&self.socket)
      .chain(self.standbys.iter().map(|(_, socket)| socket))
      .map(Arc::clone)
      .collect();
    let servers: Vec<_> = self.standbys.iter().map(|&(server, _)| server).collect();
    let waited: Vec<_> = sockets.iter().map(AsRef::as_ref).collect();

    let mut ready = Vec::new();
    socket::wait(&waited, TICK, &mut ready);

    for at in ready {
      // An error, such as nothing listening yet: the next turn tries again.
      if let Ok(len) = sockets[at].recv(buf) {
        let standby = at.checked_sub(1).map(|at| servers[at]);
        self.receive(&mut buf[..len], standby);
      }
    }
  }

  /// Takes in a frame from the path in use, or from the standby at `standby`.
  fn receive(&mut self, frame: &mut [u8], standby: Option<SocketAddr>) {
    if frame.first() == Some(&FRAME_ACCEPT) {
      match standby {
        Some(server) => self.answered(server, frame),
        None => self.accept(frame),
      }
      return;
    }

    let Some(connection) = self.connection.clone() else {
      return;
    };
    let Some(opened) = connection.session.open_in_place(frame) else {
      return;
    };

    let window = if opened.control {
      &mut self.control_window
    } else {
      &mut self.audio_window
    };
    if !window.accept(opened.seq) {
      return;
    }

    self.heard = Instant::now();
    if standby.is_none() {
      self.paths.heard(self.heard);
    }

    if opened.control {
      self.controlled(opened.plain);
    } else if let Some(audio) = parse_audio(opened.plain)
      && audio.direction == Direction::Speaker
    {
      self.paths.played(self.heard);
      self
        .incoming
        .arrived(audio.seq, audio.pcm, audio.previous, &mut self.monitor);
    }
  }

  /// Takes in what the host says besides sound.
  fn controlled(&mut self, plain: &[u8]) {
    if plain.first() == Some(&packet::DISCONNECT) {
      self.shared.dismiss();
    } else if let Some(addresses) = decode_addresses(plain) {
      self.learned(addresses);
    } else if let Some(reference) = decode_picture(plain) {
      self.shared.set_picture(reference);
    } else if let Some(media) = decode_state(plain) {
      self.shared.set_media(Some(media));
    } else if let Some((now_us, lost)) = self.monitor.on_pong(plain) {
      let redundant = self.redundancy.update(now_us, lost);
      self.shared.redundant.store(redundant, Ordering::Relaxed);
    }
  }
}
