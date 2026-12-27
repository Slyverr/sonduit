use std::time::Duration;

use sonduit_link::protocol::media::{
  MediaAction, MediaState, NowPlaying, decode_action, decode_state, encode_action, encode_state,
};

#[test]
fn a_computer_that_says_nothing_of_blocking_blocks_nothing() {
  let mut frame = vec![sonduit_link::protocol::packet::MEDIA_STATE];
  frame.extend_from_slice(br#"{"canControl":true,"canSee":true,"track":null}"#);
  let state = decode_state(&frame).unwrap();
  assert!(!state.mic_blocked && !state.speaker_blocked);
}

#[test]
fn state_and_buttons_round_trip_and_are_not_mistaken_for_each_other() {
  let state = MediaState {
    can_control: true,
    can_see: true,
    track: Some(NowPlaying {
      playing: true,
      title: "Song".to_string(),
      ..NowPlaying::default()
    }),
    ..MediaState::default()
  };
  let mut frame = Vec::new();
  encode_state(&state, &mut frame);
  assert_eq!(decode_state(&frame), Some(state));
  assert_eq!(decode_action(&frame), None);

  for action in [
    MediaAction::PlayPause,
    MediaAction::Pause,
    MediaAction::Next,
  ] {
    encode_action(action, &mut frame);
    assert_eq!(decode_action(&frame), Some(action));
  }
  assert_eq!(decode_state(&frame), None);
}

#[test]
fn a_track_moves_on_only_while_it_plays_and_has_a_length() {
  let track = |playing, length| NowPlaying {
    playing,
    position: 1000,
    length,
    ..NowPlaying::default()
  };
  let after = |track: NowPlaying| track.after(Duration::from_secs(2)).position;

  assert_eq!(after(track(true, 60_000)), 3000);
  assert_eq!(after(track(true, 2000)), 2000, "stops at the end");
  assert_eq!(after(track(false, 60_000)), 1000);
  assert_eq!(after(track(true, 0)), 1000);
}

#[test]
fn a_computer_that_does_not_say_how_far_it_is_still_shows_its_track() {
  let mut frame = vec![sonduit_link::protocol::packet::MEDIA_STATE];
  frame.extend_from_slice(
    br#"{"canControl":true,"canSee":true,"track":{"playing":true,"title":"Song","artist":"","player":"","art":""}}"#,
  );
  let track = decode_state(&frame).unwrap().track.unwrap();
  assert_eq!((track.position, track.length), (0, 0));
}

#[test]
fn the_longest_track_fits_one_datagram() {
  // Four bytes a character, and quotes that JSON has to escape.
  let long = "𝄞\"".repeat(1000);
  let track = NowPlaying {
    playing: true,
    title: long.clone(),
    artist: long.clone(),
    player: long.clone(),
    art: format!("https://{}", "a".repeat(2000)),
    position: u32::MAX,
    length: u32::MAX,
  }
  .fitted();
  assert_eq!(track.title.chars().count(), 100);
  assert!(track.art.is_empty());
  let mut frame = Vec::new();
  encode_state(
    &MediaState {
      can_control: true,
      can_see: true,
      track: Some(track),
      ..MediaState::default()
    },
    &mut frame,
  );
  assert!(
    frame.len() <= sonduit_link::protocol::packet::MAX_LEN,
    "{}",
    frame.len()
  );
}
