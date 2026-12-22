//! The thread that keeps the connection and receives the computer's sound.

use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use sonduit_dsp::ring::Producer;
use sonduit_link::crypto::session::{FRAME_ACCEPT, Hello, Pairing, ReplayWindow};
use sonduit_link::protocol::media::decode_state;
use sonduit_link::protocol::packet::{self, Direction, parse_audio};
use sonduit_link::protocol::wire::PING_INTERVAL_MS;
use sonduit_link::quality::fec::FecPolicy;
use sonduit_link::socket;
use sonduit_tune::AutoTuner;

use crate::stream::monitor::Monitor;
use crate::stream::priority;
use crate::stream::shared::{Connection, Shared, Stats};

/// Without a packet from the host for this long, the phone connects again.
const HOST_SILENCE: Duration = Duration::from_millis(1500);
const HELLO_RESEND: Duration = Duration::from_millis(200);
/// How long one attempt, with its keys and socket, is tried before a fresh one.
const HELLO_LIFETIME: Duration = Duration::from_secs(3);
const KEEPALIVE: Duration = Duration::from_secs(2);
/// How often the thread wakes without traffic, which bounds how long a disconnect takes.
const WAKE: Duration = Duration::from_millis(50);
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

pub(crate) struct Receiver {
  server: SocketAddr,
  socket: Arc<UdpSocket>,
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
    server: SocketAddr,
    socket: Arc<UdpSocket>,
    pairing: Pairing,
    speaker: Producer,
    shared: Arc<Shared>,
  ) -> Self {
    let now = Instant::now();
    Self {
      server,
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
    let mut buf = [0; 4096];
    while self.shared.running.load(Ordering::Acquire)
      && !self.shared.dismissed.load(Ordering::Relaxed)
    {
      let silent = self.connection.is_none() || self.heard.elapsed() >= HOST_SILENCE;
      self.shared.connected.store(!silent, Ordering::Relaxed);
      if silent {
        self.reconnect();
      }
      self.keep_alive();
      // A timeout, or an error such as nothing listening yet: the next turn tries again.
      if let Ok(len) = self.socket.recv(&mut buf) {
        self.receive(&mut buf[..len]);
      }
    }
  }

  fn reconnect(&mut self) {
    if self.attempt.made.elapsed() >= HELLO_LIFETIME {
      // A new socket too: the old one keeps the address of the network it was opened on.
      if let Ok(socket) = open(self.server) {
        self.socket = socket;
      }
      self.attempt = Attempt::new(&self.pairing);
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
    let Some(connection) = &self.connection else {
      return;
    };
    if self.kept_alive.elapsed() >= KEEPALIVE {
      // The second byte asks for each speaker packet to carry the one before.
      connection
        .session
        .seal_ctrl(&[packet::KEEPALIVE, 1], &mut self.wire);
      let _ = connection.socket.send(&self.wire);
      self.kept_alive = Instant::now();
    }
    if self.pinged.elapsed() >= Duration::from_millis(PING_INTERVAL_MS) {
      let adaptive = self.shared.target.load(Ordering::Relaxed);
      let report = self.monitor.report(
        self.shared.buffered.load(Ordering::Relaxed),
        self.shared.profile().speaker_buffer(adaptive).0,
        self.shared.underruns.load(Ordering::Relaxed),
        self.shared.output_delay.load(Ordering::Relaxed),
      );
      self.monitor.ping(report, &mut self.control);
      connection.session.seal_ctrl(&self.control, &mut self.wire);
      let _ = connection.socket.send(&self.wire);
      self.shared.measured(Stats {
        connected: true,
        rtt_us: self.monitor.rtt.srtt_us(),
        down: report,
        up: self.monitor.up,
        ..Stats::default()
      });
      self.pinged = Instant::now();
    }
  }

  fn receive(&mut self, frame: &mut [u8]) {
    if frame.first() == Some(&FRAME_ACCEPT) {
      self.accept(frame);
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
    if opened.control {
      if opened.plain.first() == Some(&packet::DISCONNECT) {
        self.shared.dismiss();
      } else if let Some(media) = decode_state(opened.plain) {
        self.shared.set_media(Some(media));
      } else if let Some((now_us, lost)) = self.monitor.on_pong(opened.plain) {
        let redundant = self.redundancy.update(now_us, lost);
        self.shared.redundant.store(redundant, Ordering::Relaxed);
      }
    } else if let Some(audio) = parse_audio(opened.plain)
      && audio.direction == Direction::Speaker
    {
      self.play(audio.seq, audio.pcm, audio.previous);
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
      session,
      socket: Arc::clone(&self.socket),
    });
    self.shared.connect(Arc::clone(&connection));
    self.connection = Some(connection);
    self.attempt = Attempt::new(&self.pairing);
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
