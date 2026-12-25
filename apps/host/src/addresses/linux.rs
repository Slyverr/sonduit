//! Listing the interfaces with `ip`.

use tokio::process::Command;

use super::Interface;

/// Interfaces that only containers and virtual machines can reach.
const VIRTUAL: [&str; 4] = ["docker", "br-", "veth", "virbr"];

/// Interfaces of a VPN: the pairing screen lists them, but a running link must not fail over to
/// one.
const TUNNELS: [&str; 3] = ["tun", "wg", "tailscale"];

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

/// The usable ones, USB tethering first, and those of a VPN when `tunnels` are wanted too.
/// `None` when they cannot be listed.
pub async fn interfaces_now(tunnels: bool) -> Option<Vec<Interface>> {
  let left_out: &[&str] = if tunnels { &[] } else { &TUNNELS };
  Some(usable(&show().await?, driver, left_out))
}
