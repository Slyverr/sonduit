//! The desktop's media players, through `playerctl`: what is playing, and pressing its buttons.

use std::sync::Arc;
use std::time::Duration;

use sonduit_link::media::{MediaAction, NowPlaying};
use tokio::process::Command;
use tokio::sync::{mpsc, watch};
use tracing::warn;

use crate::stats::LinkHub;

/// How often the players are asked while a phone is connected.
const POLL: Duration = Duration::from_secs(1);
/// Between the fields of a line; no title contains it.
const SEPARATOR: char = '\u{1f}';

/// The audio server's side of the players.
pub struct MediaLink {
  /// `None` while nothing is playing or paused.
  pub now: watch::Receiver<Option<NowPlaying>>,
  /// Buttons pressed on phones.
  pub actions: mpsc::Sender<MediaAction>,
}

/// Follows the players and presses their buttons until the returned link is dropped.
pub fn watch(phones: Arc<LinkHub>) -> MediaLink {
  let (now, now_rx) = watch::channel(None);
  let (actions, mut pressed) = mpsc::channel(8);
  tokio::spawn(async move {
    // The player the phones were last shown, which is the one their buttons are for.
    let mut shown = String::new();
    let mut poll = tokio::time::interval(POLL);
    loop {
      tokio::select! {
        _ = poll.tick() => {}
        action = pressed.recv() => match action {
          Some(action) => press(action, &shown).await,
          None => break,
        },
      }
      // Nobody to tell: leave the players alone.
      let found = if phones.any_connected() {
        current().await
      } else {
        None
      };
      if let Some((player, _)) = &found {
        shown.clone_from(player);
      }
      let track = found.map(|(_, track)| track);
      now.send_if_modified(|old| {
        let changed = *old != track;
        *old = track;
        changed
      });
    }
  });
  MediaLink {
    now: now_rx,
    actions,
  }
}

async fn press(action: MediaAction, player: &str) {
  let command = match action {
    MediaAction::PlayPause => "play-pause",
    MediaAction::Next => "next",
    MediaAction::Previous => "previous",
  };
  let mut playerctl = Command::new("playerctl");
  if !player.is_empty() {
    playerctl.arg(format!("--player={player}"));
  }
  if let Err(e) = playerctl.arg(command).status().await {
    warn!("Cannot control media players (is playerctl installed?): {e}");
  }
}

/// The player to show and its track.
async fn current() -> Option<(String, NowPlaying)> {
  let format = [
    "{{status}}",
    "{{playerInstance}}",
    "{{playerName}}",
    "{{artist}}",
    "{{title}}",
    "{{mpris:artUrl}}",
  ]
  .join(&SEPARATOR.to_string());
  let output = Command::new("playerctl")
    .args(["--all-players", "metadata", "--format", &format])
    .output()
    .await
    .ok()?;
  choose(&String::from_utf8_lossy(&output.stdout))
}

/// Picks from one line per player: the first one playing, else the first one paused.
pub fn choose(lines: &str) -> Option<(String, NowPlaying)> {
  let parse = |line: &str| {
    let mut fields = line.split(SEPARATOR);
    let status = fields.next()?;
    let instance = fields.next()?.to_string();
    let [player, artist, title, art] = [(); 4].map(|()| fields.next().unwrap_or("").to_string());
    let playing = match status {
      "Playing" => true,
      "Paused" => false,
      _ => return None,
    };
    // Covers kept in local files cannot be reached from a phone.
    let art = if art.starts_with("https://") || art.starts_with("http://") {
      art
    } else {
      String::new()
    };
    let track = NowPlaying {
      playing,
      title,
      artist,
      player,
      art,
    };
    Some((instance, track.fitted()))
  };
  let players: Vec<_> = lines.lines().filter_map(parse).collect();
  let playing = players.iter().position(|(_, track)| track.playing);
  players.into_iter().nth(playing.unwrap_or(0))
}
