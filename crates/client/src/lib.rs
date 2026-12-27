//! The phone's side of the link: connects to a paired host, sends the microphone and receives the
//! computer's sound. It knows nothing of the audio device: the app feeds a [`Microphone`] and
//! drains a [`Speaker`] from its audio callbacks, and both are safe to use there.
//!
//! The connection looks after itself: it keeps trying until the host answers, and connects again
//! when the host restarts or the network changes. Only the computer can end it for good.

mod host;
mod stream;

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::{self, JoinHandle, Thread};
use std::time::Instant;

use sonduit_dsp::playout::Playout;
use sonduit_dsp::ring::{Producer, ring};
use sonduit_link::crypto::session::Pairing;
pub use sonduit_link::protocol::addresses::HostAddress;
use sonduit_link::protocol::media::encode_action;
pub use sonduit_link::protocol::media::{MediaAction, MediaState, NowPlaying};
use sonduit_link::protocol::packet::{self, SAMPLE_RATE};
pub use sonduit_link::quality::budget::Budget;
pub use sonduit_tune::Profile;
use sonduit_tune::ReadTuner;

pub use self::host::{PairedHost, PairedHosts, Route, http};
pub use self::stream::path::{Path, PathPolicy, Step};
use self::stream::shared::Shared;
pub use self::stream::{DeviceDelay, Stats, paths};
use self::stream::{receiver, sender};

/// About 1.4 s of audio in each direction, far more than is ever meant to be queued.
const QUEUE: usize = 65_536;

/// A running link. Dropping it disconnects.
pub struct Client {
  shared: Arc<Shared>,
  sender: Thread,
  workers: Vec<JoinHandle<()>>,
}

/// Where captured audio goes: mono, at [`SAMPLE_RATE`].
pub struct Microphone {
  queue: Producer,
  shared: Arc<Shared>,
  sender: Thread,
}

/// Where audio to play comes from: mono, at [`SAMPLE_RATE`].
pub struct Speaker {
  playout: Playout,
  /// What the output device may take at once, which is the least worth keeping queued.
  pull: usize,
  /// How unevenly the output device takes its audio.
  reads: ReadTuner,
  shared: Arc<Shared>,
}

impl Client {
  /// Starts connecting to the host whose audio server is at `server`.
  pub fn start(server: SocketAddr, pairing: Pairing) -> io::Result<(Self, Microphone, Speaker)> {
    Self::start_route(server.into(), pairing)
  }

  /// Starts connecting to a host that may answer at any of the route's addresses.
  pub fn start_route(route: Route, pairing: Pairing) -> io::Result<(Self, Microphone, Speaker)> {
    let (at, socket) = match receiver::open_from(&route.candidates(), 0) {
      Ok(found) => found,
      // There is no way to any address known so far, but the name may lead somewhere else: the
      // receiver moves on to it once it is looked up.
      Err(_) if route.unresolved.is_some() => (0, receiver::unconnected()?),
      Err(e) => return Err(e),
    };
    let shared = Arc::new(Shared::default());
    let (captured, to_send) = ring(QUEUE);
    let (received, to_play) = ring(QUEUE);

    let state = Arc::clone(&shared);
    let sender = thread::Builder::new()
      .name("sonduit-send".into())
      .spawn(move || sender::run(to_send, &state))?;
    let sending = sender.thread().clone();
    let mut client = Self {
      shared: Arc::clone(&shared),
      sender: sending.clone(),
      workers: vec![sender],
    };

    let state = Arc::clone(&shared);
    let link = receiver::Receiver::new(route, at, socket, pairing, received, state);
    client.workers.push(
      thread::Builder::new()
        .name("sonduit-receive".into())
        .spawn(move || link.run())?,
    );

    let microphone = Microphone {
      queue: captured,
      shared: Arc::clone(&shared),
      sender: sending,
    };
    let speaker = Speaker {
      playout: Playout::new(to_play, SAMPLE_RATE),
      pull: 0,
      reads: ReadTuner::new(Instant::now()),
      shared,
    };
    Ok((client, microphone, speaker))
  }

  pub fn stats(&self) -> Stats {
    self.shared.stats()
  }

  pub fn set_profile(&self, profile: Profile) {
    self.shared.set_profile(profile);
  }

  /// The address the computer last answered at.
  pub fn server(&self) -> Option<IpAddr> {
    self.shared.server()
  }

  /// Whether the link goes through USB tethering; `None` until the computer has said where it is.
  pub fn over_usb(&self) -> Option<bool> {
    let server = self.server()?;
    self
      .addresses()
      .iter()
      .find(|address| IpAddr::V4(address.ip) == server)
      .map(|address| address.usb)
  }

  /// Where the computer says it can be reached; empty until it has.
  pub fn addresses(&self) -> Vec<HostAddress> {
    self.shared.addresses()
  }

  /// What the computer says is playing, once it has.
  pub fn media(&self) -> Option<MediaState> {
    self.shared.media()
  }

  /// The reference of the picture of the computer's user, for [`PairedHost::cover`]. Empty when
  /// there is none, `None` until the computer has said.
  pub fn picture(&self) -> Option<String> {
    self.shared.picture()
  }

  /// Presses a media button on the computer.
  pub fn press(&self, action: MediaAction) {
    let Some(connection) = self.shared.connection() else {
      return;
    };
    let (mut plain, mut frame) = (Vec::new(), Vec::new());
    encode_action(action, &mut plain);
    connection.session.seal_ctrl(&plain, &mut frame);
    // Sent twice, as nothing answers: the host takes the same frame only once.
    for _ in 0..2 {
      let _ = connection.socket.send(&frame);
    }
  }
}

impl Client {
  /// Tells the computer that this phone is leaving, so it need not wait to notice.
  fn say_goodbye(&self) {
    let Some(connection) = self.shared.connection() else {
      return;
    };

    // Sent a few times, as nothing answers it.
    let mut frame = Vec::new();
    for _ in 0..3 {
      connection
        .session
        .seal_ctrl(&[packet::DISCONNECT], &mut frame);
      let _ = connection.socket.send(&frame);
    }
  }
}

impl Drop for Client {
  fn drop(&mut self) {
    self.shared.running.store(false, Ordering::Release);
    self.sender.unpark();
    for worker in self.workers.drain(..) {
      let _ = worker.join();
    }

    self.say_goodbye();
  }
}

impl Microphone {
  /// Queues captured audio for sending. Never blocks.
  pub fn write(&mut self, samples: &[i16]) {
    self.queue.push(samples.iter().copied());
    // Waking a thread costs a system call, so only when it is asleep.
    if self.shared.sender_parked.swap(false, Ordering::SeqCst) {
      self.sender.unpark();
    }
  }
}

impl Speaker {
  /// The delay of the output device, which the computer shows with its own figures.
  pub fn set_device_delay(&self, delay_us: u32) {
    self.shared.output_delay.store(delay_us, Ordering::Relaxed);
  }

  /// The size of the output device's buffer, in samples. Less than that queued runs dry whenever
  /// the device takes it all at once.
  pub fn set_device_buffer(&mut self, samples: usize) {
    self.pull = samples;
  }

  /// How often playing ran dry, dropped a pitch period to catch up, and cut a backlog.
  pub fn counts(&self) -> [u32; 3] {
    [
      self.playout.underruns(),
      self.playout.splices(),
      self.playout.cuts(),
    ]
  }

  /// Fills `out` with the next audio to play, silence while there is none. Never blocks.
  pub fn read(&mut self, out: &mut [i16]) {
    self.reads.on_read(Instant::now(), out.len());

    // A read takes its samples at once, on top of what late packets and early reads drain.
    let usual = self.shared.target.load(Ordering::Relaxed) + out.len() + self.reads.usual();
    let worst = self.shared.worst.load(Ordering::Relaxed) + self.reads.worst();

    let (target, limit) = self.shared.profile().speaker_buffer(usual, worst);
    let target = target.max(self.pull);
    self.shared.aim.store(target, Ordering::Relaxed);

    self.playout.fill(out, target, limit.max(2 * target));

    self
      .shared
      .underruns
      .store(self.playout.underruns(), Ordering::Relaxed);
    self
      .shared
      .buffered
      .store(self.playout.buffered(), Ordering::Relaxed);
  }
}
