//! The queue deepened for a change of path.

use sonduit_link::quality::reorder::ReorderQueue;

fn pushed(queue: &mut ReorderQueue<u32>, seq: u32) -> Vec<u32> {
  let mut out = Vec::new();
  queue.push(seq, seq, |packet| out.push(packet));
  out
}

#[test]
fn a_deep_queue_waits_for_the_slower_path() {
  let mut queue = ReorderQueue::starting_at(10);
  queue.set_depth(8, |_| {});
  // The new path's packets arrive before the last ones of the old.
  assert_eq!(pushed(&mut queue, 13), [0; 0]);
  assert_eq!(pushed(&mut queue, 14), [0; 0]);
  assert_eq!(pushed(&mut queue, 10), [10]);
  assert_eq!(pushed(&mut queue, 11), [11]);
  assert_eq!(pushed(&mut queue, 12), [12, 13, 14]);
}

#[test]
fn a_deep_queue_does_not_wait_across_a_long_break() {
  let mut queue = ReorderQueue::starting_at(10);
  queue.set_depth(8, |_| {});
  assert_eq!(pushed(&mut queue, 40), [40]);
  assert_eq!(pushed(&mut queue, 41), [41]);
}

#[test]
fn what_a_queue_holds_goes_in_order_when_it_is_made_shallow() {
  let mut queue = ReorderQueue::starting_at(10);
  queue.set_depth(8, |_| {});
  for seq in [13, 12, 15] {
    pushed(&mut queue, seq);
  }
  let mut out = Vec::new();
  queue.set_depth(1, |packet| out.push(packet));
  assert_eq!(out, [12, 13]);
  queue.flush(|packet| out.push(packet));
  assert_eq!(out, [12, 13, 15]);
}
