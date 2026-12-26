//! The bridge between the control thread and the audio thread.
//!
//! [`channel`] creates a pair:
//!
//! * [`EngineHandle`] stays on the control (UI) thread. It sends [`Command`]s and reads the
//!   playhead and meters.
//! * [`AudioCore`] moves into the audio callback. It applies commands and renders audio.
//!
//! Neither side ever waits for the other.

use crate::{AudioBuffer, Engine, EngineTrack};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

/// Most tracks the engine can hold. Space is reserved at start-up so that adding a track on the
/// audio thread never allocates.
pub const MAX_TRACKS: usize = 64;

const COMMAND_CAPACITY: usize = 256;
const GARBAGE_CAPACITY: usize = 64;

/// A change the control thread asks the audio thread to make.
#[derive(Debug)]
pub enum Command {
    Play,
    Pause,
    /// Stop and return to the start.
    Stop,
    /// Move the playhead, in samples.
    Seek(u64),
    SetTempo(f64),
    /// Adds an empty track at the end. Ignored when [`MAX_TRACKS`] is reached.
    AddTrack,
    /// Inserts an empty track at `index`, moving later tracks up. Ignored when the engine is
    /// full or `index` is past the end.
    InsertTrack {
        index: usize,
    },
    /// Removes the track at `index`, moving later tracks down. Its clip is handed back to the
    /// control thread to be freed there.
    RemoveTrack {
        index: usize,
    },
    SetTrackGain {
        track: usize,
        gain: f32,
    },
    SetTrackPan {
        track: usize,
        pan: f32,
    },
    SetTrackMuted {
        track: usize,
        muted: bool,
    },
    /// Sets or clears the clip a track plays. The clip must already be at the engine's sample rate.
    SetClip {
        track: usize,
        clip: Option<Arc<AudioBuffer>>,
    },
}

/// Values the audio thread publishes for the interface to read at any time.
#[derive(Debug)]
pub struct SharedState {
    position_samples: AtomicU64,
    peak_left: AtomicU32,
    peak_right: AtomicU32,
    playing: AtomicBool,
    track_count: AtomicUsize,
    /// Per-track peaks, left in the high 32 bits and right in the low 32 bits, as `f32` bits.
    track_peaks: Vec<AtomicU64>,
}

impl Default for SharedState {
    fn default() -> Self {
        Self {
            position_samples: AtomicU64::new(0),
            peak_left: AtomicU32::new(0),
            peak_right: AtomicU32::new(0),
            playing: AtomicBool::new(false),
            track_count: AtomicUsize::new(0),
            track_peaks: (0..MAX_TRACKS).map(|_| AtomicU64::new(0)).collect(),
        }
    }
}

impl SharedState {
    /// How many tracks the audio thread holds, as of the last block.
    pub fn track_count(&self) -> usize {
        self.track_count.load(Ordering::Relaxed)
    }

    /// Peak level (left, right) of track `index` in the last block. Zero for unknown tracks.
    pub fn track_peaks(&self, index: usize) -> (f32, f32) {
        match self.track_peaks.get(index) {
            Some(packed) => {
                let bits = packed.load(Ordering::Relaxed);
                (
                    f32::from_bits((bits >> 32) as u32),
                    f32::from_bits(bits as u32),
                )
            }
            None => (0.0, 0.0),
        }
    }

    pub fn position_samples(&self) -> u64 {
        self.position_samples.load(Ordering::Relaxed)
    }

    pub fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    /// Peak level (0.0 to 1.0 and above) of the last block, left and right.
    pub fn peaks(&self) -> (f32, f32) {
        (
            f32::from_bits(self.peak_left.load(Ordering::Relaxed)),
            f32::from_bits(self.peak_right.load(Ordering::Relaxed)),
        )
    }
}

/// Creates the control-side handle and the audio-side core for an engine at `sample_rate`.
pub fn channel(sample_rate: f64) -> (EngineHandle, AudioCore) {
    let (command_tx, command_rx) = rtrb::RingBuffer::new(COMMAND_CAPACITY);
    let (garbage_tx, garbage_rx) = rtrb::RingBuffer::new(GARBAGE_CAPACITY);
    let shared = Arc::new(SharedState::default());

    let handle = EngineHandle {
        commands: command_tx,
        garbage: garbage_rx,
        shared: Arc::clone(&shared),
    };
    let core = AudioCore {
        engine: Engine::new(sample_rate, MAX_TRACKS),
        commands: command_rx,
        garbage: garbage_tx,
        shared,
    };
    (handle, core)
}

/// Control-thread side.
pub struct EngineHandle {
    commands: rtrb::Producer<Command>,
    garbage: rtrb::Consumer<Arc<AudioBuffer>>,
    shared: Arc<SharedState>,
}

impl EngineHandle {
    /// Queues a command. Returns it back if the queue is full.
    pub fn send(&mut self, command: Command) -> Result<(), Command> {
        self.commands
            .push(command)
            .map_err(|rtrb::PushError::Full(command)| command)
    }

    /// Frees clips that the audio thread has finished with. Call this regularly (for example
    /// once per interface frame) so that memory is released here and not on the audio thread.
    pub fn collect_garbage(&mut self) -> usize {
        let mut freed = 0;
        while self.garbage.pop().is_ok() {
            freed += 1;
        }
        freed
    }

    pub fn shared(&self) -> &Arc<SharedState> {
        &self.shared
    }
}

/// Audio-thread side. Call [`AudioCore::process`] from the audio callback.
pub struct AudioCore {
    engine: Engine,
    commands: rtrb::Consumer<Command>,
    garbage: rtrb::Producer<Arc<AudioBuffer>>,
    shared: Arc<SharedState>,
}

impl AudioCore {
    /// Applies pending commands, then renders one block of interleaved stereo audio into `out`.
    ///
    /// Real-time safe: no allocation, locking or blocking.
    pub fn process(&mut self, out: &mut [f32]) {
        while let Ok(command) = self.commands.pop() {
            self.apply(command);
        }
        self.engine.render(out);
        self.publish(out);
    }

    fn apply(&mut self, command: Command) {
        match command {
            Command::Play => self.engine.transport.play(),
            Command::Pause => self.engine.transport.pause(),
            Command::Stop => self.engine.transport.stop(),
            Command::Seek(samples) => self.engine.transport.seek(samples),
            Command::SetTempo(bpm) => self.engine.transport.set_tempo_bpm(bpm),
            Command::AddTrack => {
                // Never grow the vector here: growing would allocate. Room for MAX_TRACKS was
                // reserved when the engine was created.
                if self.engine.tracks.len() < MAX_TRACKS {
                    self.engine.tracks.push(EngineTrack::default());
                }
            }
            Command::InsertTrack { index } => {
                let tracks = &mut self.engine.tracks;
                if tracks.len() < MAX_TRACKS && index <= tracks.len() {
                    tracks.insert(index, EngineTrack::default());
                }
            }
            Command::RemoveTrack { index } => {
                if index < self.engine.tracks.len() {
                    let removed = self.engine.tracks.remove(index);
                    if let Some(clip) = removed.clip {
                        // Freed on the control thread. See `SetClip` for the full-queue case.
                        let _ = self.garbage.push(clip);
                    }
                }
            }
            Command::SetTrackGain { track, gain } => {
                if let Some(t) = self.engine.tracks.get_mut(track) {
                    t.settings.gain = gain;
                }
            }
            Command::SetTrackPan { track, pan } => {
                if let Some(t) = self.engine.tracks.get_mut(track) {
                    t.settings.pan = pan;
                }
            }
            Command::SetTrackMuted { track, muted } => {
                if let Some(t) = self.engine.tracks.get_mut(track) {
                    t.settings.muted = muted;
                }
            }
            Command::SetClip { track, clip } => {
                if let Some(t) = self.engine.tracks.get_mut(track) {
                    let old = std::mem::replace(&mut t.clip, clip);
                    if let Some(old) = old {
                        // Send the old clip back so that it is freed on the control thread. If
                        // the return queue is full the clip is dropped here instead, which can
                        // free memory on the audio thread. The control thread should call
                        // `collect_garbage` often enough that this does not happen.
                        let _ = self.garbage.push(old);
                    }
                }
            }
        }
    }

    fn publish(&self, out: &[f32]) {
        let (mut left, mut right) = (0.0_f32, 0.0_f32);
        for frame in out.chunks_exact(2) {
            left = left.max(frame[0].abs());
            right = right.max(frame[1].abs());
        }
        self.shared
            .position_samples
            .store(self.engine.transport.position_samples(), Ordering::Relaxed);
        self.shared
            .playing
            .store(self.engine.transport.is_playing(), Ordering::Relaxed);
        self.shared
            .peak_left
            .store(left.to_bits(), Ordering::Relaxed);
        self.shared
            .peak_right
            .store(right.to_bits(), Ordering::Relaxed);
        self.shared
            .track_count
            .store(self.engine.tracks.len(), Ordering::Relaxed);
        for (track, slot) in self.engine.tracks.iter().zip(&self.shared.track_peaks) {
            let packed =
                (u64::from(track.peak.0.to_bits()) << 32) | u64::from(track.peak.1.to_bits());
            slot.store(packed, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(frames: usize) -> Arc<AudioBuffer> {
        Arc::new(AudioBuffer::from_interleaved_stereo(
            48_000,
            vec![1.0; frames * 2],
        ))
    }

    #[test]
    fn commands_reach_the_audio_thread_and_sound_comes_out() {
        let (mut handle, mut core) = channel(48_000.0);
        handle.send(Command::AddTrack).unwrap();
        handle
            .send(Command::SetClip {
                track: 0,
                clip: Some(clip(1_000)),
            })
            .unwrap();
        handle.send(Command::Play).unwrap();

        let mut out = vec![0.0_f32; 64];
        core.process(&mut out);

        assert!(out.iter().all(|s| *s > 0.5));
        assert!(handle.shared().is_playing());
        assert_eq!(handle.shared().position_samples(), 32);
        let (left, right) = handle.shared().peaks();
        assert!(left > 0.5 && right > 0.5);
    }

    #[test]
    fn the_track_count_is_published() {
        let (mut handle, mut core) = channel(48_000.0);
        for _ in 0..3 {
            handle.send(Command::AddTrack).unwrap();
        }
        handle.send(Command::RemoveTrack { index: 1 }).unwrap();
        core.process(&mut [0.0; 8]);
        assert_eq!(handle.shared().track_count(), 2);
    }

    #[test]
    fn each_track_reports_its_own_peak() {
        let (mut handle, mut core) = channel(48_000.0);
        for _ in 0..2 {
            handle.send(Command::AddTrack).unwrap();
        }
        handle
            .send(Command::SetClip {
                track: 0,
                clip: Some(clip(100)),
            })
            .unwrap();
        handle
            .send(Command::SetTrackGain {
                track: 0,
                gain: 0.5,
            })
            .unwrap();
        handle.send(Command::Play).unwrap();
        let mut out = vec![0.0_f32; 32];
        core.process(&mut out);

        let expected = 0.5 * std::f32::consts::FRAC_1_SQRT_2;
        let (left, right) = handle.shared().track_peaks(0);
        assert!((left - expected).abs() < 1e-5 && (right - expected).abs() < 1e-5);
        assert_eq!(handle.shared().track_peaks(1), (0.0, 0.0)); // no clip
        assert_eq!(handle.shared().track_peaks(999), (0.0, 0.0)); // unknown
    }

    #[test]
    fn stop_returns_to_the_start_and_goes_silent() {
        let (mut handle, mut core) = channel(48_000.0);
        handle.send(Command::AddTrack).unwrap();
        handle
            .send(Command::SetClip {
                track: 0,
                clip: Some(clip(1_000)),
            })
            .unwrap();
        handle.send(Command::Play).unwrap();
        let mut out = vec![0.0_f32; 64];
        core.process(&mut out);

        handle.send(Command::Stop).unwrap();
        core.process(&mut out);
        assert!(out.iter().all(|s| *s == 0.0));
        assert_eq!(handle.shared().position_samples(), 0);
        assert!(!handle.shared().is_playing());
    }

    #[test]
    fn replaced_clips_come_back_to_the_control_thread() {
        let (mut handle, mut core) = channel(48_000.0);
        handle.send(Command::AddTrack).unwrap();
        handle
            .send(Command::SetClip {
                track: 0,
                clip: Some(clip(10)),
            })
            .unwrap();
        handle
            .send(Command::SetClip {
                track: 0,
                clip: Some(clip(20)),
            })
            .unwrap();
        let mut out = vec![0.0_f32; 16];
        core.process(&mut out);
        assert_eq!(handle.collect_garbage(), 1);
    }

    #[test]
    fn removing_a_track_returns_its_clip_and_shifts_the_rest() {
        let (mut handle, mut core) = channel(48_000.0);
        for _ in 0..3 {
            handle.send(Command::AddTrack).unwrap();
        }
        // Only the third track has a clip.
        handle
            .send(Command::SetClip {
                track: 2,
                clip: Some(clip(100)),
            })
            .unwrap();
        handle.send(Command::Play).unwrap();
        let mut out = vec![0.0_f32; 16];
        core.process(&mut out);
        assert!(out[0] > 0.5);

        handle.send(Command::RemoveTrack { index: 0 }).unwrap();
        core.process(&mut out);
        assert_eq!(core.engine.tracks.len(), 2);
        // The clip moved from track 2 to track 1 and still plays.
        assert!(core.engine.tracks[1].clip.is_some());

        handle.send(Command::RemoveTrack { index: 1 }).unwrap();
        core.process(&mut out);
        assert_eq!(handle.collect_garbage(), 1);
        assert!(out.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn inserting_a_track_shifts_later_tracks_up() {
        let (mut handle, mut core) = channel(48_000.0);
        handle.send(Command::AddTrack).unwrap();
        handle
            .send(Command::SetClip {
                track: 0,
                clip: Some(clip(10)),
            })
            .unwrap();
        handle.send(Command::InsertTrack { index: 0 }).unwrap();
        let mut out = vec![0.0_f32; 8];
        core.process(&mut out);
        assert_eq!(core.engine.tracks.len(), 2);
        assert!(core.engine.tracks[0].clip.is_none());
        assert!(core.engine.tracks[1].clip.is_some());
    }

    #[test]
    fn bad_insert_and_remove_indexes_are_ignored() {
        let (mut handle, mut core) = channel(48_000.0);
        handle.send(Command::InsertTrack { index: 5 }).unwrap();
        handle.send(Command::RemoveTrack { index: 0 }).unwrap();
        let mut out = vec![0.0_f32; 8];
        core.process(&mut out);
        assert!(core.engine.tracks.is_empty());
    }

    #[test]
    fn mute_and_gain_apply() {
        let (mut handle, mut core) = channel(48_000.0);
        handle.send(Command::AddTrack).unwrap();
        handle
            .send(Command::SetClip {
                track: 0,
                clip: Some(clip(100)),
            })
            .unwrap();
        handle
            .send(Command::SetTrackMuted {
                track: 0,
                muted: true,
            })
            .unwrap();
        handle.send(Command::Play).unwrap();
        let mut out = vec![1.0_f32; 16];
        core.process(&mut out);
        assert!(out.iter().all(|s| *s == 0.0));

        handle
            .send(Command::SetTrackMuted {
                track: 0,
                muted: false,
            })
            .unwrap();
        handle
            .send(Command::SetTrackGain {
                track: 0,
                gain: 0.5,
            })
            .unwrap();
        core.process(&mut out);
        let expected = 0.5 * std::f32::consts::FRAC_1_SQRT_2;
        assert!(out.iter().all(|s| (s - expected).abs() < 1e-5));
    }

    #[test]
    fn tracks_stop_at_the_reserved_capacity() {
        let (mut handle, mut core) = channel(48_000.0);
        for _ in 0..(MAX_TRACKS + 5) {
            // The queue holds 256 commands, so this fits.
            handle.send(Command::AddTrack).unwrap();
        }
        let mut out = vec![0.0_f32; 8];
        core.process(&mut out);
        assert_eq!(core.engine.tracks.len(), MAX_TRACKS);
    }

    #[test]
    fn a_full_queue_hands_the_command_back() {
        let (mut handle, _core) = channel(48_000.0);
        for _ in 0..COMMAND_CAPACITY {
            handle.send(Command::Play).unwrap();
        }
        assert!(handle.send(Command::Play).is_err());
    }
}
