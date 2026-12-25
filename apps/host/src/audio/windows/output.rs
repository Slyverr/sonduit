//! Playing to an output with as little delay as it allows.

use sonduit_link::protocol::packet::SAMPLE_RATE;
use wasapi::{
  AudioClient, AudioRenderClient, BufferFlags, Device, Direction, Handle, SampleType, StreamMode,
  TimingMode, WaveFormat,
};

use super::{QUANTUM, Result};

/// A running stream to one output.
pub struct Output {
  client: AudioClient,
  render: AudioRenderClient,
  event: Handle,
  layout: Layout,
  /// How much it takes at a time, in samples.
  period: usize,
  /// How much is kept waiting in its buffer, in samples.
  fill: usize,
  bytes: Vec<u8>,
}

#[derive(Clone, Copy)]
enum Layout {
  /// 32-bit float on this many channels, as Windows mixes.
  Float(usize),
  /// 16-bit mono, which Windows converts.
  Mono16,
}

impl Output {
  /// Opens a running stream. It starts out with silence.
  pub fn open(device: &Device) -> Result<Self> {
    // Small periods are only given to the format Windows mixes in, and not by every driver.
    let (client, layout, period) = match short_periods(device) {
      Some(opened) => opened,
      None => default_periods(device)?,
    };
    let event = client.set_get_eventhandle()?;
    let render = client.get_audiorenderclient()?;
    let buffer = client.get_buffer_size()? as usize;
    let mut output = Self {
      client,
      render,
      event,
      layout,
      period,
      // One period is taken at once, and the other is for this thread being late. Less makes a
      // virtual cable run dry.
      fill: (period * 2).min(buffer),
      bytes: Vec::new(),
    };
    output.play_silence()?;
    output.client.start_stream()?;
    Ok(output)
  }

  /// Waits for the output to have taken a period, for at most `timeout` ms.
  pub fn wait(&self, timeout: u32) {
    // A stream whose device is gone never tells: the next call to it fails.
    let _ = self.event.wait_for_event(timeout);
  }

  /// How many samples it has room for.
  pub fn wanted(&self) -> Result<usize> {
    let waiting = self.client.get_current_padding()? as usize;
    Ok(self.fill.saturating_sub(waiting))
  }

  pub fn play(&mut self, samples: &[i16]) -> Result<()> {
    self.bytes.clear();
    match self.layout {
      Layout::Mono16 => self
        .bytes
        .extend(samples.iter().flat_map(|s| s.to_le_bytes())),
      Layout::Float(channels) => {
        for &sample in samples {
          let sample = (f32::from(sample) / 32768.0).to_le_bytes();
          for _ in 0..channels {
            self.bytes.extend_from_slice(&sample);
          }
        }
      }
    }
    self.render.write_to_device(&self.bytes, None)
  }

  pub fn play_silence(&mut self) -> Result<()> {
    let frame = match self.layout {
      Layout::Mono16 => 2,
      Layout::Float(channels) => channels * 4,
    };
    let wanted = self.wanted()?;
    self.bytes.clear();
    self.bytes.resize(wanted * frame, 0);
    let mut silent = BufferFlags::none();
    silent.silent = true;
    self.render.write_to_device(&self.bytes, Some(silent))
  }

  /// How much it takes at a time, in samples.
  pub fn period(&self) -> usize {
    self.period
  }

  /// How much is kept waiting in its buffer, in samples.
  pub fn waiting(&self) -> usize {
    self.fill
  }
}

type Opened = (AudioClient, Layout, usize);

/// Periods as close to [`QUANTUM`] as the driver offers, when Windows mixes at our rate. Shorter ones
/// would double the packets on the air to save a few milliseconds.
fn short_periods(device: &Device) -> Option<Opened> {
  let mut client = device.get_iaudioclient().ok()?;
  let mix = client.get_mixformat().ok()?;
  let float = matches!(mix.get_subformat(), Ok(SampleType::Float)) && mix.get_bitspersample() == 32;
  if !float || mix.get_samplespersec() != SAMPLE_RATE {
    return None;
  }
  let periods = client.get_shared_mode_engine_period(&mix).ok()?;
  let period = (QUANTUM as u32)
    .next_multiple_of(periods.fundamental.max(1))
    .clamp(periods.min, periods.max);
  client
    .initialize_shared_audio_stream(&mix, TimingMode::Events, period)
    .ok()?;
  let layout = Layout::Float(usize::from(mix.get_nchannels()));
  Some((client, layout, period as usize))
}

/// The usual 10 ms, in our format.
fn default_periods(device: &Device) -> Result<Opened> {
  let mut client = device.get_iaudioclient()?;
  let (period, _) = client.get_device_period()?;
  let mode = StreamMode::EventsShared {
    autoconvert: true,
    buffer_duration_hns: period * 2,
  };
  let format = WaveFormat::new(16, 16, SampleType::Int, SAMPLE_RATE as usize, 1, None);
  client.initialize_client(&format, Direction::Render, mode, None)?;
  let samples = period * i64::from(SAMPLE_RATE) / 10_000_000;
  Ok((client, Layout::Mono16, samples as usize))
}
