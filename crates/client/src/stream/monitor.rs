//! The phone's end of the ping and pong exchange.

use std::time::Instant;

use sonduit_link::protocol::packet::SAMPLE_RATE;
use sonduit_link::protocol::wire::{LinkReport, Ping, decode_pong, encode_ping};
use sonduit_link::quality::rtt::RttEstimator;
use sonduit_link::quality::seq::SeqTracker;

pub(crate) struct Monitor {
  epoch: Instant,
  pings: u32,
  pub rtt: RttEstimator,
  /// Loss and jitter of the speaker stream.
  pub down: SeqTracker,
  /// The host's latest view of the microphone stream.
  pub up: Option<LinkReport>,
}

impl Monitor {
  pub fn new() -> Self {
    Self {
      epoch: Instant::now(),
      pings: 0,
      rtt: RttEstimator::new(),
      down: SeqTracker::new(),
      up: None,
    }
  }

  fn now_us(&self) -> u64 {
    self.epoch.elapsed().as_micros() as u64
  }

  /// A speaker packet of `samples` samples arrived.
  pub fn on_packet(&mut self, seq: u32, samples: usize) {
    let frame_us = (samples as u64 * 1_000_000 / u64::from(SAMPLE_RATE)) as u32;
    self.down.on_packet(seq, self.now_us(), frame_us);
  }

  /// What this phone tells the host about the speaker stream and its buffer.
  pub fn report(
    &self,
    buffered: usize,
    target: usize,
    underruns: u32,
    device_us: u32,
  ) -> LinkReport {
    let us = |samples: usize| (samples as u64 * 1_000_000 / u64::from(SAMPLE_RATE)) as u32;
    LinkReport {
      received: self.down.received(),
      lost: self.down.lost(),
      recovered: self.down.recovered(),
      jitter_us: self.down.jitter_us(),
      buffer_us: us(buffered),
      target_us: us(target),
      underruns,
      fixed_us: device_us,
    }
  }

  /// Writes the next ping into `out`.
  pub fn ping(&mut self, report: LinkReport, out: &mut Vec<u8>) {
    let ping = Ping {
      seq: self.pings,
      t0_us: self.now_us(),
      rtt_us: self.rtt.srtt_us(),
      report,
    };
    self.pings = self.pings.wrapping_add(1);
    encode_ping(&ping, out);
  }

  /// Takes in a control frame. When it is a pong, returns the time and how many microphone
  /// packets the host has missed or had to rebuild so far.
  pub fn on_pong(&mut self, plain: &[u8]) -> Option<(u64, u32)> {
    let pong = decode_pong(plain)?;
    let now = self.now_us();
    self.rtt.on_pong(pong.t0_us, pong.t1_us, pong.t2_us, now)?;
    self.up = Some(pong.report);
    Some((now, pong.report.lost.saturating_add(pong.report.recovered)))
  }
}
