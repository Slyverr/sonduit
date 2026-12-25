//! A phone, built from the shared protocol library, against the real audio server.

mod common;

use std::net::UdpSocket;
use std::sync::atomic::Ordering;
use std::time::Duration;

use bytes::Bytes;
use common::{Host, SOON, host};
use sonduit_link::crypto::keys;
use sonduit_link::crypto::session::{Pairing, Session};
use sonduit_link::protocol::packet::{Direction, encode_audio, parse_audio};
use tokio::time::timeout;

const QUIET: Duration = Duration::from_millis(200);

fn socket(host: &Host) -> UdpSocket {
  let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
  sock.connect(host.addr).unwrap();
  sock.set_read_timeout(Some(SOON)).unwrap();
  sock
}

/// The handshake, if the host answers it.
fn handshake(sock: &UdpSocket, phone: &Pairing) -> Option<Session> {
  let hello = phone.hello();
  sock.send(&hello.wire).unwrap();
  let mut reply = [0u8; 128];
  let len = sock.recv(&mut reply).ok()?;
  phone.finish(&hello, &reply[..len])
}

fn connect(host: &Host) -> (UdpSocket, Session) {
  let sock = socket(host);
  let session = handshake(&sock, &host.phone()).expect("a paired phone connects");
  (sock, session)
}

fn mic_frame(session: &Session, seq: u32, pcm: &[u8]) -> Vec<u8> {
  let (mut plain, mut wire) = (Vec::new(), Vec::new());
  encode_audio(Direction::Mic, seq, pcm, &[], &mut plain);
  session.seal_audio(seq, &plain, &mut wire);
  wire
}

async fn nothing_heard(host: &mut Host) -> bool {
  timeout(QUIET, host.mic.recv()).await.is_err()
}

#[tokio::test(flavor = "multi_thread")]
async fn audio_crosses_both_ways_and_a_replay_is_ignored() {
  let mut host = host().await;
  let (sock, session) = connect(&host);
  let wire = mic_frame(&session, 1, &[1, 0, 2, 0]);
  sock.send(&wire).unwrap();
  assert_eq!(host.heard().await, [1, 0, 2, 0]);

  sock.send(&wire).unwrap();
  assert!(
    nothing_heard(&mut host).await,
    "a replayed frame must not reach the microphone"
  );

  host
    .speaker
    .send(Bytes::from_static(&[9, 0, 9, 0]))
    .unwrap();
  let mut buf = [0u8; 2048];
  let frame = loop {
    let len = sock.recv(&mut buf).unwrap();
    let frame = session
      .open_in_place(&mut buf[..len])
      .expect("the host's frames open");
    // What is playing travels beside the audio.
    if !frame.control {
      break (frame.plain.to_vec(), frame.seq);
    }
  };
  let mut plain = frame.0;
  let audio = parse_audio(&mut plain).expect("an audio packet");
  assert_eq!(
    (audio.direction, &*audio.pcm),
    (Direction::Speaker, &[9u8, 0, 9, 0][..])
  );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_connection_replaces_the_old_one_and_old_recordings_are_useless() {
  let mut host = host().await;
  let (old_sock, old) = connect(&host);
  let recorded = mic_frame(&old, 1, &[5, 0]);
  old_sock.send(&recorded).unwrap();
  assert_eq!(host.heard().await, [5, 0]);

  let (sock, session) = connect(&host);
  sock.send(&mic_frame(&session, 1, &[6, 0])).unwrap();
  assert_eq!(
    host.heard().await,
    [6, 0],
    "sequence numbers restart with each connection"
  );

  old_sock.send(&recorded).unwrap();
  old_sock.send(&mic_frame(&old, 2, &[7, 0])).unwrap();
  assert!(
    nothing_heard(&mut host).await,
    "the replaced connection is gone"
  );
}

#[tokio::test(flavor = "multi_thread")]
async fn strangers_get_no_answer_and_a_forgotten_phone_is_cut_off() {
  let mut host = host().await;
  let stranger = Pairing::for_phone(keys::generate().0, keys::generate().1).unwrap();
  let sock = socket(&host);
  sock.set_read_timeout(Some(QUIET)).unwrap();
  assert!(handshake(&sock, &stranger).is_none());

  let (sock, session) = connect(&host);
  sock.send(&mic_frame(&session, 1, &[1, 0])).unwrap();
  host.heard().await;
  host.disconnect.send(host.id.clone()).unwrap();
  tokio::time::sleep(QUIET).await;
  sock.send(&mic_frame(&session, 2, &[2, 0])).unwrap();
  assert!(nothing_heard(&mut host).await);
}

/// The computer's sound is only captured for somebody.
#[tokio::test(flavor = "multi_thread")]
async fn the_host_knows_whether_a_phone_listens() {
  let mut host = host().await;
  let listening = |host: &Host| host.listening.load(Ordering::Relaxed);
  assert!(!listening(&host));

  let (sock, session) = connect(&host);
  sock.send(&mic_frame(&session, 1, &[1, 0])).unwrap();
  host.heard().await;
  assert!(settles(|| listening(&host)).await);

  host.disconnect.send(host.id.clone()).unwrap();
  assert!(settles(|| !listening(&host)).await);
}

/// Whether `true_now` becomes true soon.
async fn settles(true_now: impl Fn() -> bool) -> bool {
  timeout(SOON, async {
    while !true_now() {
      tokio::time::sleep(Duration::from_millis(5)).await;
    }
  })
  .await
  .is_ok()
}
