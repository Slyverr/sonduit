use sonduit_dsp::resample::Resampler;

fn converted(resampler: &mut Resampler, blocks: &[&[i16]]) -> Vec<i16> {
  let mut out = Vec::new();
  for block in blocks {
    resampler.process(block, |sample| out.push(sample));
  }
  out
}

#[test]
fn equal_rates_pass_the_audio_through() {
  let out = converted(&mut Resampler::new(48_000, 48_000), &[&[1, -2, 3], &[4]]);
  assert_eq!(out, [1, -2, 3, 4]);
}

#[test]
fn a_ramp_stays_a_ramp_across_blocks() {
  let ramp: Vec<i16> = (0..400).map(|i| i * 30).collect();
  let blocks: Vec<&[i16]> = ramp.chunks(100).collect();
  let out = converted(&mut Resampler::new(16_000, 48_000), &blocks);
  assert!(out.len().abs_diff(1200) <= 3, "{}", out.len());
  assert!(out.windows(2).all(|w| (9..=11).contains(&(w[1] - w[0]))));
}

#[test]
fn large_blocks_from_a_slow_device_are_converted_whole() {
  let block = [1000; 2048];
  let out = converted(&mut Resampler::new(8_000, 48_000), &[&block, &block]);
  assert!(out.len().abs_diff(4096 * 6) <= 6, "{}", out.len());
  assert!(out.iter().all(|&sample| sample == 1000));
}
