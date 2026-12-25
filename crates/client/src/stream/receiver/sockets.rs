//! Opening the sockets to the host's addresses.

use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use sonduit_link::socket;

/// The longest a read blocks.
const WAKE: Duration = Duration::from_millis(50);

/// A socket for talking to `server`.
pub(crate) fn open(server: SocketAddr) -> io::Result<Arc<UdpSocket>> {
  let any: SocketAddr = match server {
    SocketAddr::V4(_) => (Ipv4Addr::UNSPECIFIED, 0).into(),
    SocketAddr::V6(_) => (Ipv6Addr::UNSPECIFIED, 0).into(),
  };

  let sock = UdpSocket::bind(any)?;
  sock.connect(server)?;

  socket::tune(&sock);
  sock.set_read_timeout(Some(WAKE))?;

  Ok(Arc::new(sock))
}

/// A socket to nowhere, for a link that has no address it can reach yet: sending on it fails.
pub(crate) fn unconnected() -> io::Result<Arc<UdpSocket>> {
  let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
  sock.set_read_timeout(Some(WAKE))?;

  Ok(Arc::new(sock))
}

/// A socket to the first of `servers` there is a way to, looking from `from` on and around, with
/// its position. A network that is gone has no way to its addresses.
pub(crate) fn open_from(
  servers: &[SocketAddr],
  from: usize,
) -> io::Result<(usize, Arc<UdpSocket>)> {
  let mut failed = io::Error::from(io::ErrorKind::AddrNotAvailable);

  for at in (0..servers.len()).map(|step| (from + step) % servers.len()) {
    match open(servers[at]) {
      Ok(socket) => return Ok((at, socket)),
      Err(e) => failed = e,
    }
  }

  Err(failed)
}
