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

/// How the devices are opened.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
  /// Ask for the devices to ourselves: less delay, where the phone supports it.
  pub exclusive: bool,
}

impl Options {
  /// Shared devices are what Android falls back to by itself when it cannot give them to one app.
  fn sharing(self) -> SharingMode {
    if self.exclusive {
      SharingMode::Exclusive
    } else {
      SharingMode::Shared
    }
  }
}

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
  output: AudioStreamAsync<Output, Playback>,
  lost: Arc<AtomicBool>,
  /// Kept here, as the microphone is opened again each time it is switched on.
  microphone: Arc<Mutex<Microphone>>,
  controls: Arc<Controls>,
  options: Options,
}

impl Devices {
  pub fn open(
    microphone: Microphone,
    speaker: Speaker,
    controls: Arc<Controls>,
    options: Options,
  ) -> Result<Self, String> {
    let lost = Arc::new(AtomicBool::new(false));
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
      .set_sharing_mode(options.sharing())
      .set_callback(Playback {
        speaker,
        controls: Arc::clone(&controls),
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
    let mut devices = Self {
      input: None,
      input_raw: false,
      output,
      lost,
      microphone: Arc::new(Mutex::new(microphone)),
      controls,
      options,
    };
    if !devices.controls.microphone_closed.load(Ordering::Relaxed) {
      devices.open_input()?;
    }
    Ok(devices)
  }

  /// Opens, closes or reopens the microphone to match what is wanted; the speaker plays on. A
  /// failure counts as a lost device, so both are asked for again.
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
      eprintln!("{e}");
      self.lost.store(true, Ordering::Relaxed);
    }
  }

  fn close_input(&mut self) {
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
      .set_sharing_mode(self.options.sharing())
      .set_callback(Capture {
        microphone: Arc::clone(&self.microphone),
        controls: Arc::clone(&self.controls),
        lost: Arc::clone(&self.lost),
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
    Ok(())
  }

  pub fn lost(&self) -> bool {
    self.lost.load(Ordering::Relaxed)
  }
}

impl Drop for Devices {
  fn drop(&mut self) {
    if let Some(input) = &mut self.input {
      let _ = input.stop();
    }
    let _ = self.output.stop();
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
  speaker: Speaker,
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
    if self.callbacks.is_multiple_of(PROBE_EVERY)
      && let Some(delay) = delay_us(stream)
    {
      self.speaker.set_device_delay(delay);
      self.controls.speaker_delay.store(delay, Ordering::Relaxed);
    }
    self.callbacks = self.callbacks.wrapping_add(1);
    let buffered = stream.get_buffer_size_in_frames().max(0);
    self
      .speaker
      .set_device_buffer(buffered.unsigned_abs() as usize);
    // Read even when off, so switching on does not play old audio.
    self.speaker.read(frames);
    // The device ran dry: Android takes more at a time than is buffered, which for the loudspeaker
    // is often more than two bursts. One more until it stops.
    let xruns = stream.get_xrun_count().unwrap_or(0);
    if xruns > self.xruns {
      self.xruns = xruns;
      let larger = stream.get_buffer_size_in_frames() + stream.get_frames_per_burst();
      let _ = stream.set_buffer_size_in_frames(larger);
    }
    testing::played(self.speaker.counts(), xruns.unsigned_abs());
    if self.controls.speaker.on() {
      self.controls.speaker.amplify(frames);
    } else {
      frames.fill(0);
    }
    DataCallbackResult::Continue
  }
}
