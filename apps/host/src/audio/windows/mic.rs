//! The phone's mic into the virtual cable.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tracing::{info, warn};

use super::devices::Devices;
use super::output::Output;
use super::{IDLE, Result};
use crate::audio::Setup;
use crate::audio::streams::MicFeed;

/// After this long without a phone's mic the stream is closed.
const QUIET: Duration = Duration::from_secs(5);

/// Plays the mic until the devices change, there is nothing to play or `running` turns false.
pub fn run(
  devices: &Devices,
  running: &dyn Fn() -> bool,
  setup: &Setup,
  feed: &mut MicFeed,
) -> Result<()> {
  devices.settle();
  let device = devices.mic_output()?;
  setup.no_cable.store(device.is_none(), Ordering::Relaxed);
  let Some(device) = device else {
    warn!("No virtual audio cable: apps cannot record the phone's mic. Install VB-CABLE for it.");
    while running() && !devices.changed() {
      // What arrives meanwhile is not to be heard later.
      feed.discard();
      std::thread::sleep(IDLE);
    }
    return Ok(());
  };
  while !feed.waiting() {
    if !running() || devices.changed() {
      return Ok(());
    }
    std::thread::sleep(IDLE);
  }

  let mut output = Output::open(&device)?;
  info!(
    "Phone's mic to \"{}\", {} samples at a time",
    device.get_friendlyname()?,
    output.period()
  );
  feed.plays_into(output.period(), output.waiting());
  let mut heard = Instant::now();
  while running() && !devices.changed() && heard.elapsed() < QUIET {
    output.wait(100);
    let wanted = output.wanted()?;
    if feed.waiting() {
      heard = Instant::now();
    }
    if wanted > 0 {
      output.play(feed.next(wanted))?;
    }
  }
  Ok(())
}
