//! What the web screen can ask for. All run off the main thread, since they touch the network,
//! files or the audio devices.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use sonduit_client::PairedHost;
use tauri::{AppHandle, Manager, State};

use crate::stream::{Stream, Switches};

#[derive(Default)]
pub struct App {
  switches: Arc<Switches>,
  /// `Some` while connected.
  stream: Mutex<Option<Stream>>,
  /// The computer ended the last connection.
  dismissed: AtomicBool,
}

impl App {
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
pub fn pair(app: AppHandle, address: String, pin: String, name: String) -> Result<String, String> {
  let host = PairedHost::pair(&address, &pin, &name)?;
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
  *stream = Some(Stream::open(&host, &state.switches)?);
  Ok(())
}

#[tauri::command(async)]
pub fn disconnect(state: State<'_, App>) {
  state.stream().take();
}

#[tauri::command(async)]
pub fn set_audio(state: State<'_, App>, microphone: bool, speaker: bool) {
  state.switches.set(microphone, speaker);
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
  Ok(Status {
    running: stats.is_some(),
    linked: stats.is_some_and(|s| s.connected),
    dismissed: state.dismissed.load(Ordering::Relaxed),
    round_trip_ms: stats.map_or(0.0, |s| s.rtt_us as f32 / 1000.0),
  })
}
