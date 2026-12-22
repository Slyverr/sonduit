//! Loss, reordering, duplicate and jitter accounting for one audio stream.

/// What a packet turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
  /// First time this sequence number is seen and it is the newest.
  Fresh,
  /// Older than the newest packet but never seen before (it was overtaken in flight).
  Reordered,
  /// Seen already, or too old to tell.
  Duplicate,
}

/// A jump larger than this is a restarted sender, not loss.
const RESYNC_JUMP: i32 = 2000;

#[derive(Debug, Clone, Default)]
pub struct SeqTracker {
  started: bool,
  first: u32,
  highest: u32,
  /// Bit `i` set = sequence `highest - i` was seen.
  window: u64,
  unique: u32,
  duplicates: u32,
  reordered: u32,
  recovered: u32,
  resyncs: u32,
  /// Counters of earlier sender epochs (before a resync), so totals stay cumulative.
  prev_received: u32,
  prev_lost: u32,
  last_arrival_us: Option<u64>,
  jitter_us: f64,
}

impl SeqTracker {
  pub fn new() -> Self {
    Self::default()
  }

  /// Register a received packet. `frame_us` is the nominal audio duration of one packet.
  pub fn on_packet(&mut self, seq: u32, now_us: u64, frame_us: u32) -> Arrival {
    if !self.started {
      self.begin(seq);
      self.last_arrival_us = Some(now_us);
      return Arrival::Fresh;
    }
    let diff = seq.wrapping_sub(self.highest) as i32;
    if !(-RESYNC_JUMP..=RESYNC_JUMP).contains(&diff) {
      self.resyncs += 1;
      self.prev_received = self.prev_received.saturating_add(self.unique);
      self.prev_lost = self
        .prev_lost
        .saturating_add(self.expected().saturating_sub(self.unique));
      self.begin(seq);
      self.last_arrival_us = Some(now_us);
      return Arrival::Fresh;
    }
    if diff > 0 {
      if let Some(prev) = self.last_arrival_us {
        let actual = now_us.saturating_sub(prev) as f64;
        let nominal = diff as f64 * frame_us as f64;
        // Ignore pauses (e.g. silence suppression): they are not network jitter.
        if actual < 150_000.0 {
          self.jitter_us += ((actual - nominal).abs() - self.jitter_us) / 16.0;
        }
      }
      self.last_arrival_us = Some(now_us);
      self.window = if diff >= 64 {
        1
      } else {
        (self.window << diff) | 1
      };
      self.highest = seq;
      self.unique += 1;
      return Arrival::Fresh;
    }
    let age = (-diff) as u32;
    if age >= 64 {
      self.duplicates += 1;
      return Arrival::Duplicate;
    }
    let bit = 1u64 << age;
    if self.window & bit != 0 {
      self.duplicates += 1;
      return Arrival::Duplicate;
    }
    self.window |= bit;
    self.unique += 1;
    self.reordered += 1;
    Arrival::Reordered
  }

  /// A packet rebuilt from the next packet's piggybacked copy. Counts as received if it was missing.
  pub fn on_recovered(&mut self, seq: u32) -> bool {
    if !self.started {
      return false;
    }
    let diff = seq.wrapping_sub(self.highest) as i32;
    if diff > 0 || diff <= -64 {
      return false;
    }
    let bit = 1u64 << (-diff) as u32;
    if self.window & bit != 0 {
      return false;
    }
    self.window |= bit;
    self.unique += 1;
    self.recovered += 1;
    true
  }

  fn begin(&mut self, seq: u32) {
    self.started = true;
    self.first = seq;
    self.highest = seq;
    self.window = 1;
    self.unique = 1;
    self.duplicates = 0;
    self.reordered = 0;
    self.jitter_us = 0.0;
  }

  fn expected(&self) -> u32 {
    self.highest.wrapping_sub(self.first).wrapping_add(1)
  }

  /// Unique packets received (recovered ones included).
  pub fn received(&self) -> u32 {
    self.prev_received.saturating_add(self.unique)
  }

  /// Packets that never arrived (a late packet that shows up later stops counting as lost).
  pub fn lost(&self) -> u32 {
    if !self.started {
      return self.prev_lost;
    }
    self
      .prev_lost
      .saturating_add(self.expected().saturating_sub(self.unique))
  }

  pub fn recovered(&self) -> u32 {
    self.recovered
  }

  pub fn reordered(&self) -> u32 {
    self.reordered
  }

  pub fn duplicates(&self) -> u32 {
    self.duplicates
  }

  pub fn resyncs(&self) -> u32 {
    self.resyncs
  }

  pub fn jitter_us(&self) -> u32 {
    self.jitter_us.clamp(0.0, u32::MAX as f64) as u32
  }

  /// Loss as a fraction of everything the sender emitted so far.
  pub fn loss_ratio(&self) -> f64 {
    let lost = self.lost() as f64;
    let total = lost + self.received() as f64;
    if total <= 0.0 { 0.0 } else { lost / total }
  }
}
