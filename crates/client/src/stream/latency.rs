//! How latency is traded against steadiness, and where the milliseconds of a link go.

use sonduit_link::protocol::packet::SAMPLE_RATE;
use sonduit_link::quality::budget::{Budget, mic_budget, speaker_budget};
use sonduit_tune::max_cap_for;

use crate::Stats;

/// The host's share of the speaker path, from PipeWire's capture. It does not report it.
const HOST_CAPTURE_US: u32 = 11_000;

/// The most `Auto` queues, 60 ms: beyond it a picture and its sound drift visibly apart.
const AUTO_MOST: usize = 2880;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Profile {
  /// The speaker buffer follows what the network needs, up to what suits video.
  #[default]
  Auto,
  /// The least delay, for a clean network: a gap is preferred over waiting.
  LowLatency,
  /// Room to ride out a busy network and its stalls.
  Stable,
}

impl Profile {
  /// Microphone samples in each packet.
  pub fn packet(self) -> usize {
    match self {
      Profile::Auto => 240,
      Profile::LowLatency => 128,
      Profile::Stable => 320,
    }
  }

  /// Speaker samples to keep queued, and the backlog beyond which the oldest are cut, given what
  /// the network asks for.
  pub fn speaker_buffer(self, adaptive: usize) -> (usize, usize) {
    match self {
      Profile::Auto => {
        let target = adaptive.min(AUTO_MOST);
        (target, max_cap_for(target))
      }
      // About 5 ms queued and never more than 50.
      Profile::LowLatency => (256, 2400),
      // At least 60 ms queued, and as much as the longest recent stall.
      Profile::Stable => (adaptive.max(2880), 19_200),
    }
  }
}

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
