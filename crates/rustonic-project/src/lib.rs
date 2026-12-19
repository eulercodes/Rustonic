//! Project model, save format and undo/redo for Rustonic.

mod history;

pub use history::{Command, History, SetTempo};

use serde::{Deserialize, Serialize};

/// Version of the on-disk project format. Bump it when the format changes incompatibly.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackState {
    pub name: String,
    pub gain: f32,
    pub pan: f32,
    pub muted: bool,
}

impl TrackState {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            gain: 1.0,
            pan: 0.0,
            muted: false,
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
        project.tracks.push(TrackState::new("Drums"));
        let json = project.to_json().unwrap();
        assert_eq!(Project::from_json(&json).unwrap(), project);
    }
}
