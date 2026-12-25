//! Where the milliseconds of a link go.

use sonduit_link::protocol::packet::SAMPLE_RATE;
use sonduit_link::quality::budget::{Budget, mic_budget, speaker_budget};
use sonduit_tune::Profile;

use crate::Stats;

/// The host's share of the speaker path, from PipeWire's capture. It does not report it.
const HOST_CAPTURE_US: u32 = 11_000;

/// The delays of the phone's audio devices, as Android reports them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeviceDelay {
  pub input_us: u32,
  pub output_us: u32,
}

/// Where the time goes in each direction: the speaker's path, then the microphone's.
pub fn paths(stats: &Stats, device: DeviceDelay, profile: Profile) -> (Budget, Budget) {
  let one_way = stats.rtt_us / 2;
  let host = stats.up.unwrap_or_default();
  let packet_us = (profile.packet() as u64 * 1_000_000 / u64::from(SAMPLE_RATE)) as u32;
  (
    speaker_budget(
      HOST_CAPTURE_US,
      one_way,
      stats.down.buffer_us,
      device.output_us,
    ),
    mic_budget(
      device.input_us,
      packet_us,
      one_way,
      host.buffer_us,
      host.fixed_us,
    ),
  )
}
