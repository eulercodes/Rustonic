//! What the window shows and edits: tracks, clips, tempo and the connection to the audio engine.
//!
//! `Session` holds no drawing code, so all of its behaviour is tested without a window or a
//! sound card. It talks to the audio thread only through an [`EngineHandle`].

use rustonic_engine::{AudioBuffer, Command, EngineHandle, SharedState, MAX_TRACKS};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const MIN_DB: f32 = -60.0;
pub const MAX_DB: f32 = 6.0;

/// Converts decibels to a linear gain. At or below [`MIN_DB`] the result is silence.
pub fn db_to_gain(db: f32) -> f32 {
    if db <= MIN_DB {
        0.0
    } else {
        10.0_f32.powf(db / 20.0)
    }
}

/// An audio clip placed at the start of a track.
#[derive(Clone)]
pub struct ClipView {
    pub file_name: String,
    /// The decoded file at its own sample rate.
    pub source: Arc<AudioBuffer>,
    /// The same audio at the engine's sample rate.
    pub engine_clip: Arc<AudioBuffer>,
    /// Waveform overview for drawing.
    pub overview: Arc<Vec<(f32, f32)>>,
    pub duration_seconds: f64,
}

pub struct TrackView {
    pub name: String,
    pub gain_db: f32,
    pub pan: f32,
    pub muted: bool,
    pub clip: Option<ClipView>,
}

impl TrackView {
    fn new(name: String) -> Self {
        Self {
            name,
            gain_db: 0.0,
            pan: 0.0,
            muted: false,
            clip: None,
        }
    }
}

pub struct Session {
    handle: Option<EngineHandle>,
    sample_rate: u32,
    pub tempo_bpm: f64,
    pub tracks: Vec<TrackView>,
}

impl Session {
    /// A session with no audio engine attached. Edits are kept, and sent when one is attached.
    pub fn new() -> Self {
        Self {
            handle: None,
            sample_rate: 48_000,
            tempo_bpm: 120.0,
            tracks: Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn is_attached(&self) -> bool {
        self.handle.is_some()
    }

    /// The rate that clips must be converted to before they are sent to the engine.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Connects the session to a running engine and sends it everything in the session,
    /// converting clips to the engine's sample rate when it differs.
    pub fn attach(&mut self, handle: EngineHandle, sample_rate: u32) {
        self.handle = Some(handle);
        self.sample_rate = sample_rate;

        for track in &mut self.tracks {
            if let Some(clip) = &mut track.clip {
                if clip.engine_clip.sample_rate() != sample_rate {
                    clip.engine_clip = Arc::new(clip.source.resampled(sample_rate));
                    clip.duration_seconds = clip.engine_clip.duration_seconds();
                }
            }
        }

        self.send(Command::SetTempo(self.tempo_bpm));
        for index in 0..self.tracks.len() {
            self.send(Command::AddTrack);
            self.push_track_settings(index);
            if let Some(clip) = self.tracks[index].clip.clone() {
                self.send(Command::SetClip {
                    track: index,
                    clip: Some(clip.engine_clip),
                });
            }
        }
    }

    /// Drops the engine connection, for example when the output device goes away.
    pub fn detach(&mut self) {
        self.handle = None;
    }

    fn shared(&self) -> Option<&Arc<SharedState>> {
        self.handle.as_ref().map(EngineHandle::shared)
    }

    /// Sends a command, waiting briefly if the queue is full. Does nothing when no engine is
    /// attached.
    fn send(&mut self, command: Command) {
        let Some(handle) = self.handle.as_mut() else {
            return;
        };
        let mut command = command;
        let deadline = Instant::now() + Duration::from_millis(100);
        loop {
            match handle.send(command) {
                Ok(()) => return,
                Err(returned) => {
                    if Instant::now() >= deadline {
                        return;
                    }
                    command = returned;
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }

    fn push_track_settings(&mut self, index: usize) {
        let track = &self.tracks[index];
        let (gain, pan, muted) = (db_to_gain(track.gain_db), track.pan, track.muted);
        self.send(Command::SetTrackGain { track: index, gain });
        self.send(Command::SetTrackPan { track: index, pan });
        self.send(Command::SetTrackMuted {
            track: index,
            muted,
        });
    }

    pub fn can_add_track(&self) -> bool {
        self.tracks.len() < MAX_TRACKS
    }

    /// Adds an empty track and returns its index, or `None` when the engine is full.
    pub fn add_track(&mut self, name: impl Into<String>) -> Option<usize> {
        if !self.can_add_track() {
            return None;
        }
        self.tracks.push(TrackView::new(name.into()));
        self.send(Command::AddTrack);
        Some(self.tracks.len() - 1)
    }

    pub fn set_clip(&mut self, track: usize, clip: ClipView) {
        let Some(view) = self.tracks.get_mut(track) else {
            return;
        };
        let engine_clip = Arc::clone(&clip.engine_clip);
        view.clip = Some(clip);
        self.send(Command::SetClip {
            track,
            clip: Some(engine_clip),
        });
    }

    pub fn set_gain_db(&mut self, track: usize, db: f32) {
        if let Some(view) = self.tracks.get_mut(track) {
            view.gain_db = db.clamp(MIN_DB, MAX_DB);
            let gain = db_to_gain(view.gain_db);
            self.send(Command::SetTrackGain { track, gain });
        }
    }

    pub fn set_pan(&mut self, track: usize, pan: f32) {
        if let Some(view) = self.tracks.get_mut(track) {
            view.pan = pan.clamp(-1.0, 1.0);
            let pan = view.pan;
            self.send(Command::SetTrackPan { track, pan });
        }
    }

    pub fn set_muted(&mut self, track: usize, muted: bool) {
        if let Some(view) = self.tracks.get_mut(track) {
            view.muted = muted;
            self.send(Command::SetTrackMuted { track, muted });
        }
    }

    pub fn set_tempo(&mut self, bpm: f64) {
        self.tempo_bpm = bpm.clamp(20.0, 999.0);
        self.send(Command::SetTempo(self.tempo_bpm));
    }

    // ---- transport ----

    pub fn is_playing(&self) -> bool {
        self.shared().is_some_and(|s| s.is_playing())
    }

    pub fn play(&mut self) {
        self.send(Command::Play);
    }

    pub fn pause(&mut self) {
        self.send(Command::Pause);
    }

    pub fn stop(&mut self) {
        self.send(Command::Stop);
    }

    pub fn toggle_play(&mut self) {
        if self.is_playing() {
            self.pause();
        } else {
            self.play();
        }
    }

    pub fn seek_seconds(&mut self, seconds: f64) {
        let samples = (seconds.max(0.0) * f64::from(self.sample_rate)) as u64;
        self.send(Command::Seek(samples));
    }

    pub fn position_seconds(&self) -> f64 {
        self.shared().map_or(0.0, |s| {
            s.position_samples() as f64 / f64::from(self.sample_rate)
        })
    }

    /// Length of the longest clip, or 0 when there are none.
    pub fn content_seconds(&self) -> f64 {
        self.tracks
            .iter()
            .filter_map(|t| t.clip.as_ref())
            .map(|c| c.duration_seconds)
            .fold(0.0, f64::max)
    }

    /// Length of the timeline as drawn: the content, but never shorter than 10 seconds.
    pub fn timeline_seconds(&self) -> f64 {
        self.content_seconds().max(10.0)
    }

    pub fn master_peaks(&self) -> (f32, f32) {
        self.shared().map_or((0.0, 0.0), |s| s.peaks())
    }

    pub fn track_peaks(&self, track: usize) -> (f32, f32) {
        self.shared().map_or((0.0, 0.0), |s| s.track_peaks(track))
    }

    /// Housekeeping to call once per interface frame: frees memory that the audio thread has
    /// finished with, and stops playback when it runs past the end of the last clip.
    pub fn poll(&mut self) {
        if let Some(handle) = self.handle.as_mut() {
            handle.collect_garbage();
        }
        let content = self.content_seconds();
        if content > 0.0 && self.is_playing() && self.position_seconds() >= content {
            self.stop();
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustonic_engine::{channel, AudioCore};

    fn clip(seconds: f64, rate: u32) -> ClipView {
        let frames = (seconds * f64::from(rate)) as usize;
        let buffer = Arc::new(AudioBuffer::from_interleaved_stereo(
            rate,
            vec![1.0; frames * 2],
        ));
        ClipView {
            file_name: "test.wav".into(),
            source: Arc::clone(&buffer),
            engine_clip: buffer,
            overview: Arc::new(vec![(-1.0, 1.0)]),
            duration_seconds: seconds,
        }
    }

    fn attached(rate: u32) -> (Session, AudioCore) {
        let (handle, core) = channel(f64::from(rate));
        let mut session = Session::new();
        session.attach(handle, rate);
        (session, core)
    }

    fn render(core: &mut AudioCore, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        core.process(&mut out);
        out
    }

    #[test]
    fn decibels_convert_to_gain() {
        assert_eq!(db_to_gain(-60.0), 0.0);
        assert_eq!(db_to_gain(-100.0), 0.0);
        assert!((db_to_gain(0.0) - 1.0).abs() < 1e-6);
        assert!((db_to_gain(-6.0) - 0.501_187).abs() < 1e-4);
        assert!((db_to_gain(6.0) - 1.995_262).abs() < 1e-4);
    }

    #[test]
    fn a_detached_session_keeps_edits_and_does_not_crash() {
        let mut session = Session::new();
        let track = session.add_track("Drums").unwrap();
        session.set_clip(track, clip(1.0, 48_000));
        session.set_gain_db(track, -3.0);
        session.play();
        assert!(!session.is_attached());
        assert!(!session.is_playing());
        assert_eq!(session.tracks[0].gain_db, -3.0);
    }

    #[test]
    fn edits_reach_the_engine() {
        let (mut session, mut core) = attached(48_000);
        let track = session.add_track("Drums").unwrap();
        session.set_clip(track, clip(1.0, 48_000));
        session.set_gain_db(track, -6.0);
        session.play();

        let out = render(&mut core, 64);
        let expected = 0.501_187 * std::f32::consts::FRAC_1_SQRT_2;
        assert!(
            out.iter().all(|s| (s - expected).abs() < 1e-3),
            "{:?}",
            &out[..4]
        );
        assert!(session.is_playing());
    }

    #[test]
    fn muting_silences_the_track() {
        let (mut session, mut core) = attached(48_000);
        let track = session.add_track("T").unwrap();
        session.set_clip(track, clip(1.0, 48_000));
        session.set_muted(track, true);
        session.play();
        assert!(render(&mut core, 32).iter().all(|s| *s == 0.0));
    }

    #[test]
    fn attaching_later_sends_the_whole_session() {
        let mut session = Session::new();
        let a = session.add_track("A").unwrap();
        let b = session.add_track("B").unwrap();
        session.set_clip(a, clip(1.0, 48_000));
        session.set_clip(b, clip(1.0, 48_000));
        session.set_muted(b, true);
        session.set_tempo(90.0);

        let (handle, mut core) = channel(48_000.0);
        session.attach(handle, 48_000);
        session.play();
        // Track A plays and track B is muted: one track's worth of level.
        let out = render(&mut core, 16);
        let one_track = std::f32::consts::FRAC_1_SQRT_2;
        assert!(out.iter().all(|s| (s - one_track).abs() < 1e-3));
        assert_eq!(session.track_peaks(1), (0.0, 0.0));
    }

    #[test]
    fn attaching_at_a_new_sample_rate_converts_clips() {
        let mut session = Session::new();
        let track = session.add_track("T").unwrap();
        session.set_clip(track, clip(1.0, 44_100));
        let (handle, _core) = channel(48_000.0);
        session.attach(handle, 48_000);
        let engine_clip = &session.tracks[0].clip.as_ref().unwrap().engine_clip;
        assert_eq!(engine_clip.sample_rate(), 48_000);
        assert!((engine_clip.len_frames() as i64 - 48_000).abs() <= 1);
    }

    #[test]
    fn seeking_moves_the_playhead() {
        let (mut session, mut core) = attached(48_000);
        let track = session.add_track("T").unwrap();
        session.set_clip(track, clip(10.0, 48_000));
        session.seek_seconds(2.5);
        render(&mut core, 16);
        assert!((session.position_seconds() - 2.5).abs() < 0.01);
    }

    #[test]
    fn playback_stops_at_the_end_of_the_last_clip() {
        let (mut session, mut core) = attached(48_000);
        let track = session.add_track("T").unwrap();
        session.set_clip(track, clip(0.01, 48_000)); // 480 frames
        session.play();
        render(&mut core, 600);
        assert!(session.is_playing());
        session.poll();
        render(&mut core, 16);
        assert!(!session.is_playing());
        assert!(session.position_seconds() < 0.001);
    }

    #[test]
    fn timeline_is_at_least_ten_seconds() {
        let mut session = Session::new();
        assert_eq!(session.timeline_seconds(), 10.0);
        let track = session.add_track("T").unwrap();
        session.set_clip(track, clip(42.0, 48_000));
        assert_eq!(session.timeline_seconds(), 42.0);
    }

    #[test]
    fn track_count_is_limited() {
        let mut session = Session::new();
        for i in 0..MAX_TRACKS {
            assert!(session.add_track(format!("T{i}")).is_some());
        }
        assert!(session.add_track("one too many").is_none());
    }

    #[test]
    fn attaching_a_full_session_does_not_lose_commands() {
        let mut session = Session::new();
        for i in 0..MAX_TRACKS {
            let t = session.add_track(format!("T{i}")).unwrap();
            session.set_clip(t, clip(0.1, 48_000));
        }
        let (handle, mut core) = channel(48_000.0);
        // The audio side is not running here, so drain it from another thread as a callback would.
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let drainer = std::thread::spawn(move || {
            let mut out = vec![0.0_f32; 64];
            while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                core.process(&mut out);
                std::thread::sleep(Duration::from_micros(200));
            }
            core
        });
        session.attach(handle, 48_000);
        session.play();
        std::thread::sleep(Duration::from_millis(30));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let mut core = drainer.join().unwrap();
        let out = render(&mut core, 8);
        // 64 tracks at unity gain, centre pan.
        let expected = 64.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert!((out[0] - expected).abs() < 0.01, "got {}", out[0]);
    }
}
