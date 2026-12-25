//! What `ip` prints, which only Linux has.
#![cfg(target_os = "linux")]

use sonduit::addresses::{Interface, interfaces, offered, over_usb, parse};
use sonduit_link::protocol::addresses::MAX_ADDRESSES;

/// Every USB network device is a tethering phone.
fn tethering(_: &str) -> Option<String> {
  Some("rndis_host".to_string())
}

#[test]
fn loopback_and_virtual_interfaces_are_left_out_and_usb_comes_first() {
  let output = "\
1: lo    inet 127.0.0.1/8 scope host lo
2: wlp2s0    inet 192.168.1.10/24 brd 192.168.1.255 scope global wlp2s0
3: docker0    inet 172.17.0.1/16 brd 172.17.255.255 scope global docker0
4: br-4f1a    inet 172.18.0.1/16 scope global br-4f1a
5: enp0s20u1    inet 192.168.42.100/24 scope global enp0s20u1
";
  assert_eq!(parse(output, tethering), ["192.168.42.100", "192.168.1.10"]);
}

#[test]
fn an_interface_keeps_its_subnet() {
  let output = "\
2: wlp2s0    inet 192.168.1.10/24 brd 192.168.1.255 scope global wlp2s0
3: enp48s0f4u1    inet 10.110.28.69/24 scope global enp48s0f4u1
";
  let found = interfaces(output, tethering);
  assert_eq!(
    found[0],
    Interface {
      ip: [10, 110, 28, 69].into(),
      prefix: 24,
      usb: true
    }
  );
  assert_eq!(over_usb(&found, [10, 110, 28, 199].into()), Some(true));
  assert_eq!(over_usb(&found, [192, 168, 1, 50].into()), Some(false));
  assert_eq!(over_usb(&found, [203, 0, 113, 9].into()), None);
}

#[test]
fn a_phone_is_offered_only_so_many_addresses() {
  let output: String = (0..10)
    .map(|i| format!("{i}: eth{i}    inet 10.0.{i}.1/24 scope global eth{i}\n"))
    .collect();
  assert_eq!(
    offered(&interfaces(&output, tethering)).len(),
    MAX_ADDRESSES
  );
}

#[test]
fn a_usb_network_adapter_is_not_a_tether() {
  let output = "2: enp0s20u2    inet 10.0.0.2/24 scope global enp0s20u2\n";
  let usb = |driver: Option<&str>| interfaces(output, |_| driver.map(str::to_string))[0].usb;
  for driver in ["rndis_host", "cdc_ncm", "cdc_ether", "ipheth"] {
    assert!(usb(Some(driver)), "{driver}");
  }
  assert!(!usb(Some("r8152")));
  assert!(!usb(None));
}
#[test]
fn a_vpn_is_listed_for_pairing_but_not_offered_to_a_running_link() {
  let output = "\
2: wlp2s0    inet 192.168.1.10/24 brd 192.168.1.255 scope global wlp2s0
3: tailscale0    inet 100.64.0.3/32 scope global tailscale0
4: wg0    inet 10.8.0.2/24 scope global wg0
5: tun0    inet 10.9.0.2 peer 10.9.0.1/32 scope global tun0
";
  assert_eq!(parse(output, tethering).len(), 4);
  assert_eq!(
    offered(&interfaces(output, tethering)),
    offered(&interfaces(output.lines().next().unwrap(), tethering))
  );
  assert_eq!(interfaces(output, tethering).len(), 1);
}
