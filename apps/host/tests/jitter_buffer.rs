use std::time::{Duration, Instant};

use sonduit::audio::MicJitterBuffer;
use sonduit_tune::Profile;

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
  // Five seconds, as it settles by 2 ms a second.
  for i in 0..500 {
    jb.push_s16le_at(&pkt, t0 + Duration::from_millis(i * 10));
  }
  assert!(
    jb.target_samples() <= 480,
    "expected target to shrink on steady 10ms link, got {}",
    jb.target_samples()
  );
}

fn sine(samples: usize) -> Vec<i16> {
  (0..samples)
    .map(|i| (8000.0 * (2.0 * std::f32::consts::PI * 200.0 * i as f32 / 48000.0).sin()) as i16)
    .collect()
}

fn biggest_step(audio: &[i16]) -> i32 {
  let steps = audio.windows(2).map(|w| (w[1] as i32 - w[0] as i32).abs());
  steps.max().unwrap()
}

#[test]
fn a_gap_starts_where_the_sound_left_off_even_if_it_does_not_repeat() {
  // A steady rise never comes back to where it was a period ago.
  let rise: Vec<i16> = (0..960).map(|i| i * 8).collect();
  let mut jb = MicJitterBuffer::new(48000);
  jb.push_s16le(&s16_bytes(&rise));
  let mut heard = vec![0_i16; 2880];
  for frame in heard.chunks_mut(480) {
    jb.pop_frame(frame);
  }
  assert!(
    biggest_step(&heard[64..]) < 300,
    "{}",
    biggest_step(&heard[64..])
  );
}

#[test]
fn a_gap_is_covered_by_the_last_period_fading_out() {
  let mut jb = MicJitterBuffer::new(48000);
  jb.push_s16le(&s16_bytes(&sine(960)));
  let mut heard = vec![0_i16; 2880];
  for frame in heard.chunks_mut(480) {
    jb.pop_frame(frame);
  }
  assert_eq!(jb.underruns(), 1);

  // The tone carries on past the last packet, without a click, then fades to nothing in 30 ms.
  let loudest = |from: usize| {
    heard[from..from + 240]
      .iter()
      .map(|&s| s.abs())
      .max()
      .unwrap()
  };
  assert!(loudest(960) > 5000, "stopped dead: {}", loudest(960));
  assert!(loudest(1920) < loudest(960), "did not fade");
  assert_eq!(loudest(960 + 1440), 0);
  assert!(
    biggest_step(&heard[64..]) < 2400,
    "{}",
    biggest_step(&heard[64..])
  );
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

  // Clean packets bring it back down, once the gap is over a minute ago.
  for i in 0..9000 {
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
fn the_profile_decides_which_stalls_are_covered() {
  let target = |profile| {
    let mut jb = MicJitterBuffer::new(48000);
    jb.set_profile(profile);
    let packet = s16_bytes(&[1000_i16; 240]);

    // A minute of 5 ms packets, held up for 60 ms once.
    let mut now = Instant::now();
    for i in 0..12_000 {
      let held_up = (8000..8012).contains(&i);
      now += Duration::from_millis(if i == 8000 {
        65
      } else if held_up {
        0
      } else {
        5
      });
      jb.push_s16le_at(&packet, now);
      jb.pop_frame(&mut [0; 240]);
    }
    jb.target_samples()
  };

  assert!(target(Profile::LowLatency) <= target(Profile::Auto));
  assert!(target(Profile::Auto) < 20 * 48);
  assert!(target(Profile::Stable) > 55 * 48);
}

/// Plays `rounds` of 5 ms while a 5 ms packet arrives for each, on time.
fn run(jb: &mut MicJitterBuffer, from: Instant, audio: &[i16], rounds: usize) -> Vec<i16> {
  let mut heard = Vec::new();
  let mut frame = vec![0_i16; 240];
  for i in 0..rounds {
    let packet = &audio[(i * 240) % 2400..][..240];
    jb.push_s16le_at(
      &s16_bytes(packet),
      from + Duration::from_millis(5 * i as u64),
    );
    assert!(jb.pop_frame(&mut frame));
    heard.extend_from_slice(&frame);
  }
  heard
}

#[test]
fn a_lasting_backlog_is_squeezed_out_smoothly_instead_of_cut() {
  let mut jb = MicJitterBuffer::new(48000);
  let tone = sine(2640);
  // 40 ms at once: well above the target but below the point where it is cut.
  jb.push_s16le(&s16_bytes(&tone[..1920]));
  assert_eq!(jb.trims(), 0, "this backlog is worked off, not cut");
  let start = jb.len();

  let heard = run(&mut jb, Instant::now(), &tone, 100);
  assert!(jb.squeezes() >= 2, "squeezed {} times", jb.squeezes());
  assert_eq!(jb.underruns(), 0);
  assert!(
    jb.len() + 1000 < start,
    "queue went {start} -> {}",
    jb.len()
  );
  // No click: the biggest step between neighbours stays that of the 200 Hz sine, plus the fade-in.
  assert!(biggest_step(&heard[64..]) < 2400);
}

#[test]
fn packets_arriving_in_a_bunch_are_not_a_backlog() {
  let mut jb = MicJitterBuffer::new(48000);
  let tone = sine(2640);
  let now = Instant::now();
  jb.push_s16le_at(&s16_bytes(&tone[..480]), now);
  run(&mut jb, now + Duration::from_millis(5), &tone, 60);
  assert_eq!(jb.squeezes(), 0);

  // Six packets at once, then none while they play.
  jb.push_s16le_at(&s16_bytes(&tone[..1440]), now + Duration::from_millis(400));
  let mut frame = vec![0_i16; 240];
  for _ in 0..6 {
    jb.pop_frame(&mut frame);
  }
  assert_eq!(jb.squeezes(), 0);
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
