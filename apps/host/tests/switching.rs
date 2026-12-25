//! The connection moving between the computer's addresses without a new session. Relays on two
//! more loopback addresses stand in for the two links, each with its own delay and a cable to pull.

mod common;

use std::collections::{HashMap, HashSet, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use bytes::Bytes;
use common::{Host, host, host_announcing};
use sonduit::addresses::Interface;
use sonduit_client::{Client, HostAddress, Microphone, Route, Speaker};
use sonduit_link::crypto::session::{FRAME_ACCEPT, FRAME_AUDIO, FRAME_CTRL, Session};
use sonduit_link::protocol::packet;

const PACKET: usize = 240;
const EVERY: Duration = Duration::from_millis(5);
const USB: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);
const WIFI: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 3);
/// The longest silence allowed when the link in use is pulled.
const GAP: Duration = Duration::from_millis(300);

/// One link to the computer.
struct Relay {
  cut: Arc<AtomicBool>,
  delay_us: Arc<AtomicU64>,
  /// The sessions seen in data frames.
  sessions: Arc<Mutex<HashSet<[u8; 8]>>>,
  stop: Arc<AtomicBool>,
}

impl Relay {
  fn start(front: UdpSocket, host: SocketAddr) -> Self {
    let cut = Arc::new(AtomicBool::new(false));
    let delay_us = Arc::new(AtomicU64::new(0));
    let sessions = Arc::new(Mutex::new(HashSet::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let relay = Self {
      cut: Arc::clone(&cut),
      delay_us: Arc::clone(&delay_us),
      sessions: Arc::clone(&sessions),
      stop: Arc::clone(&stop),
    };
    front.set_nonblocking(true).unwrap();
    thread::spawn(move || {
      let mut upstream: HashMap<SocketAddr, UdpSocket> = HashMap::new();
      // Due, from or to which phone address, towards the host, bytes.
      let mut waiting: VecDeque<(Instant, SocketAddr, bool, Vec<u8>)> = VecDeque::new();
      let mut buf = [0; 4096];
      while !stop.load(Ordering::Relaxed) {
        let delay = Duration::from_micros(delay_us.load(Ordering::Relaxed));
        let lost = cut.load(Ordering::Relaxed);
        while let Ok((len, phone)) = front.recv_from(&mut buf) {
          upstream.entry(phone).or_insert_with(|| {
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            socket.connect(host).unwrap();
            socket.set_nonblocking(true).unwrap();
            socket
          });
          if len > 9 && matches!(buf[0], FRAME_AUDIO | FRAME_CTRL) {
            sessions
              .lock()
              .unwrap()
              .insert(buf[1..9].try_into().unwrap());
          }
          if !lost {
            waiting.push_back((Instant::now() + delay, phone, true, buf[..len].to_vec()));
          }
        }
        for (&phone, socket) in &upstream {
          while let Ok(len) = socket.recv(&mut buf) {
            if !lost {
              waiting.push_back((Instant::now() + delay, phone, false, buf[..len].to_vec()));
            }
          }
        }
        while waiting.front().is_some_and(|w| w.0 <= Instant::now()) {
          let (_, phone, up, bytes) = waiting.pop_front().unwrap();
          if cut.load(Ordering::Relaxed) {
            continue;
          }
          let _ = if up {
            upstream[&phone].send(&bytes)
          } else {
            front.send_to(&bytes, phone)
          };
        }
        thread::sleep(Duration::from_micros(200));
      }
    });
    relay
  }

  fn cut(&self, cut: bool) {
    self.cut.store(cut, Ordering::Relaxed);
  }

  fn delay(&self, delay: Duration) {
    self
      .delay_us
      .store(delay.as_micros() as u64, Ordering::Relaxed);
  }
}

impl Drop for Relay {
  fn drop(&mut self) {
    self.stop.store(true, Ordering::Relaxed);
  }
}

/// Two relays on the same port, as two addresses of one computer.
fn relays(host: SocketAddr) -> (Relay, Relay, u16) {
  loop {
    let usb = UdpSocket::bind((USB, 0)).unwrap();
    let port = usb.local_addr().unwrap().port();
    if let Ok(wifi) = UdpSocket::bind((WIFI, port)) {
      return (Relay::start(usb, host), Relay::start(wifi, host), port);
    }
  }
}

/// A phone talking to the host through the two relays, with sound flowing both ways.
struct Call {
  host: Host,
  usb: Relay,
  wifi: Relay,
  client: Client,
  microphone: Microphone,
  speaker: Speaker,
  level: i16,
  /// The levels the virtual mic was given, and when.
  mic: Vec<(Instant, i16)>,
  /// When the speaker last played something newer than before, and the longest wait for it.
  newest: i16,
  newest_at: Instant,
  speaker_gap: Duration,
  /// The samples of the packets played: what covers a speaker that ran dry is left out, as it
  /// repeats earlier sound, fading.
  played: Vec<i16>,
  loudest_played: i16,
  dry: bool,
}

async fn call(primary_usb: bool, prepare: impl FnOnce(&Relay, &Relay)) -> Call {
  let interface = |ip: Ipv4Addr, usb| Interface {
    ip,
    prefix: 32,
    usb,
  };
  let host = host_announcing(vec![interface(USB, primary_usb), interface(WIFI, false)]).await;
  let (usb, wifi, port) = relays(host.addr);
  prepare(&usb, &wifi);
  let route = Route {
    paired: Some(SocketAddr::from((WIFI, port))),
    unresolved: None,
    port,
    learned: vec![
      HostAddress {
        ip: USB,
        usb: primary_usb,
      },
      HostAddress {
        ip: WIFI,
        usb: false,
      },
    ],
  };
  let (client, microphone, speaker) = Client::start_route(route, host.phone()).unwrap();
  Call {
    host,
    usb,
    wifi,
    client,
    microphone,
    speaker,
    level: 100,
    mic: Vec::new(),
    newest: 0,
    newest_at: Instant::now(),
    speaker_gap: Duration::ZERO,
    played: Vec::new(),
    loudest_played: 0,
    dry: false,
  }
}

impl Call {
  /// Sends a packet each way every 5 ms, each louder than the one before so it can be told apart.
  async fn talk(&mut self, long: Duration, mut meanwhile: impl FnMut(&mut Self)) {
    let mut every = tokio::time::interval(EVERY);
    let until = Instant::now() + long;
    while Instant::now() < until {
      every.tick().await;
      self.level += 10;
      let _ = self
        .host
        .speaker
        .send(Bytes::from(self.level.to_le_bytes().repeat(PACKET)));
      self.microphone.write(&[self.level; PACKET]);
      self.hear();
      meanwhile(self);
    }
  }

  fn hear(&mut self) {
    while let Ok((_, audio)) = self.host.mic.try_recv() {
      let level = i16::from_le_bytes([audio[0], audio[1]]);
      self.mic.push((Instant::now(), level));
    }
    let mut out = [0; PACKET];
    let [underruns, ..] = self.speaker.counts();
    self.speaker.read(&mut out);
    let ran_dry = self.speaker.counts()[0] != underruns;
    self.dry |= ran_dry;
    let before = self.loudest_played;
    for sample in out {
      if !self.dry || sample >= self.loudest_played {
        self.loudest_played = self.loudest_played.max(sample);
        self.played.push(sample);
      }
    }
    // Packets are louder each than the last, so a louder sample means they are playing again.
    if !ran_dry && self.loudest_played > before {
      self.dry = false;
    }
    let loudest = out.into_iter().max().unwrap_or(0);
    if loudest > self.newest {
      (self.newest, self.newest_at) = (loudest, Instant::now());
    }
    self.speaker_gap = self.speaker_gap.max(self.newest_at.elapsed());
  }

  /// Talks until the link is up and the other addresses have answered a probe.
  async fn settle(&mut self) {
    let started = Instant::now();
    while self.mic.is_empty() || self.newest == 0 {
      self.talk(Duration::from_millis(100), |_| {}).await;
      assert!(started.elapsed() < Duration::from_secs(8), "no sound");
    }
    self.talk(Duration::from_millis(1500), |_| {}).await;
  }

  fn on(&self) -> Option<IpAddr> {
    self.client.server()
  }

  fn sessions(&self) -> usize {
    let mut seen = self.usb.sessions.lock().unwrap().clone();
    seen.extend(self.wifi.sessions.lock().unwrap().iter());
    seen.len()
  }

  /// The longest wait for the next microphone packet since `from`.
  fn mic_gap(&self, from: Instant) -> Duration {
    self
      .mic
      .windows(2)
      .filter(|pair| pair[1].0 >= from)
      .map(|pair| pair[1].0 - pair[0].0)
      .max()
      .unwrap_or(Duration::MAX)
  }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pulled_cable_barely_interrupts() {
  let mut call = call(true, |usb, wifi| {
    usb.delay(Duration::from_millis(1));
    wifi.delay(Duration::from_millis(20));
  })
  .await;
  call.settle().await;
  assert_eq!(call.on(), Some(USB.into()));

  call.speaker_gap = Duration::ZERO;
  let pulled = Instant::now();
  call.usb.cut(true);
  call.talk(Duration::from_millis(1200), |_| {}).await;

  let (speaker, mic) = (call.speaker_gap, call.mic_gap(pulled));
  println!("pulled cable: speaker gap {speaker:?}, mic gap {mic:?}");
  assert_eq!(call.on(), Some(WIFI.into()));
  assert!(
    speaker < GAP && mic < GAP,
    "speaker {speaker:?}, mic {mic:?}"
  );
  assert_eq!(call.sessions(), 1, "the same session all along");
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_to_usb_keeps_every_packet_in_order() {
  let mut call = call(true, |usb, wifi| {
    usb.delay(Duration::from_millis(1));
    wifi.delay(Duration::from_millis(20));
    usb.cut(true);
  })
  .await;
  call.settle().await;
  assert_eq!(call.on(), Some(WIFI.into()));

  let heard = call.mic.len() - 1;
  let played = call.played.len();
  let before = call.client.stats().down;
  call.speaker_gap = Duration::ZERO;
  let plugged = Instant::now();
  let mut moved = None;
  call.usb.cut(false);
  call
    .talk(Duration::from_secs(5), |call| {
      if moved.is_none() && call.on() == Some(USB.into()) {
        moved = Some(plugged.elapsed());
      }
    })
    .await;

  let (speaker, mic) = (call.speaker_gap, call.mic_gap(plugged));
  println!("plugged in: moved after {moved:?}, speaker gap {speaker:?}, mic gap {mic:?}");
  assert!(moved.is_some(), "still on Wi-Fi");
  assert!(
    speaker < GAP && mic < GAP,
    "speaker {speaker:?}, mic {mic:?}"
  );
  for pair in call.mic[heard..].windows(2) {
    assert_eq!(
      pair[1].1,
      pair[0].1 + 10,
      "a mic packet lost or out of order"
    );
  }
  let out = &call.played[played..];
  if let Some(at) = out.windows(2).position(|pair| pair[1] < pair[0]) {
    panic!(
      "the speaker went back: {:?}",
      &out[at.saturating_sub(4)..at + 4]
    );
  }
  let after = call.client.stats().down;
  assert!(after.received > before.received + 500, "{after:?}");
  assert_eq!(
    (after.lost, after.recovered),
    (before.lost, before.recovered),
    "{after:?}"
  );
  assert_eq!(call.sessions(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_loose_cable_does_not_make_the_link_flap() {
  let mut call = call(true, |usb, _| usb.delay(Duration::from_millis(1))).await;
  call.settle().await;

  let mut moves = 0;
  let mut on = call.on();
  for second in 0..12 {
    call.usb.cut(second % 2 == 0);
    call
      .talk(Duration::from_secs(1), |call| {
        if call.on() != on {
          on = call.on();
          moves += 1;
        }
      })
      .await;
  }
  println!("loose cable: {moves} moves in 12 s");
  assert!((1..=5).contains(&moves), "{moves} moves");
  assert_eq!(call.sessions(), 1);
}

/// Nothing to hear either way: only pings and probes cross the links.
async fn stays_while_quiet(primary_usb: bool) {
  let mut call = call(primary_usb, |usb, wifi| {
    usb.delay(Duration::from_millis(1));
    wifi.delay(Duration::from_millis(20));
  })
  .await;
  call.settle().await;
  let on = call.on();
  let started = Instant::now();
  while started.elapsed() < Duration::from_secs(4) {
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(call.on(), on, "moved while quiet");
  }
  assert!(call.client.stats().connected);
  assert_eq!(call.sessions(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn paused_sound_is_not_a_dead_usb_link() {
  stays_while_quiet(true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn paused_sound_is_not_a_dead_wifi_link() {
  stays_while_quiet(false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_host_means_a_new_session() {
  let mut call = call(true, |_, _| {}).await;
  call.settle().await;

  call.host.restart().await;
  let restarted = Instant::now();
  call.mic.clear();
  while call.mic.len() < 50 {
    call.talk(Duration::from_millis(100), |_| {}).await;
    assert!(restarted.elapsed() < Duration::from_secs(8), "not back");
  }
  println!("host restart: back after {:?}", restarted.elapsed());
  assert_eq!(call.sessions(), 2, "a restarted host means a new session");
}

/// A phone made of bare sockets.
struct Bare {
  host: Host,
  session: Session,
  hello: Vec<u8>,
  accept: Vec<u8>,
  old: UdpSocket,
  other: UdpSocket,
}

fn socket(to: SocketAddr) -> UdpSocket {
  let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
  socket.connect(to).unwrap();
  socket
    .set_read_timeout(Some(Duration::from_millis(300)))
    .unwrap();
  socket
}

fn receive(socket: &UdpSocket) -> Option<Vec<u8>> {
  let mut buf = [0; 4096];
  socket.recv(&mut buf).ok().map(|len| buf[..len].to_vec())
}

fn keepalive(session: &Session) -> Vec<u8> {
  let mut frame = Vec::new();
  session.seal_ctrl(&[packet::KEEPALIVE, 1], &mut frame);
  frame
}

/// Whether the next speaker packet reaches `socket`.
async fn downlink(host: &Host, socket: &UdpSocket) -> bool {
  tokio::time::sleep(Duration::from_millis(50)).await;
  socket.set_nonblocking(true).unwrap();
  while receive(socket).is_some() {}
  socket.set_nonblocking(false).unwrap();
  host.speaker.send(Bytes::from(vec![1; 2 * PACKET])).unwrap();
  std::iter::from_fn(|| receive(socket)).any(|frame| frame[0] == FRAME_AUDIO)
}

async fn bare() -> Bare {
  let host = host().await;
  let pairing = host.phone();
  let hello = pairing.hello();
  let old = socket(host.addr);
  old.send(&hello.wire).unwrap();
  let accept = receive(&old).unwrap();
  assert_eq!(accept[0], FRAME_ACCEPT);
  let session = pairing.finish(&hello, &accept).unwrap();
  old.send(&keepalive(&session)).unwrap();
  Bare {
    other: socket(host.addr),
    hello: hello.wire.to_vec(),
    host,
    session,
    accept,
    old,
  }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_probe_leaves_the_downlink_where_it_is() {
  let phone = bare().await;
  assert!(downlink(&phone.host, &phone.old).await);

  phone.other.send(&phone.hello).unwrap();
  assert_eq!(receive(&phone.other), Some(phone.accept.clone()));
  assert!(downlink(&phone.host, &phone.old).await);
  assert!(!downlink(&phone.host, &phone.other).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_late_frame_from_the_old_path_leaves_the_downlink_on_the_new_one() {
  let phone = bare().await;
  let late = keepalive(&phone.session);
  phone.other.send(&keepalive(&phone.session)).unwrap();
  assert!(downlink(&phone.host, &phone.other).await);

  phone.old.send(&late).unwrap();
  assert!(downlink(&phone.host, &phone.other).await);
  assert!(!downlink(&phone.host, &phone.old).await);
}
