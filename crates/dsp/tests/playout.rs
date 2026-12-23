use sonduit_dsp::playout::Playout;
use sonduit_dsp::ring::{Producer, ring};

const RATE: u32 = 48_000;
/// One 5 ms callback.
const BLOCK: usize = 240;
const TARGET: usize = 960;
const LIMIT: usize = 4800;

fn playout() -> (Producer, Playout) {
  let (producer, consumer) = ring(16_384);
  (producer, Playout::new(consumer, RATE))
}

fn next(playout: &mut Playout, limit: usize) -> [i16; BLOCK] {
  let mut out = [0; BLOCK];
  playout.fill(&mut out, TARGET, limit);
  out
}

#[test]
fn stays_silent_until_the_target_is_queued() {
  let (mut producer, mut playout) = playout();
  producer.push(std::iter::repeat_n(1000, TARGET - 1));
  assert_eq!(next(&mut playout, LIMIT), [0; BLOCK]);
  producer.push([1000]);
  let out = next(&mut playout, LIMIT);
  assert!(out[0] > 0 && out[0] < 100, "fades in: {}", out[0]);
  assert_eq!(out[BLOCK - 1], 1000);
}

#[test]
fn running_dry_is_covered_then_fades_out_and_counts_an_underrun() {
  let (mut producer, mut playout) = playout();
  producer.push(std::iter::repeat_n(1000, TARGET));
  for _ in 0..4 {
    next(&mut playout, LIMIT);
  }
  let out = next(&mut playout, LIMIT);
  assert_eq!(playout.underruns(), 1);
  assert!(out[BLOCK - 1] > 500, "covered: {}", out[BLOCK - 1]);
  // 30 ms later there is nothing left to say.
  for _ in 0..6 {
    next(&mut playout, LIMIT);
  }
  assert_eq!(next(&mut playout, LIMIT), [0; BLOCK]);

  // Half the target is not enough to resume.
  producer.push(std::iter::repeat_n(1000, TARGET / 2));
  assert_eq!(next(&mut playout, LIMIT), [0; BLOCK]);
  producer.push(std::iter::repeat_n(1000, TARGET / 2));
  assert_eq!(next(&mut playout, LIMIT)[BLOCK - 1], 1000);
}

#[test]
fn a_burst_beyond_the_limit_is_cut() {
  let (mut producer, mut playout) = playout();
  producer.push(std::iter::repeat_n(1000, 12_000));
  next(&mut playout, LIMIT);
  assert!(playout.buffered() <= LIMIT - BLOCK);
}

#[test]
fn a_limit_below_the_target_still_plays() {
  let (mut producer, mut playout) = playout();
  producer.push(std::iter::repeat_n(1000, 2000));
  assert_eq!(next(&mut playout, 100)[BLOCK - 1], 1000);
}

#[test]
fn a_backlog_shrinks_faster_than_it_is_played() {
  let (mut producer, mut playout) = playout();
  producer.push(std::iter::repeat_n(0, 4000));
  for _ in 0..12 {
    next(&mut playout, LIMIT);
  }
  assert!(
    playout.buffered() < 4000 - 12 * BLOCK,
    "{}",
    playout.buffered()
  );
}

#[test]
fn packets_that_only_bunch_up_are_not_spliced() {
  let (mut producer, mut playout) = playout();
  producer.push(std::iter::repeat_n(1000, TARGET));
  // Every 20 ms, 20 ms of audio at once.
  for i in 0..200 {
    if i % 4 == 0 {
      producer.push(std::iter::repeat_n(1000, 4 * BLOCK));
    }
    next(&mut playout, LIMIT);
  }
  assert_eq!((playout.splices(), playout.underruns()), (0, 0));
}
