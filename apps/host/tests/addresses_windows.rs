//! Network adapters as Windows describes them.
#![cfg(windows)]

use std::net::Ipv4Addr;

use sonduit::addresses::windows::{Adapter, interfaces_now, usable};

fn adapter(description: &str, ip: [u8; 4]) -> Adapter {
  Adapter {
    description: description.to_string(),
    ip: ip.into(),
    prefix: 24,
    tunnel: false,
    gateway: true,
  }
}

fn ips(adapters: &[Adapter], tunnels: bool) -> Vec<Ipv4Addr> {
  usable(adapters, tunnels).iter().map(|i| i.ip).collect()
}

#[test]
fn a_tethering_phone_comes_first() {
  let wifi = adapter("Intel(R) Wi-Fi 6 AX200 160MHz", [192, 168, 1, 10]);
  let phone = adapter(
    "Remote NDIS based Internet Sharing Device",
    [10, 110, 28, 69],
  );
  let found = usable(&[wifi, phone], false);
  assert_eq!(found[0].ip, Ipv4Addr::new(10, 110, 28, 69));
  assert!(found[0].usb && !found[1].usb);
}

#[test]
fn a_virtual_adapter_counts_only_with_a_way_out() {
  let shared = adapter("Hyper-V Virtual Ethernet Adapter", [192, 168, 1, 10]);
  let mut inside = adapter("Hyper-V Virtual Ethernet Adapter #2", [172, 20, 80, 1]);
  inside.gateway = false;
  assert_eq!(
    ips(&[inside, shared], false),
    [Ipv4Addr::new(192, 168, 1, 10)]
  );
}

#[test]
fn a_vpn_is_listed_for_pairing_but_not_offered_to_a_running_link() {
  let mut dialed = adapter("Work", [10, 9, 0, 2]);
  dialed.tunnel = true;
  let adapters = [adapter("WireGuard Tunnel", [10, 8, 0, 2]), dialed];
  assert_eq!(ips(&adapters, true).len(), 2);
  assert!(ips(&adapters, false).is_empty());
}

#[tokio::test]
async fn this_computers_adapters_can_be_listed() {
  assert!(interfaces_now(true).await.is_some());
}
