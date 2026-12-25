//! The hosts this phone is paired with: how they came to be, and what is kept between runs.

use std::fs;
use std::io::{self, Write};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sonduit_link::crypto::cover::{COVER_PATH, CoverRef};
use sonduit_link::crypto::exchange::PhoneExchange;
use sonduit_link::crypto::keys;
use sonduit_link::crypto::session::Pairing;
use sonduit_link::protocol::addresses::HostAddress;
use sonduit_link::protocol::packet::AUDIO_PORT_OFFSET;
use sonduit_link::protocol::pairing::{
  Answer, ApiError, DEFAULT_PORT, EXCHANGE_PATH, FINISH_PATH, Greeting, PairRequest, Paired,
  SealedReply, SealedRequest,
};

use super::{Route, http, presence, route};
use crate::{Client, Microphone, Speaker};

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
  /// Where else the computer last said it can be reached.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  addresses: Vec<HostAddress>,
}

impl PairedHost {
  /// Pairs with the host at `address` using the PIN it shows. `phone` is the name it will list.
  /// With `expected_key`, as from a scanned code, a computer with another key is refused.
  ///
  /// The PIN itself is never sent. There is no falling back to doing so for an older computer:
  /// anyone on the network could then pretend to be one.
  pub fn pair(
    address: &str,
    pin: &str,
    phone: &str,
    expected_key: Option<&str>,
  ) -> Result<Self, String> {
    let address = address.trim();
    let server = resolve(address)?;
    let (secret, public) = keys::generate();
    let exchange = PhoneExchange::start(pin.trim());
    let greeting = Greeting {
      message: hex::encode(exchange.message()),
    };
    let answer: Answer = post(server, address, EXCHANGE_PATH, &greeting)?;
    if expected_key.is_some_and(|key| !key.eq_ignore_ascii_case(&answer.public_key)) {
      return Err("this is not the computer the code came from".to_string());
    }

    let host = keys::from_hex(&answer.public_key).ok_or("the computer sent an unusable key")?;
    // Refused now rather than at every connection.
    Pairing::for_phone(secret, host).ok_or("the computer sent an unusable key")?;
    let request = PairRequest {
      name: phone.trim().to_string(),
      public_key: hex::encode(public),
    };
    let request = serde_json::to_vec(&request).map_err(|e| e.to_string())?;
    let (sealed, awaited) = hex::decode(&answer.message)
      .ok()
      .and_then(|message| exchange.request(&message, &host, &request))
      .ok_or("that address is not a Sonduit host")?;
    let request = SealedRequest {
      exchange: answer.exchange,
      sealed: hex::encode(sealed),
    };
    let reply: SealedReply = post(server, address, FINISH_PATH, &request)?;

    // Only the computer that shows the PIN can have made a reply that opens.
    let paired: Paired = hex::decode(&reply.sealed)
      .ok()
      .and_then(|sealed| awaited.open(&sealed))
      .and_then(|paired| serde_json::from_slice(&paired).ok())
      .ok_or("the computer could not prove it knows the PIN")?;
    Ok(Self {
      name: paired.host_name,
      address: address.to_string(),
      host_key: hex::encode(host),
      secret_key: hex::encode(secret),
      addresses: Vec::new(),
    })
  }

  /// Starts the link to this host.
  pub fn connect(&self) -> Result<(Client, Microphone, Speaker), String> {
    let (route, pairing) = self.audio()?;
    Client::start_route(route, pairing).map_err(|e| format!("cannot connect: {e}"))
  }

  /// Tells the computer the app is open. True when it asks the phone to connect; false also
  /// when it cannot be reached. Takes up to a second.
  pub fn announce(&self) -> Result<bool, String> {
    let (route, pairing) = self.audio()?;
    Ok(presence::announce(&route.resolved().candidates(), &pairing).unwrap_or(false))
  }

  /// Asks the computer to forget this phone too, when it can be reached. Takes up to a second.
  pub fn unpair(&self) {
    if let Ok((route, pairing)) = self.audio() {
      // Best effort: the pairing is dropped here whether or not the computer hears of it.
      let _ = presence::unpair(&route.resolved().candidates(), &pairing);
    }
  }

  /// The image behind a track's art, when that is a file on the computer (`cover:…`). `None` for
  /// art of another kind, and when the computer has moved on to another cover. `via` is the
  /// address a running link reaches the computer at, if there is one.
  pub fn cover(&self, art: &str, via: Option<IpAddr>) -> Result<Option<Vec<u8>>, String> {
    let Some(reference) = CoverRef::from_art(art) else {
      return Ok(None);
    };
    let path = format!("{COVER_PATH}{}", reference.token);
    let (server, host) = match via {
      Some(ip) => {
        let server = SocketAddr::new(ip, self.port());
        (server, server.to_string())
      }
      None => (resolve(&self.address)?, host_header(&self.address)),
    };
    let answer =
      http::get(server, &host, &path).map_err(|e| format!("cannot fetch the cover: {e}"))?;
    Ok(
      (answer.status == 200)
        .then(|| reference.open(&answer.body))
        .flatten(),
    )
  }

  /// Where else the computer can be reached, as it last said.
  pub fn addresses(&self) -> &[HostAddress] {
    &self.addresses
  }

  /// The port the computer's HTTP server listens on.
  fn port(&self) -> u16 {
    // Read from the text, as looking a name up can take seconds.
    if self.address.parse::<IpAddr>().is_ok() {
      return DEFAULT_PORT;
    }
    self
      .address
      .rsplit_once(':')
      .and_then(|(_, port)| port.parse().ok())
      .unwrap_or(DEFAULT_PORT)
  }

  /// Where the host's audio server may be, and the keys to talk to it.
  fn audio(&self) -> Result<(Route, Pairing), String> {
    let damaged = || "the stored pairing is damaged: pair again".to_string();
    let secret = keys::from_hex(&self.secret_key).ok_or_else(damaged)?;
    let host = keys::from_hex(&self.host_key).ok_or_else(damaged)?;
    let pairing = Pairing::for_phone(secret, host).ok_or_else(damaged)?;
    let port = self.port().saturating_add(AUDIO_PORT_OFFSET);
    let numeric =
      self.address.parse::<IpAddr>().is_ok() || self.address.parse::<SocketAddr>().is_ok();
    // A name is left for later only when there is somewhere else to start from.
    let (paired, unresolved) = if numeric || self.addresses.is_empty() {
      let mut server = resolve(&self.address)?;
      server.set_port(port);
      (Some(server), None)
    } else {
      (None, Some(self.address.clone()))
    };
    let route = Route {
      paired,
      unresolved,
      port,
      learned: self.addresses.clone(),
    };
    Ok((route, pairing))
  }

  /// The computer's public key, which tells it apart from the others.
  pub fn id(&self) -> &str {
    &self.host_key
  }
}

/// The computers this phone is paired with, one of them chosen to connect to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedHosts {
  hosts: Vec<PairedHost>,
  /// The chosen one's id.
  selected: String,
}

impl PairedHosts {
  pub fn all(&self) -> &[PairedHost] {
    &self.hosts
  }

  /// The computer to connect to; `None` when nothing is paired.
  pub fn selected(&self) -> Option<&PairedHost> {
    self.hosts.iter().find(|host| host.id() == self.selected)
  }

  /// Keeps a new pairing and selects it. Pairing a computer again replaces what was kept of it.
  pub fn add(&mut self, host: PairedHost) {
    self.selected = host.host_key.clone();
    match self.hosts.iter_mut().find(|kept| kept.id() == host.id()) {
      Some(kept) => *kept = host,
      None => self.hosts.push(host),
    }
  }

  /// Keeps what the computer `id` said it can be reached at; `false` when that changes nothing.
  pub fn learn(&mut self, id: &str, addresses: &[HostAddress]) -> bool {
    match self.hosts.iter_mut().find(|host| host.id() == id) {
      Some(host) if !addresses.is_empty() => {
        let merged = route::merge(&host.addresses, addresses);
        let differs = host.addresses != merged;
        host.addresses = merged;
        differs
      }
      _ => false,
    }
  }

  /// Selects the computer `id`; `false` when there is no such one.
  pub fn select(&mut self, id: &str) -> bool {
    let known = self.hosts.iter().any(|host| host.id() == id);
    if known {
      self.selected = id.to_string();
    }
    known
  }

  /// Drops the computer `id`. Forgetting the selected one selects another, if any is left.
  pub fn forget(&mut self, id: &str) {
    self.hosts.retain(|host| host.id() != id);
    if self.selected().is_none() {
      self.selected = self
        .hosts
        .first()
        .map_or_else(String::new, |host| host.host_key.clone());
    }
  }

  /// The computer asking the phone to connect, if one is. All are told the app is open, at once,
  /// so this takes up to a second however many there are.
  pub fn announce(&self) -> Option<&PairedHost> {
    std::thread::scope(|scope| {
      let asking: Vec<_> = self
        .hosts
        .iter()
        .map(|host| (host, scope.spawn(|| host.announce())))
        .collect();
      asking
        .into_iter()
        .find_map(|(host, answer)| matches!(answer.join(), Ok(Ok(true))).then_some(host))
    })
  }

  /// The pairings stored at `path`, none when there is no file.
  pub fn load(path: &Path) -> Result<Self, String> {
    let text = match fs::read_to_string(path) {
      Ok(text) => text,
      Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
      Err(e) => return Err(format!("cannot read the pairings: {e}")),
    };
    serde_json::from_str(&text).map_err(|e| format!("the stored pairings are damaged: {e}"))
  }

  /// Stores the pairings at `path`, readable by this app only.
  pub fn save(&self, path: &Path) -> Result<(), String> {
    let write = || -> io::Result<()> {
      if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
      }
      // Written aside and renamed, so a crash leaves the old list or the new one.
      let partial = path.with_extension("partial");
      let mut options = fs::OpenOptions::new();
      options.write(true).create(true).truncate(true);
      #[cfg(unix)]
      std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
      let mut file = options.open(&partial)?;
      file.write_all(&serde_json::to_vec_pretty(self)?)?;
      file.sync_all()?;
      fs::rename(&partial, path)
    };
    write().map_err(|e| format!("cannot store the pairings: {e}"))
  }
}

/// The socket address for a typed `address`: an IP or name, optionally with a port.
pub(super) fn resolve(address: &str) -> Result<SocketAddr, String> {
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

/// The host checks this header, and only takes addresses and local names.
fn host_header(address: &str) -> String {
  if address.parse::<IpAddr>().is_ok_and(|ip| ip.is_ipv6()) {
    format!("[{address}]")
  } else {
    address.to_string()
  }
}

/// One JSON request. Pairing takes two.
fn post<T: serde::de::DeserializeOwned>(
  server: SocketAddr,
  host: &str,
  path: &str,
  body: &impl Serialize,
) -> Result<T, String> {
  let body = serde_json::to_string(body).map_err(|e| e.to_string())?;
  let answer = http::post(server, &host_header(host), path, &body)
    .map_err(|e| format!("cannot reach the computer at {server}: {e}"))?;
  if answer.status == 404 {
    return Err("update Sonduit on the computer, then pair again".to_string());
  }
  if answer.status != 200 {
    return Err(match serde_json::from_slice::<ApiError>(&answer.body) {
      Ok(refused) => refused.error,
      Err(_) => "the computer refused to pair".to_string(),
    });
  }
  serde_json::from_slice(&answer.body).map_err(|_| "that address is not a Sonduit host".to_string())
}
