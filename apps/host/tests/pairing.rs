//! Pairing over the real HTTP server, the way the command line and a phone use it.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, RwLock};

use sonduit::cli::Client;
use sonduit::security::SecurityStore;
use sonduit::server::api::{
  DeviceChanges, DeviceStatus, Devices, Health, PairingStarted, PairingStatus,
};
use sonduit::server::{self, Context};
use sonduit::stats::LinkHub;
use sonduit_client::PairedHost;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;

async fn host() -> (Client, broadcast::Receiver<String>, SocketAddr) {
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let addr = listener.local_addr().unwrap();
  let (disconnect, disconnect_rx) = broadcast::channel(4);
  let context = Context {
    security: Arc::new(RwLock::new(SecurityStore::in_memory())),
    name: "desk".to_string(),
    disconnect,
    stats: LinkHub::new(Default::default()),
    covers: Arc::default(),
    setup: Arc::default(),
  };
  tokio::spawn(server::serve(
    listener,
    context,
    Vec::new(),
    std::future::pending(),
  ));
  (Client::new(addr.port()), disconnect_rx, addr)
}

async fn pair(at: SocketAddr, pin: &str, key: Option<String>) -> Result<PairedHost, String> {
  let pin = pin.to_string();
  tokio::task::spawn_blocking(move || {
    PairedHost::pair(&at.to_string(), &pin, "Phone", key.as_deref())
  })
  .await
  .unwrap()
}

/// Stands between a phone and `host`: hears everything, and changes each message with `change`.
async fn in_the_middle(
  host: SocketAddr,
  change: impl Fn(String) -> String + Send + Sync + 'static,
) -> (SocketAddr, Arc<Mutex<String>>) {
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let at = listener.local_addr().unwrap();
  let heard = Arc::new(Mutex::new(String::new()));
  let log = Arc::clone(&heard);
  tokio::spawn(async move {
    while let Ok((mut phone, _)) = listener.accept().await {
      let request = change(message(&mut phone).await);
      let mut server = TcpStream::connect(host).await.unwrap();
      server.write_all(request.as_bytes()).await.unwrap();
      let answer = change(message(&mut server).await);
      phone.write_all(answer.as_bytes()).await.unwrap();
      let mut log = log.lock().unwrap();
      log.push_str(&request);
      log.push_str(&answer);
    }
  });
  (at, heard)
}

/// One HTTP message, headers and all.
async fn message(from: &mut TcpStream) -> String {
  let mut text = String::new();
  let mut buffer = [0; 4096];
  loop {
    if let Some((head, body)) = text.split_once("\r\n\r\n") {
      let length = head
        .lines()
        .find_map(|line| {
          line
            .to_ascii_lowercase()
            .strip_prefix("content-length: ")
            .map(|n| n.parse().unwrap())
        })
        .unwrap_or(0);
      if body.len() >= length {
        return text;
      }
    }
    let read = from.read(&mut buffer).await.unwrap();
    assert_ne!(read, 0, "cut off: {text}");
    text.push_str(std::str::from_utf8(&buffer[..read]).unwrap());
  }
}

#[tokio::test]
async fn a_phone_pairs_with_the_pin_and_can_be_forgotten() {
  let (client, mut disconnect, at) = host().await;
  let health: Health = client.get("/api/health").await.unwrap();
  assert_eq!(health.name, "desk");

  let started: PairingStarted = client.post("/api/pair/start", &()).await.unwrap();
  assert_eq!(pair(at, "", None).await.unwrap_err(), "wrong PIN");
  let paired = pair(at, &started.pin, None).await.unwrap();
  assert_eq!(
    (paired.name.as_str(), paired.id()),
    ("desk", started.public_key.as_str())
  );
  let status: PairingStatus = client.get("/api/pair/status").await.unwrap();
  assert_eq!(
    (status.open, status.paired.as_deref()),
    (false, Some("Phone"))
  );

  let list: Devices = client.get("/api/devices").await.unwrap();
  assert_eq!(list.devices.len(), 1);
  let id = list.devices[0].id.clone();
  assert_eq!(list.devices[0].status, DeviceStatus::Offline);

  let changes = DeviceChanges {
    allow_mic: Some(false),
    speaker_gain: Some(9.0),
    ..DeviceChanges::default()
  };
  client
    .patch(&format!("/api/devices/{id}"), &changes)
    .await
    .unwrap();
  let list: Devices = client.get("/api/devices").await.unwrap();
  let device = &list.devices[0];
  assert_eq!(
    (device.allow_mic, device.allow_speaker, device.speaker_gain),
    (false, true, 2.0),
    "what is left out stays, and volumes stay in range"
  );
  assert!(client.patch("/api/devices/nobody", &changes).await.is_err());

  client
    .act(&format!("/api/devices/{id}/disconnect"))
    .await
    .unwrap();
  assert_eq!(disconnect.recv().await.unwrap(), id);

  client
    .post::<PairingStarted>("/api/pair/start", &())
    .await
    .unwrap();
  client.act("/api/pair/stop").await.unwrap();
  let status: PairingStatus = client.get("/api/pair/status").await.unwrap();
  assert!(!status.open);
  client.delete(&format!("/api/devices/{id}")).await.unwrap();
  assert_eq!(disconnect.recv().await.unwrap(), id);
  assert!(client.delete(&format!("/api/devices/{id}")).await.is_err());
}

#[tokio::test]
async fn a_paired_phone_can_be_renamed() {
  let (client, _disconnect, at) = host().await;
  let started: PairingStarted = client.post("/api/pair/start", &()).await.unwrap();
  pair(at, &started.pin, None).await.unwrap();
  let list: Devices = client.get("/api/devices").await.unwrap();
  let path = format!("/api/devices/{}", list.devices[0].id);

  let long = "x".repeat(60);
  for (asked, shown) in [
    ("  Kitchen phone ", "Kitchen phone"),
    ("   ", "Kitchen phone"),
    (long.as_str(), &long[..40]),
  ] {
    let changes = DeviceChanges {
      name: Some(asked.to_string()),
      ..DeviceChanges::default()
    };
    client.patch(&path, &changes).await.unwrap();

    let list: Devices = client.get("/api/devices").await.unwrap();
    assert_eq!(list.devices[0].name, shown);
  }
}

#[tokio::test]
async fn a_paired_phone_can_be_given_a_picture_but_nothing_else() {
  let (client, _disconnect, at) = host().await;
  let started: PairingStarted = client.post("/api/pair/start", &()).await.unwrap();
  pair(at, &started.pin, None).await.unwrap();
  let list: Devices = client.get("/api/devices").await.unwrap();
  assert_eq!(list.devices[0].picture, "");
  let path = format!("/api/devices/{}", list.devices[0].id);

  let photo = "data:image/webp;base64,UklGRg+/AA==";
  let huge = format!("data:image/png;base64,{}", "A".repeat(100_000));
  for (asked, shown) in [
    ("icon:car", "icon:car"),
    (photo, photo),
    ("https://img.example/1.png", photo),
    ("data:image/svg+xml;base64,PHN2Zz4=", photo),
    ("data:image/png;base64,\"><b>", photo),
    ("icon:", photo),
    (huge.as_str(), photo),
    ("", ""),
  ] {
    let changes = DeviceChanges {
      picture: Some(asked.to_string()),
      ..DeviceChanges::default()
    };
    client.patch(&path, &changes).await.unwrap();

    let list: Devices = client.get("/api/devices").await.unwrap();
    assert_eq!(list.devices[0].picture, shown);
  }
}

#[tokio::test]
async fn listening_in_shows_neither_the_pin_nor_the_phone() {
  let (client, _disconnect, host) = host().await;
  let (at, heard) = in_the_middle(host, |message| message).await;
  let started: PairingStarted = client.post("/api/pair/start", &()).await.unwrap();
  pair(at, &started.pin, Some(started.public_key))
    .await
    .unwrap();

  let heard = heard.lock().unwrap();
  assert!(heard.contains("/api/pair/finish"), "{heard}");
  // Hex may hold the same six digits by chance, so only fields that say what they are count.
  assert!(!heard.contains("\"pin\""), "{heard}");
  assert!(!heard.contains(&format!("\"{}\"", started.pin)), "{heard}");
  assert!(
    !heard.contains("Phone") && !heard.contains("desk"),
    "{heard}"
  );
}

#[tokio::test]
async fn a_key_swapped_in_the_middle_pairs_nobody() {
  let (client, _disconnect, host) = host().await;
  let started: PairingStarted = client.post("/api/pair/start", &()).await.unwrap();
  let own = hex::encode(sonduit_link::crypto::keys::generate().1);
  let theirs = started.public_key.clone();
  let (at, heard) = in_the_middle(host, move |message| message.replace(&theirs, &own)).await;

  // With a scanned code the phone knows the key beforehand, and stops before proving anything.
  let scanned = pair(at, &started.pin, Some(started.public_key)).await;
  assert_eq!(
    scanned.unwrap_err(),
    "this is not the computer the code came from"
  );
  assert!(!heard.lock().unwrap().contains("/api/pair/finish"));

  // With a typed PIN the host sees that they do not mean the same key.
  assert_eq!(pair(at, &started.pin, None).await.unwrap_err(), "wrong PIN");
  let list: Devices = client.get("/api/devices").await.unwrap();
  assert!(list.devices.is_empty());
}

#[tokio::test]
async fn a_reply_that_proves_nothing_is_not_believed() {
  let (client, _disconnect, host) = host().await;
  let started: PairingStarted = client.post("/api/pair/start", &()).await.unwrap();
  let (at, _) = in_the_middle(host, |message| {
    if message.starts_with("HTTP/1.1 200") && message.contains("{\"sealed\":\"") {
      let at = message.find("{\"sealed\":\"").unwrap() + 11;
      let first = if &message[at..=at] == "0" { "1" } else { "0" };
      return format!("{}{first}{}", &message[..at], &message[at + 1..]);
    }
    message
  })
  .await;
  assert_eq!(
    pair(at, &started.pin, None).await.unwrap_err(),
    "the computer could not prove it knows the PIN"
  );
}

#[tokio::test]
async fn a_pin_sent_in_the_clear_is_refused_and_spent() {
  let (client, _disconnect, at) = host().await;
  let started: PairingStarted = client.post("/api/pair/start", &()).await.unwrap();
  let old = serde_json::json!({
    "name": "Phone",
    "pin": started.pin,
    "publicKey": hex::encode(sonduit_link::crypto::keys::generate().1),
  });
  let refused = client
    .post::<serde_json::Value>("/api/pair/complete", &old)
    .await
    .unwrap_err();
  assert!(refused.contains("update Sonduit"), "{refused}");

  // Whoever overheard it cannot use it either.
  let refused = pair(at, &started.pin, None).await.unwrap_err();
  assert!(refused.contains("pairing is not open"), "{refused}");
  let list: Devices = client.get("/api/devices").await.unwrap();
  assert!(list.devices.is_empty());
}

#[tokio::test]
async fn an_older_computer_is_not_sent_the_pin() {
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let at = listener.local_addr().unwrap();
  let old = tokio::spawn(async move {
    let (mut phone, _) = listener.accept().await.unwrap();
    let request = message(&mut phone).await;
    let answer = "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n";
    phone.write_all(answer.as_bytes()).await.unwrap();
    drop(phone);
    let again = tokio::time::timeout(std::time::Duration::from_millis(300), listener.accept());
    assert!(again.await.is_err(), "asked another way");
    request
  });
  let refused = pair(at, "123456", None).await.unwrap_err();
  assert!(refused.contains("update Sonduit on the computer"));
  assert!(!old.await.unwrap().contains("\"pin\""));
}

#[tokio::test]
async fn a_missing_host_says_how_to_start_one() {
  // Bound then dropped, so nothing listens on it.
  let port = TcpListener::bind("127.0.0.1:0")
    .await
    .unwrap()
    .local_addr()
    .unwrap()
    .port();
  let error = Client::new(port)
    .get::<Health>("/api/health")
    .await
    .unwrap_err();
  assert!(error.contains("sonduit serve"), "{error}");
}
