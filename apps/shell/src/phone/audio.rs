//! The phone's microphone and speaker, through AAudio. The callbacks run on real-time threads,
//! so they only move samples.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use oboe::{
  AudioInputCallback, AudioInputStreamSafe, AudioOutputCallback, AudioOutputStreamSafe,
  AudioStream, AudioStreamAsync, AudioStreamBuilder, AudioStreamSafe, DataCallbackResult, Error,
  Input, InputPreset, Mono, Output, PerformanceMode, SampleRateConversionQuality, SharingMode,
  Usage,
};
use sonduit_client::{Microphone, Speaker};

use super::controls::Controls;
use super::testing;

/// Callbacks between two looks at a device's delay.
const PROBE_EVERY: u32 = 64;

/// The link's rate. Devices running at another are converted by the audio library.
const RATE: i32 = 48_000;
/// Microphone samples amplified at a time, on the stack: the recording itself cannot be changed.
const BLOCK: usize = 480;
/// Room the speaker's buffer may grow into, 100 ms. It starts at two bursts.
const OUTPUT_CAPACITY: i32 = RATE / 10;

/// The devices, running until dropped. The microphone is open only while it is wanted.
pub struct Devices {
  input: Option<AudioStreamAsync<Input, Capture>>,
  /// Whether `input` was opened without the echo canceller.
  input_raw: bool,
  output: Option<AudioStreamAsync<Output, Playback>>,
  input_lost: Arc<AtomicBool>,
  output_lost: Arc<AtomicBool>,
  /// Kept here, as either device may be opened again while the link goes on.
  microphone: Arc<Mutex<Microphone>>,
  speaker: Arc<Mutex<Speaker>>,
  controls: Arc<Controls>,
}

impl Devices {
  pub fn open(
    microphone: Microphone,
    speaker: Speaker,
    controls: Arc<Controls>,
  ) -> Result<Self, String> {
    let mut devices = Self {
      input: None,
      input_raw: false,
      output: None,
      input_lost: Arc::default(),
      output_lost: Arc::default(),
      microphone: Arc::new(Mutex::new(microphone)),
      speaker: Arc::new(Mutex::new(speaker)),
      controls,
    };
    devices.open_output()?;

    if !devices.controls.microphone_closed.load(Ordering::Relaxed) {
      devices.open_input()?;
    }
    Ok(devices)
  }

  /// Opens again what Android has taken away, and only that: the link and the other device go on.
  /// What fails stays lost, to be tried again.
  pub fn reopen(&mut self) -> Result<(), String> {
    if self.output_lost.load(Ordering::Relaxed) {
      self.open_output()?;
    }
    if self.input_lost.load(Ordering::Relaxed) {
      self.close_input();

      if !self.controls.microphone_closed.load(Ordering::Relaxed) {
        self.open_input()?;
      }
    }
    Ok(())
  }

  fn open_output(&mut self) -> Result<(), String> {
    // The old one lets go of the speaker before the new one takes it.
    if let Some(mut output) = self.output.take() {
      let _ = output.stop();
    }
    // Lost until it runs. A flag of its own, as the old one's may still be raised.
    let lost = Arc::new(AtomicBool::new(false));
    self.output_lost = Arc::new(AtomicBool::new(true));

    let mut output = AudioStreamBuilder::default()
      .set_direction::<Output>()
      .set_performance_mode(PerformanceMode::LowLatency)
      .set_format::<i16>()
      .set_channel_count::<Mono>()
      .set_sample_rate(RATE)
      .set_sample_rate_conversion_quality(SampleRateConversionQuality::Medium)
      // Media, not call audio: it plays on the loudspeaker at full quality, without the processing
      // meant for voices, and leaves Android's choice of microphone alone.
      .set_usage(Usage::Media)
      .set_buffer_capacity_in_frames(OUTPUT_CAPACITY)
      .set_sharing_mode(SharingMode::Shared)
      .set_callback(Playback {
        speaker: Arc::clone(&self.speaker),
        controls: Arc::clone(&self.controls),
        lost: Arc::clone(&lost),
        callbacks: 0,
        xruns: 0,
      })
      .open_stream()
      .map_err(|e| format!("cannot open the speaker: {e}"))?;

    let burst = output.get_frames_per_burst().max(1);
    let _ = output.set_buffer_size_in_frames(burst * 2);
    output
      .start()
      .map_err(|e| format!("cannot start the speaker: {e}"))?;

    self.output = Some(output);
    self.output_lost = lost;
    Ok(())
  }

  /// Opens, closes or reopens the microphone to match what is wanted; the speaker plays on. A
  /// failure counts as a lost device, so it is asked for again.
  pub fn apply_microphone(&mut self) {
    let closed = self.controls.microphone_closed.load(Ordering::Relaxed);
    let raw = self.controls.microphone_raw.load(Ordering::Relaxed);

    if closed || raw != self.input_raw {
      self.close_input();
    }

    if !closed
      && self.input.is_none()
      && let Err(e) = self.open_input()
    {
      // Asked for again with the next look at the link.
      eprintln!("{e}");
    }
  }

  fn close_input(&mut self) {
    self.input_lost = Arc::default();
    if let Some(mut input) = self.input.take() {
      let _ = input.stop();
      self
        .controls
        .microphone_silent
        .store(false, Ordering::Relaxed);
    }
  }

  fn open_input(&mut self) -> Result<(), String> {
    let raw = self.controls.microphone_raw.load(Ordering::Relaxed);
    let lost = Arc::new(AtomicBool::new(false));
    self.input_lost = Arc::new(AtomicBool::new(true));

    let mut input = AudioStreamBuilder::default()
      .set_direction::<Input>()
      .set_performance_mode(PerformanceMode::LowLatency)
      .set_format::<i16>()
      .set_channel_count::<Mono>()
      .set_sample_rate(RATE)
      .set_sample_rate_conversion_quality(SampleRateConversionQuality::Medium)
      // The canceller also delivers the sound in larger blocks, which is delay.
      .set_input_preset(if raw {
        InputPreset::Generic
      } else {
        InputPreset::VoiceCommunication
      })
      .set_sharing_mode(SharingMode::Shared)
      .set_callback(Capture {
        microphone: Arc::clone(&self.microphone),
        controls: Arc::clone(&self.controls),
        lost: Arc::clone(&lost),
        callbacks: 0,
        silence: 0,
      })
      .open_stream()
      .map_err(|e| format!("cannot open the microphone (is it allowed?): {e}"))?;
    // Two bursts of buffering: one can be late without a gap.
    let burst = input.get_frames_per_burst().max(1);
    let _ = input.set_buffer_size_in_frames(burst * 2);
    input
      .start()
      .map_err(|e| format!("cannot start the microphone: {e}"))?;

    self.input = Some(input);
    self.input_raw = raw;
    self.input_lost = lost;
    Ok(())
  }

  pub fn lost(&self) -> bool {
    self.output_lost.load(Ordering::Relaxed) || self.input_lost.load(Ordering::Relaxed)
  }
}

impl Drop for Devices {
  fn drop(&mut self) {
    if let Some(input) = &mut self.input {
      let _ = input.stop();
    }
    if let Some(output) = &mut self.output {
      let _ = output.stop();
    }
  }
}

struct Capture {
  /// Only one recording at a time holds it, so the audio thread never waits for the lock.
  microphone: Arc<Mutex<Microphone>>,
  controls: Arc<Controls>,
  lost: Arc<AtomicBool>,
  callbacks: u32,
  /// How many samples in a row have been exactly zero.
  silence: u32,
}

/// A device's delay in microseconds, when Android can tell.
fn delay_us<S: AudioStreamSafe + ?Sized>(stream: &mut S) -> Option<u32> {
  let ms = stream.calculate_latency_millis().ok()?;
  Some((ms.max(0.0) * 1000.0) as u32)
}

impl AudioInputCallback for Capture {
  type FrameType = (i16, Mono);

  fn on_error_after_close(&mut self, _: &mut dyn AudioInputStreamSafe, _: Error) {
    self.lost.store(true, Ordering::Relaxed);
  }

  fn on_audio_ready(
    &mut self,
    stream: &mut dyn AudioInputStreamSafe,
    frames: &[i16],
  ) -> DataCallbackResult {
    if self.callbacks.is_multiple_of(PROBE_EVERY)
      && let Some(delay) = delay_us(stream)
    {
      self
        .controls
        .microphone_delay
        .store(delay, Ordering::Relaxed);
    }
    self.callbacks = self.callbacks.wrapping_add(1);
    testing::captured(frames);
    // Read before the switch below, so a paused microphone still notices being given sound again.
    // A second of exact zeros is not a quiet room: a real microphone always has some noise.
    self.silence = if frames.iter().all(|&sample| sample == 0) {
      self.silence.saturating_add(frames.len() as u32)
    } else {
      0
    };
    let silent = self.silence >= RATE.unsigned_abs();
    self
      .controls
      .microphone_silent
      .store(silent, Ordering::Relaxed);
    let channel = &self.controls.microphone;
    if channel.on() {
      let mut microphone = self
        .microphone
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
      let mut block = [0; BLOCK];
      for chunk in frames.chunks(BLOCK) {
        let block = &mut block[..chunk.len()];
        block.copy_from_slice(chunk);
        channel.amplify(block);
        microphone.write(block);
      }
    }
    DataCallbackResult::Continue
  }
}

struct Playback {
  /// Only one stream at a time holds it, so the audio thread never waits for the lock.
  speaker: Arc<Mutex<Speaker>>,
  controls: Arc<Controls>,
  lost: Arc<AtomicBool>,
  callbacks: u32,
  /// How often the device had run dry when last looked at.
  xruns: i32,
}

impl AudioOutputCallback for Playback {
  type FrameType = (i16, Mono);

  fn on_error_after_close(&mut self, _: &mut dyn AudioOutputStreamSafe, _: Error) {
    self.lost.store(true, Ordering::Relaxed);
  }

  fn on_audio_ready(
    &mut self,
    stream: &mut dyn AudioOutputStreamSafe,
    frames: &mut [i16],
  ) -> DataCallbackResult {
    let mut speaker = self.speaker.lock().unwrap_or_else(PoisonError::into_inner);
    if self.callbacks.is_multiple_of(PROBE_EVERY)
      && let Some(delay) = delay_us(stream)
    {
      speaker.set_device_delay(delay);
      self.controls.speaker_delay.store(delay, Ordering::Relaxed);
    }
    self.callbacks = self.callbacks.wrapping_add(1);
    let buffered = stream.get_buffer_size_in_frames().max(0);
    speaker.set_device_buffer(buffered.unsigned_abs() as usize);
    // Read even when off, so switching on does not play old audio.
    speaker.read(frames);
    // The device ran dry: Android takes more at a time than is buffered, which for the loudspeaker
    // is often more than two bursts. One more until it stops.
    let xruns = stream.get_xrun_count().unwrap_or(0);
    if xruns > self.xruns {
      self.xruns = xruns;
      let larger = stream.get_buffer_size_in_frames() + stream.get_frames_per_burst();
      let _ = stream.set_buffer_size_in_frames(larger);
    }
    testing::played(speaker.counts(), xruns.unsigned_abs());
    if self.controls.speaker.on() {
      self.controls.speaker.amplify(frames);
    } else {
      frames.fill(0);
    }
    DataCallbackResult::Continue
  }
}
