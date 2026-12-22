//! The addresses a phone can use to reach this computer.

use tokio::process::Command;

/// Interfaces that only containers and virtual machines can reach.
const VIRTUAL: [&str; 4] = ["docker", "br-", "veth", "virbr"];

/// Picks the usable IPv4 addresses out of `ip -4 -o addr show`, USB tethering first: it is the
/// steadiest link.
pub fn parse(output: &str) -> Vec<String> {
  let mut found: Vec<(bool, &str)> = output
    .lines()
    .filter_map(|line| {
      let mut words = line.split_whitespace();
      let (_, interface, family, address) =
        (words.next()?, words.next()?, words.next()?, words.next()?);
      let ip = address.split('/').next()?;
      if family != "inet" || interface == "lo" || VIRTUAL.iter().any(|v| interface.starts_with(v)) {
        return None;
      }
      let usb = interface.starts_with("usb")
        || interface.starts_with("rndis")
        || (interface.starts_with("enp") && interface.contains('u'))
        || ip.starts_with("192.168.42.")
        || ip.starts_with("172.20.10.");
      Some((usb, ip))
    })
    .collect();
  found.sort_by_key(|(usb, _)| !usb);
  found.into_iter().map(|(_, ip)| ip.to_string()).collect()
}

/// Empty when they cannot be listed; the user then looks the address up.
pub async fn local_addresses() -> Vec<String> {
  match Command::new("ip")
    .args(["-4", "-o", "addr", "show"])
    .output()
    .await
  {
    Ok(out) => parse(&String::from_utf8_lossy(&out.stdout)),
    Err(e) => {
      tracing::warn!("Could not run ip to list addresses: {e}");
      Vec::new()
    }
  }
}
