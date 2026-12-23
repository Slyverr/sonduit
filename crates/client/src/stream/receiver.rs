//! The thread that keeps the connection and receives the computer's sound.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::os::fd::AsRawFd;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use sonduit_dsp::ring::Producer;
use sonduit_link::crypto::session::{FRAME_ACCEPT, Hello, Pairing, ReplayWindow};
use sonduit_link::protocol::addresses::decode_addresses;
use sonduit_link::protocol::media::decode_state;
use sonduit_link::protocol::packet::{self, Direction, parse_audio};
use sonduit_link::protocol::wire::PING_INTERVAL_MS;
use sonduit_link::quality::fec::FecPolicy;
use sonduit_link::quality::reorder::ReorderQueue;
use sonduit_link::socket;
use sonduit_tune::AutoTuner;

use crate::host::Route;
use crate::stream::monitor::Monitor;
use crate::stream::path::{Path, PathPolicy, Step};
use crate::stream::priority;
use crate::stream::shared::{Connection, FIRST_TARGET, Shared, Stats};

/// Without a packet from the host for this long, the phone connects again.
const HOST_SILENCE: Duration = Duration::from_millis(1500);
const HELLO_RESEND: Duration = Duration::from_millis(200);
/// How long one attempt, with its keys and socket, is tried before a fresh one.
const HELLO_LIFETIME: Duration = Duration::from_secs(3);
/// The same, when there are other addresses to move on to.
const ADDRESS_TRY: Duration = Duration::from_millis(600);
const KEEPALIVE: Duration = Duration::from_secs(2);
/// The longest a read blocks.
const WAKE: Duration = Duration::from_millis(50);
/// How often the thread wakes without traffic, which bounds how late a dead path is noticed and
/// how long a disconnect takes.
const TICK: Duration = Duration::from_millis(20);
/// The keepalives that tell the host of a new path, this far apart, in case one is lost.
const ANNOUNCE: u32 = 3;
const ANNOUNCE_EVERY: Duration = Duration::from_millis(20);
/// How long after a move packets are held for ones still on the old path, and how many.
const SETTLING: Duration = Duration::from_millis(60);
const SETTLING_DEPTH: usize = 16;
/// Out-of-date packets in a row after which the host is taken to have started counting again.
const RESTARTED: u8 = 10;

/// A socket for talking to `server`.
pub(crate) fn open(server: SocketAddr) -> io::Result<Arc<UdpSocket>> {
  let any: SocketAddr = match server {
    SocketAddr::V4(_) => (Ipv4Addr::UNSPECIFIED, 0).into(),
    SocketAddr::V6(_) => (Ipv6Addr::UNSPECIFIED, 0).into(),
  };
  let sock = UdpSocket::bind(any)?;
  sock.connect(server)?;
  socket::tune(&sock);
  sock.set_read_timeout(Some(WAKE))?;
  Ok(Arc::new(sock))
}

/// A socket to nowhere, for a link that has no address it can reach yet: sending on it fails.
pub(crate) fn unconnected() -> io::Result<Arc<UdpSocket>> {
  let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
  sock.set_read_timeout(Some(WAKE))?;
  Ok(Arc::new(sock))
}

/// A socket to the first of `servers` there is a way to, looking from `from` on and around, with
/// its position. A network that is gone has no way to its addresses.
pub(crate) fn open_from(
  servers: &[SocketAddr],
  from: usize,
) -> io::Result<(usize, Arc<UdpSocket>)> {
  let mut failed = io::Error::from(io::ErrorKind::AddrNotAvailable);
  for at in (0..servers.len()).map(|step| (from + step) % servers.len()) {
    match open(servers[at]) {
      Ok(socket) => return Ok((at, socket)),
      Err(e) => failed = e,
    }
  }
  Err(failed)
}

/// The connection attempt in progress.
struct Attempt {
  hello: Hello,
  made: Instant,
  sent: Option<Instant>,
}

impl Attempt {
  fn new(pairing: &Pairing) -> Self {
    Self {
      hello: pairing.hello(),
      made: Instant::now(),
      sent: None,
    }
  }
}

/// The handshake of the current connection. Sent again from elsewhere, the host answers with the
/// same bytes as long as it has the session, and changes nothing.
struct Probe {
  hello: Hello,
  accept: Vec<u8>,
}

/// A speaker packet held for an older one: its number, its audio and the copy of the one before.
type Held = (u32, Vec<u8>, Vec<u8>);

pub(crate) struct Receiver {
  route: Route,
  /// Which of the route's candidates the socket was opened to.
  at: usize,
  /// Where the answer to looking the paired name up arrives.
  looked_up: Option<mpsc::Receiver<SocketAddr>>,
  socket: Arc<UdpSocket>,
  /// A socket to each other address, for probing and for what is still on its way.
  standbys: Vec<(SocketAddr, Arc<UdpSocket>)>,
  probe: Option<Probe>,
  paths: PathPolicy,
  steps: Vec<Step>,
  /// Since when the host is being told of a new path, and how many times it has been.
  announcing: Option<(Instant, u32)>,
  /// The packets held since a move, and until when.
  settling: Option<(ReorderQueue<Held>, Instant)>,
  pairing: Pairing,
  speaker: Producer,
  shared: Arc<Shared>,
  attempt: Attempt,
  connection: Option<Arc<Connection>>,
  audio_window: ReplayWindow,
  control_window: ReplayWindow,
  /// The newest speaker packet and how many older ones have arrived since.
  newest: Option<(u32, u8)>,
  heard: Instant,
  kept_alive: Instant,
  pinged: Instant,
  monitor: Monitor,
  tuner: AutoTuner,
  redundancy: FecPolicy,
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
      standbys: Vec::new(),
      probe: None,
      paths: PathPolicy::new(path, now),
      steps: Vec::new(),
      announcing: None,
      settling: None,
      route,
      at,
      looked_up: None,
      socket,
      attempt: Attempt::new(&pairing),
      pairing,
      speaker,
      shared,
      connection: None,
      audio_window: ReplayWindow::default(),
      control_window: ReplayWindow::default(),
      newest: None,
      heard: now,
      kept_alive: now,
      pinged: now,
      monitor: Monitor::new(),
      tuner: AutoTuner::new(now),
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
        self.settling = None;
        self.reconnect();
      }
      self.keep_alive();
      self.listen(&mut buf);
      // After reading, so that packets waiting to be read are not taken for silence.
      if self.probe.is_some() && !self.shared.dismissed.load(Ordering::Relaxed) {
        self.steer();
      }
      self.release(false);
    }
  }

  /// Waits a moment for something to arrive on any path and takes it in.
  fn listen(&mut self, buf: &mut [u8]) {
    let sockets: Vec<_> = std::iter::once(&self.socket)
      .chain(self.standbys.iter().map(|(_, socket)| socket))
      .map(Arc::clone)
      .collect();
    let servers: Vec<_> = self.standbys.iter().map(|&(server, _)| server).collect();
    let fds: Vec<_> = sockets.iter().map(|socket| socket.as_raw_fd()).collect();
    let mut ready = Vec::new();
    socket::wait(&fds, TICK, &mut ready);
    for at in ready {
      // An error, such as nothing listening yet: the next turn tries again.
      if let Ok(len) = sockets[at].recv(buf) {
        let standby = at.checked_sub(1).map(|at| servers[at]);
        self.receive(&mut buf[..len], standby);
      }
    }
  }

  /// Does what the path policy finds due.
  fn steer(&mut self) {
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
    self.tuner.interrupted(Instant::now(), floor);
    let target = self.tuner.target();
    self.shared.target.store(target, Ordering::Relaxed);
    self.release(true);
    let mut held = match self.newest {
      Some((newest, _)) => ReorderQueue::starting_at(newest.wrapping_add(1)),
      None => ReorderQueue::new(),
    };
    held.set_depth(SETTLING_DEPTH, |_| {});
    self.settling = Some((held, Instant::now() + SETTLING));
    self.watch_others();
  }

  /// Keeps a socket to every address but the one in use.
  fn watch_others(&mut self) {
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

  fn over_usb(&self, server: SocketAddr) -> bool {
    self
      .route
      .learned
      .iter()
      .any(|address| address.usb && IpAddr::V4(address.ip) == server.ip())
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

  fn keepalive(&mut self) {
    let Some(connection) = self.connection.clone() else {
      return;
    };
    // The second byte asks for each speaker packet to carry the one before.
    connection
      .session
      .seal_ctrl(&[packet::KEEPALIVE, 1], &mut self.wire);
    self.send(&connection);
    self.kept_alive = Instant::now();
  }

  /// Sends the next of the keepalives that follow a move, each sealed anew, then a ping.
  fn announce(&mut self) {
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

  fn ping(&mut self) {
    let Some(connection) = self.connection.clone() else {
      return;
    };
    let adaptive = self.shared.target.load(Ordering::Relaxed);
    let report = self.monitor.report(
      self.shared.buffered.load(Ordering::Relaxed),
      self.shared.profile().speaker_buffer(adaptive).0,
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

  /// Looks the paired name up aside, so the addresses already known are not kept waiting.
  fn look_up(&mut self) {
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
  fn try_from(&mut self, from: usize) {
    // A new socket too: the old one keeps the address of the network it was opened on.
    if let Ok((at, socket)) = open_from(&self.route.candidates(), from) {
      (self.at, self.socket) = (at, socket);
    }
    self.attempt = Attempt::new(&self.pairing);
  }

  fn reconnect(&mut self) {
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

  /// Sends what the host expects at regular intervals.
  fn keep_alive(&mut self) {
    if self.connection.is_none() {
      return;
    }
    self.announce();
    if self.kept_alive.elapsed() >= KEEPALIVE {
      self.keepalive();
    }
    if self.pinged.elapsed() >= Duration::from_millis(PING_INTERVAL_MS) {
      self.ping();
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
      if opened.plain.first() == Some(&packet::DISCONNECT) {
        self.shared.dismiss();
      } else if let Some(addresses) = decode_addresses(opened.plain) {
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
      } else if let Some(media) = decode_state(opened.plain) {
        self.shared.set_media(Some(media));
      } else if let Some((now_us, lost)) = self.monitor.on_pong(opened.plain) {
        let redundant = self.redundancy.update(now_us, lost);
        self.shared.redundant.store(redundant, Ordering::Relaxed);
      }
    } else if let Some(audio) = parse_audio(opened.plain)
      && audio.direction == Direction::Speaker
    {
      self.paths.played(self.heard);
      self.arrived(audio.seq, audio.pcm, audio.previous);
    }
  }

  /// An `ACCEPT` on a standby: the same one as before vouches for the address, and another one
  /// means the host no longer has this session.
  fn answered(&mut self, server: SocketAddr, frame: &[u8]) {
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

  /// A speaker packet, held back first if an older one may still be on the path just left.
  fn arrived(&mut self, seq: u32, pcm: &[u8], previous: &[u8]) {
    let Some((held, _)) = &mut self.settling else {
      self.play(seq, pcm, previous);
      return;
    };
    let mut ordered = Vec::new();
    let before = seq.wrapping_sub(1);
    if !previous.is_empty() && held.needs_seq(before) {
      let copy = (before, previous.to_vec(), Vec::new());
      held.push(before, copy, |packet| ordered.push(packet));
    }
    let packet = (seq, pcm.to_vec(), previous.to_vec());
    held.push(seq, packet, |packet| ordered.push(packet));
    for (seq, pcm, previous) in ordered {
      self.play(seq, &pcm, &previous);
    }
  }

  /// Plays what was held once the time for it is over, or at once.
  fn release(&mut self, now: bool) {
    if !self
      .settling
      .as_ref()
      .is_some_and(|(_, until)| now || Instant::now() >= *until)
    {
      return;
    }
    if let Some((mut held, _)) = self.settling.take() {
      let mut ordered = Vec::new();
      held.flush(|packet| ordered.push(packet));
      for (seq, pcm, previous) in ordered {
        self.play(seq, &pcm, &previous);
      }
    }
  }

  fn accept(&mut self, frame: &[u8]) {
    let Some(session) = self.pairing.finish(&self.attempt.hello, frame) else {
      return;
    };
    // The first frame under the new keys, which makes the host switch to them.
    session.seal_ctrl(&[packet::KEEPALIVE, 1], &mut self.wire);
    let _ = self.socket.send(&self.wire);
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
    self.settling = None;
    self.audio_window = ReplayWindow::default();
    self.control_window = ReplayWindow::default();
    self.newest = None;
    (self.heard, self.kept_alive) = (Instant::now(), Instant::now());
    self.shared.connected.store(true, Ordering::Relaxed);
  }

  /// Queues one speaker packet, and the one before it if that was lost.
  fn play(&mut self, seq: u32, pcm: &[u8], previous: &[u8]) {
    self.monitor.on_packet(seq, pcm.len() / 2);
    let mut lost_one = false;
    if let Some((newest, late)) = self.newest {
      let ahead = seq.wrapping_sub(newest);
      if ahead == 0 || ahead >= 1 << 31 {
        if late + 1 < RESTARTED {
          self.newest = Some((newest, late + 1));
          return;
        }
      } else {
        lost_one = ahead == 2;
      }
    }
    self.newest = Some((seq, 0));

    let target = self.tuner.on_packet(
      Instant::now(),
      pcm.len() / 2,
      self.shared.underruns.load(Ordering::Relaxed),
    );
    self.shared.target.store(target, Ordering::Relaxed);
    if lost_one && !previous.is_empty() {
      self.monitor.down.on_recovered(seq.wrapping_sub(1));
      self.queue(previous);
    }
    self.queue(pcm);
  }

  fn queue(&mut self, pcm: &[u8]) {
    let samples = pcm.as_chunks::<2>().0;
    self
      .speaker
      .push(samples.iter().map(|&s| i16::from_le_bytes(s)));
  }
}
