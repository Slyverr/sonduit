//! The commands that talk to a running host.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sonduit::client::Client;
use sonduit::server::api::{DeviceStatus, Devices, PairingStarted, PairingStatus};

pub async fn pair(client: Client) -> Result<(), String> {
  let started: PairingStarted = client.post("/api/pair/start", &()).await?;
  println!("On your phone, enter:");
  match started.addresses.split_first() {
    Some((first, rest)) => {
      println!("  Computer  {first}");
      for other in rest {
        println!("            or {other}");
      }
    }
    None => println!("  Computer  this computer's IP address"),
  }
  println!("  PIN       {}", started.pin);
  println!("\nWaiting {} seconds…", started.expires_in);
  loop {
    tokio::time::sleep(Duration::from_secs(1)).await;
    let status: PairingStatus = client.get("/api/pair/status").await?;
    if let Some(name) = status.paired {
      println!("Paired with \"{name}\".");
      return Ok(());
    }
    if !status.open {
      return Err("pairing closed without a device: run `sonduit pair` again".to_string());
    }
  }
}

pub async fn devices(client: Client) -> Result<(), String> {
  let list: Devices = client.get("/api/devices").await?;
  if list.devices.is_empty() {
    println!("No paired devices. Pair one with `sonduit pair`.");
  }
  let now = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |d| d.as_secs());
  for device in list.devices {
    let seen = match device.status {
      DeviceStatus::Connected => "connected".to_string(),
      DeviceStatus::Online => "app open".to_string(),
      DeviceStatus::Offline => format!("seen {}", age(now.saturating_sub(device.last_seen_unix))),
    };
    println!("{}  {}  ({seen})", device.id, device.name);
  }
  Ok(())
}

pub async fn forget(client: Client, id: &str) -> Result<(), String> {
  client.delete(&format!("/api/devices/{id}")).await?;
  println!("Forgotten.");
  Ok(())
}

fn age(seconds: u64) -> String {
  match seconds {
    0..60 => "just now".to_string(),
    60..3600 => format!("{} min ago", seconds / 60),
    3600..86400 => format!("{} h ago", seconds / 3600),
    _ => format!("{} days ago", seconds / 86400),
  }
}
