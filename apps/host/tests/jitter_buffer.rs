use std::time::{Duration, Instant};

use sonduit::audio::MicJitterBuffer;

fn s16_bytes(samples: &[i16]) -> Vec<u8> {
  samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

#[test]
fn prebuffers_and_trims_bursts() {
  let mut jb = MicJitterBuffer::new(48000);
  let mut out = vec![0_i16; 480];

  // 10ms pushed < initial 12ms target -> outputs silence while accumulating.
  jb.push_s16le(&s16_bytes(&vec![1000_i16; 480]));
  assert!(!jb.pop_frame(&mut out));
  assert!(out.iter().all(|&s| s == 0));

  // Another 10ms exceeds target -> plays with fade-in.
  jb.push_s16le(&s16_bytes(&vec![1000_i16; 480]));
  assert!(jb.pop_frame(&mut out));
  assert!(out[0] < out[63], "expected fade-in ramp from 0");
  assert_eq!(out[479], 1000);

  // Large burst (> adaptive max_cap) trims cleanly instead of dropping everything.
  jb.push_s16le(&s16_bytes(&vec![2000_i16; 6000]));
  assert!(jb.len() <= 3840);
  assert!(jb.len() >= 500);
}

#[test]
fn adapts_down_on_clean_link() {
  let mut jb = MicJitterBuffer::new(48000);
  let t0 = Instant::now();
  let pkt = s16_bytes(&vec![100_i16; 480]);
  for i in 0..40 {
    jb.push_s16le_at(&pkt, t0 + Duration::from_millis(i * 10));
  }
  assert!(
    jb.target_samples() <= 480,
    "expected target to shrink on steady 10ms link, got {}",
    jb.target_samples()
  );
}

#[test]
fn decays_smoothly_on_underrun() {
  let mut jb = MicJitterBuffer::new(48000);
  let mut out = vec![0_i16; 480];
  jb.push_s16le(&s16_bytes(&vec![10000_i16; 1000]));
  assert!(jb.pop_frame(&mut out)); // 480
  assert!(jb.pop_frame(&mut out)); // 480 (40 left)
  assert!(jb.pop_frame(&mut out)); // 40 audio + 440 smooth decay
  assert!(out[39].abs() > out[60].abs());
  assert!(out[479].abs() < 10);
}

#[test]
fn resumes_after_an_underrun_at_half_the_target() {
  let mut out = vec![0_i16; 480];

  // First start: 10 ms (480 samples) is below the 12 ms target, so it keeps waiting.
  let mut fresh = MicJitterBuffer::new(48000);
  fresh.push_s16le(&s16_bytes(&vec![1000_i16; 480]));
  assert!(!fresh.pop_frame(&mut out));

  // Run dry once, then the same 10 ms is enough to resume.
  let mut jb = MicJitterBuffer::new(48000);
  jb.push_s16le(&s16_bytes(&vec![1000_i16; 960]));
  for _ in 0..3 {
    jb.pop_frame(&mut out);
  }
  assert_eq!(jb.underruns(), 1);
  jb.push_s16le(&s16_bytes(&vec![1000_i16; 480]));
  assert!(jb.pop_frame(&mut out));
  assert_eq!(
    out[479], 1000,
    "resumed with real audio, not the fade-out tail"
  );
  assert_eq!(jb.underruns(), 1);
}

#[test]
fn an_underrun_raises_the_target_and_a_clean_stream_lowers_it_again() {
  let mut out = vec![0_i16; 480];
  let t0 = Instant::now();
  let mut jb = MicJitterBuffer::new(48000);
  let chunk = s16_bytes(&vec![1000_i16; 480]);
  // 10 ms packets exactly on time keep the jitter estimate (and so the target) flat. The first 3 s of
  // playback are a grace period in which underruns (the phone is still starting) are not held against it.
  for i in 0..400 {
    jb.push_s16le_at(&chunk, t0 + Duration::from_millis(10 * i));
    jb.pop_frame(&mut out);
  }
  assert_eq!(jb.underruns(), 0);
  let settled = jb.target_samples();

  // Drain everything and run dry: the next target is 4 ms (192 samples) higher.
  for _ in 0..50 {
    jb.pop_frame(&mut out);
  }
  assert!(jb.underruns() >= 1);
  jb.push_s16le_at(&chunk, t0 + Duration::from_millis(4100));
  let raised = jb.target_samples();
  assert!(
    raised >= settled + 150,
    "raised {raised} vs settled {settled}"
  );

  // Clean packets for a minute bring it back down.
  for i in 0..6000 {
    jb.push_s16le_at(&chunk, t0 + Duration::from_millis(4110 + 10 * i));
    jb.pop_frame(&mut out);
  }
  assert!(
    jb.target_samples() < raised,
    "target {} should decay below {raised}",
    jb.target_samples()
  );
}

#[test]
fn counts_underruns_and_trims_for_diagnostics() {
  let mut jb = MicJitterBuffer::new(48000);
  let mut out = vec![0_i16; 480];
  assert_eq!((jb.underruns(), jb.trims(), jb.overflows()), (0, 0, 0));

  // Playing, then running dry: exactly one underrun, and re-buffering is not counted again.
  jb.push_s16le(&s16_bytes(&vec![1000_i16; 960]));
  assert!(jb.pop_frame(&mut out));
  assert!(jb.pop_frame(&mut out));
  assert!(
    jb.pop_frame(&mut out),
    "the empty buffer still plays its fade-out tail"
  );
  assert_eq!(jb.underruns(), 1);
  assert!(
    !jb.pop_frame(&mut out) || jb.underruns() == 1,
    "waiting for the prebuffer is not an underrun"
  );

  // A burst larger than the cap is trimmed once.
  jb.push_s16le(&s16_bytes(&vec![2000_i16; 6000]));
  assert_eq!(jb.trims(), 1);
}

#[test]
fn start_up_underruns_do_not_raise_the_target() {
  let mut out = vec![0_i16; 480];
  let mut jb = MicJitterBuffer::new(48000);
  jb.push_s16le(&s16_bytes(&vec![1000_i16; 960]));
  let before = jb.target_samples();
  for _ in 0..5 {
    jb.pop_frame(&mut out);
  }
  assert_eq!(jb.underruns(), 1);
  jb.push_s16le(&s16_bytes(&vec![1000_i16; 480]));
  assert!(
    jb.target_samples() <= before + 200,
    "no 4 ms penalty inside the grace period"
  );
}

#[test]
fn a_backlog_is_squeezed_out_smoothly_instead_of_cut() {
  let mut jb = MicJitterBuffer::new(48000);
  let sine: Vec<i16> = (0..2640)
    .map(|i| (8000.0 * (2.0 * std::f32::consts::PI * 200.0 * i as f32 / 48000.0).sin()) as i16)
    .collect();
  // 55 ms of audio at once: well above the 12 ms target but below the point where it is cut.
  jb.push_s16le(&s16_bytes(&sine));
  assert_eq!(jb.trims(), 0, "this backlog is worked off, not cut");
  let start_len = jb.len();

  let mut heard = Vec::new();
  let mut frame = vec![0_i16; 240];
  for _ in 0..8 {
    assert!(jb.pop_frame(&mut frame));
    heard.extend_from_slice(&frame);
  }
  assert!(jb.squeezes() >= 2, "squeezed {} times", jb.squeezes());
  assert_eq!(jb.underruns(), 0);
  // 8 frames played 1920 samples; squeezing took out more than that from the queue.
  assert!(
    start_len - jb.len() > heard.len() + 400,
    "queue went {start_len} -> {}",
    jb.len()
  );
  // No click: the biggest step between neighbours stays that of the 200 Hz sine (about 1700), plus the fade-in.
  let skip = 64; // first samples are the start-up fade
  let worst = heard[skip..]
    .windows(2)
    .map(|w| (w[1] as i32 - w[0] as i32).abs())
    .max()
    .unwrap();
  assert!(worst < 2400, "worst step {worst}");
}

#[test]
fn a_small_backlog_is_left_alone() {
  let mut jb = MicJitterBuffer::new(48000);
  jb.push_s16le(&s16_bytes(&vec![1000_i16; 960])); // 20 ms vs a 12 ms target
  let mut frame = vec![0_i16; 240];
  for _ in 0..3 {
    jb.pop_frame(&mut frame);
  }
  assert_eq!(jb.squeezes(), 0);
}

#[test]
fn a_large_output_block_raises_the_target() {
  let mut jb = MicJitterBuffer::new(48000);
  let mut out = [0i16; 2048];
  assert!(!jb.pop_frame(&mut out));
  assert!(
    jb.target_samples() >= out.len(),
    "target {}",
    jb.target_samples()
  );
}
