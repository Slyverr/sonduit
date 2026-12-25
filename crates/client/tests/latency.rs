use sonduit_client::Profile;

/// 1 ms of speaker audio.
const MS: usize = 48;

#[test]
fn auto_stops_at_what_suits_video_and_stable_covers_longer_stalls() {
  assert_eq!(Profile::Auto.speaker_buffer(20 * MS, 20 * MS).0, 20 * MS);
  assert_eq!(Profile::Auto.speaker_buffer(120 * MS, 120 * MS).0, 60 * MS);
  assert_eq!(Profile::Stable.speaker_buffer(20 * MS, 20 * MS).0, 60 * MS);
  assert_eq!(
    Profile::Stable.speaker_buffer(120 * MS, 120 * MS).0,
    120 * MS
  );

  // A stall the usual figure leaves out is still covered by Stable, and only by it.
  assert_eq!(Profile::Auto.speaker_buffer(20 * MS, 120 * MS).0, 20 * MS);
  assert_eq!(
    Profile::Stable.speaker_buffer(20 * MS, 120 * MS).0,
    120 * MS
  );
}
