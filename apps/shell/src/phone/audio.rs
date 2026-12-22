//! The phone's microphone and speaker, through AAudio. The callbacks run on real-time threads,
//! so they only move samples.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use oboe::{
  AudioInputCallback, AudioInputStreamSafe, AudioOutputCallback, AudioOutputStreamSafe,
  AudioStream, AudioStreamAsync, AudioStreamBuilder, AudioStreamSafe, DataCallbackResult, Error,
  Input, InputPreset, Mono, Output, PerformanceMode, SampleRateConversionQuality, Usage,
};
use sonduit_client::{Microphone, Speaker};

use super::controls::Controls;

/// The link's rate. Devices running at another are converted by the audio library.
const RATE: i32 = 48_000;
/// Microphone samples amplified at a time, on the stack: the recording itself cannot be changed.
const BLOCK: usize = 480;

/// Both devices, running until dropped.
pub struct Devices {
  input: AudioStreamAsync<Input, Capture>,
  output: AudioStreamAsync<Output, Playback>,
  lost: Arc<AtomicBool>,
}

impl Devices {
  pub fn open(
    microphone: Microphone,
    speaker: Speaker,
    controls: Arc<Controls>,
  ) -> Result<Self, String> {
    let lost = Arc::new(AtomicBool::new(false));
    let mut input = AudioStreamBuilder::default()
      .set_direction::<Input>()
      .set_performance_mode(PerformanceMode::LowLatency)
      .set_format::<i16>()
      .set_channel_count::<Mono>()
      .set_sample_rate(RATE)
      .set_sample_rate_conversion_quality(SampleRateConversionQuality::Medium)
      // The platform's echo canceller, so the speaker is not sent back to the computer.
      .set_input_preset(InputPreset::VoiceCommunication)
      .set_callback(Capture {
        microphone,
        controls: Arc::clone(&controls),
        lost: Arc::clone(&lost),
      })
      .open_stream()
      .map_err(|e| format!("cannot open the microphone (is it allowed?): {e}"))?;
    let mut output = AudioStreamBuilder::default()
      .set_direction::<Output>()
      .set_performance_mode(PerformanceMode::LowLatency)
      .set_format::<i16>()
      .set_channel_count::<Mono>()
      .set_sample_rate(RATE)
      .set_sample_rate_conversion_quality(SampleRateConversionQuality::Medium)
      .set_usage(Usage::VoiceCommunication)
      .set_callback(Playback {
        speaker,
        controls,
        lost: Arc::clone(&lost),
      })
      .open_stream()
      .map_err(|e| format!("cannot open the speaker: {e}"))?;

    // Two bursts of buffering: one can be late without a gap.
    let burst = input.get_frames_per_burst().max(1);
    let _ = input.set_buffer_size_in_frames(burst * 2);
    let burst = output.get_frames_per_burst().max(1);
    let _ = output.set_buffer_size_in_frames(burst * 2);
    input
      .start()
      .map_err(|e| format!("cannot start the microphone: {e}"))?;
    output
      .start()
      .map_err(|e| format!("cannot start the speaker: {e}"))?;
    Ok(Self {
      input,
      output,
      lost,
    })
  }

  pub fn lost(&self) -> bool {
    self.lost.load(Ordering::Relaxed)
  }
}

impl Drop for Devices {
  fn drop(&mut self) {
    let _ = self.input.stop();
    let _ = self.output.stop();
  }
}

struct Capture {
  microphone: Microphone,
  controls: Arc<Controls>,
  lost: Arc<AtomicBool>,
}

impl AudioInputCallback for Capture {
  type FrameType = (i16, Mono);

  fn on_error_after_close(&mut self, _: &mut dyn AudioInputStreamSafe, _: Error) {
    self.lost.store(true, Ordering::Relaxed);
  }

  fn on_audio_ready(
    &mut self,
    _: &mut dyn AudioInputStreamSafe,
    frames: &[i16],
  ) -> DataCallbackResult {
    let channel = &self.controls.microphone;
    if channel.on() {
      let mut block = [0; BLOCK];
      for chunk in frames.chunks(BLOCK) {
        let block = &mut block[..chunk.len()];
        block.copy_from_slice(chunk);
        channel.amplify(block);
        self.microphone.write(block);
      }
    }
    DataCallbackResult::Continue
  }
}

struct Playback {
  speaker: Speaker,
  controls: Arc<Controls>,
  lost: Arc<AtomicBool>,
}

impl AudioOutputCallback for Playback {
  type FrameType = (i16, Mono);

  fn on_error_after_close(&mut self, _: &mut dyn AudioOutputStreamSafe, _: Error) {
    self.lost.store(true, Ordering::Relaxed);
  }

  fn on_audio_ready(
    &mut self,
    _: &mut dyn AudioOutputStreamSafe,
    frames: &mut [i16],
  ) -> DataCallbackResult {
    // Read even when off, so switching on does not play old audio.
    self.speaker.read(frames);
    if self.controls.speaker.on() {
      self.controls.speaker.amplify(frames);
    } else {
      frames.fill(0);
    }
    DataCallbackResult::Continue
  }
}
