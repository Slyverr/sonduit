//! Latency budget: where the milliseconds of one direction go.
//!
//! Every leg is either measured (network round trip, jitter-buffer fill, AAudio latency) or a labelled
//! estimate (fixed pipeline of the other side). The total is the sum of the legs, so it can be compared
//! against what the user actually perceives.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leg {
  pub name: &'static str,
  pub us: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Budget {
  pub legs: Vec<Leg>,
}

impl Budget {
  pub fn total_us(&self) -> u32 {
    self.legs.iter().fold(0u32, |a, l| a.saturating_add(l.us))
  }

  pub fn get(&self, name: &str) -> Option<u32> {
    self.legs.iter().find(|l| l.name == name).map(|l| l.us)
  }

  fn push(mut self, name: &'static str, us: u32) -> Self {
    self.legs.push(Leg { name, us });
    self
  }
}

/// Host speaker -> phone speaker.
/// `capture`: PipeWire capture on the host (quantum + stream latency), `network`: one way,
/// `buffer`: phone jitter buffer fill, `device`: AAudio output latency.
pub fn speaker_budget(capture_us: u32, one_way_us: u32, buffer_us: u32, device_us: u32) -> Budget {
  Budget::default()
    .push("capture", capture_us)
    .push("network", one_way_us)
    .push("buffer", buffer_us)
    .push("device", device_us)
}

/// Phone mic -> host virtual mic.
/// `device`: AAudio input latency, `packetize`: mic chunk length, `network`: one way,
/// `buffer`: host jitter buffer fill, `pipeline`: host pacer + PipeWire playback.
pub fn mic_budget(
  device_us: u32,
  packetize_us: u32,
  one_way_us: u32,
  buffer_us: u32,
  pipeline_us: u32,
) -> Budget {
  Budget::default()
    .push("device", device_us)
    .push("packetize", packetize_us)
    .push("network", one_way_us)
    .push("buffer", buffer_us)
    .push("pipeline", pipeline_us)
}
