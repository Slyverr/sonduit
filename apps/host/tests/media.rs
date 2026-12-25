//! What `playerctl` prints, which only Linux has.
#![cfg(target_os = "linux")]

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
  let (instance, track) = choose(&lines, "").unwrap();
  assert_eq!(instance, "spotify");
  assert!(track.playing);
  assert_eq!(
    (&*track.artist, &*track.title, &*track.art),
    ("Artist", "Song", "https://img/1")
  );
}

#[test]
fn the_player_already_shown_is_kept() {
  let player = |status, name| line([status, name, name, "", "", ""]);
  let chosen = |lines: [String; 2], shown| choose(&lines.join("\n"), shown).unwrap().0;
  // Nothing playing: the play button resumes what the pause button stopped.
  let paused = || [player("Paused", "vlc"), player("Paused", "mpv")];
  assert_eq!(chosen(paused(), "mpv"), "mpv");
  assert_eq!(chosen(paused(), "gone"), "vlc");
  let both = [player("Playing", "vlc"), player("Playing", "mpv")];
  assert_eq!(chosen(both, "mpv"), "mpv");
  // Another one starting takes over from the paused one.
  let other = [player("Paused", "mpv"), player("Playing", "vlc")];
  assert_eq!(chosen(other, "mpv"), "vlc");
}

#[test]
fn nothing_playing_is_nothing() {
  assert!(choose("", "").is_none());
  assert!(choose(&line(["Stopped", "mpv", "mpv", "", "", ""]), "").is_none());
}
