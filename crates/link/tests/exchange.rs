//! The key exchange pairing rests on, and what somebody without the PIN can do to it.

use sonduit_link::crypto::exchange::{HostExchange, PhoneExchange};

const PIN: &str = "123456";
const KEY: [u8; 32] = [7; 32];

#[test]
fn the_same_pin_carries_a_request_and_a_reply() {
  let phone = PhoneExchange::start(PIN);
  let (host, answer) = HostExchange::answer(PIN, phone.message(), &KEY).unwrap();
  let (sealed, awaited) = phone.request(&answer, &KEY, b"a request").unwrap();
  let (request, owed) = host.open(&sealed).expect("the right PIN");
  assert_eq!(request, b"a request");
  assert_eq!(awaited.open(&owed.seal(b"a reply")).unwrap(), b"a reply");
}

#[test]
fn another_pin_opens_nothing_on_either_side() {
  let phone = PhoneExchange::start("123457");
  let (host, answer) = HostExchange::answer(PIN, phone.message(), &KEY).unwrap();
  let (sealed, _) = phone.request(&answer, &KEY, b"a request").unwrap();
  assert!(host.open(&sealed).is_none());

  // Somebody posing as the computer, who accepts any request and replies as well as they can.
  let phone = PhoneExchange::start(PIN);
  let decoy = PhoneExchange::start("000000");
  let (_, answer) = HostExchange::answer("000000", phone.message(), &KEY).unwrap();
  let (_, awaited) = phone.request(&answer, &KEY, b"a request").unwrap();
  let (other, other_answer) = HostExchange::answer("000000", decoy.message(), &KEY).unwrap();
  let (sealed, _) = decoy.request(&other_answer, &KEY, b"a request").unwrap();
  let (_, owed) = other.open(&sealed).unwrap();
  assert!(awaited.open(&owed.seal(b"a reply")).is_none());
}

#[test]
fn a_public_key_swapped_on_the_way_is_noticed() {
  let phone = PhoneExchange::start(PIN);
  let (host, answer) = HostExchange::answer(PIN, phone.message(), &KEY).unwrap();
  let (sealed, _) = phone.request(&answer, &[8; 32], b"a request").unwrap();
  assert!(host.open(&sealed).is_none());
}

#[test]
fn any_changed_byte_is_noticed() {
  let run = |change: &dyn Fn(&mut Vec<u8>, &mut Vec<u8>)| {
    let phone = PhoneExchange::start(PIN);
    let (host, answer) = HostExchange::answer(PIN, phone.message(), &KEY).unwrap();
    let (mut sealed, awaited) = phone.request(&answer, &KEY, b"a request").unwrap();
    let mut none = Vec::new();
    change(&mut sealed, &mut none);
    let (_, owed) = host.open(&sealed)?;
    let mut reply = owed.seal(b"a reply");
    change(&mut none, &mut reply);
    awaited.open(&reply)
  };
  assert!(run(&|_, _| {}).is_some());

  let length = b"a request".len() + 16 + 32;
  for at in 0..length {
    let flip = |bytes: &mut Vec<u8>| {
      if let Some(byte) = bytes.get_mut(at) {
        *byte ^= 1 << (at % 8);
      }
    };
    assert!(run(&|request, _| flip(request)).is_none(), "request {at}");
    if at < b"a reply".len() + 16 + 32 {
      assert!(run(&|_, reply| flip(reply)).is_none(), "reply {at}");
    }
  }
  assert!(run(&|request, _| request.truncate(31)).is_none());
  assert!(run(&|request, _| request.clear()).is_none());
}

#[test]
fn messages_of_another_exchange_are_refused() {
  let phone = PhoneExchange::start(PIN);
  let (first, answer) = HostExchange::answer(PIN, phone.message(), &KEY).unwrap();
  let (second, _) = HostExchange::answer(PIN, phone.message(), &KEY).unwrap();
  let (sealed, _) = phone.request(&answer, &KEY, b"a request").unwrap();
  assert!(second.open(&sealed).is_none(), "recorded and sent again");
  assert!(first.open(&sealed).is_some());
}

#[test]
fn junk_and_reflected_messages_are_refused() {
  let own = PhoneExchange::start(PIN);
  let back = own.message().to_vec();
  assert!(own.request(&back, &KEY, b"a request").is_none());

  let (_, answer) = HostExchange::answer(PIN, PhoneExchange::start(PIN).message(), &KEY).unwrap();
  assert!(HostExchange::answer(PIN, &answer, &KEY).is_none());

  for length in [0, 1, 32, 33, 34, 4096] {
    for byte in (0..=255).step_by(15) {
      let mut junk = vec![byte; length];
      // Whatever it is taken for, it must not bring the host down.
      let _ = HostExchange::answer(PIN, &junk, &KEY);
      if let Some(side) = junk.first_mut() {
        *side = b'A';
      }
      if let Some((host, _)) = HostExchange::answer(PIN, &junk, &KEY) {
        assert!(host.open(&junk).is_none());
      }
    }
  }
}

#[test]
fn nothing_sent_says_what_the_pin_is() {
  // The same PIN never looks the same twice, so a recording cannot be checked against guesses.
  let (one, two) = (PhoneExchange::start(PIN), PhoneExchange::start(PIN));
  assert_ne!(one.message(), two.message());
  let (_, first) = HostExchange::answer(PIN, one.message(), &KEY).unwrap();
  let (_, second) = HostExchange::answer(PIN, one.message(), &KEY).unwrap();
  assert_ne!(first, second);
}
