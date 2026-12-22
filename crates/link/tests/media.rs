use sonduit_link::media::{
  MediaAction, MediaState, NowPlaying, decode_action, decode_state, encode_action, encode_state,
};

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
  };
  let mut frame = Vec::new();
  encode_state(&state, &mut frame);
  assert_eq!(decode_state(&frame), Some(state));
  assert_eq!(decode_action(&frame), None);

  encode_action(MediaAction::Next, &mut frame);
  assert_eq!(decode_action(&frame), Some(MediaAction::Next));
  assert_eq!(decode_state(&frame), None);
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
    },
    &mut frame,
  );
  assert!(
    frame.len() <= sonduit_link::packet::MAX_LEN,
    "{}",
    frame.len()
  );
}
