use tokio::net::UdpSocket;

/// Voice priority and roomier buffers for the audio socket.
pub(super) fn tune(sock: &UdpSocket) {
  use std::os::fd::AsRawFd;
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
    fn setsockopt(fd: i32, level: i32, name: i32, value: *const std::ffi::c_void, len: u32) -> i32;
  }
  let fd = sock.as_raw_fd();
  // Safety: `fd` is a live UDP socket owned by `sock` and the pointers refer to initialised `i32`s.
  unsafe {
    setsockopt(fd, IPPROTO_IP, IP_TOS, (&DSCP_EF as *const i32).cast(), 4);
    setsockopt(
      fd,
      SOL_SOCKET,
      SO_PRIORITY,
      (&PRIO_INTERACTIVE as *const i32).cast(),
      4,
    );
    setsockopt(
      fd,
      SOL_SOCKET,
      SO_RCVBUF,
      (&BUF_SIZE as *const i32).cast(),
      4,
    );
    setsockopt(
      fd,
      SOL_SOCKET,
      SO_SNDBUF,
      (&BUF_SIZE as *const i32).cast(),
      4,
    );
  }
}
