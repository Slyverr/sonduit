use sonduit_client::{PairedHost, PairedHosts};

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
