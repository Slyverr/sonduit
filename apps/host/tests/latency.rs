//! The phone's latency profiles and the figures it shows.

use sonduit_client::{DeviceDelay, Profile, Stats, paths};
use sonduit_link::protocol::wire::LinkReport;

#[test]
fn profiles_trade_delay_for_steadiness() {
  let measured = 720;
  let (low, low_limit) = Profile::LowLatency.speaker_buffer(measured, measured);
  let (auto, auto_limit) = Profile::Auto.speaker_buffer(measured, measured);
  let (stable, stable_limit) = Profile::Stable.speaker_buffer(measured, measured);
  assert!(low < auto && auto < stable);
  assert!(low_limit < auto_limit && auto_limit < stable_limit);
  assert!(Profile::LowLatency.packet() < Profile::Stable.packet());
  // A network that needs more than the floor still gets it.
  assert_eq!(Profile::Stable.speaker_buffer(4000, 4000).0, 4000);
}

#[test]
fn each_path_adds_up_what_both_ends_measured() {
  let stats = Stats {
    rtt_us: 4000,
    down: LinkReport {
      buffer_us: 15_000,
      ..LinkReport::default()
    },
    up: Some(LinkReport {
      buffer_us: 20_000,
      fixed_us: 5000,
      ..LinkReport::default()
    }),
    ..Stats::default()
  };
  let device = DeviceDelay {
    input_us: 8000,
    output_us: 30_000,
  };
  let (speaker, mic) = paths(&stats, device, Profile::Auto);
  assert_eq!(speaker.get("network"), Some(2000));
  assert_eq!(speaker.get("device"), Some(30_000));
  assert_eq!(speaker.total_us(), 11_000 + 2000 + 15_000 + 30_000);
  assert_eq!(mic.total_us(), 8000 + 5000 + 2000 + 20_000 + 5000);
}
