// Temporary: measures CI on a code-only change.
//! The desktop's media players, through `playerctl`: what is playing, and pressing its buttons.

pub mod covers;

use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use sonduit_link::protocol::media::{MediaAction, NowPlaying};
use tokio::io::{AsyncBufReadExt, BufReader, Lines};
use tokio::process::{ChildStdout, Command};
use tokio::sync::{mpsc, watch};
use tracing::warn;

use self::covers::Covers;
use crate::stats::LinkHub;

/// How often the players are asked while a phone is connected, besides whenever one reports a
/// change.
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
pub fn watch(phones: Arc<LinkHub>, covers: Arc<Covers>) -> MediaLink {
  let (now, now_rx) = watch::channel(None);
  let (actions, mut pressed) = mpsc::channel(8);
  tokio::spawn(async move {
    // The player the phones were last shown, which is the one their buttons are for.
    let mut shown = String::new();
    let mut poll = tokio::time::interval(POLL);
    let mut changes = follow();
    loop {
      tokio::select! {
        _ = poll.tick() => {}
        line = next_change(&mut changes) => if !line {
          changes = None;
          continue;
        },
        action = pressed.recv() => match action {
          Some(action) => press(action, &shown).await,
          None => break,
        },
      }
      // Nobody to tell: leave the players alone.
      let found = if phones.any_connected() {
        current(&shown).await
      } else {
        None
      };
      if let Some((player, _)) = &found {
        shown.clone_from(player);
      }
      let track = match found {
        Some((_, mut track)) => {
          track.art = covers.publish(track.art).await;
          Some(track)
        }
        None => None,
      };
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

/// A line from `playerctl` whenever a player starts, stops or changes track, so phones hear of it at
/// once. `None` without `playerctl`, which leaves the polling.
fn follow() -> Option<Lines<BufReader<ChildStdout>>> {
  let format = [
    "{{playerInstance}}",
    "{{status}}",
    "{{title}}",
    "{{mpris:artUrl}}",
  ]
  .join(" ");
  let mut child = Command::new("playerctl")
    .args(["--all-players", "--follow", "metadata", "--format", &format])
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .kill_on_drop(true)
    .spawn()
    .ok()?;
  let lines = BufReader::new(child.stdout.take()?).lines();
  // Reaped when it ends; it is killed if the host stops first.
  tokio::spawn(async move { child.wait().await });
  Some(lines)
}

/// Waits for the next line. `false` once there will be no more.
async fn next_change(changes: &mut Option<Lines<BufReader<ChildStdout>>>) -> bool {
  match changes {
    Some(lines) => matches!(lines.next_line().await, Ok(Some(_))),
    None => std::future::pending().await,
  }
}

/// The player to show and its track.
async fn current(shown: &str) -> Option<(String, NowPlaying)> {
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
  choose(&String::from_utf8_lossy(&output.stdout), shown)
}

/// Picks from one line per player: the one already `shown` if it is playing, else the first one
/// playing, else the one shown, else the first one paused. Staying with the one shown means the
/// phone's play button resumes what its pause button stopped.
pub fn choose(lines: &str, shown: &str) -> Option<(String, NowPlaying)> {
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
    let track = NowPlaying {
      playing,
      title,
      artist,
      player,
      art,
    };
    Some((instance, track.fitted()))
  };
  let mut players: Vec<_> = lines.lines().filter_map(parse).collect();
  // Stable: what is left in the order playerctl listed it.
  players.sort_by_key(|(instance, track)| (!track.playing, instance != shown));
  players.into_iter().next()
}
