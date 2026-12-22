//! Small operations on 16-bit little-endian mono PCM.

/// Scales the samples in place, clipping instead of wrapping around.
pub fn apply_gain(pcm: &mut [u8], gain: f32) {
  if (gain - 1.0).abs() < 0.001 {
    return;
  }
  for sample in pcm.as_chunks_mut::<2>().0 {
    let scaled = i16::from_le_bytes(*sample) as f32 * gain;
    *sample = (scaled.clamp(i16::MIN as f32, i16::MAX as f32) as i16).to_le_bytes();
  }
}

/// Loudness of the block, 0 to 1.
pub fn rms(pcm: &[u8]) -> f32 {
  let count = pcm.len() / 2;
  if count == 0 {
    return 0.0;
  }
  let sum: f64 = pcm
    .as_chunks::<2>()
    .0
    .iter()
    .map(|s| (i16::from_le_bytes(*s) as f64 / 32768.0).powi(2))
    .sum();
  (sum / count as f64).sqrt() as f32
}

/// Mixes interleaved stereo down to mono.
pub fn downmix(stereo: &[u8]) -> Vec<u8> {
  stereo
    .as_chunks::<4>()
    .0
    .iter()
    .flat_map(|&[l0, l1, r0, r1]| {
      let sum = i32::from(i16::from_le_bytes([l0, l1])) + i32::from(i16::from_le_bytes([r0, r1]));
      ((sum / 2) as i16).to_le_bytes()
    })
    .collect()
}
