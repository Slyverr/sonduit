//! The phone's side of the link against the real audio server.

mod common;

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use bytes::Bytes;
use common::{Host, host};
use sonduit::media::MediaLink;
use sonduit::media::covers::Covers;
use sonduit::security::SecurityStore;
use sonduit::server::{self, Context};
use sonduit::stats::LinkHub;
use sonduit::udp;
use sonduit_client::{
  Client, HostAddress, MediaAction, MediaState, Microphone, NowPlaying, PairedHost, PairedHosts,
  Profile, Route, Speaker,
};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, watch};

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
    if let Ok(Some((_, audio))) = heard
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
async fn the_host_follows_the_phones_latency_profile() {
  let mut host = host().await;
  let (client, mut microphone, _speaker) = start(&host);
  speak(&mut host, &mut microphone, 1000).await;
  assert_eq!(
    host.mic_profile.load(Ordering::Relaxed),
    Profile::Auto as u8
  );

  // Told at once, not with the next regular keepalive.
  client.set_profile(Profile::Stable);
  tokio::time::sleep(Duration::from_millis(300)).await;
  microphone.write(&[1000; 960]);
  tokio::time::sleep(Duration::from_millis(100)).await;
  assert_eq!(
    host.mic_profile.load(Ordering::Relaxed),
    Profile::Stable as u8
  );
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

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_pairs_over_http_and_is_remembered() {
  let security = Arc::new(RwLock::new(SecurityStore::in_memory()));
  let covers = Arc::new(Covers::default());
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let address = listener.local_addr().unwrap().to_string();
  tokio::spawn(server::serve(
    listener,
    Context {
      security: Arc::clone(&security),
      name: "desk".to_string(),
      disconnect: broadcast::channel(1).0,
      stats: LinkHub::new(Default::default()),
      covers: Arc::clone(&covers),
      setup: Arc::default(),
    },
    Vec::new(),
    std::future::pending(),
  ));
  let pin = security
    .write()
    .unwrap()
    .open_pairing(Duration::from_secs(60));

  let pair = |pin: String| {
    let address = address.clone();
    tokio::task::spawn_blocking(move || PairedHost::pair(&address, &pin, "Pixel", None))
  };
  let refused = pair(String::new()).await.unwrap().unwrap_err();
  assert_eq!(refused, "wrong PIN");

  // A scanned code names the key; another computer at that address is refused.
  let elsewhere = address.clone();
  let impostor = pin.clone();
  let key = hex::encode(sonduit_link::crypto::keys::generate().1);
  let refused = tokio::task::spawn_blocking(move || {
    PairedHost::pair(&elsewhere, &impostor, "Pixel", Some(&key))
  })
  .await
  .unwrap()
  .unwrap_err();
  assert_eq!(refused, "this is not the computer the code came from");
  let pin = security
    .write()
    .unwrap()
    .open_pairing(Duration::from_secs(60));
  let paired = pair(pin).await.unwrap().unwrap();
  assert_eq!(paired.name, "desk");
  assert!(security.read().unwrap().peers().any(|p| p.name == "Pixel"));

  // The paired phone fetches a local cover over the same server.
  let picture = std::env::temp_dir().join(format!("sonduit-cover-{}.png", std::process::id()));
  std::fs::write(&picture, b"\x89PNG and the rest").unwrap();
  let art = covers
    .publish(format!("file://{}", picture.display()))
    .await;
  let phone = paired.clone();
  let fetched = tokio::task::spawn_blocking(move || phone.cover(&art, None)).await;
  assert_eq!(fetched.unwrap(), Ok(Some(b"\x89PNG and the rest".to_vec())));
  std::fs::remove_file(picture).unwrap();

  let folder = std::env::temp_dir().join(format!("sonduit-pairing-{}", std::process::id()));
  let file = folder.join("hosts.json");
  assert_eq!(PairedHosts::load(&file), Ok(PairedHosts::default()));
  let mut hosts = PairedHosts::default();
  hosts.add(paired);
  hosts.save(&file).unwrap();
  assert_eq!(PairedHosts::load(&file), Ok(hosts));
  std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_that_leaves_is_no_longer_shown() {
  let mut host = host().await;
  let (client, mut microphone, _speaker) = start(&host);
  speak(&mut host, &mut microphone, 1000).await;
  assert_eq!(host.shown(), 1);

  // Changing how the audio devices are opened starts the next link before the last one ends.
  let (second, mut microphone, _speaker) = start(&host);
  speak(&mut host, &mut microphone, 2000).await;
  drop(client);
  tokio::time::sleep(Duration::from_millis(300)).await;
  assert_eq!(host.shown(), 1, "the new link is still up");

  drop(second);
  tokio::time::sleep(Duration::from_millis(300)).await;
  assert_eq!(host.shown(), 0);
  assert!(host.stats.online(&host.id), "its app is still open");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_computer_can_disconnect_a_phone_for_good() {
  let mut host = host().await;
  let (client, mut microphone, _speaker) = start(&host);
  speak(&mut host, &mut microphone, 1000).await;

  host.disconnect.send(host.id.clone()).unwrap();
  tokio::time::sleep(Duration::from_millis(300)).await;
  assert!(client.stats().dismissed);
  assert!(!client.stats().connected);

  while host.mic.try_recv().is_ok() {}
  // Longer than the silence after which a phone would otherwise connect again.
  for _ in 0..25 {
    microphone.write(&[2000; PACKET]);
    tokio::time::sleep(Duration::from_millis(100)).await;
  }
  assert!(host.mic.try_recv().is_err(), "a dismissed phone stays away");
}

/// Waits for the phone to be told something that satisfies `wanted`.
async fn told(client: &Client, wanted: impl Fn(&MediaState) -> bool) -> MediaState {
  let started = Instant::now();
  loop {
    if let Some(media) = client.media()
      && wanted(&media)
    {
      return media;
    }
    assert!(started.elapsed() < PATIENCE, "got {:?}", client.media());
    tokio::time::sleep(Duration::from_millis(50)).await;
  }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_sees_and_controls_the_players_only_as_far_as_it_may() {
  let mut host = host().await;
  let (client, mut microphone, _speaker) = start(&host);
  speak(&mut host, &mut microphone, 1000).await;

  let song = NowPlaying {
    playing: true,
    title: "Song".to_string(),
    ..NowPlaying::default()
  };
  host.playing.send(Some(song.clone())).unwrap();
  let media = told(&client, |m| m.track.is_some()).await;
  assert_eq!((media.track, media.can_control), (Some(song), true));

  client.press(MediaAction::Next);
  assert_eq!(
    tokio::time::timeout(PATIENCE, host.pressed.recv()).await,
    Ok(Some(MediaAction::Next))
  );

  host.allow(|device| {
    device.allow_media = false;
    device.show_now_playing = false;
  });
  let media = told(&client, |m| !m.can_see).await;
  assert_eq!((media.track, media.can_control), (None, false));
  client.press(MediaAction::PlayPause);
  tokio::time::sleep(Duration::from_millis(300)).await;
  assert!(
    host.pressed.try_recv().is_err(),
    "a button it may not press"
  );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_is_told_what_the_computer_blocks() {
  let mut host = host().await;
  let (client, mut microphone, _speaker) = start(&host);
  speak(&mut host, &mut microphone, 1000).await;
  told(&client, |m| !m.mic_blocked && !m.speaker_blocked).await;

  host.allow(|device| device.allow_mic = false);
  told(&client, |m| m.mic_blocked && !m.speaker_blocked).await;
  host.allow(|device| device.allow_speaker = false);
  told(&client, |m| m.mic_blocked && m.speaker_blocked).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_that_forgets_the_computer_leaves_its_list() {
  let host = host().await;
  let paired = host.paired();
  assert!(host.trusts_phone());

  tokio::task::spawn_blocking(move || paired.unpair())
    .await
    .unwrap();
  let started = Instant::now();
  while host.trusts_phone() {
    assert!(started.elapsed() < PATIENCE, "still listed");
    tokio::time::sleep(Duration::from_millis(20)).await;
  }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_computer_can_ask_an_open_app_to_connect() {
  let security = Arc::new(RwLock::new(SecurityStore::in_memory()));
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let port = listener.local_addr().unwrap().port();
  let stats = LinkHub::new(Default::default());
  // The audio server sits two ports above, as phones expect.
  let audio = udp::bind(port + 2).await.unwrap();
  tokio::spawn(udp::serve(
    audio,
    udp::Links {
      security: Arc::clone(&security),
      stats: Arc::clone(&stats),
      mic_tx: tokio::sync::mpsc::channel(1).0,
      mic_profile: Arc::default(),
      speaker_tx: broadcast::channel(1).0,
      listening: Arc::default(),
      disconnect: broadcast::channel(1).1,
      media: MediaLink {
        now: watch::channel(None).1,
        actions: tokio::sync::mpsc::channel(1).0,
      },
      interfaces: watch::channel(Vec::new()).1,
      picture: watch::channel(String::new()).1,
    },
  ));
  tokio::spawn(server::serve(
    listener,
    Context {
      security: Arc::clone(&security),
      name: "desk".to_string(),
      disconnect: broadcast::channel(1).0,
      stats: Arc::clone(&stats),
      covers: Arc::default(),
      setup: Arc::default(),
    },
    Vec::new(),
    std::future::pending(),
  ));
  let pin = security
    .write()
    .unwrap()
    .open_pairing(Duration::from_secs(60));
  let address = format!("127.0.0.1:{port}");
  let paired = tokio::task::spawn_blocking(move || PairedHost::pair(&address, &pin, "Pixel", None))
    .await
    .unwrap()
    .unwrap();
  let id = security.read().unwrap().peers().next().unwrap().id.clone();
  let announce = || {
    let host = paired.clone();
    tokio::task::spawn_blocking(move || host.announce())
  };

  assert_eq!(announce().await.unwrap(), Ok(false));
  assert!(stats.online(&id));
  stats.request_connect(&id);
  assert_eq!(announce().await.unwrap(), Ok(true));
  assert_eq!(announce().await.unwrap(), Ok(false), "asked once");
}

/// Waits for the computer to say where it can be reached.
async fn learned(client: &Client) -> Vec<HostAddress> {
  let started = Instant::now();
  while client.addresses().is_empty() {
    assert!(started.elapsed() < PATIENCE, "no addresses");
    tokio::time::sleep(Duration::from_millis(50)).await;
  }
  client.addresses()
}

const LOOPBACK: HostAddress = HostAddress {
  ip: Ipv4Addr::LOCALHOST,
  usb: true,
};

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_learns_where_else_the_computer_is() {
  let mut host = host().await;
  let (client, mut microphone, _speaker) = start(&host);
  speak(&mut host, &mut microphone, 1000).await;

  assert_eq!(learned(&client).await, [LOOPBACK]);
  assert_eq!(client.server(), Some(LOOPBACK.ip.into()));
  assert_eq!(client.over_usb(), Some(true));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_is_told_of_the_users_picture_and_of_its_removal() {
  let mut host = host().await;
  let (client, mut microphone, _speaker) = start(&host);
  assert_eq!(client.picture(), None, "nothing said yet");
  speak(&mut host, &mut microphone, 1000).await;

  for reference in ["cover:12ab:34cd", ""] {
    host.picture.send(reference.to_string()).unwrap();
    let started = Instant::now();
    while client.picture().as_deref() != Some(reference) {
      assert!(started.elapsed() < PATIENCE, "got {:?}", client.picture());
      tokio::time::sleep(Duration::from_millis(50)).await;
    }
  }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_tries_the_other_addresses_when_one_is_silent() {
  let mut host = host().await;
  let route = Route {
    // Nothing listens here, as at an address from another network.
    paired: Some(SocketAddr::from(([127, 0, 0, 1], 9))),
    unresolved: None,
    port: host.addr.port(),
    learned: vec![HostAddress {
      usb: false,
      ..LOOPBACK
    }],
  };
  let (client, mut microphone, _speaker) = Client::start_route(route, host.phone()).unwrap();
  speak(&mut host, &mut microphone, 1000).await;
  assert_eq!(client.server(), Some(LOOPBACK.ip.into()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_reaches_the_computer_at_a_learned_address_to_say_goodbye() {
  let host = host().await;
  let mut stored = serde_json::to_value(host.paired()).unwrap();
  // The paired address is now dead; the learned one, on the same port, is not.
  stored["address"] = format!("sonduit.invalid:{}", host.addr.port() - 2).into();
  stored["addresses"] = serde_json::to_value([LOOPBACK]).unwrap();
  let paired: PairedHost = serde_json::from_value(stored).unwrap();

  tokio::task::spawn_blocking(move || paired.unpair())
    .await
    .unwrap();
  let started = Instant::now();
  while host.trusts_phone() {
    assert!(started.elapsed() < PATIENCE, "still listed");
    tokio::time::sleep(Duration::from_millis(20)).await;
  }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_is_looked_up_while_the_learned_addresses_are_tried() {
  let mut host = host().await;
  let route = Route {
    paired: None,
    unresolved: Some(format!("127.0.0.1:{}", host.addr.port() - 2)),
    port: host.addr.port(),
    // An address kept for documentation, where nothing answers.
    learned: vec![HostAddress {
      ip: Ipv4Addr::new(192, 0, 2, 1),
      usb: true,
    }],
  };
  let (client, mut microphone, _speaker) = Client::start_route(route, host.phone()).unwrap();
  speak(&mut host, &mut microphone, 1000).await;
  assert_eq!(client.server(), Some(LOOPBACK.ip.into()));
}
#[tokio::test(flavor = "multi_thread")]
async fn a_name_is_looked_up_when_no_learned_address_can_be_reached() {
  let mut host = host().await;
  let route = Route {
    paired: None,
    unresolved: Some(format!("127.0.0.1:{}", host.addr.port() - 2)),
    port: host.addr.port(),
    // Connecting to the broadcast address is refused at once, whatever networks there are.
    learned: vec![HostAddress {
      ip: Ipv4Addr::BROADCAST,
      usb: true,
    }],
  };
  let (client, mut microphone, _speaker) = Client::start_route(route, host.phone()).unwrap();
  speak(&mut host, &mut microphone, 1000).await;
  assert_eq!(client.server(), Some(LOOPBACK.ip.into()));
}
