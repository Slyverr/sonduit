//! The connection figures of the Audio screen.

use std::sync::atomic::Ordering;

use serde::Serialize;
use sonduit_client::{Budget, DeviceDelay, Profile, Stats, paths};

use super::controls::Controls;

#[derive(Serialize)]
pub struct Leg {
  name: &'static str,
  ms: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkView {
  rtt_ms: f32,
  jitter_ms: f32,
  loss_pct: f32,
  underruns: u32,
  /// Speaker audio queued, and how much is aimed for.
  buffer_ms: f32,
  target_ms: f32,
  speaker_ms: f32,
  speaker_legs: Vec<Leg>,
  mic_ms: f32,
  mic_legs: Vec<Leg>,
}

fn ms(us: u32) -> f32 {
  (us as f32 / 100.0).round() / 10.0
}

pub fn link_view(stats: &Stats, profile: Profile, controls: &Controls) -> LinkView {
  let device = DeviceDelay {
    input_us: controls.microphone_delay.load(Ordering::Relaxed),
    output_us: controls.speaker_delay.load(Ordering::Relaxed),
  };
  let (speaker, mic) = paths(stats, device, profile);
  let legs = |budget: &Budget| {
    budget
      .legs
      .iter()
      .map(|leg| Leg {
        name: leg.name,
        ms: ms(leg.us),
      })
      .collect()
  };
  let down = stats.down;
  let expected = down.received + down.lost;
  LinkView {
    rtt_ms: ms(stats.rtt_us),
    jitter_ms: ms(down.jitter_us),
    loss_pct: if expected == 0 {
      0.0
    } else {
      (down.lost as f32 * 1000.0 / expected as f32).round() / 10.0
    },
    underruns: down.underruns,
    buffer_ms: ms(down.buffer_us),
    target_ms: ms(down.target_us),
    speaker_ms: ms(speaker.total_us()),
    speaker_legs: legs(&speaker),
    mic_ms: ms(mic.total_us()),
    mic_legs: legs(&mic),
  }
}
