//! Plays the engine through the default audio output device.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use rustonic_engine::{channel, AudioCore, EngineHandle};
use std::fmt;

/// The most frames the engine renders in one go. Larger device buffers are split up.
const MAX_BLOCK_FRAMES: usize = 8192;

#[derive(Debug)]
pub enum OutputError {
    /// No output device is available.
    NoDevice,
    /// The device cannot be used (unsupported format, or it refused to open).
    Device(String),
}

impl fmt::Display for OutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice => write!(f, "no audio output device was found"),
            Self::Device(why) => write!(f, "the audio output device could not be used: {why}"),
        }
    }
}

impl std::error::Error for OutputError {}

/// A running output stream. Audio stops when this is dropped.
pub struct AudioOutput {
    _stream: cpal::Stream,
    device_name: String,
    sample_rate: u32,
    channels: u16,
}

impl AudioOutput {
    /// Opens the default output device and starts the engine on it.
    ///
    /// Returns the output (keep it alive while you want sound) and the handle that controls
    /// the engine. The engine runs at the device's sample rate.
    pub fn start() -> Result<(Self, EngineHandle), OutputError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or(OutputError::NoDevice)?;
        let device_name = device
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|_| "unknown device".to_string());

        let supported = device
            .default_output_config()
            .map_err(|e| OutputError::Device(e.to_string()))?;
        let format = supported.sample_format();
        let config: StreamConfig = supported.into();
        if config.channels == 0 {
            return Err(OutputError::Device("the device reports no channels".into()));
        }

        let (handle, core) = channel(f64::from(config.sample_rate));
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, &config, core),
            SampleFormat::F64 => build::<f64>(&device, &config, core),
            SampleFormat::I16 => build::<i16>(&device, &config, core),
            SampleFormat::I32 => build::<i32>(&device, &config, core),
            SampleFormat::U16 => build::<u16>(&device, &config, core),
            other => Err(OutputError::Device(format!(
                "the sample format {other} is not supported yet"
            ))),
        }?;
        stream
            .play()
            .map_err(|e| OutputError::Device(e.to_string()))?;

        Ok((
            Self {
                _stream: stream,
                device_name,
                sample_rate: config.sample_rate,
                channels: config.channels,
            },
            handle,
        ))
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }
}

/// Names of the available output devices.
pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    match host.output_devices() {
        Ok(devices) => devices
            .filter_map(|d| d.description().ok().map(|d| d.name().to_string()))
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut core: AudioCore,
) -> Result<cpal::Stream, OutputError>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels);
    // Allocated here, on the control thread, so the callback never allocates.
    let mut scratch = vec![0.0_f32; MAX_BLOCK_FRAMES * 2];

    device
        .build_output_stream(
            *config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                fill_device_buffer(&mut core, &mut scratch, data, channels);
            },
            |error| eprintln!("audio stream error: {error}"),
            None,
        )
        .map_err(|e| OutputError::Device(e.to_string()))
}

/// Renders the engine into `data`, which holds `channels` interleaved device channels.
///
/// The engine renders stereo. A mono device gets the average of left and right, and extra
/// channels beyond the first two stay silent. Samples are clamped so that integer formats
/// cannot wrap around.
///
/// Real-time safe as long as `core.process` is: it does not allocate.
pub fn fill_device_buffer<T>(
    core: &mut AudioCore,
    scratch: &mut [f32],
    data: &mut [T],
    channels: usize,
) where
    T: Sample + FromSample<f32>,
{
    let max_frames = scratch.len() / 2;
    for chunk in data.chunks_mut(channels * max_frames) {
        let frames = chunk.len() / channels;
        let block = &mut scratch[..frames * 2];
        core.process(block);

        for (index, frame) in chunk.chunks_exact_mut(channels).enumerate() {
            let left = block[index * 2].clamp(-1.0, 1.0);
            let right = block[index * 2 + 1].clamp(-1.0, 1.0);
            if channels == 1 {
                frame[0] = T::from_sample((left + right) * 0.5);
            } else {
                frame[0] = T::from_sample(left);
                frame[1] = T::from_sample(right);
                for extra in &mut frame[2..] {
                    *extra = T::EQUILIBRIUM;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustonic_engine::{AudioBuffer, Command};
    use std::sync::Arc;

    fn playing_core() -> (EngineHandle, AudioCore) {
        let (mut handle, core) = channel(48_000.0);
        handle.send(Command::AddTrack).unwrap();
        handle
            .send(Command::SetClip {
                track: 0,
                clip: Some(Arc::new(AudioBuffer::from_interleaved_stereo(
                    48_000,
                    vec![1.0; 2_000],
                ))),
            })
            .unwrap();
        handle
            .send(Command::SetTrackPan {
                track: 0,
                pan: -1.0,
            })
            .unwrap();
        handle.send(Command::Play).unwrap();
        (handle, core)
    }

    #[test]
    fn stereo_device_gets_left_and_right() {
        let (_handle, mut core) = playing_core();
        let mut scratch = vec![0.0_f32; 64];
        let mut data = vec![0.0_f32; 8]; // 4 frames, 2 channels
        fill_device_buffer(&mut core, &mut scratch, &mut data, 2);
        // Panned hard left.
        assert!((data[0] - 1.0).abs() < 1e-5 && data[1].abs() < 1e-5);
    }

    #[test]
    fn surround_device_keeps_extra_channels_silent() {
        let (_handle, mut core) = playing_core();
        let mut scratch = vec![0.0_f32; 64];
        let mut data = vec![9.0_f32; 24]; // 4 frames, 6 channels
        fill_device_buffer(&mut core, &mut scratch, &mut data, 6);
        for frame in data.chunks_exact(6) {
            assert!(frame[0] > 0.5);
            assert!(frame[2..].iter().all(|s| *s == 0.0));
        }
    }

    #[test]
    fn mono_device_gets_the_average() {
        let (_handle, mut core) = playing_core();
        let mut scratch = vec![0.0_f32; 64];
        let mut data = vec![0.0_f32; 4];
        fill_device_buffer(&mut core, &mut scratch, &mut data, 1);
        assert!((data[0] - 0.5).abs() < 1e-5);
    }

    #[test]
    fn integer_formats_work_and_never_wrap() {
        let (_handle, mut core) = playing_core();
        let mut scratch = vec![0.0_f32; 64];
        let mut data = vec![0_i16; 8];
        fill_device_buffer(&mut core, &mut scratch, &mut data, 2);
        assert!(data[0] > 30_000, "left was {}", data[0]);
    }

    #[test]
    fn buffers_larger_than_the_scratch_are_split() {
        let (_handle, mut core) = playing_core();
        let mut scratch = vec![0.0_f32; 8]; // 4 frames at a time
        let mut data = vec![0.0_f32; 40]; // 20 frames
        fill_device_buffer(&mut core, &mut scratch, &mut data, 2);
        assert!(data.chunks_exact(2).all(|f| f[0] > 0.5));
    }
}
