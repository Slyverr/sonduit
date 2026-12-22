//! Pairing over the real HTTP server, the way the command line and a phone use it.

use std::sync::{Arc, RwLock};

use sonduit::client::Client;
use sonduit::security::SecurityStore;
use sonduit::server::api::{Devices, Health, PairRequest, Paired, PairingStarted, PairingStatus};
use sonduit::server::{self, Context};
use sonduit::stats::LinkHub;
use tokio::net::TcpListener;
use tokio::sync::broadcast;

async fn host() -> (Client, broadcast::Receiver<String>) {
  let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
  let port = listener.local_addr().unwrap().port();
  let (forgotten, forgotten_rx) = broadcast::channel(4);
  let context = Context {
    security: Arc::new(RwLock::new(SecurityStore::in_memory())),
    name: "desk".to_string(),
    forgotten,
    stats: LinkHub::new(Default::default()),
  };
  tokio::spawn(server::serve(
    listener,
    context,
    Vec::new(),
    std::future::pending(),
  ));
  (Client::new(port), forgotten_rx)
}

#[tokio::test]
async fn a_phone_pairs_with_the_pin_and_can_be_forgotten() {
  let (client, mut forgotten) = host().await;
  let health: Health = client.get("/api/health").await.unwrap();
  assert_eq!(health.name, "desk");

  let started: PairingStarted = client.post("/api/pair/start", &()).await.unwrap();
  let request = |pin: &str| PairRequest {
    name: "Phone".to_string(),
    pin: pin.to_string(),
    public_key: hex::encode(sonduit_link::keys::generate().1),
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
  client.delete(&format!("/api/devices/{id}")).await.unwrap();
  assert_eq!(forgotten.recv().await.unwrap(), id);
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
