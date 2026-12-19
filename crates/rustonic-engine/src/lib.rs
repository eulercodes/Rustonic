//! Real-time audio engine for Rustonic.
//!
//! # Real-time rules
//!
//! Everything reachable from [`Engine::render`] runs on the audio thread. Code on that path
//! must never allocate, lock a mutex, block on I/O, or panic. State changes arrive from the UI
//! thread through lock-free queues (planned) and are applied between render calls.

pub mod mixer;
pub mod transport;

pub use mixer::{pan_gains, Track};
pub use transport::Transport;

/// The audio engine: a transport plus a set of mixer tracks.
#[derive(Debug, Clone)]
pub struct Engine {
    pub transport: Transport,
    pub tracks: Vec<Track>,
}

impl Engine {
    /// Creates an engine at 120 BPM.
    pub fn new(sample_rate: f64) -> Self {
        Self {
            transport: Transport::new(sample_rate, 120.0),
            tracks: Vec::new(),
        }
    }

    /// Renders one block of interleaved stereo audio into `out`.
    ///
    /// `inputs` holds one interleaved stereo buffer per track, in track order.
    /// Tracks without a matching input are skipped.
    pub fn render(&mut self, inputs: &[&[f32]], out: &mut [f32]) {
        out.fill(0.0);
        for (track, input) in self.tracks.iter().zip(inputs.iter()) {
            track.mix_into(input, out);
        }
        self.transport.advance(out.len() / 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_mixes_tracks_and_advances_transport() {
        let mut engine = Engine::new(48_000.0);
        engine.transport.play();
        engine.tracks.push(Track::default());
        engine.tracks.push(Track::default());

        let a = vec![1.0_f32; 8];
        let b = vec![1.0_f32; 8];
        let mut out = vec![0.0_f32; 8];
        engine.render(&[&a, &b], &mut out);

        let expected = 2.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert!(out.iter().all(|s| (s - expected).abs() < 1e-5));
        assert_eq!(engine.transport.position_samples(), 4);
    }

    #[test]
    fn stopped_transport_does_not_advance() {
        let mut engine = Engine::new(48_000.0);
        let mut out = vec![0.0_f32; 16];
        engine.render(&[], &mut out);
        assert_eq!(engine.transport.position_samples(), 0);
    }
}
