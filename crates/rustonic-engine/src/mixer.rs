//! Mixer tracks: gain, constant-power panning and mute.

use std::f32::consts::FRAC_PI_4;

/// Constant-power pan law. `pan` runs from -1.0 (full left) to 1.0 (full right).
/// Returns the (left, right) gains. Centre gives about 0.707 on both sides.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    (angle.cos(), angle.sin())
}

/// One mixer channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Track {
    pub gain: f32,
    pub pan: f32,
    pub muted: bool,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            gain: 1.0,
            pan: 0.0,
            muted: false,
        }
    }
}

impl Track {
    /// Adds this track's interleaved stereo `input` into `output`.
    ///
    /// Returns the peak level (left, right) that this track contributed, after gain and pan.
    pub fn mix_into(&self, input: &[f32], output: &mut [f32]) -> (f32, f32) {
        if self.muted {
            return (0.0, 0.0);
        }
        let (left_gain, right_gain) = pan_gains(self.pan);
        let (mut peak_left, mut peak_right) = (0.0_f32, 0.0_f32);
        for (src, dst) in input.chunks_exact(2).zip(output.chunks_exact_mut(2)) {
            let left = src[0] * self.gain * left_gain;
            let right = src[1] * self.gain * right_gain;
            dst[0] += left;
            dst[1] += right;
            peak_left = peak_left.max(left.abs());
            peak_right = peak_right.max(right.abs());
        }
        (peak_left, peak_right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centre_pan_is_minus_three_db() {
        let (l, r) = pan_gains(0.0);
        assert!((l - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
        assert!((r - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-5);
    }

    #[test]
    fn hard_left_silences_right() {
        let (l, r) = pan_gains(-1.0);
        assert!((l - 1.0).abs() < 1e-5);
        assert!(r.abs() < 1e-5);
    }

    #[test]
    fn muted_track_adds_nothing() {
        let track = Track {
            muted: true,
            ..Track::default()
        };
        let mut out = [0.0_f32; 4];
        let peaks = track.mix_into(&[1.0; 4], &mut out);
        assert_eq!(out, [0.0; 4]);
        assert_eq!(peaks, (0.0, 0.0));
    }

    #[test]
    fn peaks_include_gain_and_pan() {
        let track = Track {
            gain: 0.5,
            pan: -1.0,
            muted: false,
        };
        let mut out = [0.0_f32; 4];
        let (left, right) = track.mix_into(&[1.0; 4], &mut out);
        assert!((left - 0.5).abs() < 1e-5);
        assert!(right.abs() < 1e-5);
    }
}
