//! When the connection moves, with the clock handed in.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use sonduit_client::{Path, PathPolicy, Step};

fn path(last: u8, usb: bool) -> Path {
  Path {
    server: SocketAddr::from(([192, 0, 2, last], 9)),
    usb,
    paired: false,
    separate: true,
  }
}

fn paired(last: u8) -> Path {
  Path {
    paired: true,
    ..path(last, false)
  }
}

struct Run {
  policy: PathPolicy,
  start: Instant,
  ms: u64,
  /// Which addresses answer probes.
  answering: Vec<SocketAddr>,
  /// Whether the path in use delivers.
  alive: bool,
  /// Whether sound is playing; without it the path delivers only answers to pings.
  sounding: bool,
  moves: Vec<(u64, SocketAddr)>,
  pings: u32,
  reopened: u32,
}

impl Run {
  fn new(active: Path, others: &[Path]) -> Self {
    let start = Instant::now();
    let mut policy = PathPolicy::new(active, start);
    policy.set_standbys(others);
    Self {
      policy,
      start,
      ms: 0,
      // The path started on answers too, once it is one of the others.
      answering: others.iter().chain([&active]).map(|p| p.server).collect(),
      alive: true,
      sounding: true,
      moves: Vec::new(),
      pings: 0,
      reopened: 0,
    }
  }

  /// Time passes with the thread asleep.
  fn sleep(&mut self, ms: u64) {
    self.ms += ms;
  }

  /// Time passes in steps of 10 ms; while the path delivers, sound arrives in each, or else an
  /// answer to the regular ping twice a second.
  fn pass(&mut self, ms: u64) {
    let mut steps = Vec::new();
    let mut asked = false;
    for _ in 0..ms / 10 {
      self.ms += 10;
      let now = self.start + Duration::from_millis(self.ms);
      if self.alive && (self.sounding || asked || self.ms.is_multiple_of(500)) {
        self.policy.heard(now);
      }
      if self.alive && self.sounding {
        self.policy.played(now);
      }
      asked = false;
      self.policy.tick(now, &mut steps);
      for &step in &steps {
        match step {
          Step::Ping => {
            self.pings += 1;
            asked = true;
          }
          Step::Probe(server) => {
            if self.answering.contains(&server) {
              self.policy.answered(server, now);
            }
          }
          Step::Reopen(_) => self.reopened += 1,
          Step::Move(server) => self.moves.push((self.ms, server)),
        }
      }
    }
  }
}

#[test]
fn dead_usb_is_left_after_150_ms_and_dead_wifi_after_400() {
  for (usb, limit) in [(true, 150), (false, 400)] {
    let other = path(2, false);
    let mut run = Run::new(path(1, usb), &[other]);
    run.pass(2000);
    assert!(run.moves.is_empty());

    run.alive = false;
    let dead = run.ms;
    run.pass(600);
    let &(at, to) = run.moves.first().unwrap();
    assert_eq!((at - dead, to), (limit, other.server));
    assert!(run.pings > 0, "asked before giving up");
  }
}

#[test]
fn an_unreachable_path_is_left_at_once() {
  let mut run = Run::new(path(1, true), &[path(2, false)]);
  run.pass(2000);
  run.alive = false;
  run.policy.unreachable();
  run.pass(10);
  assert_eq!(run.moves.len(), 1);
}

#[test]
fn nothing_moves_to_an_address_that_has_not_answered() {
  let mut run = Run::new(path(1, true), &[path(2, false)]);
  run.answering.clear();
  run.pass(2000);
  run.alive = false;
  run.pass(2000);
  assert!(run.moves.is_empty());
  assert_eq!(run.pings, 0);
  assert!(run.reopened > 0, "a silent address gets a new socket");
}

#[test]
fn usb_that_answers_is_moved_to_and_wifi_is_not() {
  let usb = path(2, true);
  let mut run = Run::new(path(1, false), &[usb]);
  run.pass(1000);
  assert_eq!(run.moves.len(), 1, "{:?}", run.moves);
  let (at, to) = run.moves[0];
  // The first probe at once, then two more 200 ms apart.
  assert!(to == usb.server && (400..=450).contains(&at), "{at}");

  let mut run = Run::new(path(1, false), &[path(2, false)]);
  run.pass(5000);
  assert!(run.moves.is_empty(), "sideways only when the path fails");
}

#[test]
fn usb_that_keeps_failing_is_left_alone_longer_each_time() {
  let (wifi, usb) = (path(1, false), path(2, true));
  let mut run = Run::new(wifi, &[usb]);
  let mut waits = Vec::new();
  for _ in 0..6 {
    while run.policy.active() != usb {
      run.pass(10);
      assert!(run.ms < 200_000);
    }
    // It fails soon after being moved to.
    run.alive = false;
    run.pass(200);
    assert_eq!(run.policy.active(), wifi);
    run.alive = true;
    let failed = run.moves.last().unwrap().0;
    while run.policy.active() != usb {
      run.pass(10);
      assert!(run.ms < 200_000);
    }
    waits.push((run.moves.last().unwrap().0 - failed + 500) / 1000);
  }
  assert_eq!(&waits[..5], [3, 6, 12, 24, 30], "{waits:?}");
}
#[test]
fn a_dead_path_is_left_for_the_paired_address_or_else_the_first() {
  for (others, to) in [
    ([path(2, false), paired(3)], paired(3)),
    ([path(2, false), path(3, false)], path(2, false)),
  ] {
    let mut run = Run::new(path(1, true), &others);
    run.pass(2000);
    run.alive = false;
    run.pass(300);
    assert_eq!(run.policy.active(), to);
  }
}

#[test]
fn the_paired_address_is_returned_to_once_it_has_answered_for_a_while() {
  let mut run = Run::new(path(1, false), &[path(2, false), paired(3)]);
  run.pass(9_000);
  assert!(run.moves.is_empty());
  run.pass(3_000);
  assert_eq!(run.policy.active(), paired(3));
  run.pass(30_000);
  assert_eq!(run.moves.len(), 1);
}

#[test]
fn waking_late_is_not_silence() {
  let mut run = Run::new(path(1, true), &[path(2, false)]);
  run.pass(2000);
  run.sleep(400);
  run.alive = false;
  run.pass(10);
  assert!(run.moves.is_empty());
  assert_eq!(run.pings, 1, "asked first");
  run.alive = true;
  run.pass(500);
  assert!(run.moves.is_empty());

  run.sleep(400);
  run.alive = false;
  run.pass(100);
  assert_eq!(run.moves.len(), 1, "no answer to the ping");
}

#[test]
fn without_sound_pings_are_slow_and_silence_is_given_a_second() {
  for usb in [true, false] {
    let mut run = Run::new(path(1, usb), &[path(2, false)]);
    run.sounding = false;
    run.pass(3000);
    let before = run.pings;
    run.pass(10_000);
    assert!(run.pings - before <= 25, "{}", run.pings - before);
    assert!(run.moves.is_empty());

    run.alive = false;
    let dead = run.ms;
    run.pass(1500);
    let (at, _) = run.moves[0];
    assert!((500..=1000).contains(&(at - dead)), "{}", at - dead);
  }
}

#[test]
fn a_replaced_socket_has_to_answer_again() {
  let other = path(2, false);
  let mut run = Run::new(path(1, true), &[other]);
  run.pass(2000);
  run.policy.unverified(other.server);
  run.answering.clear();
  run.alive = false;
  run.pass(500);
  assert!(run.moves.is_empty());
}
