//! The computer's sound, on its way to the phones.

use std::sync::atomic::Ordering;

use sonduit_link::protocol::packet::SAMPLE_RATE;
use tracing::{info, warn};
use wasapi::{Direction, SampleType, StreamMode, WaveFormat};

use super::devices::Devices;
use super::output::Output;
use super::{IDLE, Result};
use crate::audio::Setup;
use crate::audio::streams::SpeakerTap;

/// Room for this much sound, should the thread be held up: 100 ms, in units of 100 ns.
const ROOM: i64 = 1_000_000;
/// Bytes of one 16-bit stereo sample.
const FRAME: usize = 4;

/// Captures the default output until it changes or nobody is `wanted` to hear it.
pub fn run(
  devices: &Devices,
  running: &dyn Fn() -> bool,
  wanted: &dyn Fn() -> bool,
  setup: &Setup,
  tap: &mut SpeakerTap,
) -> Result<()> {
  devices.settle();
  let wait_for_change = || {
    while running() && !devices.changed() {
      std::thread::sleep(IDLE);
    }
  };

  let Some(device) = devices.default_output() else {
    wait_for_change();
    return Ok(());
  };
  let is_cable = match devices.mic_output()? {
    Some(cable) => cable.get_id()? == device.get_id()?,
    None => false,
  };
  setup.cable_is_output.store(is_cable, Ordering::Relaxed);
  if is_cable {
    warn!(
      "The virtual cable is the computer's default output, so phones would hear their own mic. \
       Choose your speakers in the sound settings."
    );
    wait_for_change();
    return Ok(());
  }

  while !wanted() {
    if !running() || devices.changed() {
      return Ok(());
    }
    std::thread::sleep(IDLE);
  }

  // Loopback only has something to give while the output plays, and in the periods it plays in:
  // silence of our own keeps both going.
  let mut silence = Output::open(&device)?;
  let mut client = device.get_iaudioclient()?;
  let format = WaveFormat::new(16, 16, SampleType::Int, SAMPLE_RATE as usize, 2, None);
  let mode = StreamMode::EventsShared {
    autoconvert: true,
    buffer_duration_hns: ROOM,
  };
  client.initialize_client(&format, Direction::Capture, mode, None)?;
  let event = client.set_get_eventhandle()?;
  let capture = client.get_audiocaptureclient()?;
  let mut bytes = vec![0; client.get_buffer_size()? as usize * FRAME];
  client.start_stream()?;
  info!(
    "Phones hear \"{}\", {} samples at a time",
    device.get_friendlyname()?,
    silence.period()
  );

  tap.restart();
  while wanted() && !devices.changed() {
    // As above: a device that is gone is noticed by the calls below.
    let _ = event.wait_for_event(100);
    silence.play_silence()?;
    while capture.get_next_packet_size()?.is_some_and(|size| size > 0) {
      let (frames, _) = capture.read_from_device(&mut bytes)?;
      tap.push(&bytes[..frames as usize * FRAME]);
    }
  }
  Ok(())
}
