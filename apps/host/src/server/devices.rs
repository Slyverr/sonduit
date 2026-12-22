use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};

use super::api::{Device, Devices};
use super::{Context, ThisComputer, refuse};

pub(super) async fn list(_: ThisComputer, State(context): State<Arc<Context>>) -> Json<Devices> {
  let mut devices: Vec<Device> = context
    .store()
    .peers()
    .map(|p| Device {
      id: p.id.clone(),
      name: p.name.clone(),
      last_seen_unix: p.last_seen_unix,
    })
    .collect();
  devices.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
  Json(Devices { devices })
}

pub(super) async fn forget(
  _: ThisComputer,
  State(context): State<Arc<Context>>,
  Path(id): Path<String>,
) -> Response {
  if !context.store_mut().forget(&id) {
    return refuse(StatusCode::NOT_FOUND, "no paired device has that id");
  }
  // Ends its audio connection; no listener is fine.
  let _ = context.forgotten.send(id);
  StatusCode::NO_CONTENT.into_response()
}
