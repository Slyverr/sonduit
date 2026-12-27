//! What `ListenService.kt` runs while the app is closed. It is another process, without Tauri.

use std::path::Path;

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use sonduit_client::PairedHosts;

/// Tells the paired computers the phone is there. `{ id, name }` of one asking for a connection, else null.
#[unsafe(no_mangle)]
extern "system" fn Java_dev_sonduit_app_ListenService_announce<'l>(
  mut env: JNIEnv<'l>,
  _: JClass<'l>,
  pairings: JString<'l>,
) -> jstring {
  let Ok(pairings) = env.get_string(&pairings).map(String::from) else {
    return std::ptr::null_mut();
  };
  // Read each time: the app may have changed it since.
  let hosts = PairedHosts::load(Path::new(&pairings)).unwrap_or_default();

  hosts
    .announce()
    .map(|host| serde_json::json!({ "id": host.id(), "name": host.name }).to_string())
    .and_then(|asking| env.new_string(asking).ok())
    .map_or(std::ptr::null_mut(), JString::into_raw)
}
