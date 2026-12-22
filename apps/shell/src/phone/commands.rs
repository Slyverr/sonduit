//! What the web screen can ask for. All run off the main thread, since they touch the network,
//! files or the audio devices.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use sonduit_client::{MediaAction, MediaState, PairedHost, Profile};
use tauri::{AppHandle, Manager, State};

use super::audio::Options;
use super::controls::Controls;
use super::link_view::{LinkView, link_view};
use super::stream::{Stream, Tuning};

#[derive(Default)]
pub struct App {
  controls: Arc<Controls>,
  /// `Some` while connected.
  stream: Mutex<Option<Stream>>,
  /// The computer ended the last connection.
  dismissed: AtomicBool,
  tuning: Mutex<Tuning>,
}

impl App {
  fn tuning(&self) -> Tuning {
    *self.tuning.lock().unwrap_or_else(PoisonError::into_inner)
  }

  fn stream(&self) -> MutexGuard<'_, Option<Stream>> {
    self.stream.lock().unwrap_or_else(PoisonError::into_inner)
  }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
  /// The user asked to be connected.
  running: bool,
  /// The computer is answering.
  linked: bool,
  /// The computer disconnected this phone.
  dismissed: bool,
  round_trip_ms: f32,
  /// How loud each direction has been since the last status, 0 to 1.
  microphone_level: f32,
  speaker_level: f32,
  /// What the computer says is playing.
  media: Option<MediaState>,
  /// The connection figures, while the computer is answering.
  link: Option<LinkView>,
}

fn pairing_file(app: &AppHandle) -> Result<PathBuf, String> {
  let folder = app.path().app_data_dir().map_err(|e| e.to_string())?;
  Ok(folder.join("host.json"))
}

fn paired_host(app: &AppHandle) -> Result<Option<PairedHost>, String> {
  PairedHost::load(&pairing_file(app)?)
}

/// The paired computer's name.
#[tauri::command(async)]
pub fn paired(app: AppHandle) -> Result<Option<String>, String> {
  Ok(paired_host(&app)?.map(|host| host.name))
}

#[tauri::command(async)]
pub fn pair(
  app: AppHandle,
  address: String,
  pin: String,
  name: String,
  key: Option<String>,
) -> Result<String, String> {
  let host = PairedHost::pair(&address, &pin, &name, key.as_deref())?;
  host.save(&pairing_file(&app)?)?;
  Ok(host.name)
}

#[tauri::command(async)]
pub fn forget(app: AppHandle, state: State<'_, App>) -> Result<(), String> {
  state.stream().take();
  match fs::remove_file(pairing_file(&app)?) {
    Err(e) if e.kind() != io::ErrorKind::NotFound => Err(format!("cannot forget: {e}")),
    _ => Ok(()),
  }
}

#[tauri::command(async)]
pub fn connect(app: AppHandle, state: State<'_, App>) -> Result<(), String> {
  let host = paired_host(&app)?.ok_or("pair with a computer first")?;
  let mut stream = state.stream();
  // The old one lets go of the devices before the new one opens them.
  stream.take();
  state.dismissed.store(false, Ordering::Relaxed);
  *stream = Some(Stream::open(&host, &state.controls, state.tuning())?);
  Ok(())
}

#[tauri::command(async)]
pub fn disconnect(state: State<'_, App>) {
  state.stream().take();
}

#[tauri::command(async)]
pub fn set_audio(
  state: State<'_, App>,
  microphone: bool,
  speaker: bool,
  microphone_gain: f32,
  speaker_gain: f32,
) {
  state.controls.microphone.set(microphone, microphone_gain);
  state.controls.speaker.set(speaker, speaker_gain);
}

#[tauri::command(async)]
pub fn status(app: AppHandle, state: State<'_, App>) -> Result<Status, String> {
  let lost = state.stream().as_ref().is_some_and(Stream::lost);
  if lost {
    // Android closed the devices, as when headphones are unplugged: open them again.
    connect(app, state.clone())?;
  }
  let mut stats = state.stream().as_ref().map(Stream::stats);
  if stats.is_some_and(|s| s.dismissed) {
    state.stream().take();
    state.dismissed.store(true, Ordering::Relaxed);
    stats = None;
  }
  // Read even when not running, so an old peak is never shown later.
  let microphone_level = state.controls.microphone.take_level();
  let speaker_level = state.controls.speaker.take_level();
  let linked = stats.is_some_and(|s| s.connected);
  Ok(Status {
    running: stats.is_some(),
    linked,
    dismissed: state.dismissed.load(Ordering::Relaxed),
    round_trip_ms: stats.map_or(0.0, |s| s.rtt_us as f32 / 1000.0),
    microphone_level,
    speaker_level,
    media: state.stream().as_ref().and_then(Stream::media),
    link: stats
      .filter(|s| s.connected)
      .map(|s| link_view(&s, state.tuning().profile, &state.controls)),
  })
}

/// The Audio screen's choices. Changing how the devices are opened reconnects a running link.
#[tauri::command(async)]
pub fn set_tuning(
  app: AppHandle,
  state: State<'_, App>,
  profile: String,
  echo_cancel: bool,
  exclusive: bool,
) -> Result<(), String> {
  let tuning = Tuning {
    profile: match profile.as_str() {
      "low" => Profile::LowLatency,
      "stable" => Profile::Stable,
      _ => Profile::Auto,
    },
    devices: Options {
      echo_cancel,
      exclusive,
    },
  };
  *state.tuning.lock().unwrap_or_else(PoisonError::into_inner) = tuning;
  let reopen = state
    .stream()
    .as_mut()
    .is_some_and(|stream| !stream.retune(tuning));
  if reopen {
    connect(app, state)?;
  }
  Ok(())
}

/// Tells the computer the app is open; true when it asks for a connection.
#[tauri::command(async)]
pub fn announce(app: AppHandle) -> Result<bool, String> {
  match paired_host(&app)? {
    Some(host) => host.announce(),
    None => Ok(false),
  }
}

/// Presses a media button on the computer.
#[tauri::command(async)]
pub fn media(state: State<'_, App>, action: MediaAction) {
  if let Some(stream) = state.stream().as_ref() {
    stream.press(action);
  }
}
