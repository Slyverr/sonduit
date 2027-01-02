//! Windows: the sound of the default output, captured through WASAPI's loopback, and the phone's mic
//! played into a virtual audio cable, whose other end apps record from. Windows only gets a
//! microphone of its own from a signed driver, which the cable brings.
//!
//! An open stream keeps the computer awake, so there is one only while there is sound to carry.

mod devices;
mod mic;
mod output;
mod speaker;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tracing::warn;
use wasapi::WasapiError;
use windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW;
use windows::core::w;

use self::devices::Devices;
use super::streams::{MicFeed, SpeakerTap};
use super::{AudioConfig, QUANTUM, Wires};

type Result<T> = std::result::Result<T, WasapiError>;

/// How often a stream that waits for something looks again.
const IDLE: Duration = Duration::from_millis(20);
/// Before a stream that failed is opened again.
const RETRY: Duration = Duration::from_millis(500);

/// The two streams, each on a thread of its own.
pub struct Engine {
  running: Arc<AtomicBool>,
  threads: Vec<JoinHandle<()>>,
}

impl Engine {
  pub async fn start(cfg: AudioConfig, wires: Wires) -> std::result::Result<Self, String> {
    let mut engine = Self {
      running: Arc::new(AtomicBool::new(true)),
      threads: Vec::new(),
    };
    let mic_output = cfg.mic_output;

    let mut feed = MicFeed::new(wires.mic_rx, wires.mic_profile, Arc::clone(&wires.stats));
    let wanted = mic_output.clone();
    let setup = Arc::clone(&wires.setup);
    engine.spawn("sonduit-mic", wanted, move |devices, running| {
      mic::run(devices, running, &setup, &mut feed)
    })?;

    let mut tap = SpeakerTap::new(
      wires.speaker_tx,
      wires.stats,
      Arc::clone(&wires.setup),
      QUANTUM,
    );
    let listening = wires.listening;
    let setup = wires.setup;
    engine.spawn("sonduit-speaker", mic_output, move |devices, running| {
      let wanted = || running() && listening.load(Ordering::Relaxed);
      speaker::run(devices, running, &wanted, &setup, &mut tap)
    })?;
    Ok(engine)
  }

  /// Runs `stream` over and over on its own thread: it returns when its device has changed, and
  /// fails when that has gone.
  fn spawn(
    &mut self,
    name: &'static str,
    mic_output: Option<String>,
    mut stream: impl FnMut(&Devices, &dyn Fn() -> bool) -> Result<()> + Send + 'static,
  ) -> std::result::Result<(), String> {
    let running = Arc::clone(&self.running);
    let thread = thread::Builder::new()
      .name(name.to_string())
      .spawn(move || {
        let _ = wasapi::initialize_mta();
        // Safety: the name ends in a null and the index outlives the call. Windows takes the class
        // back when the thread ends, and without it the thread only runs at the usual priority.
        let _ = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut 0) };
        let running = || running.load(Ordering::Relaxed);
        let mut devices = None;
        let mut reported = String::new();

        while running() {
          let result = match &devices {
            Some(devices) => stream(devices, &running),
            None => Devices::new(mic_output.clone()).map(|found| devices = Some(found)),
          };
          match result {
            Ok(()) => reported.clear(),
            Err(e) => {
              // The same trouble is told once, not twice a second.
              let e = e.to_string();
              if e != reported {
                warn!("{name}: {e}; trying again");
                reported = e;
              }
              thread::sleep(RETRY);
            }
          }
        }
      })
      .map_err(|e| format!("cannot start the {name} thread: {e}"))?;
    self.threads.push(thread);
    Ok(())
  }

  pub async fn stop(&mut self) {
    self.running.store(false, Ordering::Relaxed);
    for thread in self.threads.drain(..) {
      let _ = thread.join();
    }
  }
}
