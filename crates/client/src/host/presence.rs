//! What a phone tells a paired computer without streaming: that the app is open (and whether the
//! computer wants a connection), or that it should be forgotten.

use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use sonduit_link::crypto::session::{Hello, Pairing, Session};
use sonduit_link::protocol::packet::{CONNECT_REQUEST, PRESENCE, UNPAIR};

use crate::stream::receiver;

/// Waits for the answer to each `HELLO`, which is resent when lost.
const HANDSHAKE: [u64; 3] = [100, 200, 400];
/// How long the computer has to ask for a connection after being told.
const ANSWER: Duration = Duration::from_millis(400);

/// True when the computer asks this phone to connect. `false` also when it does not answer.
pub(crate) fn announce(servers: &[SocketAddr], pairing: &Pairing) -> std::io::Result<bool> {
  let Some((socket, session)) = reach(servers, pairing) else {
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
pub(crate) fn unpair(servers: &[SocketAddr], pairing: &Pairing) -> std::io::Result<()> {
  let Some((socket, session)) = reach(servers, pairing) else {
    return Ok(());
  };
  let mut frame = Vec::new();
  session.seal_ctrl(&[UNPAIR], &mut frame);
  for _ in 0..3 {
    socket.send(&frame)?;
  }
  Ok(())
}

/// Shakes hands with the computer at the first of `servers`, in their order, where it answers. All
/// are tried at once, so this takes no longer than one does.
fn reach(servers: &[SocketAddr], pairing: &Pairing) -> Option<(Arc<UdpSocket>, Session)> {
  // One `HELLO` for all, so the computer makes one session however many of them reach it.
  let hello = pairing.hello();
  thread::scope(|scope| {
    let tries: Vec<_> = servers
      .iter()
      .map(|&server| {
        let hello = &hello;
        scope.spawn(move || handshake(server, pairing, hello))
      })
      .collect();
    tries
      .into_iter()
      .find_map(|attempt| attempt.join().ok().flatten())
  })
}

/// `None` when there is no way to `server`, or the computer does not answer there.
fn handshake(
  server: SocketAddr,
  pairing: &Pairing,
  hello: &Hello,
) -> Option<(Arc<UdpSocket>, Session)> {
  let socket = receiver::open(server).ok()?;
  let mut reply = [0; 128];
  for wait in HANDSHAKE {
    // A refusal, such as nothing listening yet, is like silence: the next turn tries again.
    let _ = socket.send(&hello.wire);
    socket
      .set_read_timeout(Some(Duration::from_millis(wait)))
      .ok()?;
    if let Ok(len) = socket.recv(&mut reply)
      && let Some(session) = pairing.finish(hello, &reply[..len])
    {
      return Some((socket, session));
    }
  }
  None
}
