//! Decoded audio held in memory.

use std::f32::consts::TAU;

/// Interleaved stereo audio at a known sample rate.
///
/// Buffers are created and filled on non-real-time threads, then shared with the audio thread
/// through an `Arc`.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBuffer {
    sample_rate: u32,
    samples: Vec<f32>,
}

impl AudioBuffer {
    /// Wraps interleaved stereo samples. A trailing unpaired sample is dropped.
    pub fn from_interleaved_stereo(sample_rate: u32, mut samples: Vec<f32>) -> Self {
        samples.truncate(samples.len() / 2 * 2);
        Self {
            sample_rate,
            samples,
        }
    }

    /// A sine wave on both channels. Useful for checking that audio output works.
    pub fn sine(sample_rate: u32, frequency_hz: f32, seconds: f32, amplitude: f32) -> Self {
        let frames = (sample_rate as f32 * seconds) as usize;
        let mut samples = Vec::with_capacity(frames * 2);
        for n in 0..frames {
            let phase = TAU * frequency_hz * n as f32 / sample_rate as f32;
            let value = phase.sin() * amplitude;
            samples.push(value);
            samples.push(value);
        }
        Self {
            sample_rate,
            samples,
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Interleaved samples: left, right, left, right, ...
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    pub fn len_frames(&self) -> usize {
        self.samples.len() / 2
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn duration_seconds(&self) -> f64 {
        self.len_frames() as f64 / f64::from(self.sample_rate.max(1))
    }

    /// Converts to another sample rate with linear interpolation.
    ///
    /// This is a basic conversion that is good enough to hear a file at the right pitch. A
    /// higher-quality resampler is planned.
    pub fn resampled(&self, target_rate: u32) -> Self {
        if target_rate == self.sample_rate || self.is_empty() || target_rate == 0 {
            return self.clone();
        }
        let source_frames = self.len_frames();
        let ratio = f64::from(self.sample_rate) / f64::from(target_rate);
        let target_frames = (source_frames as f64 / ratio) as usize;
        let mut samples = Vec::with_capacity(target_frames * 2);
        for n in 0..target_frames {
            let position = n as f64 * ratio;
            let index = position as usize;
            let fraction = (position - index as f64) as f32;
            let next = (index + 1).min(source_frames - 1);
            for channel in 0..2 {
                let a = self.samples[index * 2 + channel];
                let b = self.samples[next * 2 + channel];
                samples.push(a + (b - a) * fraction);
            }
        }
        Self {
            sample_rate: target_rate,
            samples,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpaired_trailing_sample_is_dropped() {
        let buffer = AudioBuffer::from_interleaved_stereo(44_100, vec![0.0; 5]);
        assert_eq!(buffer.len_frames(), 2);
    }

    #[test]
    fn resampling_changes_length_in_proportion() {
        let buffer = AudioBuffer::sine(44_100, 440.0, 1.0, 0.5);
        let up = buffer.resampled(48_000);
        assert_eq!(up.sample_rate(), 48_000);
        assert!((up.len_frames() as i64 - 48_000).abs() <= 1);
        assert!((up.duration_seconds() - 1.0).abs() < 0.001);
    }

    #[test]
    fn resampling_to_the_same_rate_is_a_copy() {
        let buffer = AudioBuffer::sine(48_000, 100.0, 0.1, 0.5);
        assert_eq!(buffer.resampled(48_000), buffer);
    }
}
