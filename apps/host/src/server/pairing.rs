use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use tracing::info;

use super::api::{PairRequest, Paired, PairingStarted, PairingStatus};
use super::{Context, ThisComputer, refuse};
use crate::addresses::local_addresses;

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

pub(super) async fn complete(
  State(context): State<Arc<Context>>,
  Json(request): Json<PairRequest>,
) -> Response {
  let mut store = context.store_mut();
  match store.pair(&request.pin, &request.name, &request.public_key) {
    Ok(peer) => {
      info!("Paired with \"{}\" ({})", peer.name, peer.id);
      Json(Paired {
        device_id: store.device_id(),
        host_name: context.name.clone(),
        public_key: store.public_key_hex(),
        token: peer.token,
      })
      .into_response()
    }
    Err(e) => refuse(StatusCode::UNAUTHORIZED, e),
  }
}
