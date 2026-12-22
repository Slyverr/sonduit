use sonduit_dsp::{crossfade, needed, period};

const RATE: u32 = 48_000;

fn sine(freq: f32, n: usize, amp: f32) -> Vec<i16> {
  (0..n)
    .map(|i| (amp * (2.0 * std::f32::consts::PI * freq * i as f32 / RATE as f32).sin()) as i16)
    .collect()
}

fn max_step(s: &[i16]) -> i32 {
  s.windows(2)
    .map(|w| (w[1] as i32 - w[0] as i32).abs())
    .max()
    .unwrap_or(0)
}

/// What the listener hears after one compression at the start of `s`.
fn compressed(s: &[i16]) -> (Vec<i16>, usize) {
  let p = period(&s[..needed(RATE)], RATE);
  let mut blend = vec![0_i16; p];
  crossfade(&s[..2 * p], p, &mut blend);
  let mut out = blend;
  out.extend_from_slice(&s[2 * p..]);
  (out, p)
}

#[test]
fn finds_the_period_of_a_tone() {
  let s = sine(200.0, 4000, 8000.0); // 240 samples per cycle
  let p = period(&s[..needed(RATE)], RATE);
  assert!((238..=242).contains(&p), "period {p}");
}

#[test]
fn finds_the_period_of_a_voice_like_wave_with_harmonics() {
  let a = sine(120.0, 4000, 6000.0);
  let b = sine(240.0, 4000, 3000.0);
  let c = sine(360.0, 4000, 2000.0);
  let s: Vec<i16> = (0..4000).map(|i| a[i] + b[i] + c[i]).collect(); // 400 samples per cycle
  let p = period(&s[..needed(RATE)], RATE);
  assert!((395..=405).contains(&p), "period {p}");
}

#[test]
fn removing_a_period_leaves_no_click() {
  let s = sine(200.0, 4000, 8000.0);
  let (out, p) = compressed(&s);
  assert_eq!(out.len(), s.len() - p);
  assert!(
    max_step(&out) <= max_step(&s) + 60,
    "step {} vs {}",
    max_step(&out),
    max_step(&s)
  );
}

#[test]
fn works_at_any_phase_of_the_signal() {
  let s = sine(173.0, 6000, 12000.0);
  for start in [0, 37, 101, 250, 777] {
    let (out, _) = compressed(&s[start..]);
    assert!(
      max_step(&out) <= max_step(&s) + 120,
      "start {start}: {}",
      max_step(&out)
    );
  }
}

#[test]
fn silence_loses_a_fixed_five_milliseconds() {
  let s = vec![0_i16; 4000];
  let p = period(&s[..needed(RATE)], RATE);
  assert_eq!(p, 240);
  let (out, _) = compressed(&s);
  assert!(out.iter().all(|&v| v == 0));
}

#[test]
fn a_short_slice_does_not_panic() {
  let s = sine(200.0, 300, 8000.0);
  let p = period(&s, RATE);
  assert!(p <= s.len() / 2);
}

/// The original exhaustive search (48 kHz constants), kept as the reference for [`period`].
fn exhaustive_period(src: &[i16]) -> usize {
  let (min_p, max_p, w) = (96, 576, 192);
  let mean_abs = src[..w].iter().map(|&s| (s as i64).abs()).sum::<i64>() / w as i64;
  if mean_abs < 40 {
    return 240;
  }
  let mut scores = Vec::with_capacity(max_p - min_p + 1);
  for p in min_p..=max_p {
    let (mut xy, mut xx, mut yy) = (0_i64, 0_i64, 0_i64);
    for i in 0..w {
      let (x, y) = (src[i] as i64, src[i + p] as i64);
      xy += x * y;
      xx += x * x;
      yy += y * y;
    }
    let denom = ((xx as f64) * (yy as f64)).sqrt();
    scores.push(if denom > 0.0 { xy as f64 / denom } else { 0.0 });
  }
  let best = scores.iter().cloned().fold(f64::MIN, f64::max);
  let mut i = scores.iter().position(|&s| s >= best - 0.02).unwrap_or(0);
  while i + 1 < scores.len() && scores[i + 1] > scores[i] {
    i += 1;
  }
  min_p + i
}

/// Tones, harmonic stacks, a pitch glide, noisy voice, hard edges and plain noise.
fn signals() -> Vec<(&'static str, Vec<i16>)> {
  let n = 12_000;
  let mut seed = 0x2545_f491_u32;
  let noise: Vec<i16> = (0..n)
    .map(|_| {
      seed ^= seed << 13;
      seed ^= seed >> 17;
      seed ^= seed << 5;
      ((seed >> 16) as i16) / 8
    })
    .collect();
  let mix = |parts: &[(f32, f32)]| -> Vec<i16> {
    let waves: Vec<_> = parts.iter().map(|&(f, a)| sine(f, n, a)).collect();
    (0..n).map(|i| waves.iter().map(|w| w[i]).sum()).collect()
  };
  let voice = mix(&[(120.0, 6000.0), (240.0, 3000.0), (360.0, 2000.0)]);
  let glide = (0..n)
    .map(|i| {
      let t = i as f32 / RATE as f32;
      (9000.0 * (2.0 * std::f32::consts::PI * (110.0 * t + 200.0 * t * t)).sin()) as i16
    })
    .collect();
  vec![
    ("sine 83", sine(83.0, n, 9000.0)),
    ("sine 173", sine(173.0, n, 12000.0)),
    ("sine 497", sine(497.0, n, 8000.0)),
    ("voice", voice.clone()),
    (
      "bright",
      mix(&[(150.0, 4000.0), (2850.0, 4000.0), (4350.0, 3000.0)]),
    ),
    (
      "chord",
      mix(&[(220.0, 5000.0), (277.2, 5000.0), (329.6, 5000.0)]),
    ),
    ("glide", glide),
    (
      "noisy voice",
      voice.iter().zip(&noise).map(|(&a, &b)| a + b).collect(),
    ),
    (
      "square",
      sine(140.0, n, 100.0)
        .iter()
        .map(|&v| v.signum() * 9000)
        .collect(),
    ),
    ("noise", noise),
  ]
}

#[test]
fn matches_the_exhaustive_search() {
  let (mut total, mut same) = (0, 0);
  for (name, s) in signals() {
    for start in (0..s.len() - needed(RATE)).step_by(97) {
      let window = &s[start..start + needed(RATE)];
      let (got, want) = (period(window, RATE), exhaustive_period(window));
      total += 1;
      same += usize::from(got == want);
      // White noise has no period: any lag is as good as another.
      assert!(
        got == want || name == "noise",
        "{name} at {start}: {got} vs {want}"
      );
    }
  }
  println!("{same}/{total} identical");
}

/// `cargo test --release -p sonduit-dsp -- --ignored --nocapture`
#[test]
#[ignore = "timing measurement"]
fn time_the_period_search() {
  for (name, s) in signals() {
    let time = |f: &dyn Fn(&[i16]) -> usize| {
      let started = std::time::Instant::now();
      for i in 0..2000 {
        let start = i * 37 % (s.len() - needed(RATE));
        std::hint::black_box(f(std::hint::black_box(&s[start..start + needed(RATE)])));
      }
      started.elapsed().as_secs_f64() * 1e6 / 2000.0
    };
    let (old, new) = (time(&exhaustive_period), time(&|w| period(w, RATE)));
    println!("{name:12} old {old:7.1} us  new {new:6.1} us");
  }
}
