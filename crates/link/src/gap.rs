//! Longest silence between packets of one stream: the figure that decides whether a jitter buffer
//! runs dry. Two windows are kept so the answer always covers at least one full window.

/// Gap between consecutive arrivals above which the audio will have audibly stalled.
pub const STALL_US: u64 = 50_000;
/// A longer silence is the stream being switched off and on, not a stall.
pub const PAUSE_US: u64 = 2_000_000;

#[derive(Debug, Clone)]
pub struct GapTracker {
  window_us: u64,
  last_us: Option<u64>,
  window_start_us: u64,
  cur_max_us: u64,
  prev_max_us: u64,
  stalls: u32,
}

impl Default for GapTracker {
  /// A 10 s window.
  fn default() -> Self {
    Self::new(10_000_000)
  }
}

impl GapTracker {
  pub fn new(window_us: u64) -> Self {
    Self {
      window_us: window_us.max(1),
      last_us: None,
      window_start_us: 0,
      cur_max_us: 0,
      prev_max_us: 0,
      stalls: 0,
    }
  }

  pub fn on_arrival(&mut self, now_us: u64) {
    if self.last_us.is_none() {
      self.window_start_us = now_us;
    }
    if now_us.saturating_sub(self.window_start_us) >= self.window_us {
      // A quiet stream skips whole windows: only the one just finished is worth keeping.
      let skipped = now_us.saturating_sub(self.window_start_us) >= self.window_us * 2;
      self.prev_max_us = if skipped { 0 } else { self.cur_max_us };
      self.cur_max_us = 0;
      self.window_start_us = now_us;
    }
    if let Some(last) = self.last_us {
      let gap = now_us.saturating_sub(last);
      if gap < PAUSE_US {
        self.cur_max_us = self.cur_max_us.max(gap);
        if gap >= STALL_US {
          self.stalls = self.stalls.saturating_add(1);
        }
      }
    }
    self.last_us = Some(now_us);
  }

  /// Longest gap in the current and the previous window.
  pub fn max_us(&self) -> u64 {
    self.cur_max_us.max(self.prev_max_us)
  }

  /// Gaps of [`STALL_US`] or more since the stream started.
  pub fn stalls(&self) -> u32 {
    self.stalls
  }
}
