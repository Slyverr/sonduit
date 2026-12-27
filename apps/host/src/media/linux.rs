//! Linux: players that speak MPRIS, through `playerctl`.

use std::process::Stdio;

use sonduit_link::protocol::media::{MediaAction, NowPlaying};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tracing::warn;

use super::{Player, pick};

/// Between the fields of a line; no title contains it.
const SEPARATOR: char = '\u{1f}';

pub async fn press(action: MediaAction, player: &str) {
  let command = match action {
    MediaAction::PlayPause => "play-pause",
    MediaAction::Pause => "pause",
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

/// Tells whenever a player starts, stops or changes track, so phones hear of it at once. `None`
/// without `playerctl`, which leaves the polling.
pub fn follow() -> Option<mpsc::Receiver<()>> {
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
  let mut lines = BufReader::new(child.stdout.take()?).lines();
  let (tell, told) = mpsc::channel(1);
  // `playerctl` is killed if the host stops first.
  tokio::spawn(async move {
    while let Ok(Some(_)) = lines.next_line().await {
      // One that is still waiting to be heard says enough.
      if let Err(mpsc::error::TrySendError::Closed(())) = tell.try_send(()) {
        break;
      }
    }
    let _ = child.kill().await;
  });
  Some(told)
}

/// The players that are playing or paused.
pub async fn list() -> Vec<Player> {
  let format = [
    "{{status}}",
    "{{playerInstance}}",
    "{{playerName}}",
    "{{artist}}",
    "{{title}}",
    "{{mpris:artUrl}}",
    "{{position}}",
    "{{mpris:length}}",
  ]
  .join(&SEPARATOR.to_string());
  let output = Command::new("playerctl")
    .args(["--all-players", "metadata", "--format", &format])
    .output()
    .await;
  output.map_or_else(
    |_| Vec::new(),
    |output| parse(&String::from_utf8_lossy(&output.stdout)),
  )
}

/// Players name their covers instead.
#[expect(clippy::unused_async, reason = "the same on every system")]
pub async fn picture(_player: &str) -> Option<Vec<u8>> {
  None
}

/// The one to show, out of `playerctl`'s `lines`.
pub fn choose(lines: &str, shown: &str) -> Option<Player> {
  pick(parse(lines), shown)
}

fn millis(us: u64) -> u32 {
  u32::try_from(us / 1000).unwrap_or(u32::MAX)
}

/// One line per player.
fn parse(lines: &str) -> Vec<Player> {
  let parse = |line: &str| {
    let mut fields = line.split(SEPARATOR);
    let status = fields.next()?;
    let instance = fields.next()?.to_string();
    let [player, artist, title, art] = [(); 4].map(|()| fields.next().unwrap_or("").to_string());
    // In microseconds; nothing from a player that does not know.
    let [position, length] = [(); 2].map(|()| {
      fields
        .next()
        .and_then(|us| us.parse().ok())
        .map_or(0, millis)
    });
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
      position,
      length,
    };
    Some((instance, track.fitted()))
  };
  lines.lines().filter_map(parse).collect()
}
