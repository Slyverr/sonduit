//! Just enough HTTP/1.1 to talk to a host on the local network.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use sonduit_link::crypto::cover::MAX_COVER;

/// How long the host may take to answer.
const TIMEOUT: Duration = Duration::from_secs(5);
/// The longest answer read: a cover with its headers.
const MOST: u64 = MAX_COVER as u64 + 4096;

pub struct Answer {
  pub status: u16,
  pub body: Vec<u8>,
}

/// `host` is what the `Host` header says; the server checks it.
pub fn get(server: SocketAddr, host: &str, path: &str) -> io::Result<Answer> {
  request(server, host, "GET", path, "")
}

/// Sends `body` as JSON.
pub fn post(server: SocketAddr, host: &str, path: &str, body: &str) -> io::Result<Answer> {
  request(server, host, "POST", path, body)
}

fn request(
  server: SocketAddr,
  host: &str,
  method: &str,
  path: &str,
  body: &str,
) -> io::Result<Answer> {
  let mut stream = TcpStream::connect_timeout(&server, TIMEOUT)?;
  stream.set_read_timeout(Some(TIMEOUT))?;
  let request = format!(
    "{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n\
     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
    body.len()
  );
  stream.write_all(request.as_bytes())?;
  let mut answer = Vec::new();
  stream.take(MOST).read_to_end(&mut answer)?;

  let not_http = || io::Error::other("not an HTTP answer");
  let end = answer.windows(4).position(|w| w == b"\r\n\r\n");
  let body = answer.split_off(end.ok_or_else(not_http)? + 4);
  let status = String::from_utf8_lossy(&answer)
    .split_whitespace()
    .nth(1)
    .and_then(|status| status.parse().ok())
    .ok_or_else(not_http)?;
  Ok(Answer { status, body })
}
