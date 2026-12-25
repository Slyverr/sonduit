//! The covers of the last tracks shown to phones. Some are on the web, where phones fetch them. The
//! others are files on this computer or handed over by the system, and phones get a sealed copy.

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use sonduit_link::crypto::cover::{CoverRef, MAX_COVER};
use sonduit_link::protocol::media::NowPlaying;

use crate::system;

/// How many covers are kept, for going back to an earlier track.
const KEPT: usize = 8;

/// What tells one cover from another.
#[derive(PartialEq)]
enum Source {
  /// The file and when it was written: players reuse names.
  File(PathBuf, SystemTime),
  /// The hash of a picture the system handed over.
  Picture(u64),
}

struct Cover {
  source: Source,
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
  /// What to tell phones for a track's cover, which is `picture` where the system hands it over.
  /// Browsers stop naming the cover of a track they come back to, so the one it had before is used
  /// then.
  pub async fn of(&self, track: &NowPlaying, picture: Option<Vec<u8>>) -> String {
    let art = match picture {
      Some(picture) => self.seal_picture(&picture).unwrap_or_default(),
      None => self.publish(track.art.clone()).await,
    };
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
      Some(path) => self
        .seal_file(&percent_decoded(path))
        .await
        .unwrap_or_default(),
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

  fn seal_picture(&self, picture: &[u8]) -> Option<String> {
    let mut hash = DefaultHasher::new();
    picture.hash(&mut hash);
    let source = Source::Picture(hash.finish());
    self
      .already_sealed(&source)
      .or_else(|| self.seal(source, picture))
  }

  async fn seal_file(&self, path: &Path) -> Option<String> {
    let found = tokio::fs::metadata(path).await.ok()?;
    if !found.is_file() || found.len() > MAX_COVER as u64 {
      return None;
    }
    let source = Source::File(path.to_path_buf(), found.modified().ok()?);
    if let Some(art) = self.already_sealed(&source) {
      return Some(art);
    }
    self.seal(source, &tokio::fs::read(path).await.ok()?)
  }

  /// Whatever a player names, only a picture leaves this computer.
  fn seal(&self, source: Source, file: &[u8]) -> Option<String> {
    if !is_image(file) {
      return None;
    }
    let (reference, sealed) = CoverRef::seal(file)?;
    let art = reference.to_art();
    let cover = Cover {
      source,
      reference,
      sealed: Arc::new(sealed),
    };
    keep(&mut lock(&self.sealed), cover);
    Some(art)
  }

  /// The reference of a cover sealed before, which counts as the newest again.
  fn already_sealed(&self, source: &Source) -> Option<String> {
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
  system::path_from_bytes(bytes)
}
