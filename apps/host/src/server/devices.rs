use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};

use super::api::{Device, DeviceChanges, DeviceStatus, Devices};
use super::{Context, ThisComputer, refuse};

pub(super) async fn list(_: ThisComputer, State(context): State<Arc<Context>>) -> Json<Devices> {
  let mut devices: Vec<Device> = context
    .store()
    .peers()
    .map(|p| {
      let link = hex::decode(&p.id)
        .ok()
        .and_then(|id| <[u8; 8]>::try_from(id).ok());
      let connected = link.filter(|id| context.stats.connected(id));
      Device {
        id: p.id.clone(),
        name: p.name.clone(),
        picture: p.picture.clone(),
        status: if connected.is_some() {
          DeviceStatus::Connected
        } else if context.stats.online(&p.id) {
          DeviceStatus::Online
        } else {
          DeviceStatus::Offline
        },
        over_usb: connected.and_then(|id| context.stats.over_usb(&id)),
        allow_mic: p.allow_mic,
        allow_speaker: p.allow_speaker,
        allow_media: p.allow_media,
        show_now_playing: p.show_now_playing,
        mic_gain: p.mic_gain,
        speaker_gain: p.speaker_gain,
        mic_level: link.map_or(0.0, |id| context.stats.mic_level(&id)),
        last_seen_unix: p.last_seen_unix,
      }
    })
    .collect();
  devices.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
  Json(Devices { devices })
}

pub(super) async fn change(
  _: ThisComputer,
  State(context): State<Arc<Context>>,
  Path(id): Path<String>,
  Json(changes): Json<DeviceChanges>,
) -> Response {
  let found = context.store_mut().change(&id, |device| {
    if let Some(name) = changes.name {
      device.name = name;
    }
    if let Some(picture) = changes.picture {
      device.picture = picture;
    }
    device.allow_mic = changes.allow_mic.unwrap_or(device.allow_mic);
    device.allow_speaker = changes.allow_speaker.unwrap_or(device.allow_speaker);
    device.allow_media = changes.allow_media.unwrap_or(device.allow_media);
    device.show_now_playing = changes.show_now_playing.unwrap_or(device.show_now_playing);
    device.mic_gain = changes.mic_gain.unwrap_or(device.mic_gain);
    device.speaker_gain = changes.speaker_gain.unwrap_or(device.speaker_gain);
  });
  if !found {
    return unknown();
  }
  StatusCode::NO_CONTENT.into_response()
}

/// Asks the device's app, if it is open or listening, to connect; its user decides.
pub(super) async fn connect(
  _: ThisComputer,
  State(context): State<Arc<Context>>,
  Path(id): Path<String>,
) -> Response {
  if context.store().peer(&id).is_none() {
    return unknown();
  }
  context.stats.request_connect(&id);
  StatusCode::NO_CONTENT.into_response()
}

/// Ends the device's connection; it stays paired.
pub(super) async fn disconnect(
  _: ThisComputer,
  State(context): State<Arc<Context>>,
  Path(id): Path<String>,
) -> Response {
  if context.store().peer(&id).is_none() {
    return unknown();
  }
  // No listener is fine: then there is no connection to end.
  let _ = context.disconnect.send(id);
  StatusCode::NO_CONTENT.into_response()
}

pub(super) async fn forget(
  _: ThisComputer,
  State(context): State<Arc<Context>>,
  Path(id): Path<String>,
) -> Response {
  if !context.store_mut().forget(&id) {
    return unknown();
  }
  let _ = context.disconnect.send(id);
  StatusCode::NO_CONTENT.into_response()
}

fn unknown() -> Response {
  refuse(StatusCode::NOT_FOUND, "no paired device has that id")
}
