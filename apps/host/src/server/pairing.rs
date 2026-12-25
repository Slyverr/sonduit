use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use tracing::{info, warn};

use sonduit_link::protocol::pairing::{Answer, Greeting, Paired, SealedReply, SealedRequest};

use super::api::{PairingStarted, PairingStatus};
use super::{Context, ThisComputer, refuse};
use crate::addresses::local_addresses;
use crate::security::PairError;

/// How long a PIN is accepted.
const PAIRING_WINDOW: Duration = Duration::from_secs(60);

pub(super) async fn start(
  _: ThisComputer,
  State(context): State<Arc<Context>>,
) -> Json<PairingStarted> {
  let addresses = local_addresses().await;
  let mut store = context.store_mut();
  let pin = store.open_pairing(PAIRING_WINDOW);
  Json(PairingStarted {
    pin,
    expires_in: PAIRING_WINDOW.as_secs(),
    addresses,
    public_key: store.public_key_hex(),
  })
}

pub(super) async fn stop(_: ThisComputer, State(context): State<Arc<Context>>) -> StatusCode {
  context.store_mut().close_pairing();
  StatusCode::NO_CONTENT
}

pub(super) async fn status(
  _: ThisComputer,
  State(context): State<Arc<Context>>,
) -> Json<PairingStatus> {
  let store = context.store();
  Json(PairingStatus {
    open: store.is_pairing_open(),
    paired: store.last_paired().map(|p| p.name.clone()),
  })
}

/// A phone begins to pair. Nothing here tells it whether it has the right PIN.
pub(super) async fn exchange(
  State(context): State<Arc<Context>>,
  Json(greeting): Json<Greeting>,
) -> Response {
  let mut store = context.store_mut();
  let begun = hex::decode(&greeting.message)
    .map_err(|_| PairError::BadExchange)
    .and_then(|message| store.begin_exchange(&message));

  match begun {
    Ok((exchange, message)) => Json(Answer {
      exchange,
      message: hex::encode(message),
      public_key: store.public_key_hex(),
    })
    .into_response(),
    Err(e) => refuse(StatusCode::UNAUTHORIZED, e),
  }
}

pub(super) async fn finish(
  State(context): State<Arc<Context>>,
  Json(request): Json<SealedRequest>,
) -> Response {
  let paired = hex::decode(&request.sealed)
    .map_err(|_| PairError::BadExchange)
    .and_then(|sealed| context.store_mut().pair(&request.exchange, &sealed));

  match paired {
    Ok((peer, reply)) => {
      info!("Paired with \"{}\" ({})", peer.name, peer.id);
      let paired = Paired {
        host_name: context.name.clone(),
      };
      let paired = serde_json::to_vec(&paired).expect("a name is plain data");
      Json(SealedReply {
        sealed: hex::encode(reply.seal(&paired)),
      })
      .into_response()
    }
    Err(e) => refuse(StatusCode::UNAUTHORIZED, e),
  }
}

/// A phone too old to keep the PIN to itself. Whoever listens has it now, so it is no longer good.
pub(super) async fn plain(State(context): State<Arc<Context>>) -> Response {
  context.store_mut().close_pairing();
  warn!("Refused a phone that sends the PIN unencrypted: update Sonduit on it");
  refuse(
    StatusCode::UPGRADE_REQUIRED,
    "update Sonduit on this phone, then pair again",
  )
}
