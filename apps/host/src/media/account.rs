//! The picture of the computer's user, by which their phones show the computer.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use super::covers::Covers;
use crate::system;

/// How often the picture is looked at for a change.
const REFRESH: Duration = Duration::from_secs(10);

/// What to tell phones for the picture, as it is now: a reference to its sealed copy, or nothing.
pub fn watch(covers: Arc<Covers>) -> watch::Receiver<String> {
  let (changed, receiver) = watch::channel(String::new());
  tokio::spawn(async move {
    let mut every = tokio::time::interval(REFRESH);
    while !changed.is_closed() {
      every.tick().await;
      let art = covers.account(&system::account_pictures()).await;
      changed.send_replace(art);
    }
  });
  receiver
}
