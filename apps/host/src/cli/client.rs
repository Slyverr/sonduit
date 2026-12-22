//! Talks to the host running on this computer, for the command line. The API is local and small,
//! so this speaks just enough HTTP/1.1 instead of pulling in a client library.

use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::server::api::ApiError;

pub struct Client {
  port: u16,
}

impl Client {
  pub fn new(port: u16) -> Self {
    Self { port }
  }

  pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
    self.json("GET", path, "").await
  }

  pub async fn post<T: DeserializeOwned>(
    &self,
    path: &str,
    body: &impl Serialize,
  ) -> Result<T, String> {
    let body = serde_json::to_string(body).map_err(|e| e.to_string())?;
    self.json("POST", path, &body).await
  }

  /// A change, answered with no content.
  pub async fn patch(&self, path: &str, body: &impl Serialize) -> Result<(), String> {
    let body = serde_json::to_string(body).map_err(|e| e.to_string())?;
    self.send("PATCH", path, &body).await.map(drop)
  }

  /// An action that takes nothing and is answered with no content.
  pub async fn act(&self, path: &str) -> Result<(), String> {
    self.send("POST", path, "").await.map(drop)
  }

  /// A request answered with no content.
  pub async fn delete(&self, path: &str) -> Result<(), String> {
    self.send("DELETE", path, "").await.map(drop)
  }

  async fn json<T: DeserializeOwned>(
    &self,
    method: &str,
    path: &str,
    body: &str,
  ) -> Result<T, String> {
    let answer = self.send(method, path, body).await?;
    serde_json::from_str(&answer).map_err(|e| format!("unexpected answer from the host: {e}"))
  }

  async fn send(&self, method: &str, path: &str, body: &str) -> Result<String, String> {
    let port = self.port;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.map_err(|_| {
      format!("no Sonduit host is running on port {port}: start it with `sonduit serve`")
    })?;
    let request = format!(
      "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n\
       Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
      body.len()
    );
    let broken = |e: std::io::Error| format!("lost the connection to the host: {e}");
    stream.write_all(request.as_bytes()).await.map_err(broken)?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.map_err(broken)?;

    let (head, body) = answer
      .split_once("\r\n\r\n")
      .ok_or("the host answered with no headers")?;
    let status: u16 = head
      .split_whitespace()
      .nth(1)
      .and_then(|s| s.parse().ok())
      .unwrap_or(0);
    if (200..300).contains(&status) {
      return Ok(body.to_string());
    }
    Err(match serde_json::from_str::<ApiError>(body) {
      Ok(refused) => refused.error,
      Err(_) => format!("the host refused ({status}): {body}"),
    })
  }
}
