//! What `playerctl` prints, which only Linux has.
#![cfg(target_os = "linux")]

use std::time::Duration;

use sonduit::media::{choose, differs};
use sonduit_link::protocol::media::NowPlaying;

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
fn how_far_a_track_is_comes_in_milliseconds() {
  let place = |position: &str, length: &str| {
    let line = [
      &*line(["Playing", "mpv", "mpv", "", "Film", ""]),
      position,
      length,
    ]
    .join("\u{1f}");
    let (_, track) = choose(&line, "").unwrap();
    (track.position, track.length)
  };
  assert_eq!(place("337000042", "1973000000"), (337_000, 1_973_000));
  assert_eq!(place("", ""), (0, 0), "a player that does not say");
  assert_eq!(place("-1", "9223372036854775807"), (0, u32::MAX));
}

#[test]
fn phones_are_told_of_a_jump_but_not_of_time_passing() {
  let at = |position| NowPlaying {
    playing: true,
    position,
    length: 60_000,
    ..NowPlaying::default()
  };
  let second = Duration::from_secs(1);
  let told = |new: &NowPlaying| differs(Some(at(10_000)), Some(new), second);

  assert!(!told(&at(11_000)));
  assert!(!told(&at(11_900)), "players round it");
  assert!(told(&at(30_000)));
  assert!(told(&at(0)));
  assert!(told(&NowPlaying {
    playing: false,
    ..at(11_000)
  }));
  assert!(differs(None, Some(&at(0)), second) && differs(Some(at(0)), None, second));
  assert!(!differs(None, None, second));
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
