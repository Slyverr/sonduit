use sonduit::server::guard::{host_allowed, origin_allowed};

#[test]
fn local_names_and_addresses_are_accepted() {
  for host in [
    "127.0.0.1:8765",
    "192.168.1.10:8765",
    "[::1]:8765",
    "[fe80::1]:8765",
    "localhost:8765",
    "mydesktop",
    "mydesktop.local:8765",
    "mydesktop.lan.",
    "tauri.localhost",
  ] {
    assert!(host_allowed(host, &[]), "{host}");
  }
}

#[test]
fn public_names_are_rejected_unless_listed() {
  for host in [
    "evil.example.com",
    "127.0.0.1.nip.io:8765",
    "local.example.com",
    "",
  ] {
    assert!(!host_allowed(host, &[]), "{host}");
  }
  let extra = vec!["desk.tail1234.ts.net".to_string()];
  assert!(host_allowed("Desk.tail1234.ts.net:8765", &extra));
}

#[test]
fn only_the_app_and_same_origin_pages_are_accepted() {
  let host = Some("192.168.1.10:8765");
  for origin in [
    "tauri://localhost",
    "http://tauri.localhost",
    "http://localhost:5173",
    "http://127.0.0.1:8765",
    "http://[::1]:8765",
    "http://192.168.1.10:8765",
  ] {
    assert!(origin_allowed(origin, host), "{origin}");
  }
  for origin in [
    "null",
    "https://evil.example.com",
    "http://localhost.evil.example.com",
    "http://192.168.1.10:9999",
    "http://tauri.localhost.evil.example.com",
  ] {
    assert!(!origin_allowed(origin, host), "{origin}");
  }
}
