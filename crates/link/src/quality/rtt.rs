//! Round-trip estimation from a ping/pong exchange.

use std::collections::VecDeque;

const WINDOW: usize = 64;

#[derive(Debug, Clone, Default)]
pub struct RttEstimator {
  srtt_us: f64,
  jitter_us: f64,
  last_us: u32,
  samples: u32,
  recent: VecDeque<u32>,
}

impl RttEstimator {
  pub fn new() -> Self {
    Self::default()
  }

  /// `t0`/`t3` are on the client clock (send, receive), `t1`/`t2` on the host clock (receive, send).
  /// The host's own processing time (`t2 - t1`) is removed. Returns the RTT in microseconds, or
  /// `None` when the timestamps are impossible (reply before request, host time running backwards).
  pub fn on_pong(&mut self, t0: u64, t1: u64, t2: u64, t3: u64) -> Option<u32> {
    if t3 < t0 || t2 < t1 {
      return None;
    }
    let total = t3 - t0;
    let held = t2 - t1;
    let rtt = total.saturating_sub(held).min(u32::MAX as u64) as u32;
    if self.samples == 0 {
      self.srtt_us = rtt as f64;
    } else {
      let dev = (rtt as f64 - self.srtt_us).abs();
      self.jitter_us += (dev - self.jitter_us) / 8.0;
      self.srtt_us += (rtt as f64 - self.srtt_us) / 8.0;
    }
    self.last_us = rtt;
    self.samples = self.samples.saturating_add(1);
    if self.recent.len() == WINDOW {
      self.recent.pop_front();
    }
    self.recent.push_back(rtt);
    Some(rtt)
  }

  pub fn samples(&self) -> u32 {
    self.samples
  }

  pub fn last_us(&self) -> u32 {
    self.last_us
  }

  /// Smoothed RTT.
  pub fn srtt_us(&self) -> u32 {
    self.srtt_us as u32
  }

  /// Smoothed deviation of the RTT.
  pub fn jitter_us(&self) -> u32 {
    self.jitter_us as u32
  }

  /// Smallest RTT of the recent window: the path with no queueing.
  pub fn min_us(&self) -> u32 {
    self.recent.iter().copied().min().unwrap_or(0)
  }

  pub fn max_us(&self) -> u32 {
    self.recent.iter().copied().max().unwrap_or(0)
  }

  /// 95th percentile of the recent window.
  pub fn p95_us(&self) -> u32 {
    if self.recent.is_empty() {
      return 0;
    }
    let mut v: Vec<u32> = self.recent.iter().copied().collect();
    v.sort_unstable();
    v[((v.len() - 1) as f64 * 0.95).round() as usize]
  }
}
