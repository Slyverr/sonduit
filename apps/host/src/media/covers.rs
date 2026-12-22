//! The cover of the track shown to phones, when it is a file on this computer (browsers and local
//! players keep theirs so). One at a time: the current one.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use sonduit_link::crypto::cover::{CoverRef, MAX_COVER};

struct Cover {
  /// The file and when it was written: players reuse names.
  source: (PathBuf, SystemTime),
  reference: CoverRef,
  sealed: Arc<Vec<u8>>,
}

#[derive(Default)]
pub struct Covers {
  current: Mutex<Option<Cover>>,
}

impl Covers {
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

  /// The sealed bytes behind `token`, while that cover is the current one.
  pub fn sealed(&self, token: &str) -> Option<Arc<Vec<u8>>> {
    self
      .current()
      .as_ref()
      .filter(|cover| cover.reference.token == token)
      .map(|cover| Arc::clone(&cover.sealed))
  }

  fn current(&self) -> MutexGuard<'_, Option<Cover>> {
    self.current.lock().unwrap_or_else(PoisonError::into_inner)
  }

  async fn seal(&self, path: &Path) -> Option<String> {
    let found = tokio::fs::metadata(path).await.ok()?;
    if !found.is_file() || found.len() > MAX_COVER as u64 {
      return None;
    }
    let source = (path.to_path_buf(), found.modified().ok()?);
    if let Some(cover) = self.current().as_ref().filter(|c| c.source == source) {
      return Some(cover.reference.to_art());
    }
    let file = tokio::fs::read(path).await.ok()?;
    // Whatever a player names, only a picture leaves this computer.
    if !is_image(&file) {
      return None;
    }
    let (reference, sealed) = CoverRef::seal(&file)?;
    let art = reference.to_art();
    *self.current() = Some(Cover {
      source,
      reference,
      sealed: Arc::new(sealed),
    });
    Some(art)
  }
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
