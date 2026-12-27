//! Windows: players that show up in the system's media controls.

use std::time::{SystemTime, UNIX_EPOCH};

use sonduit_link::crypto::cover::MAX_COVER;
use sonduit_link::protocol::media::{MediaAction, NowPlaying};
use tokio::sync::mpsc;
use tokio::task::spawn_blocking;
use tracing::warn;
use windows::Media::Control::{
  GlobalSystemMediaTransportControlsSession as Session,
  GlobalSystemMediaTransportControlsSessionManager as Manager,
  GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;
use windows::core::Result;

use super::Player;

/// The start of 1970 in Windows' time: tenths of a microsecond since 1601.
const UNIX_TICKS: i64 = 116_444_736_000_000_000;

/// Polling is enough: asking costs no new process here.
pub fn follow() -> Option<mpsc::Receiver<()>> {
  None
}

/// The players that are playing or paused.
pub async fn list() -> Vec<Player> {
  let listed = spawn_blocking(|| Ok(sessions()?.iter().filter_map(player).collect()));
  match listed.await {
    Ok(Ok(players)) => players,
    // Said when a button is pressed: this is asked every second.
    Ok(Err::<_, windows::core::Error>(_)) | Err(_) => Vec::new(),
  }
}

/// The cover of the player's track. Asked for each time: players often add it after the title.
pub async fn picture(player: &str) -> Option<Vec<u8>> {
  let player = player.to_string();
  let read = spawn_blocking(move || -> Result<Option<Vec<u8>>> {
    let Some(session) = find(&sessions()?, &player).cloned() else {
      return Ok(None);
    };
    let properties = session.TryGetMediaPropertiesAsync()?.join()?;
    let stream = properties.Thumbnail()?.OpenReadAsync()?.join()?;
    let Ok(size @ 1..=MAX_COVER) = usize::try_from(stream.Size()?) else {
      return Ok(None);
    };
    let reader = DataReader::CreateDataReader(&stream)?;
    let loaded = reader.LoadAsync(size as u32)?.join()?;
    let mut picture = vec![0; loaded as usize];
    reader.ReadBytes(&mut picture)?;
    Ok(Some(picture))
  });
  // A track without a cover is an error to Windows.
  read.await.ok()?.ok()?
}

pub async fn press(action: MediaAction, player: &str) {
  let player = player.to_string();
  let pressed = spawn_blocking(move || -> Result<()> {
    let sessions = sessions()?;
    if let Some(session) = find(&sessions, &player).or(sessions.first()) {
      match action {
        MediaAction::PlayPause => session.TryTogglePlayPauseAsync()?.join()?,
        MediaAction::Pause => session.TryPauseAsync()?.join()?,
        MediaAction::Next => session.TrySkipNextAsync()?.join()?,
        MediaAction::Previous => session.TrySkipPreviousAsync()?.join()?,
      };
    }
    Ok(())
  });
  if let Ok(Err(e)) = pressed.await {
    warn!("Cannot control media players: {e}");
  }
}

fn sessions() -> Result<Vec<Session>> {
  let _ = wasapi::initialize_mta();
  let sessions = Manager::RequestAsync()?.join()?.GetSessions()?;
  Ok(sessions.into_iter().collect())
}

fn find<'a>(sessions: &'a [Session], player: &str) -> Option<&'a Session> {
  sessions
    .iter()
    .find(|session| id(session).is_some_and(|id| id == player))
}

/// The app a session belongs to.
fn id(session: &Session) -> Option<String> {
  Some(session.SourceAppUserModelId().ok()?.to_string())
}

fn player(session: &Session) -> Option<Player> {
  let playing = match session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()? {
    Status::Playing => true,
    Status::Paused => false,
    _ => return None,
  };
  let properties = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
  let id = id(session)?;
  let (position, length) = timeline(session, playing).unwrap_or_default();
  let track = NowPlaying {
    playing,
    title: properties.Title().ok()?.to_string(),
    artist: properties.Artist().ok()?.to_string(),
    player: id.strip_suffix(".exe").unwrap_or(&id).to_string(),
    art: String::new(),
    position,
    length,
  };
  Some((id, track.fitted()))
}

/// How far the track is and how long it is, in milliseconds. Apps say where they are only now and
/// then, so the time since counts too.
fn timeline(session: &Session, playing: bool) -> Result<(u32, u32)> {
  let timeline = session.GetTimelineProperties()?;
  let start = timeline.StartTime()?.Duration;
  let length = timeline.EndTime()?.Duration - start;
  let mut position = timeline.Position()?.Duration - start;

  if playing {
    let now = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .unwrap_or_default();
    let now = i64::try_from(now.as_nanos() / 100).unwrap_or(i64::MAX - UNIX_TICKS) + UNIX_TICKS;
    position += (now - timeline.LastUpdatedTime()?.UniversalTime).max(0);
  }

  let millis = |ticks: i64| u32::try_from(ticks.max(0) / 10_000).unwrap_or(u32::MAX);
  Ok((millis(position.min(length)), millis(length)))
}
