//! The choices between little delay and steady sound.

use crate::max_cap_for;

/// The most `Auto` queues, 60 ms: beyond it a picture and its sound drift visibly apart.
const AUTO_MOST: usize = 2880;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Profile {
  /// The buffers follow what the network needs, up to what suits video.
  #[default]
  Auto,
  /// The least delay, for a clean network: a gap is preferred over waiting.
  LowLatency,
  /// Room to ride out a busy network and its stalls.
  Stable,
}

impl Profile {
  /// The profile sent as `byte`, which is `self as u8`. An unknown one is taken for `Auto`.
  pub fn from_byte(byte: u8) -> Self {
    match byte {
      n if n == Self::LowLatency as u8 => Self::LowLatency,
      n if n == Self::Stable as u8 => Self::Stable,
      _ => Self::Auto,
    }
  }

  /// Microphone samples in each packet.
  pub fn packet(self) -> usize {
    match self {
      Self::Auto => 240,
      Self::LowLatency => 128,
      Self::Stable => 320,
    }
  }

  /// How many seconds of a minute may be worse than the buffer covers.
  pub fn spared(self) -> usize {
    match self {
      Self::Auto => 2,
      Self::LowLatency => 12,
      Self::Stable => 0,
    }
  }

  /// Milliseconds the microphone's buffer grows by after running dry.
  pub fn mic_penalty_ms(self) -> usize {
    match self {
      Self::LowLatency => 1,
      Self::Auto | Self::Stable => 4,
    }
  }

  /// The most milliseconds the microphone's buffer may ask for.
  pub fn mic_most_ms(self) -> usize {
    match self {
      Self::Auto | Self::LowLatency => 40,
      // Stalls are covered or not: stopping halfway would only add delay.
      Self::Stable => 80,
    }
  }

  /// Speaker samples to keep queued, and the backlog beyond which the oldest are cut. `usual` is
  /// what the network asks for and `worst` what its longest recent stall did.
  pub fn speaker_buffer(self, usual: usize, worst: usize) -> (usize, usize) {
    match self {
      Self::Auto => {
        let target = usual.min(AUTO_MOST);
        (target, max_cap_for(target))
      }
      // About 5 ms queued and never more than 50.
      Self::LowLatency => (256, 2400),
      // At least 60 ms queued, and as much as the longest recent stall.
      Self::Stable => (worst.max(2880), 19_200),
    }
  }
}
