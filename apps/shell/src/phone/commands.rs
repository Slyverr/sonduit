//! What the web screen can ask for. All run off the main thread, since they touch the network,
//! files or the audio devices.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use sonduit_client::{MediaAction, MediaState, PairedHost, PairedHosts, Profile};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

use super::controls::Controls;
use super::link_view::{LinkView, link_view};
use super::stream::{OpenError, Stream};
use super::testing;

/// Between attempts at opening the devices again.
const RETRY: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct App {
  controls: Arc<Controls>,
  /// `Some` while the devices are open.
  stream: Mutex<Option<Stream>>,
  /// The user asked to be connected, which stands while the devices cannot be opened.
  wanted: AtomicBool,
  /// Android refused the devices at the last attempt.
  refused: AtomicBool,
  /// When opening them again was last tried.
  retried: Mutex<Option<Instant>>,
  /// The computer ended the last connection.
  dismissed: AtomicBool,
  profile: Mutex<Profile>,
  /// Held while the stored pairings are read, changed and written.
  pairings: Mutex<()>,
}

impl App {
  fn profile(&self) -> Profile {
    *self.profile.lock().unwrap_or_else(PoisonError::into_inner)
  }

  fn stream(&self) -> MutexGuard<'_, Option<Stream>> {
    self.stream.lock().unwrap_or_else(PoisonError::into_inner)
  }

  /// Ends the link: nothing opens it again but the user.
  fn end(&self) {
    let mut stream = self.stream();
    self.wanted.store(false, Ordering::Relaxed);
    stream.take();
  }

  /// Whether it is time for another attempt, which this then counts as.
  fn retry_due(&self) -> bool {
    let mut retried = self.retried.lock().unwrap_or_else(PoisonError::into_inner);
    let due = retried.is_none_or(|at| at.elapsed() >= RETRY);
    if due {
      *retried = Some(Instant::now());
    }
    due
  }
}

/// Opens the link to the selected computer into `stream`, in place of what it holds.
fn open(app: &AppHandle, state: &App, stream: &mut Option<Stream>) -> Result<(), String> {
  let hosts = paired_hosts(app)?;
  let host = hosts.selected().ok_or("pair with a computer first")?;
  // The old one lets go of the devices before the new one opens them.
  stream.take();
  state.dismissed.store(false, Ordering::Relaxed);
  let opened = Stream::open(host, &state.controls, state.profile());
  let refused = matches!(opened, Err(OpenError::Devices(_)));
  state.refused.store(refused, Ordering::Relaxed);
  *stream = Some(opened?);
  Ok(())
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
  /// Android is refusing the audio devices, which keep being asked for.
  devices_refused: bool,
  round_trip_ms: f32,
  /// Whether the link goes through USB tethering, once the computer has said.
  over_usb: Option<bool>,
  /// How loud each direction has been since the last status, 0 to 1.
  microphone_level: f32,
  speaker_level: f32,
  /// The microphone is giving nothing but zeros.
  microphone_silent: bool,
  /// What the computer says is playing.
  media: Option<MediaState>,
  /// The picture of the computer's user, once it has said.
  picture: Option<Picture>,
  /// The connection figures, while the computer is answering.
  link: Option<LinkView>,
}

#[derive(Serialize)]
pub struct Picture {
  /// The computer's id.
  host: String,
  /// The reference [`cover`] takes, empty when there is no picture.
  art: String,
}

fn pairing_file(app: &AppHandle) -> Result<PathBuf, String> {
  let folder = app.path().app_data_dir().map_err(|e| e.to_string())?;
  Ok(folder.join("hosts.json"))
}

fn paired_hosts(app: &AppHandle) -> Result<PairedHosts, String> {
  PairedHosts::load(&pairing_file(app)?)
}

/// Reads the pairings, applies `change` and stores them.
fn change_hosts(app: &AppHandle, change: impl FnOnce(&mut PairedHosts)) -> Result<(), String> {
  let state = app.state::<App>();
  // Or an older list could be written over a newer one.
  let _held = state
    .pairings
    .lock()
    .unwrap_or_else(PoisonError::into_inner);
  let mut hosts = paired_hosts(app)?;
  change(&mut hosts);
  hosts.save(&pairing_file(app)?)
}

#[derive(Serialize)]
pub struct Computer {
  id: String,
  name: String,
}

#[derive(Serialize)]
pub struct Computers {
  all: Vec<Computer>,
  /// The id of the one to connect to.
  selected: Option<String>,
}

/// The paired computers.
#[tauri::command(async)]
pub fn computers(app: AppHandle) -> Result<Computers, String> {
  let hosts = paired_hosts(&app)?;
  Ok(Computers {
    all: hosts
      .all()
      .iter()
      .map(|host| Computer {
        id: host.id().to_string(),
        name: host.name.clone(),
      })
      .collect(),
    selected: hosts.selected().map(|host| host.id().to_string()),
  })
}

#[tauri::command(async)]
pub fn pair(
  app: AppHandle,
  state: State<'_, App>,
  address: String,
  pin: String,
  name: String,
  key: Option<String>,
) -> Result<(), String> {
  let host = PairedHost::pair(&address, &pin, &name, key.as_deref())?;
  // The newly paired computer is selected, so a link to another one ends.
  state.end();
  change_hosts(&app, |hosts| hosts.add(host))
}

/// Selects the computer to connect to, ending any link.
#[tauri::command(async)]
pub fn select(app: AppHandle, state: State<'_, App>, id: String) -> Result<(), String> {
  state.end();
  state.dismissed.store(false, Ordering::Relaxed);
  change_hosts(&app, |hosts| {
    hosts.select(&id);
  })
}

#[tauri::command(async)]
pub fn forget(app: AppHandle, state: State<'_, App>, id: String) -> Result<(), String> {
  let hosts = paired_hosts(&app)?;
  if hosts.selected().is_some_and(|host| host.id() == id) {
    state.end();
  }
  if let Some(host) = hosts.all().iter().find(|host| host.id() == id) {
    host.unpair();
  }
  change_hosts(&app, |hosts| hosts.forget(&id))
}

#[tauri::command(async)]
pub fn connect(app: AppHandle, state: State<'_, App>) -> Result<(), String> {
  let mut stream = state.stream();
  open(&app, &state, &mut stream)?;
  state.wanted.store(true, Ordering::Relaxed);
  Ok(())
}

#[tauri::command(async)]
pub fn disconnect(state: State<'_, App>) {
  state.end();
}

#[tauri::command(async)]
pub fn set_audio(
  state: State<'_, App>,
  microphone: bool,
  speaker: bool,
  microphone_gain: f32,
  speaker_gain: f32,
  record: bool,
  echo_cancel: bool,
) {
  state.controls.microphone.set(microphone, microphone_gain);
  state.controls.speaker.set(speaker, speaker_gain);
  state
    .controls
    .microphone_closed
    .store(!record, Ordering::Relaxed);
  state
    .controls
    .microphone_raw
    .store(!echo_cancel, Ordering::Relaxed);
  if let Some(stream) = state.stream().as_mut() {
    stream.apply_microphone();
  }
}

#[tauri::command(async)]
pub fn status(app: AppHandle, state: State<'_, App>) -> Result<Status, String> {
  testing::report();
  let learned = {
    let mut stream = state.stream();
    // Android closed the devices, as when headphones are unplugged: open them again, and keep
    // trying if it will not give them back yet.
    if state.wanted.load(Ordering::Relaxed)
      && stream.as_ref().is_none_or(Stream::lost)
      && state.retry_due()
    {
      // A failure is shown, and tried again shortly.
      match stream.as_mut() {
        Some(stream) => {
          let refused = stream.reopen_devices().is_err();
          state.refused.store(refused, Ordering::Relaxed);
        }
        None => {
          let _ = open(&app, &state, &mut stream);
        }
      }
    }
    stream.as_mut().and_then(Stream::new_addresses)
  };
  if let Some((id, addresses)) = learned {
    // Without them the next link starts from the paired address, which still works.
    if let Err(e) = change_hosts(&app, |hosts| {
      hosts.learn(&id, &addresses);
    }) {
      eprintln!("{e}");
    }
  }
  let mut stats = state.stream().as_ref().map(Stream::stats);
  if stats.is_some_and(|s| s.dismissed) {
    state.end();
    state.dismissed.store(true, Ordering::Relaxed);
    stats = None;
  }
  // Read even when not running, so an old peak is never shown later.
  let microphone_level = state.controls.microphone.take_level();
  let speaker_level = state.controls.speaker.take_level();
  let running = state.wanted.load(Ordering::Relaxed);
  // One no longer wanted, as a microphone switched off, is not refused any more.
  let missing = state.stream().as_ref().is_none_or(Stream::lost);
  let linked = stats.is_some_and(|s| s.connected);
  // Read before the answer is put together: the lock would be held until it is.
  let (media, picture) = state
    .stream()
    .as_ref()
    .map_or((None, None), |stream| (stream.media(), stream.picture()));
  Ok(Status {
    running,
    linked,
    dismissed: state.dismissed.load(Ordering::Relaxed),
    devices_refused: running && missing && state.refused.load(Ordering::Relaxed),
    round_trip_ms: stats.map_or(0.0, |s| s.rtt_us as f32 / 1000.0),
    over_usb: linked
      .then(|| state.stream().as_ref().and_then(Stream::over_usb))
      .flatten(),
    microphone_level,
    speaker_level,
    microphone_silent: stats.is_some() && state.controls.microphone_silent.load(Ordering::Relaxed),
    media,
    picture: picture.map(|(host, art)| Picture { host, art }),
    link: stats
      .filter(|s| s.connected)
      .map(|s| link_view(&s, state.profile(), &state.controls)),
  })
}

/// The Audio screen's choice between less delay and fewer gaps.
#[tauri::command(async)]
pub fn set_profile(state: State<'_, App>, profile: String) {
  let profile = match profile.as_str() {
    "low" => Profile::LowLatency,
    "stable" => Profile::Stable,
    _ => Profile::Auto,
  };
  *state.profile.lock().unwrap_or_else(PoisonError::into_inner) = profile;

  if let Some(stream) = state.stream().as_ref() {
    stream.set_profile(profile);
  }
}

/// Tells the paired computers the app is open. The id of one asking for a connection.
#[tauri::command(async)]
pub fn announce(app: AppHandle) -> Result<Option<String>, String> {
  let hosts = paired_hosts(&app)?;
  Ok(hosts.announce().map(|host| host.id().to_string()))
}

/// The image behind a `cover:` reference, a track's or the user's picture. Empty when the computer
/// no longer has it.
#[tauri::command(async)]
pub fn cover(app: AppHandle, state: State<'_, App>, art: String) -> Result<Response, String> {
  let hosts = paired_hosts(&app)?;
  let via = state.stream().as_ref().and_then(Stream::server);
  let image = match hosts.selected() {
    Some(host) => host.cover(&art, via)?,
    None => None,
  };
  Ok(Response::new(image.unwrap_or_default()))
}

/// Presses a media button on the computer.
#[tauri::command(async)]
pub fn media(state: State<'_, App>, action: MediaAction) {
  if let Some(stream) = state.stream().as_ref() {
    stream.press(action);
  }
}
