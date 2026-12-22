use sonduit_dsp::ring::ring;

#[test]
fn keeps_order_across_the_wrap() {
  let (mut producer, mut consumer) = ring(8);
  let mut out = [0; 8];
  for round in 0..5 {
    let samples: Vec<i16> = (0..5).map(|i| round * 5 + i).collect();
    assert_eq!(producer.push(samples.iter().copied()), 5);
    assert_eq!(consumer.pop(&mut out), 5);
    assert_eq!(out[..5], samples[..]);
  }
}

#[test]
fn a_full_queue_drops_what_does_not_fit_and_keeps_the_oldest() {
  let (mut producer, mut consumer) = ring(4);
  assert_eq!(producer.push(1..=6), 4);
  assert_eq!(producer.push([7]), 0);
  let mut out = [0; 8];
  assert_eq!(consumer.pop(&mut out), 4);
  assert_eq!(out[..4], [1, 2, 3, 4]);
  assert!(consumer.is_empty());
}

#[test]
fn hands_every_sample_to_the_other_thread_in_order() {
  const COUNT: usize = 200_000;
  let (mut producer, mut consumer) = ring(64);
  let writer = std::thread::spawn(move || {
    let mut next = 0;
    while next < COUNT {
      next += producer.push((next..COUNT).take(32).map(|i| i as i16));
      std::hint::spin_loop();
    }
  });
  let (mut expected, mut out) = (0, [0; 48]);
  while expected < COUNT {
    let count = consumer.pop(&mut out);
    for &sample in &out[..count] {
      assert_eq!(sample, expected as i16);
      expected += 1;
    }
    std::hint::spin_loop();
  }
  writer.join().unwrap();
}
