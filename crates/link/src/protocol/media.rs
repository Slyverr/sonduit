//! What the computer is playing, and the buttons a phone presses. Both travel on the encrypted
//! control stream, as a tag followed by JSON.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::protocol::packet::{MEDIA_ACTION, MEDIA_STATE};

/// Longest title, artist or player name, in characters: the frame has to fit one datagram.
const MAX_TEXT: usize = 100;
/// A longer cover address is left out.
const MAX_ART: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum MediaAction {
  PlayPause,
  /// Leaves a paused player alone, unlike `PlayPause`.
  Pause,
  Next,
  Previous,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct NowPlaying {
  /// Playing rather than paused.
  pub playing: bool,
  pub title: String,
  pub artist: String,
  pub player: String,
  /// The cover's `http` or `https` address, or empty.
  pub art: String,
  /// How far it is, in milliseconds.
  #[serde(default)]
  pub position: u32,
  /// How long it is, in milliseconds. Zero when the player does not say, as for a live stream.
  #[serde(default)]
  pub length: u32,
}

impl NowPlaying {
  /// The same, `later` on: nobody has to be told of time passing.
  pub fn after(mut self, later: Duration) -> Self {
    if self.playing && self.length > 0 {
      let passed = u32::try_from(later.as_millis()).unwrap_or(u32::MAX);
      self.position = self.position.saturating_add(passed).min(self.length);
    }
    self
  }

  /// The same, cut to what fits a frame.
  pub fn fitted(mut self) -> Self {
    for text in [&mut self.title, &mut self.artist, &mut self.player] {
      if let Some((end, _)) = text.char_indices().nth(MAX_TEXT) {
        text.truncate(end);
      }
    }
    if self.art.len() > MAX_ART {
      self.art.clear();
    }
    self
  }
}

/// What one phone is told. Without permission to see it, `track` is left out entirely.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
  pub can_control: bool,
  pub can_see: bool,
  pub track: Option<NowPlaying>,
  /// The computer has switched this phone's microphone or speaker off.
  #[serde(default)]
  pub mic_blocked: bool,
  #[serde(default)]
  pub speaker_blocked: bool,
}

pub fn encode_state(state: &MediaState, out: &mut Vec<u8>) {
  encode(MEDIA_STATE, state, out);
}

pub fn decode_state(plain: &[u8]) -> Option<MediaState> {
  decode(MEDIA_STATE, plain)
}

pub fn encode_action(action: MediaAction, out: &mut Vec<u8>) {
  encode(MEDIA_ACTION, &action, out);
}

pub fn decode_action(plain: &[u8]) -> Option<MediaAction> {
  decode(MEDIA_ACTION, plain)
}

fn encode(tag: u8, value: &impl Serialize, out: &mut Vec<u8>) {
  out.clear();
  out.push(tag);
  // Writing plain data to memory cannot fail.
  let _ = serde_json::to_writer(out, value);
}

fn decode<'a, T: Deserialize<'a>>(tag: u8, plain: &'a [u8]) -> Option<T> {
  match plain.split_first() {
    Some((&first, json)) if first == tag => serde_json::from_slice(json).ok(),
    _ => None,
  }
}
