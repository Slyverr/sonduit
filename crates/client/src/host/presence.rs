//! What a phone tells a paired computer without streaming: that the app is open (and whether the
//! computer wants a connection), or that it should be forgotten.

use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

use sonduit_link::crypto::session::{Pairing, Session};
use sonduit_link::protocol::packet::{CONNECT_REQUEST, PRESENCE, UNPAIR};

use crate::stream::receiver;

/// Waits for the answer to each `HELLO`, which is resent when lost.
const HANDSHAKE: [u64; 3] = [100, 200, 400];
/// How long the computer has to ask for a connection after being told.
const ANSWER: Duration = Duration::from_millis(400);

/// True when the computer asks this phone to connect. `false` also when it does not answer.
pub(crate) fn announce(server: SocketAddr, pairing: &Pairing) -> std::io::Result<bool> {
  let socket = receiver::open(server)?;
  let Some(session) = handshake(&socket, pairing)? else {
    return Ok(false);
  };
  let mut frame = Vec::new();
  session.seal_ctrl(&[PRESENCE], &mut frame);
  socket.send(&frame)?;
  socket.set_read_timeout(Some(ANSWER))?;
  let mut reply = [0; 128];
  let Ok(len) = socket.recv(&mut reply) else {
    return Ok(false);
  };
  Ok(
    session
      .open_in_place(&mut reply[..len])
      .is_some_and(|frame| frame.control && frame.plain == [CONNECT_REQUEST]),
  )
}

/// Asks the computer to forget this phone. Nothing answers, so it is sent a few times; a computer
/// that cannot be reached keeps the phone in its list.
pub(crate) fn unpair(server: SocketAddr, pairing: &Pairing) -> std::io::Result<()> {
  let socket = receiver::open(server)?;
  let Some(session) = handshake(&socket, pairing)? else {
    return Ok(());
  };
  let mut frame = Vec::new();
  session.seal_ctrl(&[UNPAIR], &mut frame);
  for _ in 0..3 {
    socket.send(&frame)?;
  }
  Ok(())
}

fn handshake(socket: &UdpSocket, pairing: &Pairing) -> std::io::Result<Option<Session>> {
  let hello = pairing.hello();
  let mut reply = [0; 128];
  for wait in HANDSHAKE {
    socket.send(&hello.wire)?;
    socket.set_read_timeout(Some(Duration::from_millis(wait)))?;
    if let Ok(len) = socket.recv(&mut reply)
      && let Some(session) = pairing.finish(&hello, &reply[..len])
    {
      return Ok(Some(session));
    }
  }
  Ok(None)
}
