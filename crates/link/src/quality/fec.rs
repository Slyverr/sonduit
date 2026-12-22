//! When to piggyback the previous mic chunk on every packet (about double the bytes) so one lost packet can be
//! rebuilt. On a clean link that is wasted bandwidth and radio time, so it is switched off after a quiet
//! spell and back on at the first sign of loss.

/// Clean time (no loss reported) before the extra copy is dropped.
pub const QUIET_US: u64 = 20_000_000;
/// Once loss is seen the extra copy stays on at least this long.
pub const HOLD_US: u64 = 30_000_000;

#[derive(Debug, Clone)]
pub struct FecPolicy {
  on: bool,
  last_loss_total: Option<u32>,
  /// Time of the last loss (or the start), the base for both timers.
  last_event_us: u64,
}

impl Default for FecPolicy {
  /// Starts on: until the link has proven itself clean, protect.
  fn default() -> Self {
    Self {
      on: true,
      last_loss_total: None,
      last_event_us: 0,
    }
  }
}

impl FecPolicy {
  /// `loss_total` is the host's count of packets that were lost or had to be rebuilt, since the stream began.
  pub fn update(&mut self, now_us: u64, loss_total: u32) -> bool {
    match self.last_loss_total {
      None => self.last_event_us = now_us,
      Some(prev) if loss_total > prev => {
        self.last_event_us = now_us;
        self.on = true;
      }
      // The counter went backwards: the host restarted the stream. Protect again.
      Some(prev) if loss_total < prev => {
        self.last_event_us = now_us;
        self.on = true;
      }
      _ => {}
    }
    self.last_loss_total = Some(loss_total);
    let quiet = now_us.saturating_sub(self.last_event_us);
    if self.on && quiet >= QUIET_US {
      self.on = false;
    }
    self.on
  }

  pub fn is_on(&self) -> bool {
    self.on
  }

  /// Back to the protective default (a new connection).
  pub fn reset(&mut self) {
    *self = Self::default();
  }
}
