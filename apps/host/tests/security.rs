use std::path::PathBuf;
use std::time::Duration;

use sonduit::security::{PairError, SecurityStore, TrustedPeer};
use sonduit_link::crypto::exchange::PhoneExchange;
use sonduit_link::crypto::keys;
use sonduit_link::protocol::pairing::PairRequest;

const TTL: Duration = Duration::from_secs(60);

fn state_path(test: &str) -> PathBuf {
  let dir = std::env::temp_dir().join(format!("sonduit-{test}-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  dir.join("state.json")
}

fn device_key() -> String {
  hex::encode(keys::generate().1)
}

/// A phone's request, sealed for `store` with `pin`: the exchange and what is sent in it.
fn request(
  store: &mut SecurityStore,
  pin: &str,
  name: &str,
  key: &str,
) -> Result<(String, Vec<u8>), PairError> {
  let phone = PhoneExchange::start(pin);
  let (exchange, answer) = store.begin_exchange(phone.message())?;
  let host = keys::from_hex(&store.public_key_hex()).unwrap();
  let request = serde_json::to_vec(&PairRequest {
    name: name.to_string(),
    public_key: key.to_string(),
  })
  .unwrap();
  let (sealed, _) = phone.request(&answer, &host, &request).unwrap();
  Ok((exchange, sealed))
}

fn pair(
  store: &mut SecurityStore,
  pin: &str,
  name: &str,
  key: &str,
) -> Result<TrustedPeer, PairError> {
  let (exchange, sealed) = request(store, pin, name, key)?;
  store.pair(&exchange, &sealed).map(|(peer, _)| peer)
}

fn wrong(pin: &str) -> &'static str {
  if pin == "000000" { "111111" } else { "000000" }
}

#[test]
fn the_pin_pairs_one_device_once() {
  let mut store = SecurityStore::in_memory();
  assert_eq!(
    pair(&mut store, "123456", "Phone", &device_key()).unwrap_err(),
    PairError::Closed
  );
  let pin = store.open_pairing(TTL);
  assert_eq!(
    pair(&mut store, wrong(&pin), "Phone", &device_key()).unwrap_err(),
    PairError::WrongPin
  );
  assert_eq!(
    pair(&mut store, &pin, "Phone", "not a key").unwrap_err(),
    PairError::BadKey
  );
  let peer = pair(&mut store, &pin, "Phone", &device_key()).expect("right PIN");
  assert_eq!(peer.name, "Phone");
  assert_eq!(
    pair(&mut store, &pin, "Again", &device_key()).unwrap_err(),
    PairError::Closed
  );
}

#[test]
fn guessing_closes_the_window() {
  let mut store = SecurityStore::in_memory();
  let pin = store.open_pairing(TTL);
  for _ in 0..4 {
    assert_eq!(
      pair(&mut store, wrong(&pin), "x", &device_key()).unwrap_err(),
      PairError::WrongPin
    );
  }
  assert_eq!(
    pair(&mut store, wrong(&pin), "x", &device_key()).unwrap_err(),
    PairError::TooManyAttempts
  );
  assert_eq!(
    pair(&mut store, &pin, "x", &device_key()).unwrap_err(),
    PairError::Closed
  );
}

#[test]
fn an_exchange_is_good_for_one_guess() {
  let mut store = SecurityStore::in_memory();
  let pin = store.open_pairing(TTL);
  let (exchange, sealed) = request(&mut store, &pin, "Phone", &device_key()).unwrap();
  let mut spoiled = sealed.clone();
  spoiled[0] ^= 1;
  assert_eq!(
    store.pair(&exchange, &spoiled).err(),
    Some(PairError::WrongPin)
  );
  assert_eq!(
    store.pair(&exchange, &sealed).err(),
    Some(PairError::BadExchange)
  );
}

#[test]
fn exchanges_side_by_side_share_the_guesses() {
  let mut store = SecurityStore::in_memory();
  let pin = store.open_pairing(TTL);
  let begun: Vec<_> = (0..6)
    .map(|_| request(&mut store, wrong(&pin), "x", &device_key()).unwrap())
    .collect();
  let refused: Vec<_> = begun
    .iter()
    .map(|(exchange, sealed)| store.pair(exchange, sealed).err().unwrap())
    .collect();
  assert_eq!(refused[..4], [PairError::WrongPin; 4]);
  assert_eq!(
    refused[4..],
    [PairError::TooManyAttempts, PairError::Closed]
  );
}

#[test]
fn an_exchange_ends_with_its_window() {
  let mut store = SecurityStore::in_memory();
  let pin = store.open_pairing(TTL);
  let (exchange, sealed) = request(&mut store, &pin, "Phone", &device_key()).unwrap();
  store.close_pairing();
  assert_eq!(
    store.pair(&exchange, &sealed).err(),
    Some(PairError::Closed)
  );
  store.open_pairing(TTL);
  assert_eq!(
    store.pair(&exchange, &sealed).err(),
    Some(PairError::BadExchange)
  );
  assert_eq!(store.peers().count(), 0);
}

#[test]
fn exchanges_left_open_do_not_pile_up() {
  let mut store = SecurityStore::in_memory();
  let pin = store.open_pairing(TTL);
  let (first, sealed) = request(&mut store, &pin, "Phone", &device_key()).unwrap();
  for _ in 0..16 {
    request(&mut store, &pin, "x", &device_key()).unwrap();
  }
  assert_eq!(
    store.pair(&first, &sealed).err(),
    Some(PairError::BadExchange)
  );
  assert!(pair(&mut store, &pin, "Phone", &device_key()).is_ok());
}

#[test]
fn an_expired_window_refuses_the_right_pin() {
  let mut store = SecurityStore::in_memory();
  let pin = store.open_pairing(Duration::ZERO);
  assert_eq!(
    pair(&mut store, &pin, "Phone", &device_key()).unwrap_err(),
    PairError::Closed
  );
}

#[test]
fn identity_and_devices_survive_a_restart_until_forgotten() {
  let path = state_path("restart");
  let mut store = SecurityStore::load(path.clone()).unwrap();
  let pin = store.open_pairing(TTL);
  let peer = pair(&mut store, &pin, "Phone", &device_key()).unwrap();

  let mut again = SecurityStore::load(path.clone()).unwrap();
  assert_eq!(again.public_key_hex(), store.public_key_hex());
  assert_eq!(again.peer(&peer.id).map(|p| p.name.as_str()), Some("Phone"));
  assert!(again.forget(&peer.id));
  assert!(!again.forget(&peer.id));
  assert_eq!(
    SecurityStore::load(path.clone()).unwrap().peers().count(),
    0
  );

  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
  }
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

/// Needs a file that never finishes writing, which `mkfifo` makes.
#[cfg(unix)]
#[test]
fn a_change_does_not_wait_for_the_disk_and_is_kept() {
  let path = state_path("change");
  let mut store = SecurityStore::load(path.clone()).unwrap();
  let pin = store.open_pairing(TTL);
  let id = pair(&mut store, &pin, "Phone", &device_key()).unwrap().id;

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

#[test]
fn following_the_system_mute_outlives_a_restart() {
  let path = state_path("follow-mute");
  let mut store = SecurityStore::load(path.clone()).unwrap();
  assert!(!store.follow_system_mute());
  store.set_follow_system_mute(true);
  drop(store);

  assert!(
    SecurityStore::load(path.clone())
      .unwrap()
      .follow_system_mute()
  );

  // A file from before the setting existed.
  let text = std::fs::read_to_string(&path).unwrap();
  let mut state: serde_json::Value = serde_json::from_str(&text).unwrap();
  state.as_object_mut().unwrap().remove("follow_system_mute");
  std::fs::write(&path, state.to_string()).unwrap();
  assert!(!SecurityStore::load(path).unwrap().follow_system_mute());
}
