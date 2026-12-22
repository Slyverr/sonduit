//! PING / PONG control frames.
//!
//! Both travel on the encrypted control stream (see the security module), one exchange every
//! [`PING_INTERVAL_MS`]. Timestamps are microseconds on each side's own monotonic clock; only
//! differences taken on the same clock are ever used, so the clocks never need to agree.
//!
//! ```text
//! PING  [0x10][seq u32][t0 u64][rtt u32][report 32]             client -> host
//! PONG  [0x11][seq u32][t0 u64][t1 u64][t2 u64][report 32]      host -> client
//! ```
//! `t0` = client send time, `t1` = host receive time, `t2` = host send time, `rtt` = the client's latest
//! smoothed round trip (so the host can show it). The report in each frame
//! describes what the sender *received* (PING: the speaker stream, PONG: the mic stream).

pub const FRAME_PING: u8 = 0x10;
pub const FRAME_PONG: u8 = 0x11;
/// How often the phone pings the host.
pub const PING_INTERVAL_MS: u64 = 500;

/// What one side saw of the audio stream it receives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LinkReport {
  /// Unique packets received since the stream started (FEC-recovered ones included).
  pub received: u32,
  /// Packets that never arrived.
  pub lost: u32,
  /// Packets rebuilt from the piggybacked previous chunk.
  pub recovered: u32,
  /// Inter-arrival jitter (RFC 3550 style, against the nominal packet spacing).
  pub jitter_us: u32,
  /// Audio currently waiting in the jitter buffer.
  pub buffer_us: u32,
  /// Jitter-buffer depth the receiver is aiming for.
  pub target_us: u32,
  /// Times the playout ran dry.
  pub underruns: u32,
  /// Estimated fixed latency after the jitter buffer (device buffers, pipes), not measured per packet.
  pub fixed_us: u32,
}

impl LinkReport {
  pub const LEN: usize = 32;

  pub fn encode_into(&self, out: &mut Vec<u8>) {
    for v in [
      self.received,
      self.lost,
      self.recovered,
      self.jitter_us,
      self.buffer_us,
      self.target_us,
      self.underruns,
      self.fixed_us,
    ] {
      out.extend_from_slice(&v.to_le_bytes());
    }
  }

  pub fn decode(b: &[u8]) -> Option<Self> {
    if b.len() < Self::LEN {
      return None;
    }
    let u = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    Some(Self {
      received: u(0),
      lost: u(4),
      recovered: u(8),
      jitter_us: u(12),
      buffer_us: u(16),
      target_us: u(20),
      underruns: u(24),
      fixed_us: u(28),
    })
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ping {
  pub seq: u32,
  pub t0_us: u64,
  /// Client's smoothed RTT in microseconds (0 until the first pong).
  pub rtt_us: u32,
  pub report: LinkReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pong {
  pub seq: u32,
  pub t0_us: u64,
  pub t1_us: u64,
  pub t2_us: u64,
  pub report: LinkReport,
}

pub const PING_LEN: usize = 1 + 4 + 8 + 4 + LinkReport::LEN;
pub const PONG_LEN: usize = 1 + 4 + 8 + 8 + 8 + LinkReport::LEN;

pub fn encode_ping(p: &Ping, out: &mut Vec<u8>) {
  out.clear();
  out.push(FRAME_PING);
  out.extend_from_slice(&p.seq.to_le_bytes());
  out.extend_from_slice(&p.t0_us.to_le_bytes());
  out.extend_from_slice(&p.rtt_us.to_le_bytes());
  p.report.encode_into(out);
}

pub fn decode_ping(b: &[u8]) -> Option<Ping> {
  if b.len() < PING_LEN || b[0] != FRAME_PING {
    return None;
  }
  Some(Ping {
    seq: u32::from_le_bytes(b[1..5].try_into().ok()?),
    t0_us: u64::from_le_bytes(b[5..13].try_into().ok()?),
    rtt_us: u32::from_le_bytes(b[13..17].try_into().ok()?),
    report: LinkReport::decode(&b[17..])?,
  })
}

pub fn encode_pong(p: &Pong, out: &mut Vec<u8>) {
  out.clear();
  out.push(FRAME_PONG);
  out.extend_from_slice(&p.seq.to_le_bytes());
  out.extend_from_slice(&p.t0_us.to_le_bytes());
  out.extend_from_slice(&p.t1_us.to_le_bytes());
  out.extend_from_slice(&p.t2_us.to_le_bytes());
  p.report.encode_into(out);
}

pub fn decode_pong(b: &[u8]) -> Option<Pong> {
  if b.len() < PONG_LEN || b[0] != FRAME_PONG {
    return None;
  }
  Some(Pong {
    seq: u32::from_le_bytes(b[1..5].try_into().ok()?),
    t0_us: u64::from_le_bytes(b[5..13].try_into().ok()?),
    t1_us: u64::from_le_bytes(b[13..21].try_into().ok()?),
    t2_us: u64::from_le_bytes(b[21..29].try_into().ok()?),
    report: LinkReport::decode(&b[29..])?,
  })
}
