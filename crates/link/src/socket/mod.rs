//! Settings for the UDP socket that carries the audio, on either end.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::net::UdpSocket;
use std::time::Duration;

#[cfg(unix)]
use std::os::fd::AsRawFd as Socket;
#[cfg(windows)]
use std::os::windows::io::AsRawSocket as Socket;

#[cfg(unix)]
use self::unix as system;
#[cfg(windows)]
use self::windows as system;

/// Voice priority and roomier buffers. A system that refuses them still carries the audio.
pub fn tune(sock: &impl Socket) {
  system::tune(sock);
}

/// Waits up to `timeout` for any of `socks` to have a datagram or an error to report, and sets
/// `ready` to the positions of those that do.
pub fn wait(socks: &[&UdpSocket], timeout: Duration, ready: &mut Vec<usize>) {
  system::wait(socks, timeout, ready);
}
