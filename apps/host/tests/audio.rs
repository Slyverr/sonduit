//! A phone, built from the shared protocol library, against the real audio server.

use std::net::UdpSocket;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use bytes::Bytes;
use sonduit::security::SecurityStore;
use sonduit::stats::LinkHub;
use sonduit::udp;
use sonduit_link::keys;
use sonduit_link::packet::{Direction, encode_audio, parse_audio};
use sonduit_link::session::{Pairing, Session};
use tokio::sync::{broadcast, mpsc};
use tokio::time::timeout;

const SOON: Duration = Duration::from_secs(1);
const QUIET: Duration = Duration::from_millis(200);

struct Host {
  addr: String,
  mic: mpsc::Receiver<Bytes>,
  speaker: broadcast::Sender<Bytes>,
  forgotten: broadcast::Sender<String>,
  phone: Pairing,
  id: String,
}

async fn host() -> Host {
  let (secret, public) = keys::generate();
  let mut store = SecurityStore::in_memory();
  let pin = store.open_pairing(Duration::from_secs(60));
  let id = store.pair(&pin, "Phone", &hex::encode(public)).unwrap().id;
  let phone = Pairing::for_phone(secret, keys::from_hex(&store.public_key_hex()).unwrap()).unwrap();

  let (mic_tx, mic) = mpsc::channel(32);
  let (speaker, _) = broadcast::channel(32);
  let (forgotten, forgotten_rx) = broadcast::channel(4);
  let sock = udp::bind(0).await.unwrap();
  let addr = format!("127.0.0.1:{}", sock.local_addr().unwrap().port());
  tokio::spawn(udp::serve(
    sock,
    udp::Links {
      security: Arc::new(RwLock::new(store)),
      stats: LinkHub::new(Default::default()),
      mic_tx,
      speaker_tx: speaker.clone(),
      forgotten: forgotten_rx,
    },
  ));
  // The server subscribes to the speaker channel when it starts running.
  while speaker.receiver_count() == 0 {
    tokio::task::yield_now().await;
  }
  Host {
    addr,
    mic,
    speaker,
    forgotten,
    phone,
    id,
  }
}

fn socket(host: &Host) -> UdpSocket {
  let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
  sock.connect(&host.addr).unwrap();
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
  let session = handshake(&sock, &host.phone).expect("a paired phone connects");
  (sock, session)
}

fn mic_frame(session: &Session, seq: u32, pcm: &[u8]) -> Vec<u8> {
  let (mut plain, mut wire) = (Vec::new(), Vec::new());
  encode_audio(Direction::Mic, seq, pcm, &[], &mut plain);
  session.seal_audio(seq, &plain, &mut wire);
  wire
}

async fn heard(host: &mut Host) -> Vec<u8> {
  timeout(SOON, host.mic.recv())
    .await
    .expect("mic audio")
    .unwrap()
    .to_vec()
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
  assert_eq!(heard(&mut host).await, [1, 0, 2, 0]);

  sock.send(&wire).unwrap();
  assert!(
    nothing_heard(&mut host).await,
    "a replayed frame must not reach the microphone"
  );

  host
    .speaker
    .send(Bytes::from_static(&[9, 0, 9, 0]))
    .unwrap();
  let mut buf = [0u8; 256];
  let len = sock.recv(&mut buf).unwrap();
  let frame = session
    .open_in_place(&mut buf[..len])
    .expect("speaker audio opens");
  let audio = parse_audio(frame.plain).expect("an audio packet");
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
  assert_eq!(heard(&mut host).await, [5, 0]);

  let (sock, session) = connect(&host);
  sock.send(&mic_frame(&session, 1, &[6, 0])).unwrap();
  assert_eq!(
    heard(&mut host).await,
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
  heard(&mut host).await;
  host.forgotten.send(host.id.clone()).unwrap();
  tokio::time::sleep(QUIET).await;
  sock.send(&mic_frame(&session, 2, &[2, 0])).unwrap();
  assert!(nothing_heard(&mut host).await);
}
