use std::path::PathBuf;
use std::time::Duration;

use sonduit::security::{PairError, SecurityStore};
use sonduit_link::crypto::keys;

const TTL: Duration = Duration::from_secs(60);

fn state_path(test: &str) -> PathBuf {
  let dir = std::env::temp_dir().join(format!("sonduit-{test}-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  dir.join("state.json")
}

fn device_key() -> String {
  hex::encode(keys::generate().1)
}

fn wrong(pin: &str) -> &'static str {
  if pin == "000000" { "111111" } else { "000000" }
}

#[test]
fn the_pin_pairs_one_device_once() {
  let mut store = SecurityStore::in_memory();
  assert_eq!(
    store.pair("123456", "Phone", &device_key()).unwrap_err(),
    PairError::Closed
  );
  let pin = store.open_pairing(TTL);
  assert_eq!(
    store.pair(wrong(&pin), "Phone", &device_key()).unwrap_err(),
    PairError::WrongPin
  );
  assert_eq!(
    store.pair(&pin, "Phone", "not a key").unwrap_err(),
    PairError::BadKey
  );
  let peer = store.pair(&pin, "Phone", &device_key()).expect("right PIN");
  assert_eq!(peer.name, "Phone");
  assert_eq!(
    store.pair(&pin, "Again", &device_key()).unwrap_err(),
    PairError::Closed
  );
}

#[test]
fn guessing_closes_the_window() {
  let mut store = SecurityStore::in_memory();
  let pin = store.open_pairing(TTL);
  for _ in 0..4 {
    assert_eq!(
      store.pair(wrong(&pin), "x", &device_key()).unwrap_err(),
      PairError::WrongPin
    );
  }
  assert_eq!(
    store.pair(wrong(&pin), "x", &device_key()).unwrap_err(),
    PairError::TooManyAttempts
  );
  assert_eq!(
    store.pair(&pin, "x", &device_key()).unwrap_err(),
    PairError::Closed
  );
}

#[test]
fn an_expired_window_refuses_the_right_pin() {
  let mut store = SecurityStore::in_memory();
  let pin = store.open_pairing(Duration::ZERO);
  assert_eq!(
    store.pair(&pin, "Phone", &device_key()).unwrap_err(),
    PairError::Closed
  );
}

#[test]
fn identity_and_devices_survive_a_restart_until_forgotten() {
  let path = state_path("restart");
  let mut store = SecurityStore::load(path.clone()).unwrap();
  let pin = store.open_pairing(TTL);
  let peer = store.pair(&pin, "Phone", &device_key()).unwrap();

  let mut again = SecurityStore::load(path.clone()).unwrap();
  assert_eq!(again.public_key_hex(), store.public_key_hex());
  assert_eq!(again.peer(&peer.id).map(|p| p.name.as_str()), Some("Phone"));
  assert!(again.forget(&peer.id));
  assert!(!again.forget(&peer.id));
  assert_eq!(
    SecurityStore::load(path.clone()).unwrap().peers().count(),
    0
  );

  use std::os::unix::fs::PermissionsExt;
  assert_eq!(
    std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
    0o600
  );
  std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_damaged_state_file_is_an_error_and_is_left_alone() {
  let path = state_path("damaged");
  std::fs::create_dir_all(path.parent().unwrap()).unwrap();
  std::fs::write(&path, "{ not json").unwrap();
  assert!(SecurityStore::load(path.clone()).is_err());
  assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
  std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[test]
fn a_change_does_not_wait_for_the_disk_and_is_kept() {
  let path = state_path("change");
  let mut store = SecurityStore::load(path.clone()).unwrap();
  let pin = store.open_pairing(TTL);
  let id = store.pair(&pin, "Phone", &device_key()).unwrap().id;

  // A disk that does not answer: writing to a pipe waits until somebody reads it.
  let stuck = path.with_extension("tmp");
  let made = std::process::Command::new("mkfifo").arg(&stuck).status();
  assert!(made.unwrap().success());

  let (changed, done) = std::sync::mpsc::channel();
  let change = {
    let id = id.clone();
    std::thread::spawn(move || {
      store.change(&id, |device| device.allow_media = false);
      changed.send(()).unwrap();
      store
    })
  };
  let waited = done.recv_timeout(Duration::from_secs(5)).is_err();
  std::fs::read(&stuck).unwrap();
  assert!(!waited, "the change waited for the disk");

  // The pipe has taken the file's place; the next save puts a real one there.
  let mut store = change.join().unwrap();
  store.save().unwrap();
  store.change(&id, |device| device.mic_gain = 0.5);
  drop(store);

  let again = SecurityStore::load(path.clone()).unwrap();
  let device = again.peer(&id).unwrap();
  assert!(!device.allow_media);
  assert!((device.mic_gain - 0.5).abs() < f32::EPSILON);
  std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
}
