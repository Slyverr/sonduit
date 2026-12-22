use bytes::Bytes;
use sonduit::udp::reorder::ReorderQueue;

#[test]
fn reassembles_out_of_order_and_resyncs() {
  let mut q = ReorderQueue::new();
  let mut out = Vec::new();
  q.push(10, Bytes::from_static(&[10]), |b| out.push(b[0]));
  q.push(12, Bytes::from_static(&[12]), |b| out.push(b[0])); // buffered
  q.push(11, Bytes::from_static(&[11]), |b| out.push(b[0])); // flushes 11, 12
  q.push(11, Bytes::from_static(&[99]), |b| out.push(b[0])); // duplicate dropped
  assert_eq!(out, vec![10, 11, 12]);

  // Sender restarted seq counter -> resyncs immediately.
  q.push(1000, Bytes::from_static(&[42]), |b| out.push(b[0]));
  assert_eq!(out, vec![10, 11, 12, 42]);
}

#[test]
fn fec_recovers_missing_previous_frame() {
  let mut q = ReorderQueue::new();
  let mut out = Vec::new();
  q.push(1, Bytes::from_static(&[1]), |b| out.push(b[0]));
  // Packet 2 dropped; packet 3 arrives carrying prev=2 via FEC.
  assert!(q.needs_seq(2));
  q.push(2, Bytes::from_static(&[2]), |b| out.push(b[0]));
  assert!(!q.needs_seq(2));
  q.push(3, Bytes::from_static(&[3]), |b| out.push(b[0]));
  assert_eq!(out, vec![1, 2, 3]);
}

/// Pushes each sequence number and returns what had been emitted after each push.
fn feed(seqs: &[u8]) -> Vec<Vec<u8>> {
  let mut q = ReorderQueue::new();
  seqs
    .iter()
    .map(|&s| {
      let mut out = Vec::new();
      q.push(s.into(), Bytes::copy_from_slice(&[s]), |b| out.push(b[0]));
      out
    })
    .collect()
}

#[test]
fn single_loss_is_skipped_after_two_later_packets() {
  // 2 is lost.
  assert_eq!(feed(&[1, 3, 4, 5]), [vec![1], vec![], vec![3, 4], vec![5]]);
}

#[test]
fn double_loss_is_skipped_after_two_later_packets() {
  // 2 and 3 are lost.
  assert_eq!(feed(&[1, 4, 5, 6]), [vec![1], vec![], vec![4, 5], vec![6]]);
}

#[test]
fn a_swapped_pair_is_restored() {
  assert_eq!(feed(&[1, 3, 2, 4]), [vec![1], vec![], vec![2, 3], vec![4]]);
}

#[test]
fn late_and_duplicate_packets_are_dropped() {
  // A duplicate of a held packet must not count towards giving up; 2 arrives after the skip.
  assert_eq!(
    feed(&[1, 3, 3, 4, 2, 4]),
    [vec![1], vec![], vec![], vec![3, 4], vec![], vec![]]
  );
}

#[test]
fn a_second_gap_gets_its_own_wait() {
  // 2 and 4 are swapped out of place: skipping 2 must still leave room for 4.
  assert_eq!(feed(&[1, 3, 5, 4]), [vec![1], vec![], vec![3], vec![4, 5]]);
}
