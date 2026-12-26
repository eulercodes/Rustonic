//! What the window shows and edits: the project, its undo history, the decoded clips, and the
//! connection to the audio engine.
//!
//! `Session` holds no drawing code, so all of its behaviour is tested without a window or a
//! sound card. It talks to the audio thread only through an [`EngineHandle`].

use rustonic_engine::{AudioBuffer, Command, EngineHandle, SharedState, MAX_TRACKS};
use rustonic_project::{Edit, History, Project, TrackState};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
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

/// The value to send to the engine: the old one when undoing, the new one otherwise.
fn pick<T>(reverse: bool, old: T, new: T) -> T {
    if reverse {
        old
    } else {
        new
    }
}

/// Everything the window edits: a [`Project`] (the part that is saved), the undo history, the
/// decoded audio for each clip, and the connection to the audio engine.
///
/// All changes go through [`Session::edit`], which updates the project, records the change for
/// undo, and sends the matching command to the audio thread. Undo and redo do the same in
/// reverse, so the project and the engine never disagree.
pub struct Session {
    handle: Option<EngineHandle>,
    sample_rate: u32,
    project: Project,
    /// The project as it was last saved or opened, to tell whether there are unsaved changes.
    saved: Project,
    history: History,
    /// Decoded audio by file path. Clips stay here after their track is removed, so that undoing
    /// the removal does not need to decode the file again.
    clips: HashMap<PathBuf, ClipView>,
}

impl Session {
    /// A session with no audio engine attached. Edits are kept, and sent when one is attached.
    pub fn new() -> Self {
        Self {
            handle: None,
            sample_rate: 48_000,
            project: Project::new("Untitled"),
            saved: Project::new("Untitled"),
            history: History::new(),
            clips: HashMap::new(),
        }
    }

    #[cfg(test)]
    pub fn is_attached(&self) -> bool {
        self.handle.is_some()
    }

    /// How many tracks the audio thread holds, as of the last rendered block.
    #[cfg(test)]
    fn engine_track_count(&self) -> usize {
        self.shared().map_or(0, |s| s.track_count())
    }

    /// The rate that clips must be converted to before they are sent to the engine.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    // ---- reading the project ----

    pub fn tempo_bpm(&self) -> f64 {
        self.project.tempo_bpm
    }

    pub fn track_count(&self) -> usize {
        self.project.tracks.len()
    }

    pub fn track(&self, index: usize) -> &TrackState {
        &self.project.tracks[index]
    }

    /// The decoded clip that track `index` plays, if it has one and it has been loaded.
    pub fn clip(&self, index: usize) -> Option<&ClipView> {
        let path = self.project.tracks.get(index)?.clip_path.as_ref()?;
        self.clips.get(path)
    }

    // ---- the project as a document ----

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn project_name(&self) -> &str {
        &self.project.name
    }

    /// True when the project differs from the last saved or opened version. Undoing back to the
    /// saved state makes this false again.
    pub fn is_dirty(&self) -> bool {
        self.project != self.saved
    }

    /// Records that the current project has just been written to disk under `name`.
    pub fn mark_saved(&mut self, name: &str) {
        self.project.name = name.to_string();
        self.saved = self.project.clone();
    }

    /// Replaces the whole project, for example after opening a file or starting a new one.
    ///
    /// The engine is emptied and refilled, the undo history is cleared, and decoded clips that
    /// the new project does not use are released. Clips it does use stay in memory, and the
    /// others have to be supplied afterwards with [`Session::provide_clip`].
    pub fn load_project(&mut self, project: Project) {
        self.stop();
        for index in (0..self.project.tracks.len()).rev() {
            self.send(Command::RemoveTrack { index });
        }

        let wanted: HashSet<&PathBuf> = project
            .tracks
            .iter()
            .filter_map(|t| t.clip_path.as_ref())
            .collect();
        self.clips.retain(|path, _| wanted.contains(path));

        self.saved = project.clone();
        self.project = project;
        self.history.clear();

        self.send(Command::Seek(0));
        self.send(Command::SetTempo(self.project.tempo_bpm));
        for index in 0..self.project.tracks.len() {
            self.send(Command::AddTrack);
            self.push_track(index);
        }
    }

    /// Starts an empty project.
    pub fn new_project(&mut self) {
        self.load_project(Project::new("Untitled"));
    }

    /// Supplies decoded audio for `path`, for tracks that were opened before their file was
    /// loaded. Every track that uses the file starts playing it.
    pub fn provide_clip(&mut self, path: PathBuf, mut clip: ClipView) {
        if clip.engine_clip.sample_rate() != self.sample_rate {
            clip.engine_clip = Arc::new(clip.source.resampled(self.sample_rate));
            clip.duration_seconds = clip.engine_clip.duration_seconds();
        }
        let engine_clip = Arc::clone(&clip.engine_clip);
        let users: Vec<usize> = self
            .project
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.clip_path.as_ref() == Some(&path))
            .map(|(i, _)| i)
            .collect();
        self.clips.insert(path, clip);
        for track in users {
            self.send(Command::SetClip {
                track,
                clip: Some(Arc::clone(&engine_clip)),
            });
        }
    }

    /// True if the audio for `path` is already decoded and in memory.
    pub fn clip_loaded(&self, path: &std::path::Path) -> bool {
        self.clips.contains_key(path)
    }

    /// True for a track that refers to an audio file whose audio is not loaded.
    pub fn clip_is_missing(&self, index: usize) -> bool {
        self.project
            .tracks
            .get(index)
            .is_some_and(|t| t.clip_path.is_some())
            && self.clip(index).is_none()
    }

    // ---- connecting to the engine ----

    /// Connects the session to a running engine and sends it everything in the session,
    /// converting clips to the engine's sample rate when it differs.
    pub fn attach(&mut self, handle: EngineHandle, sample_rate: u32) {
        self.handle = Some(handle);
        self.sample_rate = sample_rate;

        for clip in self.clips.values_mut() {
            if clip.engine_clip.sample_rate() != sample_rate {
                clip.engine_clip = Arc::new(clip.source.resampled(sample_rate));
                clip.duration_seconds = clip.engine_clip.duration_seconds();
            }
        }

        self.send(Command::SetTempo(self.project.tempo_bpm));
        for index in 0..self.project.tracks.len() {
            self.send(Command::AddTrack);
            self.push_track(index);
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

    /// Sends one track's settings and clip to the engine track at the same index.
    fn push_track(&mut self, index: usize) {
        let track = &self.project.tracks[index];
        let (gain, pan, muted) = (db_to_gain(track.gain_db), track.pan, track.muted);
        let clip = self.clip(index).map(|c| Arc::clone(&c.engine_clip));
        self.send(Command::SetTrackGain { track: index, gain });
        self.send(Command::SetTrackPan { track: index, pan });
        self.send(Command::SetTrackMuted {
            track: index,
            muted,
        });
        if let Some(clip) = clip {
            self.send(Command::SetClip {
                track: index,
                clip: Some(clip),
            });
        }
    }

    // ---- editing ----

    pub fn can_add_track(&self) -> bool {
        self.project.tracks.len() < MAX_TRACKS
    }

    /// Applies an edit, records it for undo, and sends it to the engine. `now` is a clock in
    /// seconds, used to merge the small edits of a drag into one undo step.
    pub fn edit(&mut self, edit: Edit, now: f64) -> bool {
        if !edit.apply(&mut self.project) {
            return false;
        }
        self.mirror_to_engine(&edit, false);
        self.history.record(edit, now);
        true
    }

    /// Brings the engine in line with an edit that has just been applied to the project
    /// (`reverse` false) or reverted (`reverse` true).
    fn mirror_to_engine(&mut self, edit: &Edit, reverse: bool) {
        match edit {
            Edit::Tempo { old, new } => self.send(Command::SetTempo(pick(reverse, *old, *new))),
            Edit::Gain { track, old, new } => self.send(Command::SetTrackGain {
                track: *track,
                gain: db_to_gain(pick(reverse, *old, *new)),
            }),
            Edit::Pan { track, old, new } => self.send(Command::SetTrackPan {
                track: *track,
                pan: pick(reverse, *old, *new),
            }),
            Edit::Muted { track, old, new } => self.send(Command::SetTrackMuted {
                track: *track,
                muted: pick(reverse, *old, *new),
            }),
            Edit::AddTrack { index, .. } if !reverse => self.insert_engine_track(*index),
            Edit::RemoveTrack { index, .. } if reverse => self.insert_engine_track(*index),
            Edit::AddTrack { index, .. } | Edit::RemoveTrack { index, .. } => {
                self.send(Command::RemoveTrack { index: *index });
            }
        }
    }

    fn insert_engine_track(&mut self, index: usize) {
        self.send(Command::InsertTrack { index });
        self.push_track(index);
    }

    /// Adds a track that plays `clip`, loaded from `path`. Returns its index, or `None` when
    /// the engine is full.
    pub fn add_clip_track(
        &mut self,
        name: impl Into<String>,
        path: PathBuf,
        clip: ClipView,
        now: f64,
    ) -> Option<usize> {
        if !self.can_add_track() {
            return None;
        }
        self.clips.insert(path.clone(), clip);
        let mut track = TrackState::new(name);
        track.clip_path = Some(path);
        let index = self.project.tracks.len();
        self.edit(Edit::AddTrack { index, track }, now);
        Some(index)
    }

    pub fn remove_track(&mut self, index: usize, now: f64) {
        if let Some(track) = self.project.tracks.get(index).cloned() {
            self.edit(Edit::RemoveTrack { index, track }, now);
        }
    }

    pub fn set_gain_db(&mut self, track: usize, db: f32, now: f64) {
        if let Some(old) = self.project.tracks.get(track).map(|t| t.gain_db) {
            let new = db.clamp(MIN_DB, MAX_DB);
            self.edit(Edit::Gain { track, old, new }, now);
        }
    }

    pub fn set_pan(&mut self, track: usize, pan: f32, now: f64) {
        if let Some(old) = self.project.tracks.get(track).map(|t| t.pan) {
            let new = pan.clamp(-1.0, 1.0);
            self.edit(Edit::Pan { track, old, new }, now);
        }
    }

    pub fn set_muted(&mut self, track: usize, muted: bool, now: f64) {
        if let Some(old) = self.project.tracks.get(track).map(|t| t.muted) {
            self.edit(
                Edit::Muted {
                    track,
                    old,
                    new: muted,
                },
                now,
            );
        }
    }

    pub fn set_tempo(&mut self, bpm: f64, now: f64) {
        let old = self.project.tempo_bpm;
        self.edit(
            Edit::Tempo {
                old,
                new: bpm.clamp(20.0, 999.0),
            },
            now,
        );
    }

    // ---- undo and redo ----

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn undo_label(&self) -> Option<&'static str> {
        self.history.undo_label()
    }

    pub fn redo_label(&self) -> Option<&'static str> {
        self.history.redo_label()
    }

    /// Undoes the newest edit. Returns what was undone, for example "volume change".
    pub fn undo(&mut self) -> Option<&'static str> {
        let edit = self.history.undo(&mut self.project)?;
        self.mirror_to_engine(&edit, true);
        Some(edit.describe())
    }

    /// Redoes the edit that was undone last.
    pub fn redo(&mut self) -> Option<&'static str> {
        let edit = self.history.redo(&mut self.project)?;
        self.mirror_to_engine(&edit, false);
        Some(edit.describe())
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
        (0..self.project.tracks.len())
            .filter_map(|i| self.clip(i))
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

    const RATE: u32 = 48_000;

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

    /// Adds a track named `name` that plays `seconds` of constant signal. Each call uses a
    /// distinct time so that edits are never merged by accident.
    fn add(session: &mut Session, name: &str, seconds: f64, now: f64) -> usize {
        session
            .add_clip_track(
                name,
                PathBuf::from(format!("{name}.wav")),
                clip(seconds, RATE),
                now,
            )
            .unwrap()
    }

    fn attached() -> (Session, AudioCore) {
        let (handle, core) = channel(f64::from(RATE));
        let mut session = Session::new();
        session.attach(handle, RATE);
        (session, core)
    }

    fn render(core: &mut AudioCore, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        core.process(&mut out);
        out
    }

    const CENTRE: f32 = std::f32::consts::FRAC_1_SQRT_2;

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
        add(&mut session, "Drums", 1.0, 0.0);
        session.set_gain_db(0, -3.0, 1.0);
        session.play();
        assert!(!session.is_attached());
        assert!(!session.is_playing());
        assert_eq!(session.track(0).gain_db, -3.0);
        assert!(session.clip(0).is_some());
    }

    #[test]
    fn edits_reach_the_engine() {
        let (mut session, mut core) = attached();
        add(&mut session, "Drums", 1.0, 0.0);
        session.set_gain_db(0, -6.0, 1.0);
        session.play();

        let out = render(&mut core, 64);
        let expected = 0.501_187 * CENTRE;
        assert!(
            out.iter().all(|s| (s - expected).abs() < 1e-3),
            "{:?}",
            &out[..4]
        );
        assert!(session.is_playing());
    }

    #[test]
    fn muting_silences_the_track() {
        let (mut session, mut core) = attached();
        add(&mut session, "T", 1.0, 0.0);
        session.set_muted(0, true, 1.0);
        session.play();
        assert!(render(&mut core, 32).iter().all(|s| *s == 0.0));
    }

    #[test]
    fn attaching_later_sends_the_whole_session() {
        let mut session = Session::new();
        add(&mut session, "A", 1.0, 0.0);
        add(&mut session, "B", 1.0, 1.0);
        session.set_muted(1, true, 2.0);
        session.set_tempo(90.0, 3.0);

        let (handle, mut core) = channel(f64::from(RATE));
        session.attach(handle, RATE);
        session.play();
        // Track A plays and track B is muted: one track's worth of level.
        let out = render(&mut core, 16);
        assert!(out.iter().all(|s| (s - CENTRE).abs() < 1e-3));
        assert_eq!(session.track_peaks(1), (0.0, 0.0));
    }

    #[test]
    fn attaching_at_a_new_sample_rate_converts_clips() {
        let mut session = Session::new();
        session.add_clip_track("T", PathBuf::from("t.wav"), clip(1.0, 44_100), 0.0);
        let (handle, _core) = channel(f64::from(RATE));
        session.attach(handle, RATE);
        let engine_clip = &session.clip(0).unwrap().engine_clip;
        assert_eq!(engine_clip.sample_rate(), RATE);
        assert!((engine_clip.len_frames() as i64 - 48_000).abs() <= 1);
    }

    #[test]
    fn seeking_moves_the_playhead() {
        let (mut session, mut core) = attached();
        add(&mut session, "T", 10.0, 0.0);
        session.seek_seconds(2.5);
        render(&mut core, 16);
        assert!((session.position_seconds() - 2.5).abs() < 0.01);
    }

    #[test]
    fn playback_stops_at_the_end_of_the_last_clip() {
        let (mut session, mut core) = attached();
        add(&mut session, "T", 0.01, 0.0); // 480 frames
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
        add(&mut session, "T", 42.0, 0.0);
        assert_eq!(session.timeline_seconds(), 42.0);
    }

    #[test]
    fn track_count_is_limited() {
        let mut session = Session::new();
        for i in 0..MAX_TRACKS {
            add(&mut session, &format!("T{i}"), 0.1, i as f64);
        }
        let extra = session.add_clip_track("x", PathBuf::from("x.wav"), clip(0.1, RATE), 99.0);
        assert!(extra.is_none());
        assert_eq!(session.track_count(), MAX_TRACKS);
    }

    #[test]
    fn attaching_a_full_session_does_not_lose_commands() {
        let mut session = Session::new();
        for i in 0..MAX_TRACKS {
            add(&mut session, &format!("T{i}"), 0.1, i as f64);
        }
        let (handle, mut core) = channel(f64::from(RATE));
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
        session.attach(handle, RATE);
        session.play();
        std::thread::sleep(Duration::from_millis(30));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let mut core = drainer.join().unwrap();
        let out = render(&mut core, 8);
        // 64 tracks at unity gain, centre pan.
        let expected = 64.0 * CENTRE;
        assert!((out[0] - expected).abs() < 0.01, "got {}", out[0]);
    }

    // ---- undo and redo ----

    #[test]
    fn undoing_a_fader_move_changes_what_you_hear() {
        let (mut session, mut core) = attached();
        add(&mut session, "T", 10.0, 0.0);
        session.set_gain_db(0, -6.0, 5.0);
        session.play();
        let quiet = render(&mut core, 8)[0];
        assert!((quiet - 0.501_187 * CENTRE).abs() < 1e-3);

        assert_eq!(session.undo(), Some("volume change"));
        let loud = render(&mut core, 8)[0];
        assert!((loud - CENTRE).abs() < 1e-3);
        assert_eq!(session.track(0).gain_db, 0.0);

        assert_eq!(session.redo(), Some("volume change"));
        assert!((render(&mut core, 8)[0] - quiet).abs() < 1e-3);
    }

    #[test]
    fn a_whole_fader_drag_undoes_in_one_step() {
        let (mut session, _core) = attached();
        add(&mut session, "T", 1.0, 0.0);
        session.undo(); // forget the add so only the drag is in the history
        add(&mut session, "T", 1.0, 100.0);
        for i in 1..=40 {
            session.set_gain_db(0, -(i as f32), 200.0 + f64::from(i) * 0.016);
        }
        assert_eq!(session.track(0).gain_db, -40.0);
        session.undo();
        assert_eq!(session.track(0).gain_db, 0.0);
        assert_eq!(session.undo_label(), Some("adding a track"));
    }

    #[test]
    fn undoing_an_added_track_removes_it_from_the_engine() {
        let (mut session, mut core) = attached();
        add(&mut session, "T", 10.0, 0.0);
        session.play();
        assert!(render(&mut core, 8)[0] > 0.5);

        assert_eq!(session.undo(), Some("adding a track"));
        assert_eq!(session.track_count(), 0);
        assert!(render(&mut core, 8).iter().all(|s| *s == 0.0));

        assert_eq!(session.redo(), Some("adding a track"));
        assert_eq!(session.track_count(), 1);
        assert!(render(&mut core, 8)[0] > 0.5);
    }

    #[test]
    fn undoing_a_removal_restores_the_track_in_place_with_its_settings() {
        let (mut session, mut core) = attached();
        add(&mut session, "A", 10.0, 0.0);
        add(&mut session, "B", 10.0, 1.0);
        session.set_gain_db(1, -6.0, 2.0);
        session.set_pan(1, 1.0, 3.0);
        session.remove_track(0, 4.0);
        session.play();
        render(&mut core, 8);
        assert_eq!(session.track_count(), 1);
        assert_eq!(session.track(0).name, "B");

        assert_eq!(session.undo(), Some("removing a track"));
        assert_eq!(session.track_count(), 2);
        assert_eq!(session.track(0).name, "A");
        assert_eq!(session.track(1).name, "B");
        render(&mut core, 8);
        // Track A is back and plays at full level; B kept its volume and its pan.
        let (a_left, _) = session.track_peaks(0);
        assert!((a_left - CENTRE).abs() < 1e-3);
        let (b_left, b_right) = session.track_peaks(1);
        assert!(b_left < 1e-3, "B is panned hard right");
        assert!((b_right - 0.501_187).abs() < 1e-3);
    }

    #[test]
    fn a_removed_track_comes_back_without_decoding_again() {
        let mut session = Session::new();
        add(&mut session, "A", 1.0, 0.0);
        session.remove_track(0, 1.0);
        assert!(session.clip(0).is_none());
        session.undo();
        assert!(session.clip(0).is_some());
    }

    #[test]
    fn a_new_edit_after_undo_clears_redo() {
        let mut session = Session::new();
        add(&mut session, "A", 1.0, 0.0);
        session.set_muted(0, true, 1.0);
        session.undo();
        assert!(session.can_redo());
        session.set_pan(0, 0.5, 2.0);
        assert!(!session.can_redo());
    }

    #[test]
    fn tempo_changes_can_be_undone() {
        let (mut session, _core) = attached();
        session.set_tempo(90.0, 0.0);
        assert_eq!(session.tempo_bpm(), 90.0);
        session.undo();
        assert_eq!(session.tempo_bpm(), 120.0);
        assert_eq!(session.undo(), None);
    }

    #[test]
    fn undo_works_without_an_engine() {
        let mut session = Session::new();
        add(&mut session, "A", 1.0, 0.0);
        session.set_gain_db(0, -9.0, 1.0);
        assert!(session.undo().is_some());
        assert_eq!(session.track(0).gain_db, 0.0);
    }

    #[test]
    fn undo_and_redo_report_nothing_when_there_is_nothing() {
        let mut session = Session::new();
        assert_eq!(session.undo(), None);
        assert_eq!(session.redo(), None);
        assert_eq!(session.undo_label(), None);
    }

    // ---- projects ----

    #[test]
    fn the_track_limits_of_the_project_and_the_engine_agree() {
        assert_eq!(rustonic_project::MAX_TRACKS, MAX_TRACKS);
    }

    #[test]
    fn a_fresh_session_is_clean_and_edits_make_it_dirty() {
        let mut session = Session::new();
        assert!(!session.is_dirty());
        add(&mut session, "A", 1.0, 0.0);
        assert!(session.is_dirty());
        session.mark_saved("Song");
        assert!(!session.is_dirty());
        assert_eq!(session.project_name(), "Song");
        session.set_muted(0, true, 1.0);
        assert!(session.is_dirty());
    }

    #[test]
    fn undoing_back_to_the_saved_state_is_clean_again() {
        let mut session = Session::new();
        add(&mut session, "A", 1.0, 0.0);
        session.mark_saved("Song");
        session.set_gain_db(0, -6.0, 5.0);
        assert!(session.is_dirty());
        session.undo();
        assert!(!session.is_dirty());
        session.redo();
        assert!(session.is_dirty());
    }

    #[test]
    fn loading_a_project_replaces_the_engine_contents() {
        let (mut session, mut core) = attached();
        add(&mut session, "Old", 10.0, 0.0);
        session.play();
        assert!(render(&mut core, 8)[0] > 0.5);

        // A new project with one muted track that has no audio loaded yet.
        let mut project = Project::new("Opened");
        project.tempo_bpm = 100.0;
        let mut track = TrackState::new("New");
        track.clip_path = Some(PathBuf::from("new.wav"));
        track.muted = true;
        project.tracks.push(track);
        session.load_project(project);

        assert_eq!(session.track_count(), 1);
        assert_eq!(session.track(0).name, "New");
        assert_eq!(session.tempo_bpm(), 100.0);
        assert!(!session.is_dirty());
        assert!(!session.can_undo(), "history belongs to the old project");
        assert!(!session.is_playing() || render(&mut core, 8).iter().all(|s| *s == 0.0));
        session.play();
        assert!(render(&mut core, 8).iter().all(|s| *s == 0.0));
        render(&mut core, 8);
        assert_eq!(session.engine_track_count(), 1);
    }

    #[test]
    fn clips_supplied_after_loading_start_playing() {
        let (mut session, mut core) = attached();
        let mut project = Project::new("Opened");
        let mut track = TrackState::new("T");
        track.clip_path = Some(PathBuf::from("t.wav"));
        project.tracks.push(track);
        session.load_project(project);

        assert!(session.clip_is_missing(0));
        session.play();
        assert!(render(&mut core, 8).iter().all(|s| *s == 0.0));

        session.provide_clip(PathBuf::from("t.wav"), clip(10.0, RATE));
        assert!(!session.clip_is_missing(0));
        assert!(render(&mut core, 8)[0] > 0.5);
        assert!(!session.is_dirty(), "loading audio is not an edit");
    }

    #[test]
    fn loading_a_project_releases_clips_it_does_not_use() {
        let mut session = Session::new();
        add(&mut session, "Keep", 1.0, 0.0);
        add(&mut session, "Drop", 1.0, 1.0);
        let mut next = Project::new("Next");
        let mut t = TrackState::new("Keep");
        t.clip_path = Some(PathBuf::from("Keep.wav"));
        next.tracks.push(t);
        session.load_project(next);
        assert!(
            session.clip(0).is_some(),
            "still in memory, no decoding needed"
        );
        assert_eq!(session.clips.len(), 1);
    }

    #[test]
    fn a_new_project_is_empty_and_clean() {
        let (mut session, mut core) = attached();
        add(&mut session, "A", 10.0, 0.0);
        session.new_project();
        render(&mut core, 8);
        assert_eq!(session.engine_track_count(), 0);
        assert_eq!(session.track_count(), 0);
        assert!(!session.is_dirty());
        session.play();
        assert!(render(&mut core, 8).iter().all(|s| *s == 0.0));
    }
}
