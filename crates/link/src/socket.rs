//! Settings for the UDP socket that carries the audio, on either end.

use std::os::fd::{AsRawFd, RawFd};
use std::time::Duration;

/// Voice priority and roomier buffers. A system that refuses them still carries the audio.
pub fn tune(sock: &impl AsRawFd) {
  const IPPROTO_IP: i32 = 0;
  const IP_TOS: i32 = 1;
  const SOL_SOCKET: i32 = 1;
  const SO_SNDBUF: i32 = 7;
  const SO_RCVBUF: i32 = 8;
  const SO_PRIORITY: i32 = 12;
  const DSCP_EF: i32 = 0xB8; // Expedited Forwarding (voice priority over Wi-Fi/qdisc)
  const PRIO_INTERACTIVE: i32 = 6;
  const BUF_SIZE: i32 = 262_144;
  unsafe extern "C" {
    fn setsockopt(fd: i32, level: i32, name: i32, value: *const i32, len: u32) -> i32;
  }
  let fd = sock.as_raw_fd();
  for (level, name, value) in [
    (IPPROTO_IP, IP_TOS, DSCP_EF),
    (SOL_SOCKET, SO_PRIORITY, PRIO_INTERACTIVE),
    (SOL_SOCKET, SO_RCVBUF, BUF_SIZE),
    (SOL_SOCKET, SO_SNDBUF, BUF_SIZE),
  ] {
    // Safety: `fd` is open while `sock` is borrowed, and `value` is an `i32` of the length given.
    unsafe { setsockopt(fd, level, name, &value, size_of::<i32>() as u32) };
  }
}

/// Waits up to `timeout` for any of `socks` to have a datagram or an error to report, and sets
/// `ready` to the positions of those that do.
pub fn wait(socks: &[RawFd], timeout: Duration, ready: &mut Vec<usize>) {
  const POLLIN: i16 = 1;
  #[repr(C)]
  struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
  }
  #[cfg(target_os = "android")]
  type Count = u32;
  #[cfg(not(target_os = "android"))]
  type Count = std::ffi::c_ulong;
  unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: Count, timeout_ms: i32) -> i32;
  }
  let mut fds: Vec<_> = socks
    .iter()
    .map(|&fd| PollFd {
      fd,
      events: POLLIN,
      revents: 0,
    })
    .collect();
  let millis = i32::try_from(timeout.as_millis()).unwrap_or(i32::MAX);
  // Safety: `fds` holds as many entries as the count given, and outlives the call.
  unsafe { poll(fds.as_mut_ptr(), fds.len() as Count, millis) };
  ready.clear();
  ready.extend((0..fds.len()).filter(|&i| fds[i].revents != 0));
}
