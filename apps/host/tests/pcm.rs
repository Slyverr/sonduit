use sonduit::audio::pcm::{apply_gain, downmix, rms};

fn pcm(samples: &[i16]) -> Vec<u8> {
  samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

#[test]
fn gain_clips_instead_of_wrapping() {
  let mut block = pcm(&[20_000, -20_000, 100]);
  apply_gain(&mut block, 2.0);
  assert_eq!(block, pcm(&[i16::MAX, i16::MIN, 200]));
}

#[test]
fn loudness_of_silence_and_full_scale() {
  assert_eq!(rms(&pcm(&[0; 8])), 0.0);
  assert!((rms(&pcm(&[i16::MIN; 8])) - 1.0).abs() < 1e-6);
  assert_eq!(rms(&[]), 0.0);
}

#[test]
fn downmixing_keeps_both_channels() {
  // Left only, right only, both at full scale.
  let stereo = pcm(&[1000, 0, 0, -3000, i16::MAX, i16::MAX]);
  assert_eq!(downmix(&stereo), pcm(&[500, -1500, i16::MAX]));
}
