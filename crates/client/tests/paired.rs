use std::net::{Ipv4Addr, SocketAddr};

use sonduit_client::{HostAddress, PairedHost, PairedHosts, Route};

/// A pairing as it is stored, without a computer to make it with.
fn host(key: &str, name: &str) -> PairedHost {
  serde_json::from_value(serde_json::json!({
    "name": name,
    "address": "192.168.1.10",
    "host_key": key,
    "secret_key": "secret",
  }))
  .unwrap()
}

fn selected(hosts: &PairedHosts) -> Option<&str> {
  hosts.selected().map(|host| host.name.as_str())
}

#[test]
fn a_new_pairing_is_selected_and_pairing_again_replaces_it() {
  let mut hosts = PairedHosts::default();
  assert_eq!(selected(&hosts), None);
  hosts.add(host("a", "desk"));
  hosts.add(host("b", "laptop"));
  assert_eq!(selected(&hosts), Some("laptop"));
  hosts.add(host("a", "desk, renamed"));
  assert_eq!(hosts.all().len(), 2);
  assert_eq!(selected(&hosts), Some("desk, renamed"));
}

#[test]
fn forgetting_the_selected_computer_selects_another() {
  let mut hosts = PairedHosts::default();
  hosts.add(host("a", "desk"));
  hosts.add(host("b", "laptop"));
  assert!(hosts.select("a"));
  assert!(!hosts.select("unknown"));
  hosts.forget("b");
  assert_eq!(selected(&hosts), Some("desk"));
  hosts.forget("a");
  assert_eq!(selected(&hosts), None);
}

fn address(last: u8, usb: bool) -> HostAddress {
  HostAddress {
    ip: Ipv4Addr::new(10, 0, 0, last),
    usb,
  }
}

#[test]
fn a_pairing_stored_without_addresses_loads_and_can_learn_them() {
  let mut hosts = PairedHosts::default();
  hosts.add(host("a", "desk"));
  assert!(hosts.all()[0].addresses().is_empty());

  let said = [address(1, true), address(2, false)];
  assert!(hosts.learn("a", &said));
  assert!(!hosts.learn("a", &said), "nothing new");
  assert!(!hosts.learn("a", &[]), "an empty list forgets nothing");
  assert!(!hosts.learn("unknown", &said));

  let stored = serde_json::to_string(&hosts).unwrap();
  let loaded: PairedHosts = serde_json::from_str(&stored).unwrap();
  assert_eq!(loaded.all()[0].addresses(), said);
}

#[test]
fn usb_is_tried_first_then_the_paired_address_then_the_rest() {
  let at = |last, port| SocketAddr::from(([10, 0, 0, last], port));
  let route = Route {
    paired: Some(at(3, 8767)),
    unresolved: None,
    port: 8767,
    learned: vec![address(2, false), address(3, false), address(1, true)],
  };
  assert_eq!(route.candidates(), [at(1, 8767), at(3, 8767), at(2, 8767)]);
  assert_eq!(Route::from(at(9, 1)).candidates(), [at(9, 1)]);
}

#[test]
fn a_usb_address_is_kept_once_the_cable_is_out() {
  let mut hosts = PairedHosts::default();
  hosts.add(host("a", "desk"));
  assert!(hosts.learn("a", &[address(1, true), address(2, false)]));
  assert!(hosts.learn("a", &[address(2, false)]));
  assert_eq!(
    hosts.all()[0].addresses(),
    [address(2, false), address(1, true)]
  );
  assert!(!hosts.learn("a", &[address(2, false)]), "nothing new");

  // Only the latest two, and they keep their place in a full list.
  let full: Vec<_> = (10..16).map(|last| address(last, false)).collect();
  let mut route = Route::from(SocketAddr::from(([10, 0, 0, 9], 1)));
  for usb in 1..4 {
    route.learn(&[address(usb, true)]);
  }
  assert_eq!(
    route.learned,
    [address(3, true), address(2, true), address(1, true)]
  );
  route.learn(&full);
  assert_eq!(route.learned[..4], full[..4]);
  assert_eq!(route.learned[4..], [address(3, true), address(2, true)]);
}
