//! The addresses a phone can use to reach this computer.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
pub mod windows;

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

#[cfg(target_os = "linux")]
pub use linux::{interfaces, parse};
use sonduit_link::protocol::addresses::{HostAddress, MAX_ADDRESSES};
use tokio::sync::watch;

#[cfg(target_os = "linux")]
use self::linux as system;
#[cfg(windows)]
use self::windows as system;

/// How often the interfaces are looked at again, as a cable is plugged in or a network joined.
const REFRESH: Duration = Duration::from_secs(5);

/// One usable IPv4 address and the network it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interface {
  pub ip: Ipv4Addr,
  pub prefix: u8,
  /// USB tethering.
  pub usb: bool,
}

/// What phones are told.
pub fn offered(interfaces: &[Interface]) -> Vec<HostAddress> {
  interfaces
    .iter()
    .take(MAX_ADDRESSES)
    .map(|&Interface { ip, usb, .. }| HostAddress { ip, usb })
    .collect()
}

/// Whether `peer` is on a USB tethering network; `None` when it is on none of the computer's own
/// networks, so the interface it comes through is not known.
pub fn over_usb(interfaces: &[Interface], peer: IpAddr) -> Option<bool> {
  let IpAddr::V4(peer) = peer else {
    return None;
  };
  interfaces
    .iter()
    .filter(|i| {
      let mask = u32::MAX.checked_shl(32 - u32::from(i.prefix)).unwrap_or(0);
      u32::from(i.ip) & mask == u32::from(peer) & mask
    })
    .max_by_key(|i| i.prefix)
    .map(|i| i.usb)
}

/// Empty when they cannot be listed; the user then looks the address up.
pub async fn local_addresses() -> Vec<String> {
  let found = system::interfaces_now(true).await.unwrap_or_default();
  found
    .iter()
    .map(|interface| interface.ip.to_string())
    .collect()
}

/// The interfaces, kept up to date while someone holds the receiver.
pub fn watch() -> watch::Receiver<Vec<Interface>> {
  let (changed, receiver) = watch::channel(Vec::new());
  tokio::spawn(async move {
    let mut every = tokio::time::interval(REFRESH);
    while !changed.is_closed() {
      every.tick().await;
      // When they cannot be listed there is nothing to follow; it was said once.
      let Some(found) = system::interfaces_now(false).await else {
        break;
      };
      changed.send_if_modified(|known| {
        let differs = *known != found;
        *known = found;
        differs
      });
    }
  });
  receiver
}
