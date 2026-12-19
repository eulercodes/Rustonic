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
    pub fn mix_into(&self, input: &[f32], output: &mut [f32]) {
        if self.muted {
            return;
        }
        let (left, right) = pan_gains(self.pan);
        for (src, dst) in input.chunks_exact(2).zip(output.chunks_exact_mut(2)) {
            dst[0] += src[0] * self.gain * left;
            dst[1] += src[1] * self.gain * right;
        }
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
        track.mix_into(&[1.0; 4], &mut out);
        assert_eq!(out, [0.0; 4]);
    }
}
