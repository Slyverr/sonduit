//! The phone's side of the link against the real audio server.

mod common;

use std::time::{Duration, Instant};

use bytes::Bytes;
use common::{Host, host};
use sonduit_client::{Client, Microphone, Speaker};

/// Well past a reconnection: silence is noticed after 1.5 s.
const PATIENCE: Duration = Duration::from_secs(8);
const PACKET: usize = 240;

fn start(host: &Host) -> (Client, Microphone, Speaker) {
  Client::start(host.addr, host.phone()).unwrap()
}

/// Speaks into the microphone until the host's virtual mic gets it.
async fn speak(host: &mut Host, microphone: &mut Microphone, level: i16) {
  let started = Instant::now();
  loop {
    microphone.write(&[level; PACKET]);
    let heard = tokio::time::timeout(Duration::from_millis(50), host.mic.recv()).await;
    if let Ok(Some(audio)) = heard
      && audio == level.to_le_bytes().repeat(PACKET)
    {
      return;
    }
    assert!(started.elapsed() < PATIENCE, "the host heard nothing");
  }
}

/// Plays sound on the host until it comes out of the phone's speaker.
async fn listen(host: &Host, speaker: &mut Speaker, level: i16) {
  let started = Instant::now();
  let frame = Bytes::from(level.to_le_bytes().repeat(PACKET));
  loop {
    let _ = host.speaker.send(frame.clone());
    tokio::time::sleep(Duration::from_millis(5)).await;
    let mut out = [0; PACKET];
    speaker.read(&mut out);
    if out.iter().all(|&sample| sample == level) {
      return;
    }
    assert!(started.elapsed() < PATIENCE, "the phone played nothing");
  }
}

#[tokio::test(flavor = "multi_thread")]
async fn audio_crosses_both_ways() {
  let mut host = host().await;
  let (client, mut microphone, mut speaker) = start(&host);
  speak(&mut host, &mut microphone, 1000).await;
  listen(&host, &mut speaker, 2000).await;
  assert!(client.stats().connected);

  // A ping every half second measures the link.
  tokio::time::sleep(Duration::from_millis(1100)).await;
  let stats = client.stats();
  assert!(stats.up.is_some_and(|up| up.received > 0), "{stats:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn connects_again_after_the_host_restarts() {
  let mut host = host().await;
  let (_client, mut microphone, mut speaker) = start(&host);
  speak(&mut host, &mut microphone, 1000).await;

  host.restart().await;
  speak(&mut host, &mut microphone, 3000).await;
  listen(&host, &mut speaker, 4000).await;
}
