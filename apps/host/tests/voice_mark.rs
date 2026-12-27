//! Packets are marked as voice, except for a phone whose network drops the marked ones.

#![cfg(target_os = "linux")]

mod common;

use std::net::{SocketAddr, UdpSocket};
use std::os::fd::AsRawFd;
use std::time::Duration;

use common::host;
use sonduit_link::crypto::session::{Hello, Pairing};
use sonduit_link::protocol::packet;

const VOICE: u8 = 0xB8;

/// A phone's socket that sees how packets are marked.
struct Phone(UdpSocket);

impl Phone {
  fn new(host: SocketAddr) -> Self {
    const IPPROTO_IP: i32 = 0;
    const IP_RECVTOS: i32 = 13;
    unsafe extern "C" {
      fn setsockopt(fd: i32, level: i32, name: i32, value: *const i32, len: u32) -> i32;
    }

    let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
    sock.connect(host).unwrap();
    sock.set_read_timeout(Some(Duration::from_secs(2))).unwrap();

    // Safety: the socket is open, and the value is an `i32` of the length given.
    let set = unsafe { setsockopt(sock.as_raw_fd(), IPPROTO_IP, IP_RECVTOS, &1, 4) };
    assert_eq!(set, 0);

    Self(sock)
  }

  /// The next packet, with its mark.
  fn receive(&self) -> (Vec<u8>, u8) {
    #[repr(C)]
    struct Part {
      base: *mut u8,
      len: usize,
    }
    #[repr(C)]
    struct Message {
      name: *mut u8,
      name_len: u32,
      parts: *mut Part,
      part_count: usize,
      control: *mut u8,
      control_len: usize,
      flags: i32,
    }
    /// One control message, which is all that was asked for.
    #[repr(C)]
    struct Control {
      len: usize,
      level: i32,
      kind: i32,
      tos: u8,
      rest: [u8; 7],
    }
    unsafe extern "C" {
      fn recvmsg(fd: i32, message: *mut Message, flags: i32) -> isize;
    }

    let mut frame = vec![0; 4096];
    let mut control = Control {
      len: 0,
      level: 0,
      kind: 0,
      tos: 0,
      rest: [0; 7],
    };
    let mut part = Part {
      base: frame.as_mut_ptr(),
      len: frame.len(),
    };
    let mut message = Message {
      name: std::ptr::null_mut(),
      name_len: 0,
      parts: &mut part,
      part_count: 1,
      control: (&raw mut control).cast(),
      control_len: size_of::<Control>(),
      flags: 0,
    };

    // Safety: every pointer is to a live buffer of the length given with it.
    let len = unsafe { recvmsg(self.0.as_raw_fd(), &mut message, 0) };
    frame.truncate(usize::try_from(len).expect("a packet"));

    (frame, control.tos)
  }

  fn ask(&self, hello: &Hello) -> (Vec<u8>, u8) {
    self.0.send(&hello.wire).unwrap();
    self.receive()
  }

  /// Uses the keys of `accept`, and returns how what the host then says is marked.
  fn connect(&self, pairing: &Pairing, hello: &Hello, accept: &[u8]) -> u8 {
    let session = pairing.finish(hello, accept).unwrap();
    let mut wire = Vec::new();
    session.seal_ctrl(&packet::keepalive(0), &mut wire);
    self.0.send(&wire).unwrap();
    self.receive().1
  }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_that_hears_the_first_answer_gets_voice_packets() {
  let host = host().await;
  let (pairing, phone) = (host.phone(), Phone::new(host.addr));
  let hello = pairing.hello();

  let (accept, mark) = phone.ask(&hello);

  assert_eq!(mark, VOICE);
  assert_eq!(phone.connect(&pairing, &hello, &accept), VOICE);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_that_keeps_asking_gets_unmarked_packets() {
  let host = host().await;
  let (pairing, phone) = (host.phone(), Phone::new(host.addr));
  let hello = pairing.hello();

  let marks = [(); 3].map(|()| phone.ask(&hello).1);
  assert_eq!(marks, [VOICE, VOICE, 0]);

  let (accept, _) = phone.ask(&hello);
  assert_eq!(phone.connect(&pairing, &hello, &accept), 0);

  // Another phone, or this one on another network, still gets its priority.
  let (elsewhere, again) = (Phone::new(host.addr), pairing.hello());
  assert_eq!(elsewhere.ask(&again).1, VOICE);
}

#[tokio::test(flavor = "multi_thread")]
async fn asking_again_once_connected_changes_nothing() {
  let host = host().await;
  let (pairing, phone) = (host.phone(), Phone::new(host.addr));
  let hello = pairing.hello();

  let (accept, _) = phone.ask(&hello);
  phone.connect(&pairing, &hello, &accept);

  let probe = Phone::new(host.addr);
  let marks = [(); 4].map(|()| probe.ask(&hello).1);
  assert_eq!(marks, [VOICE; 4]);
}
