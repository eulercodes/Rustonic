//! Transport: play state, tempo and playhead position.

/// Play state, tempo and playhead position, measured in samples.
#[derive(Debug, Clone)]
pub struct Transport {
    sample_rate: f64,
    tempo_bpm: f64,
    playing: bool,
    position_samples: u64,
}

impl Transport {
    pub fn new(sample_rate: f64, tempo_bpm: f64) -> Self {
        Self {
            sample_rate,
            tempo_bpm,
            playing: false,
            position_samples: 0,
        }
    }

    pub fn play(&mut self) {
        self.playing = true;
    }

    /// Stops playback and keeps the playhead where it is.
    pub fn pause(&mut self) {
        self.playing = false;
    }

    /// Stops playback and returns the playhead to the start.
    pub fn stop(&mut self) {
        self.playing = false;
        self.position_samples = 0;
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn tempo_bpm(&self) -> f64 {
        self.tempo_bpm
    }

    /// Sets the tempo, clamped to the range 20 to 999 BPM.
    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        self.tempo_bpm = bpm.clamp(20.0, 999.0);
    }

    /// Moves the playhead to `samples`.
    pub fn seek(&mut self, samples: u64) {
        self.position_samples = samples;
    }

    pub fn position_samples(&self) -> u64 {
        self.position_samples
    }

    /// Moves the playhead forward by `frames` if the transport is playing.
    pub fn advance(&mut self, frames: usize) {
        if self.playing {
            self.position_samples += frames as u64;
        }
    }

    /// Playhead position in beats (quarter notes).
    pub fn position_beats(&self) -> f64 {
        self.position_samples as f64 / self.sample_rate * self.tempo_bpm / 60.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_at_120_bpm_is_two_beats() {
        let mut t = Transport::new(48_000.0, 120.0);
        t.play();
        t.advance(48_000);
        assert!((t.position_beats() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn stop_resets_position() {
        let mut t = Transport::new(44_100.0, 100.0);
        t.play();
        t.advance(1_000);
        t.stop();
        assert_eq!(t.position_samples(), 0);
        assert!(!t.is_playing());
    }

    #[test]
    fn tempo_is_clamped() {
        let mut t = Transport::new(44_100.0, 120.0);
        t.set_tempo_bpm(5.0);
        assert_eq!(t.tempo_bpm(), 20.0);
        t.set_tempo_bpm(5_000.0);
        assert_eq!(t.tempo_bpm(), 999.0);
    }
}
