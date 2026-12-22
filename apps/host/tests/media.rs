use sonduit::media::choose;

fn line(fields: [&str; 6]) -> String {
  fields.join("\u{1f}")
}

#[test]
fn a_playing_player_wins_over_a_paused_one() {
  let lines = [
    line(["Paused", "vlc", "vlc", "", "Film", ""]),
    line(["Stopped", "mpv", "mpv", "", "", ""]),
    line([
      "Playing",
      "spotify",
      "spotify",
      "Artist",
      "Song",
      "https://img/1",
    ]),
  ]
  .join("\n");
  let (instance, track) = choose(&lines).unwrap();
  assert_eq!(instance, "spotify");
  assert!(track.playing);
  assert_eq!(
    (&*track.artist, &*track.title, &*track.art),
    ("Artist", "Song", "https://img/1")
  );
}

#[test]
fn a_local_cover_is_left_out_and_nothing_playing_is_nothing() {
  let lines = line(["Paused", "vlc", "vlc", "", "Film", "file:///tmp/cover.png"]);
  assert_eq!(choose(&lines).unwrap().1.art, "");
  assert!(choose("").is_none());
  assert!(choose(&line(["Stopped", "mpv", "mpv", "", "", ""])).is_none());
}
