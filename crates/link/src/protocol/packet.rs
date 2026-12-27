//! What travels inside a session: the first byte of a decrypted frame says what it is.
//!
//! Audio packets are mono 16-bit PCM, optionally carrying the previous packet again so a single
//! loss costs nothing:
//!
//! - plain: `[tag][seq u32][pcm]`
//! - with the previous packet: `[tag][seq u32][len u16][pcm (len)][previous]`
//!
//! Ping and pong tags are in [`crate::protocol::wire`].

/// Mic audio, phone to host.
pub const MIC_PCM: u8 = 0x01;
/// Desktop audio, host to phone.
pub const SPEAKER_PCM: u8 = 0x02;
/// The phone's "still here" on the control stream (see [`keepalive`]).
pub const KEEPALIVE: u8 = 0x03;
/// [`MIC_PCM`] with the previous packet.
pub const MIC_PCM_FEC: u8 = 0x04;
/// [`SPEAKER_PCM`] with the previous packet.
pub const SPEAKER_PCM_FEC: u8 = 0x05;
/// A paired phone that is not streaming, telling the host it is around.
pub const PRESENCE: u8 = 0x06;
/// A paired phone asking the host to forget it.
pub const UNPAIR: u8 = 0x07;
/// The host's answer to [`PRESENCE`] when someone asked for the phone to connect.
pub const CONNECT_REQUEST: u8 = 0x12;
/// Ends a connection. From the host: the phone stops and does not connect again by itself. From a
/// phone: it is leaving, which older hosts only notice by its silence.
pub const DISCONNECT: u8 = 0x13;
/// What the computer is playing and what the phone may do about it (see [`crate::protocol::media`]).
pub const MEDIA_STATE: u8 = 0x14;
/// A media button pressed on the phone (see [`crate::protocol::media`]).
pub const MEDIA_ACTION: u8 = 0x15;
/// Where the computer can be reached (see [`crate::protocol::addresses`]). Older phones ignore it.
pub const HOST_ADDRESSES: u8 = 0x16;
/// The picture of the computer's user (see [`crate::protocol::picture`]). Older phones ignore it.
pub const HOST_PICTURE: u8 = 0x17;

const HEADER: usize = 5;
const FEC_HEADER: usize = 7;
/// Largest packet that still fits one Ethernet frame once sealed.
pub const MAX_LEN: usize = 1360;
/// The audio server listens on the pairing port plus this.
pub const AUDIO_PORT_OFFSET: u16 = 2;
/// Audio is 16-bit mono PCM at this rate, both ways.
pub const SAMPLE_RATE: u32 = 48_000;

/// A [`KEEPALIVE`] that asks for each speaker packet to carry the one before, and tells the host
/// the phone's latency profile. Older hosts ignore the profile and older phones leave it out.
pub fn keepalive(profile: u8) -> [u8; 3] {
  [KEEPALIVE, 1, profile]
}

/// Which way an audio packet travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
  Mic,
  Speaker,
}

impl Direction {
  fn tag(self, redundant: bool) -> u8 {
    match (self, redundant) {
      (Direction::Mic, false) => MIC_PCM,
      (Direction::Mic, true) => MIC_PCM_FEC,
      (Direction::Speaker, false) => SPEAKER_PCM,
      (Direction::Speaker, true) => SPEAKER_PCM_FEC,
    }
  }
}

/// A parsed audio packet. The samples are mutable so a receiver can apply gain in place.
#[derive(Debug)]
pub struct AudioPacket<'a> {
  pub direction: Direction,
  pub seq: u32,
  pub pcm: &'a mut [u8],
  /// The packet numbered `seq - 1`; empty when it was not sent along.
  pub previous: &'a mut [u8],
}

/// Writes an audio packet to `out`. `previous` is left out when empty or when the packet would
/// not fit [`MAX_LEN`].
pub fn encode_audio(
  direction: Direction,
  seq: u32,
  pcm: &[u8],
  previous: &[u8],
  out: &mut Vec<u8>,
) {
  let redundant = !previous.is_empty() && FEC_HEADER + pcm.len() + previous.len() <= MAX_LEN;
  out.clear();
  out.push(direction.tag(redundant));
  out.extend_from_slice(&seq.to_le_bytes());
  if redundant {
    // Bounded by MAX_LEN, so the length fits.
    out.extend_from_slice(&(pcm.len() as u16).to_le_bytes());
  }
  out.extend_from_slice(pcm);
  if redundant {
    out.extend_from_slice(previous);
  }
}

/// `None` for anything that is not a well-formed audio packet.
pub fn parse_audio(plain: &mut [u8]) -> Option<AudioPacket<'_>> {
  let (direction, redundant) = match *plain.first()? {
    MIC_PCM => (Direction::Mic, false),
    MIC_PCM_FEC => (Direction::Mic, true),
    SPEAKER_PCM => (Direction::Speaker, false),
    SPEAKER_PCM_FEC => (Direction::Speaker, true),
    _ => return None,
  };
  let header = if redundant { FEC_HEADER } else { HEADER };
  if plain.len() < header {
    return None;
  }
  let seq = u32::from_le_bytes(plain[1..HEADER].try_into().ok()?);
  let len = if redundant {
    u16::from_le_bytes([plain[5], plain[6]]) as usize
  } else {
    plain.len() - header
  };
  if header + len > plain.len() {
    return None;
  }
  let (pcm, previous) = plain[header..].split_at_mut(len);
  Some(AudioPacket {
    direction,
    seq,
    pcm,
    previous,
  })
}
