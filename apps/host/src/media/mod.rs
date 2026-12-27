//! The desktop's media players: what is playing, and pressing its buttons.
//!
//! Each system has a module with the same functions: `follow` (hearing of changes at once, where the
//! system tells), `list` (the players and their tracks), `picture` (a track's cover, where the
//! system hands it over instead of naming it in the track) and `press`.

pub mod account;
pub mod covers;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use std::sync::Arc;
use std::time::{Duration, Instant};

use sonduit_link::protocol::media::{MediaAction, NowPlaying};
use tokio::sync::{mpsc, watch};

use self::covers::Covers;
#[cfg(target_os = "linux")]
use self::linux as system;
#[cfg(windows)]
use self::windows as system;
use crate::stats::LinkHub;

/// How often the players are asked while a phone is connected, besides whenever one reports a
/// change.
const POLL: Duration = Duration::from_secs(1);

/// How far the position may be from where it should be: players round it, and are asked late.
const JUMP_MS: u32 = 1500;

#[cfg(target_os = "linux")]
pub use self::linux::choose;

/// The system's id of a player, and its track.
type Player = (String, NowPlaying);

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
    let mut asked = Instant::now();
    let mut poll = tokio::time::interval(POLL);
    let mut changes = system::follow();
    loop {
      tokio::select! {
        _ = poll.tick() => {}
        change = next(&mut changes) => if change.is_none() {
          changes = None;
          continue;
        },
        action = pressed.recv() => match action {
          Some(action) => system::press(action, &shown).await,
          None => break,
        },
      }
      // Nobody to tell: leave the players alone.
      let found = if phones.any_connected() {
        pick(system::list().await, &shown)
      } else {
        None
      };
      if let Some((player, _)) = &found {
        shown.clone_from(player);
      }
      let track = match found {
        Some((player, mut track)) => {
          let picture = system::picture(&player).await;
          track.art = covers.of(&track, picture).await;
          Some(track)
        }
        None => None,
      };
      let passed = asked.elapsed();
      asked = Instant::now();
      now.send_if_modified(|old| {
        let changed = differs(old.take(), track.as_ref(), passed);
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

/// Whether phones have to be told of `new`, `passed` after `old`. They count the time themselves.
pub fn differs(old: Option<NowPlaying>, new: Option<&NowPlaying>, passed: Duration) -> bool {
  let (Some(old), Some(new)) = (&old, new) else {
    return old.is_some() || new.is_some();
  };
  let expected = old.clone().after(passed);
  let jumped = expected.position.abs_diff(new.position) > JUMP_MS;

  jumped
    || NowPlaying {
      position: new.position,
      ..expected
    } != *new
}

/// Waits for the next change. `None` once there will be no more.
async fn next(changes: &mut Option<mpsc::Receiver<()>>) -> Option<()> {
  match changes {
    Some(changes) => changes.recv().await,
    None => std::future::pending().await,
  }
}

/// Picks the player to show: the one already `shown` if it is playing, else the first one playing,
/// else the one shown, else the first one paused. Staying with the one shown means the phone's
/// play button resumes what its pause button stopped.
fn pick(mut players: Vec<Player>, shown: &str) -> Option<Player> {
  // Stable: what is left in the order the system listed it.
  players.sort_by_key(|(id, track)| (!track.playing, id != shown));
  players.into_iter().next()
}
