//! A host this phone is paired with: how it came to be, and what is kept between runs.

use std::fs;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sonduit_link::keys;
use sonduit_link::packet::AUDIO_PORT_OFFSET;
use sonduit_link::pairing::{ApiError, DEFAULT_PORT, PAIR_PATH, PairRequest, Paired};
use sonduit_link::session::Pairing;

use crate::{Client, Microphone, Speaker};

/// How long the computer may take to answer while pairing.
const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedHost {
  /// The name the computer gave.
  pub name: String,
  /// Where it is, as typed at pairing: a name or IP address, with a port if not the usual one.
  pub address: String,
  /// The computer's hex public key.
  host_key: String,
  /// This phone's hex secret key, made for this computer only.
  secret_key: String,
}

impl PairedHost {
  /// Pairs with the host at `address` using the PIN it shows. `phone` is the name it will list.
  pub fn pair(address: &str, pin: &str, phone: &str) -> Result<Self, String> {
    let address = address.trim();
    let server = resolve(address)?;
    let (secret, public) = keys::generate();
    let request = PairRequest {
      name: phone.trim().to_string(),
      pin: pin.trim().to_string(),
      public_key: hex::encode(public),
    };
    let paired: Paired = post(server, address, PAIR_PATH, &request)?;
    keys::from_hex(&paired.public_key).ok_or("the computer sent an unusable key")?;
    Ok(Self {
      name: paired.host_name,
      address: address.to_string(),
      host_key: paired.public_key,
      secret_key: hex::encode(secret),
    })
  }

  /// Starts the link to this host.
  pub fn connect(&self) -> Result<(Client, Microphone, Speaker), String> {
    let damaged = || "the stored pairing is damaged: pair again".to_string();
    let secret = keys::from_hex(&self.secret_key).ok_or_else(damaged)?;
    let host = keys::from_hex(&self.host_key).ok_or_else(damaged)?;
    let pairing = Pairing::for_phone(secret, host).ok_or_else(damaged)?;
    let mut server = resolve(&self.address)?;
    server.set_port(server.port().saturating_add(AUDIO_PORT_OFFSET));
    Client::start(server, pairing).map_err(|e| format!("cannot connect: {e}"))
  }

  /// The pairing stored at `path`, `None` when there is none.
  pub fn load(path: &Path) -> Result<Option<Self>, String> {
    let text = match fs::read_to_string(path) {
      Ok(text) => text,
      Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
      Err(e) => return Err(format!("cannot read the pairing: {e}")),
    };
    serde_json::from_str(&text)
      .map(Some)
      .map_err(|e| format!("the stored pairing is damaged: {e}"))
  }

  /// Stores the pairing at `path`, readable by this app only.
  pub fn save(&self, path: &Path) -> Result<(), String> {
    let write = || -> io::Result<()> {
      if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
      }
      // Written aside and renamed, so a crash leaves the old pairing or the new one.
      let partial = path.with_extension("partial");
      let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&partial)?;
      file.write_all(&serde_json::to_vec_pretty(self)?)?;
      file.sync_all()?;
      fs::rename(&partial, path)
    };
    write().map_err(|e| format!("cannot store the pairing: {e}"))
  }
}

/// The socket address for a typed `address`: an IP or name, optionally with a port.
fn resolve(address: &str) -> Result<SocketAddr, String> {
  if let Ok(ip) = address.parse::<IpAddr>() {
    return Ok(SocketAddr::new(ip, DEFAULT_PORT));
  }
  let found = if address.contains(':') {
    address.to_socket_addrs()
  } else {
    (address, DEFAULT_PORT).to_socket_addrs()
  };
  found
    .ok()
    .and_then(|mut found| found.next())
    .ok_or_else(|| format!("\"{address}\" is not an address"))
}

/// One JSON request over plain HTTP/1.1, which is all pairing needs.
fn post<T: serde::de::DeserializeOwned>(
  server: SocketAddr,
  host: &str,
  path: &str,
  body: &impl Serialize,
) -> Result<T, String> {
  let unreachable = |e: io::Error| format!("cannot reach the computer at {server}: {e}");
  let mut stream = TcpStream::connect_timeout(&server, TIMEOUT).map_err(unreachable)?;
  stream
    .set_read_timeout(Some(TIMEOUT))
    .map_err(unreachable)?;
  let body = serde_json::to_string(body).map_err(|e| e.to_string())?;
  // The host checks this header, and only takes addresses and local names.
  let host = if host.parse::<IpAddr>().is_ok_and(|ip| ip.is_ipv6()) {
    format!("[{host}]")
  } else {
    host.to_string()
  };
  let request = format!(
    "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n\
     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
    body.len()
  );
  stream.write_all(request.as_bytes()).map_err(unreachable)?;
  let mut answer = String::new();
  stream.read_to_string(&mut answer).map_err(unreachable)?;

  let (head, body) = answer
    .split_once("\r\n\r\n")
    .ok_or("that address is not a Sonduit host")?;
  if head.split_whitespace().nth(1) != Some("200") {
    return Err(match serde_json::from_str::<ApiError>(body) {
      Ok(refused) => refused.error,
      Err(_) => "the computer refused to pair".to_string(),
    });
  }
  serde_json::from_str(body).map_err(|_| "that address is not a Sonduit host".to_string())
}
