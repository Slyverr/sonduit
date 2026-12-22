//! Pairing over the real HTTP server, the way the command line and a phone use it.

use std::sync::{Arc, RwLock};

use sonduit::cli::Client;
use sonduit::security::SecurityStore;
use sonduit::server::api::{
  DeviceChanges, DeviceStatus, Devices, Health, PairRequest, Paired, PairingStarted, PairingStatus,
};
use sonduit::server::{self, Context};
use sonduit::stats::LinkHub;
use tokio::net::TcpListener;
use tokio::sync::broadcast;

async fn host() -> (Client, broadcast::Receiver<String>) {
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let port = listener.local_addr().unwrap().port();
  let (disconnect, disconnect_rx) = broadcast::channel(4);
  let context = Context {
    security: Arc::new(RwLock::new(SecurityStore::in_memory())),
    name: "desk".to_string(),
    disconnect,
    stats: LinkHub::new(Default::default()),
    covers: Arc::default(),
  };
  tokio::spawn(server::serve(
    listener,
    context,
    Vec::new(),
    std::future::pending(),
  ));
  (Client::new(port), disconnect_rx)
}

#[tokio::test]
async fn a_phone_pairs_with_the_pin_and_can_be_forgotten() {
  let (client, mut disconnect) = host().await;
  let health: Health = client.get("/api/health").await.unwrap();
  assert_eq!(health.name, "desk");

  let started: PairingStarted = client.post("/api/pair/start", &()).await.unwrap();
  let request = |pin: &str| PairRequest {
    name: "Phone".to_string(),
    pin: pin.to_string(),
    public_key: hex::encode(sonduit_link::crypto::keys::generate().1),
  };
  let refused = client
    .post::<Paired>("/api/pair/complete", &request(""))
    .await
    .unwrap_err();
  assert_eq!(refused, "wrong PIN");

  let paired: Paired = client
    .post("/api/pair/complete", &request(&started.pin))
    .await
    .unwrap();
  assert_eq!(
    (paired.host_name.as_str(), paired.device_id),
    ("desk", health.device_id)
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
