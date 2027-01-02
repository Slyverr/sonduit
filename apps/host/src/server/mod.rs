//! The HTTP side: pairing and the list of trusted devices.

pub mod api;
mod devices;
pub mod guard;
mod pairing;

use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

use axum::extract::{ConnectInfo, FromRequestParts, Path as UrlPath, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::middleware;
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, patch, post};
use sonduit_link::crypto::cover::COVER_PATH;
use sonduit_link::protocol::pairing::{EXCHANGE_PATH, FINISH_PATH, PLAIN_PATH};
use tokio::net::TcpListener;
use tokio::sync::broadcast;

use crate::audio::Setup;
use crate::media::covers::Covers;
use crate::security::SecurityStore;
use crate::stats::LinkHub;

/// What the request handlers share.
pub struct Context {
  pub security: Arc<RwLock<SecurityStore>>,
  /// Name this computer shows to devices.
  pub name: String,
  /// Told the id of a device whose connections are to end.
  pub disconnect: broadcast::Sender<String>,
  /// Live figures of the audio links.
  pub stats: Arc<LinkHub>,
  /// The current track's cover, sealed for phones.
  pub covers: Arc<Covers>,
  /// What stands in the way of the sound.
  pub setup: Arc<Setup>,
}

impl Context {
  fn store(&self) -> RwLockReadGuard<'_, SecurityStore> {
    self
      .security
      .read()
      .expect("the trust store lock is never poisoned")
  }

  fn store_mut(&self) -> RwLockWriteGuard<'_, SecurityStore> {
    self
      .security
      .write()
      .expect("the trust store lock is never poisoned")
  }
}

/// Serves the API on `listener` until `shutdown` resolves.
pub async fn serve(
  listener: TcpListener,
  context: Context,
  allow_hosts: Vec<String>,
  shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
  let app = axum::Router::new()
    .route("/api/health", get(health))
    .route("/api/audio", patch(change_audio))
    .route("/api/stats", get(stats))
    .route("/api/pair/start", post(pairing::start))
    .route("/api/pair/status", get(pairing::status))
    .route(EXCHANGE_PATH, post(pairing::exchange))
    .route(FINISH_PATH, post(pairing::finish))
    .route(PLAIN_PATH, post(pairing::plain))
    .route("/api/devices", get(devices::list))
    .route(
      "/api/devices/{id}",
      patch(devices::change).delete(devices::forget),
    )
    .route("/api/devices/{id}/connect", post(devices::connect))
    .route("/api/devices/{id}/disconnect", post(devices::disconnect))
    .route("/api/pair/stop", post(pairing::stop))
    .route(&format!("{COVER_PATH}{{token}}"), get(cover))
    .layer(middleware::from_fn_with_state(
      Arc::new(allow_hosts),
      guard::check,
    ))
    .with_state(Arc::new(context));
  axum::serve(
    listener,
    app.into_make_service_with_connect_info::<SocketAddr>(),
  )
  .with_graceful_shutdown(shutdown)
  .await
}

async fn health(State(context): State<Arc<Context>>) -> Json<api::Health> {
  Json(api::Health {
    name: context.name.clone(),
    device_id: context.store().device_id(),
    version: option_env!("SONDUIT_VERSION")
      .filter(|v| !v.is_empty())
      .unwrap_or(env!("CARGO_PKG_VERSION"))
      .to_string(),
    setup: api::Setup {
      no_cable: context.setup.no_cable.load(Ordering::Relaxed),
      cable_is_output: context.setup.cable_is_output.load(Ordering::Relaxed),
      can_follow_system_mute: cfg!(target_os = "linux"),
      follow_system_mute: context.setup.follow_system_mute.load(Ordering::Relaxed),
      system_muted: context.setup.system_muted.load(Ordering::Relaxed),
    },
  })
}

async fn change_audio(
  _: ThisComputer,
  State(context): State<Arc<Context>>,
  Json(changes): Json<api::AudioChanges>,
) -> StatusCode {
  if let Some(follow) = changes.follow_system_mute {
    context
      .setup
      .follow_system_mute
      .store(follow, Ordering::Relaxed);
    context.store_mut().set_follow_system_mute(follow);
  }
  StatusCode::NO_CONTENT
}

/// Sealed, and only the phones that were shown the track hold the key.
async fn cover(State(context): State<Arc<Context>>, UrlPath(token): UrlPath<String>) -> Response {
  match context.covers.sealed(&token) {
    Some(sealed) => sealed.to_vec().into_response(),
    None => StatusCode::NOT_FOUND.into_response(),
  }
}

/// Latency, jitter and loss of each phone's link, and the state of the mic path.
async fn stats(_: ThisComputer, State(context): State<Arc<Context>>) -> Json<serde_json::Value> {
  let store = context.store();
  Json(
    context
      .stats
      .snapshot_json(|id| store.peer(&hex::encode(id)).map(|p| p.name.clone())),
  )
}

fn refuse(status: StatusCode, error: impl ToString) -> Response {
  (
    status,
    Json(api::ApiError {
      error: error.to_string(),
    }),
  )
    .into_response()
}

/// Extractor for requests that only this computer may make.
struct ThisComputer;

impl<S: Send + Sync> FromRequestParts<S> for ThisComputer {
  type Rejection = Response;

  async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Response> {
    match parts.extensions.get::<ConnectInfo<SocketAddr>>() {
      Some(ConnectInfo(from)) if from.ip().is_loopback() => Ok(Self),
      _ => Err(refuse(
        StatusCode::FORBIDDEN,
        "only this computer may do that",
      )),
    }
  }
}
