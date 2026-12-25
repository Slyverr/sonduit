//! Listing the interfaces with the IP Helper API.

use std::net::Ipv4Addr;

use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR, WIN32_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{
  GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
  GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IF_TYPE_PPP, IF_TYPE_SOFTWARE_LOOPBACK,
  IF_TYPE_TUNNEL, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

use super::Interface;

/// Adapters that only containers and virtual machines can reach. One that has a way out of the
/// computer counts all the same: with a shared Hyper-V switch it is the computer's own.
const VIRTUAL: [&str; 3] = ["hyper-v", "virtualbox", "vmware"];
/// Adapters of a VPN: the pairing screen lists them, but a running link must not fail over to one.
const TUNNELS: [&str; 5] = ["tailscale", "tap-windows", "vpn", "wintun", "wireguard"];
/// What a tethering phone shows up as.
const TETHERS: [&str; 4] = ["remote ndis", "rndis", "usb ncm", "apple mobile device"];

/// A network adapter that is up, as Windows describes it.
#[derive(Debug, Clone)]
pub struct Adapter {
  /// The driver's name for it.
  pub description: String,
  pub ip: Ipv4Addr,
  pub prefix: u8,
  /// A tunnel or dial-up connection.
  pub tunnel: bool,
  /// It leads somewhere beyond its own network.
  pub gateway: bool,
}

/// Picks the usable ones, USB tethering first: it is the steadiest link. Those of a VPN only
/// when `tunnels` are wanted too.
pub fn usable(adapters: &[Adapter], tunnels: bool) -> Vec<Interface> {
  let mut found: Vec<Interface> = adapters
    .iter()
    .filter_map(|adapter| {
      let description = adapter.description.to_lowercase();
      let is = |names: &[&str]| names.iter().any(|name| description.contains(name));
      let tunnel = adapter.tunnel || is(&TUNNELS);
      if (is(&VIRTUAL) && !adapter.gateway) || (tunnel && !tunnels) {
        return None;
      }
      let [a, b, c, _] = adapter.ip.octets();
      let usb = is(&TETHERS) || [a, b, c] == [192, 168, 42] || [a, b, c] == [172, 20, 10];
      Some(Interface {
        ip: adapter.ip,
        prefix: adapter.prefix,
        usb,
      })
    })
    .collect();
  found.sort_by_key(|interface| !interface.usb);
  found
}

/// The usable interfaces as they are now, as [`usable`] picks them. `None` when they cannot be
/// listed.
pub async fn interfaces_now(tunnels: bool) -> Option<Vec<Interface>> {
  match adapters() {
    Ok(adapters) => Some(usable(&adapters, tunnels)),
    Err(e) => {
      tracing::warn!(
        "Could not list the network adapters: {}",
        e.to_hresult().message()
      );
      None
    }
  }
}

fn adapters() -> Result<Vec<Adapter>, WIN32_ERROR> {
  let flags = GAA_FLAG_INCLUDE_GATEWAYS
    | GAA_FLAG_SKIP_ANYCAST
    | GAA_FLAG_SKIP_MULTICAST
    | GAA_FLAG_SKIP_DNS_SERVER;
  let mut size = 16 * 1024_u32;
  let buffer = loop {
    // Of `u64`s, which the structures inside are aligned like.
    let mut buffer = vec![0_u64; size.div_ceil(8) as usize];
    // Safety: `buffer` has room for the `size` bytes announced.
    let result = unsafe {
      GetAdaptersAddresses(
        u32::from(AF_INET.0),
        flags,
        None,
        Some(buffer.as_mut_ptr().cast()),
        &mut size,
      )
    };
    match WIN32_ERROR(result) {
      NO_ERROR => break buffer,
      // An adapter came up meanwhile: `size` says what is needed now.
      ERROR_BUFFER_OVERFLOW => {}
      failed => return Err(failed),
    }
  };

  let mut found = Vec::new();
  let mut next = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
  // Safety: Windows filled `buffer` with a list whose links stay inside it or are null, and
  // `buffer` outlives the loop.
  while let Some(adapter) = unsafe { next.as_ref() } {
    next = adapter.Next;
    if adapter.OperStatus != IfOperStatusUp || adapter.IfType == IF_TYPE_SOFTWARE_LOOPBACK {
      continue;
    }
    // Safety: as above.
    let description = unsafe { adapter.Description.to_string() }.unwrap_or_default();
    let mut address = adapter.FirstUnicastAddress;
    // Safety: as above.
    while let Some(entry) = unsafe { address.as_ref() } {
      address = entry.Next;
      // Safety: only IPv4 was asked for, so each address is a `SOCKADDR_IN`.
      let Some(socket) = (unsafe { entry.Address.lpSockaddr.cast::<SOCKADDR_IN>().as_ref() })
      else {
        continue;
      };
      // Safety: every byte pattern is a valid `u32`.
      let ip = Ipv4Addr::from(u32::from_be(unsafe { socket.sin_addr.S_un.S_addr }));
      // An adapter that was given no address makes one up, which leads nowhere.
      if ip.is_link_local() {
        continue;
      }
      found.push(Adapter {
        description: description.clone(),
        ip,
        prefix: entry.OnLinkPrefixLength.min(32),
        tunnel: matches!(adapter.IfType, IF_TYPE_TUNNEL | IF_TYPE_PPP),
        gateway: !adapter.FirstGatewayAddress.is_null(),
      });
    }
  }
  Ok(found)
}
