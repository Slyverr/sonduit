//! The addresses a phone can use to reach this computer.

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use sonduit_link::protocol::addresses::{HostAddress, MAX_ADDRESSES};
use tokio::process::Command;
use tokio::sync::watch;

/// How often the interfaces are looked at again, as a cable is plugged in or a network joined.
const REFRESH: Duration = Duration::from_secs(5);

/// Interfaces that only containers and virtual machines can reach.
const VIRTUAL: [&str; 4] = ["docker", "br-", "veth", "virbr"];

/// Interfaces of a VPN: the pairing screen lists them, but a running link must not fail over to
/// one.
const TUNNELS: [&str; 3] = ["tun", "wg", "tailscale"];

/// One usable IPv4 address and the network it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interface {
  pub ip: Ipv4Addr,
  pub prefix: u8,
  /// USB tethering.
  pub usb: bool,
}

/// The drivers a tethering phone shows up with.
const TETHER_DRIVERS: [&str; 4] = ["rndis_host", "cdc_ncm", "cdc_ether", "ipheth"];

/// The kernel driver behind `interface`, when it has a device.
fn driver(interface: &str) -> Option<String> {
  let link = std::fs::read_link(format!("/sys/class/net/{interface}/device/driver")).ok()?;
  Some(link.file_name()?.to_str()?.to_string())
}

/// Picks the usable addresses out of `ip -4 -o addr show`, USB tethering first: it is the
/// steadiest link. `driver` names the driver behind an interface.
pub fn interfaces(output: &str, driver: impl Fn(&str) -> Option<String>) -> Vec<Interface> {
  usable(output, driver, &TUNNELS)
}

fn usable(
  output: &str,
  driver: impl Fn(&str) -> Option<String>,
  left_out: &[&str],
) -> Vec<Interface> {
  let mut found: Vec<Interface> = output
    .lines()
    .filter_map(|line| {
      let mut words = line.split_whitespace();
      let (_, interface, family, address) =
        (words.next()?, words.next()?, words.next()?, words.next()?);
      let skipped = VIRTUAL
        .iter()
        .chain(left_out)
        .any(|v| interface.starts_with(v));
      if family != "inet" || interface == "lo" || skipped {
        return None;
      }
      // Point-to-point addresses come without a prefix: they cover themselves only.
      let (ip, prefix) = address.split_once('/').unwrap_or((address, "32"));
      let usb = interface.starts_with("usb")
        || interface.starts_with("rndis")
        // Named by its USB port, as USB network adapters are too: the driver tells them apart.
        || (interface.starts_with("enp")
          && interface.contains('u')
          && driver(interface).is_some_and(|name| TETHER_DRIVERS.contains(&name.as_str())))
        || ip.starts_with("192.168.42.")
        || ip.starts_with("172.20.10.");
      Some(Interface {
        ip: ip.parse().ok()?,
        prefix: prefix.parse().ok().filter(|p| *p <= 32)?,
        usb,
      })
    })
    .collect();
  found.sort_by_key(|interface| !interface.usb);
  found
}

/// The addresses alone, in the same order, those of a VPN included.
pub fn parse(output: &str, driver: impl Fn(&str) -> Option<String>) -> Vec<String> {
  usable(output, driver, &[])
    .iter()
    .map(|interface| interface.ip.to_string())
    .collect()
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

/// `None` when `ip` could not be run.
async fn show() -> Option<String> {
  match Command::new("ip")
    .args(["-4", "-o", "addr", "show"])
    .output()
    .await
  {
    Ok(out) => Some(String::from_utf8_lossy(&out.stdout).into_owned()),
    Err(e) => {
      tracing::warn!("Could not run ip to list addresses: {e}");
      None
    }
  }
}

/// Empty when they cannot be listed; the user then looks the address up.
pub async fn local_addresses() -> Vec<String> {
  show()
    .await
    .map_or_else(Vec::new, |output| parse(&output, driver))
}

/// The interfaces, kept up to date while someone holds the receiver.
pub fn watch() -> watch::Receiver<Vec<Interface>> {
  let (changed, receiver) = watch::channel(Vec::new());
  tokio::spawn(async move {
    let mut every = tokio::time::interval(REFRESH);
    while !changed.is_closed() {
      every.tick().await;
      // Without `ip` there is nothing to follow; it was said once.
      let Some(output) = show().await else { break };
      changed.send_if_modified(|known| {
        let found = interfaces(&output, driver);
        let differs = *known != found;
        *known = found;
        differs
      });
    }
  });
  receiver
}
