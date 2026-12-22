use sonduit_link::crypto::session::{ACCEPT_LEN, HELLO_LEN, Pairing, ReplayWindow, Session};
use x25519_dalek::{PublicKey, StaticSecret};

fn pairing(phone: u8, host: u8) -> (Pairing, Pairing) {
  let host_secret = StaticSecret::from([host; 32]);
  let phone_pub = PublicKey::from(&StaticSecret::from([phone; 32])).to_bytes();
  let a = Pairing::for_phone([phone; 32], PublicKey::from(&host_secret).to_bytes()).unwrap();
  let b = Pairing::for_host(&host_secret, phone_pub).unwrap();
  (a, b)
}

fn connect(phone: &Pairing, host: &Pairing) -> (Session, Session) {
  let hello = phone.hello();
  let (accept, host_session) = host.accept(&hello.wire).expect("host accepts");
  (
    phone.finish(&hello, &accept).expect("phone finishes"),
    host_session,
  )
}

#[test]
fn frames_cross_in_both_directions_and_the_accept_is_the_smaller_message() {
  let (phone, host) = pairing(1, 2);
  let (p, h) = connect(&phone, &host);
  const { assert!(ACCEPT_LEN < HELLO_LEN) };
  let mut wire = Vec::new();
  p.seal_audio(7, b"mic", &mut wire);
  let got = h.open_in_place(&mut wire).expect("host opens");
  assert_eq!((got.control, got.seq, &*got.plain), (false, 7, &b"mic"[..]));
  h.seal_ctrl(b"pong", &mut wire);
  let got = p.open_in_place(&mut wire).expect("phone opens");
  assert_eq!((got.control, &*got.plain), (true, &b"pong"[..]));
}

#[test]
fn every_connection_has_its_own_keys() {
  let (phone, host) = pairing(1, 2);
  let (first, first_host) = connect(&phone, &host);
  let (second, _) = connect(&phone, &host);
  let (mut a, mut b) = (Vec::new(), Vec::new());
  first.seal_audio(1, b"same audio", &mut a);
  second.seal_audio(1, b"same audio", &mut b);
  assert_ne!(first.sid, second.sid);
  assert_ne!(
    a[13..],
    b[13..],
    "the same number and audio must not encrypt the same way"
  );
  assert!(
    first_host.open_in_place(&mut b).is_none(),
    "one session cannot read another"
  );
}

#[test]
fn strangers_and_tampering_are_refused() {
  let (phone, host) = pairing(1, 2);
  let (stranger, _) = pairing(3, 2);
  assert!(host.accept(&stranger.hello().wire).is_none());
  let hello = phone.hello();
  let mut forged = hello.wire;
  forged[20] ^= 1;
  assert!(host.accept(&forged).is_none());
  let (mut accept, host_session) = host.accept(&hello.wire).unwrap();
  accept[5] ^= 1;
  assert!(phone.finish(&hello, &accept).is_none());
  let mut wire = Vec::new();
  host_session.seal_audio(1, b"x", &mut wire);
  let last = wire.len() - 1;
  wire[last] ^= 1;
  let (p, _) = connect(&phone, &host);
  assert!(p.open_in_place(&mut wire).is_none());
}

/// Phones and computers are updated apart, so what one seals today the other has to open tomorrow.
#[test]
fn a_hello_recorded_from_an_earlier_build_is_still_accepted() {
  let (_, host) = pairing(1, 2);
  let hello = hex::decode(
    "e21a92f23852dc908d3e94dabe383173e6a5641e56a867be6b88969d1b18b9564c32ebe8e3b945472a\
     09887c34ce6d6e674c608679151ffe52",
  )
  .unwrap();
  assert!(host.accept(&hello).is_some());
}

#[test]
fn replay_window_takes_each_number_once() {
  let mut w = ReplayWindow::default();
  for seq in [5, 6, 8, 7] {
    assert!(w.accept(seq), "{seq}");
  }
  assert!(!w.accept(7) && !w.accept(8));
  assert!(w.accept(1000));
  assert!(!w.accept(8), "far behind the window");
  assert!(w.accept(999));
  assert!(w.accept(u32::MAX / 2), "far ahead is new");
}
