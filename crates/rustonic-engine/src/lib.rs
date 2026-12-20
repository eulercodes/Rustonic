//! Real-time audio engine for Rustonic.
//!
//! # Real-time rules
//!
//! Everything reachable from [`AudioCore::process`] runs on the audio thread. Code on that path
//! must never allocate, lock a mutex, block on I/O, or panic. The control (UI) thread talks to
//! the audio thread through an [`EngineHandle`]: commands go in through a lock-free queue, and
//! playhead and meter values come back through atomics.

pub mod buffer;
pub mod mixer;
pub mod realtime;
pub mod transport;

pub use buffer::AudioBuffer;
pub use mixer::{pan_gains, Track};
pub use realtime::{channel, AudioCore, Command, EngineHandle, SharedState, MAX_TRACKS};
pub use transport::Transport;

use std::sync::Arc;

/// A mixer track together with the clip it plays.
#[derive(Debug, Clone, Default)]
pub struct EngineTrack {
    pub settings: Track,
    pub clip: Option<Arc<AudioBuffer>>,
    /// Peak level (left, right) of the last rendered block, after gain and pan.
    pub peak: (f32, f32),
}

/// The audio engine: a transport plus a set of tracks.
#[derive(Debug, Clone)]
pub struct Engine {
    pub transport: Transport,
    pub tracks: Vec<EngineTrack>,
}

impl Engine {
    /// Creates an engine at 120 BPM. Room for `track_capacity` tracks is reserved up front so
    /// that adding tracks later does not allocate.
    pub fn new(sample_rate: f64, track_capacity: usize) -> Self {
        Self {
            transport: Transport::new(sample_rate, 120.0),
            tracks: Vec::with_capacity(track_capacity),
        }
    }

    /// Renders one block of interleaved stereo audio into `out` and advances the transport.
    pub fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        let frames = out.len() / 2;

        for track in &mut self.tracks {
            track.peak = (0.0, 0.0);
        }

        if self.transport.is_playing() {
            let start = self.transport.position_samples() as usize;
            for track in &mut self.tracks {
                let Some(clip) = &track.clip else { continue };
                let samples = clip.samples();
                let begin = start.saturating_mul(2).min(samples.len());
                let end = start
                    .saturating_add(frames)
                    .saturating_mul(2)
                    .min(samples.len());
                track.peak = track.settings.mix_into(&samples[begin..end], out);
            }
        }

        self.transport.advance(frames);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn constant_clip(frames: usize) -> Arc<AudioBuffer> {
        Arc::new(AudioBuffer::from_interleaved_stereo(
            48_000,
            vec![1.0; frames * 2],
        ))
    }

    #[test]
    fn render_plays_clips_through_the_mixer_and_advances() {
        let mut engine = Engine::new(48_000.0, 4);
        engine.tracks.push(EngineTrack {
            clip: Some(constant_clip(100)),
            ..EngineTrack::default()
        });
        engine.transport.play();

        let mut out = vec![0.0_f32; 8];
        engine.render(&mut out);

        let expected = std::f32::consts::FRAC_1_SQRT_2;
        assert!(out.iter().all(|s| (s - expected).abs() < 1e-5));
        assert_eq!(engine.transport.position_samples(), 4);
    }

    #[test]
    fn playback_ends_with_silence_when_the_clip_runs_out() {
        let mut engine = Engine::new(48_000.0, 1);
        engine.tracks.push(EngineTrack {
            clip: Some(constant_clip(2)),
            ..EngineTrack::default()
        });
        engine.transport.play();

        let mut out = vec![0.0_f32; 8]; // 4 frames, clip has 2
        engine.render(&mut out);
        assert!(out[0] > 0.5 && out[3] > 0.5);
        assert_eq!(&out[4..], &[0.0; 4]);
    }

    #[test]
    fn stopped_transport_renders_silence_and_does_not_advance() {
        let mut engine = Engine::new(48_000.0, 1);
        engine.tracks.push(EngineTrack {
            clip: Some(constant_clip(10)),
            ..EngineTrack::default()
        });
        let mut out = vec![1.0_f32; 8];
        engine.render(&mut out);
        assert!(out.iter().all(|s| *s == 0.0));
        assert_eq!(engine.transport.position_samples(), 0);
    }
}
