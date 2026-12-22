//! Settings for the UDP socket that carries the audio, on either end.

use std::os::fd::AsRawFd;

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
