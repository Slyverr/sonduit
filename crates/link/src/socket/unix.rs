//! Linux and Android.

use std::net::UdpSocket;
use std::os::fd::AsRawFd;
use std::time::Duration;

const SOL_SOCKET: i32 = 1;

fn set(sock: &impl AsRawFd, options: &[(i32, i32, i32)]) {
  unsafe extern "C" {
    fn setsockopt(fd: i32, level: i32, name: i32, value: *const i32, len: u32) -> i32;
  }
  let fd = sock.as_raw_fd();
  for (level, name, value) in options {
    // Safety: `fd` is open while `sock` is borrowed, and `value` is an `i32` of the length given.
    unsafe { setsockopt(fd, *level, *name, value, size_of::<i32>() as u32) };
  }
}

pub fn tune(sock: &impl AsRawFd) {
  const SO_SNDBUF: i32 = 7;
  const SO_RCVBUF: i32 = 8;
  const BUF_SIZE: i32 = 262_144;

  prioritize(sock, true);
  set(
    sock,
    &[
      (SOL_SOCKET, SO_RCVBUF, BUF_SIZE),
      (SOL_SOCKET, SO_SNDBUF, BUF_SIZE),
    ],
  );
}

pub fn prioritize(sock: &impl AsRawFd, voice: bool) {
  const IPPROTO_IP: i32 = 0;
  const IP_TOS: i32 = 1;
  const SO_PRIORITY: i32 = 12;
  const DSCP_EF: i32 = 0xB8; // Expedited Forwarding (voice priority over Wi-Fi/qdisc)
  const PRIO_INTERACTIVE: i32 = 6;

  let dscp = if voice { DSCP_EF } else { 0 };
  // In this order: setting the mark resets the priority, which stays on this machine.
  set(
    sock,
    &[
      (IPPROTO_IP, IP_TOS, dscp),
      (SOL_SOCKET, SO_PRIORITY, PRIO_INTERACTIVE),
    ],
  );
}

pub fn wait(socks: &[&UdpSocket], timeout: Duration, ready: &mut Vec<usize>) {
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
    .map(|sock| PollFd {
      fd: sock.as_raw_fd(),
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
