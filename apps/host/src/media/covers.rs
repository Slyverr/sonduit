//! The covers of the last tracks shown to phones. Browsers and local players keep theirs in files on
//! this computer, which phones get a sealed copy of.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use sonduit_link::crypto::cover::{CoverRef, MAX_COVER};
use sonduit_link::protocol::media::NowPlaying;

/// How many covers are kept, for going back to an earlier track.
const KEPT: usize = 8;

struct Cover {
  /// The file and when it was written: players reuse names.
  source: (PathBuf, SystemTime),
  reference: CoverRef,
  sealed: Arc<Vec<u8>>,
}

/// A track, told apart by its player, artist and title.
type TrackKey = [String; 3];

#[derive(Default)]
pub struct Covers {
  /// Newest last, as are the tracks.
  sealed: Mutex<VecDeque<Cover>>,
  tracks: Mutex<VecDeque<(TrackKey, String)>>,
}

impl Covers {
  /// What to tell phones for a track's cover. Browsers stop naming the cover of a track they come
  /// back to, so the one it had before is used then.
  pub async fn of(&self, track: &NowPlaying) -> String {
    let art = self.publish(track.art.clone()).await;
    if track.title.is_empty() {
      return art;
    }

    let key = [&track.player, &track.artist, &track.title].map(String::clone);
    let mut tracks = lock(&self.tracks);
    let known = tracks
      .iter()
      .position(|(track, _)| *track == key)
      .and_then(|at| tracks.remove(at));
    let art = match known {
      Some((_, before)) if art.is_empty() => before,
      _ => art,
    };

    if !art.is_empty() {
      keep(&mut tracks, (key, art.clone()));
    }
    art
  }

  /// What to tell phones for a player's `art`: a web address as it is, a local image as a
  /// reference to its sealed copy, anything else nothing.
  pub async fn publish(&self, art: String) -> String {
    if art.starts_with("https://") || art.starts_with("http://") {
      return art;
    }
    match art.strip_prefix("file://") {
      Some(path) => self.seal(&percent_decoded(path)).await.unwrap_or_default(),
      None => String::new(),
    }
  }

  /// The sealed bytes behind `token`, while that cover is kept.
  pub fn sealed(&self, token: &str) -> Option<Arc<Vec<u8>>> {
    lock(&self.sealed)
      .iter()
      .find(|cover| cover.reference.token == token)
      .map(|cover| Arc::clone(&cover.sealed))
  }

  async fn seal(&self, path: &Path) -> Option<String> {
    let found = tokio::fs::metadata(path).await.ok()?;
    if !found.is_file() || found.len() > MAX_COVER as u64 {
      return None;
    }
    let source = (path.to_path_buf(), found.modified().ok()?);
    if let Some(art) = self.already_sealed(&source) {
      return Some(art);
    }
    let file = tokio::fs::read(path).await.ok()?;
    // Whatever a player names, only a picture leaves this computer.
    if !is_image(&file) {
      return None;
    }
    let (reference, sealed) = CoverRef::seal(&file)?;
    let art = reference.to_art();
    let cover = Cover {
      source,
      reference,
      sealed: Arc::new(sealed),
    };
    keep(&mut lock(&self.sealed), cover);
    Some(art)
  }

  /// The reference of a file sealed before, which counts as the newest again.
  fn already_sealed(&self, source: &(PathBuf, SystemTime)) -> Option<String> {
    let mut sealed = lock(&self.sealed);
    let at = sealed.iter().position(|cover| cover.source == *source)?;
    let cover = sealed.remove(at)?;
    let art = cover.reference.to_art();
    sealed.push_back(cover);
    Some(art)
  }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
  shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Adds the newest, letting go of the oldest.
fn keep<T>(kept: &mut VecDeque<T>, newest: T) {
  if kept.len() == KEPT {
    kept.pop_front();
  }
  kept.push_back(newest);
}

fn is_image(file: &[u8]) -> bool {
  file.starts_with(b"\x89PNG")
    || file.starts_with(b"\xff\xd8\xff")
    || file.starts_with(b"GIF8")
    || (file.starts_with(b"RIFF") && file.get(8..12) == Some(b"WEBP"))
}

/// The path of a `file://` address, which writes some characters as `%xx`.
fn percent_decoded(path: &str) -> PathBuf {
  let mut bytes = Vec::with_capacity(path.len());
  let mut rest = path.as_bytes();
  while let Some((&byte, after)) = rest.split_first() {
    let escaped = (byte == b'%')
      .then(|| after.get(..2))
      .flatten()
      .and_then(|hex| std::str::from_utf8(hex).ok())
      .and_then(|hex| u8::from_str_radix(hex, 16).ok());
    match escaped {
      Some(decoded) => {
        bytes.push(decoded);
        rest = &after[2..];
      }
      None => {
        bytes.push(byte);
        rest = after;
      }
    }
  }
  PathBuf::from(OsString::from_vec(bytes))
}
