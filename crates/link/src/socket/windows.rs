//! Windows. Voice priority is missing: Windows ignores it on the socket and wants it asked for
//! through its QoS service.

use std::net::UdpSocket;
use std::os::windows::io::AsRawSocket;
use std::ptr::{null, null_mut};
use std::time::Duration;

#[repr(C)]
struct PollFd {
  socket: usize,
  events: i16,
  revents: i16,
}

#[link(name = "ws2_32")]
unsafe extern "system" {
  fn setsockopt(socket: usize, level: i32, name: i32, value: *const i32, len: i32) -> i32;
  fn WSAIoctl(
    socket: usize,
    code: u32,
    input: *const i32,
    input_len: u32,
    output: *mut u8,
    output_len: u32,
    returned: *mut u32,
    overlapped: *mut u8,
    completion: *const u8,
  ) -> i32;
  fn WSAPoll(fds: *mut PollFd, count: u32, timeout_ms: i32) -> i32;
}

pub fn tune(sock: &impl AsRawSocket) {
  const SOL_SOCKET: i32 = 0xffff;
  const SO_SNDBUF: i32 = 0x1001;
  const SO_RCVBUF: i32 = 0x1002;
  const SIO_UDP_CONNRESET: u32 = 0x9800_000c;
  const BUF_SIZE: i32 = 262_144;

  let socket = sock.as_raw_socket() as usize;
  for name in [SO_RCVBUF, SO_SNDBUF] {
    // Safety: `socket` is open while `sock` is borrowed, and the value is an `i32` of the length
    // given.
    unsafe { setsockopt(socket, SOL_SOCKET, name, &BUF_SIZE, size_of::<i32>() as i32) };
  }

  // Otherwise a phone that is gone makes reading fail, for every other phone on the socket too.
  let (off, mut returned) = (0_i32, 0_u32);
  // Safety: as above; nothing is written but `returned`, and no completion is asked for.
  unsafe {
    WSAIoctl(
      socket,
      SIO_UDP_CONNRESET,
      &off,
      size_of::<i32>() as u32,
      null_mut(),
      0,
      &mut returned,
      null_mut(),
      null(),
    )
  };
}

/// Nothing is marked on Windows.
pub fn prioritize(_sock: &impl AsRawSocket, _voice: bool) {}

pub fn wait(socks: &[&UdpSocket], timeout: Duration, ready: &mut Vec<usize>) {
  const POLLIN: i16 = 0x0300;
  let mut fds: Vec<_> = socks
    .iter()
    .map(|sock| PollFd {
      socket: sock.as_raw_socket() as usize,
      events: POLLIN,
      revents: 0,
    })
    .collect();
  let millis = i32::try_from(timeout.as_millis()).unwrap_or(i32::MAX);
  // Safety: `fds` holds as many entries as the count given, and outlives the call.
  unsafe { WSAPoll(fds.as_mut_ptr(), fds.len() as u32, millis) };
  ready.clear();
  ready.extend((0..fds.len()).filter(|&i| fds[i].revents != 0));
}
