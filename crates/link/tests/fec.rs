use sonduit_link::quality::fec::{FecPolicy, QUIET_US};

const S: u64 = 1_000_000;

#[test]
fn starts_protected_and_relaxes_after_a_quiet_spell() {
  let mut f = FecPolicy::default();
  assert!(f.is_on());
  assert!(f.update(0, 0));
  assert!(f.update(10 * S, 0), "still inside the quiet period");
  assert!(!f.update(QUIET_US, 0));
}

#[test]
fn loss_switches_it_back_on_at_once() {
  let mut f = FecPolicy::default();
  f.update(0, 0);
  assert!(!f.update(30 * S, 0));
  assert!(f.update(31 * S, 1));
  assert!(f.update(40 * S, 1), "held for a while after the loss");
  assert!(!f.update(31 * S + QUIET_US, 1));
}

#[test]
fn every_new_loss_restarts_the_timer() {
  let mut f = FecPolicy::default();
  f.update(0, 0);
  f.update(15 * S, 1);
  f.update(30 * S, 2);
  assert!(f.update(30 * S + QUIET_US - 1, 2));
  assert!(!f.update(30 * S + QUIET_US, 2));
}

#[test]
fn a_restarted_stream_resets_the_count_and_protects_again() {
  let mut f = FecPolicy::default();
  f.update(0, 5);
  assert!(!f.update(25 * S, 5));
  assert!(f.update(26 * S, 0), "counter went backwards");
}

#[test]
fn reset_returns_to_the_default() {
  let mut f = FecPolicy::default();
  f.update(0, 0);
  f.update(25 * S, 0);
  assert!(!f.is_on());
  f.reset();
  assert!(f.is_on());
}
