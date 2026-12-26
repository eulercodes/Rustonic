//! Project model, save format and undo/redo for Rustonic.
//!
//! Every user-visible change is an [`Edit`]. Edits know how to apply and revert themselves, and
//! [`History`] keeps the undo and redo stacks, merging the many small edits of a fader drag
//! into one step.

mod edit;
mod file;
mod history;
pub mod paths;

pub use edit::Edit;
pub use file::{ensure_extension, ProjectError, FILE_EXTENSION};
pub use history::{History, MERGE_WINDOW_SECONDS};

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Version of the on-disk project format. Bump it when the format changes incompatibly.
pub const FORMAT_VERSION: u32 = 1;

/// Most tracks a project can hold. Must equal the audio engine's limit (the app has a test
/// that checks this).
pub const MAX_TRACKS: usize = 64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackState {
    pub name: String,
    /// Volume in decibels. At or below -60 the track is silent.
    pub gain_db: f32,
    /// -1.0 is hard left, 0.0 is centre, 1.0 is hard right.
    pub pan: f32,
    pub muted: bool,
    /// The audio file this track plays, if any.
    #[serde(default)]
    pub clip_path: Option<PathBuf>,
}

impl TrackState {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            gain_db: 0.0,
            pan: 0.0,
            muted: false,
            clip_path: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format_version: u32,
    pub name: String,
    pub tempo_bpm: f64,
    pub tracks: Vec<TrackState>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            format_version: FORMAT_VERSION,
            name: name.into(),
            tempo_bpm: 120.0,
            tracks: Vec::new(),
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip() {
        let mut project = Project::new("Demo");
        let mut drums = TrackState::new("Drums");
        drums.clip_path = Some(PathBuf::from("audio/drums.wav"));
        drums.gain_db = -3.5;
        project.tracks.push(drums);
        let json = project.to_json().unwrap();
        assert_eq!(Project::from_json(&json).unwrap(), project);
    }

    #[test]
    fn tracks_without_a_clip_path_still_load() {
        let json = r#"{"format_version":1,"name":"x","tempo_bpm":120.0,
            "tracks":[{"name":"T","gain_db":0.0,"pan":0.0,"muted":false}]}"#;
        let project = Project::from_json(json).unwrap();
        assert_eq!(project.tracks[0].clip_path, None);
    }
}
