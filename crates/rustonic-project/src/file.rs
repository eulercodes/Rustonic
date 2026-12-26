//! Reading and writing project files.

use crate::paths::{normalize, relative_to, to_portable};
use crate::{Project, FORMAT_VERSION, MAX_TRACKS};
use std::fmt;
use std::io;
use std::path::Path;

/// The extension of project files, without the dot.
pub const FILE_EXTENSION: &str = "rustonic";

/// Project files larger than this are rejected. A real project is a few kilobytes.
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug)]
pub enum ProjectError {
    Io(io::Error),
    /// The file is not a valid project file.
    Invalid(String),
    /// The file was saved by a newer version of Rustonic.
    TooNew {
        found: u32,
        supported: u32,
    },
    TooManyTracks {
        found: usize,
        max: usize,
    },
    TooLarge,
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Invalid(why) => write!(f, "this is not a valid Rustonic project ({why})"),
            Self::TooNew { found, supported } => write!(
                f,
                "this project was saved by a newer version of Rustonic (file format {found}, \
                 this version reads up to {supported}). Update Rustonic to open it"
            ),
            Self::TooManyTracks { found, max } => write!(
                f,
                "this project has {found} tracks, but Rustonic supports up to {max}"
            ),
            Self::TooLarge => write!(f, "this file is too large to be a Rustonic project"),
        }
    }
}

impl std::error::Error for ProjectError {}

impl From<io::Error> for ProjectError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Adds `.rustonic` to a path chosen in a save dialog unless it already ends with it. An
/// existing different extension is kept as part of the name, so `song.v2` becomes
/// `song.v2.rustonic`.
pub fn ensure_extension(path: &Path) -> std::path::PathBuf {
    let has_it = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(FILE_EXTENSION));
    if has_it {
        return path.to_path_buf();
    }
    let mut text = path.as_os_str().to_owned();
    text.push(format!(".{FILE_EXTENSION}"));
    std::path::PathBuf::from(text)
}

impl Project {
    /// Saves the project to `path`.
    ///
    /// Audio paths are written relative to the project file when the audio is nearby, so that
    /// the folder can be moved or shared. The file is written under a temporary name and then
    /// renamed, so that a crash while saving cannot destroy the previous version.
    pub fn save_to_file(&self, path: &Path) -> Result<(), ProjectError> {
        let folder = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(crate::paths::absolutize);

        let mut portable = self.clone();
        portable.format_version = FORMAT_VERSION;
        for track in &mut portable.tracks {
            if let Some(clip) = &track.clip_path {
                let relative = folder.as_deref().and_then(|dir| relative_to(dir, clip));
                track.clip_path = Some(match relative {
                    Some(rel) => to_portable(&rel),
                    None => clip.clone(),
                });
            }
        }

        let json = portable
            .to_json()
            .map_err(|e| ProjectError::Invalid(e.to_string()))?;
        let temp = path.with_extension(format!("{FILE_EXTENSION}.tmp"));
        std::fs::write(&temp, json)?;
        if let Err(error) = std::fs::rename(&temp, path) {
            let _ = std::fs::remove_file(&temp);
            return Err(error.into());
        }
        Ok(())
    }

    /// Opens a project file. Relative audio paths are resolved against the file's folder, and
    /// values outside their valid range are brought back into range.
    pub fn load_from_file(path: &Path) -> Result<Project, ProjectError> {
        if std::fs::metadata(path)?.len() > MAX_FILE_BYTES {
            return Err(ProjectError::TooLarge);
        }
        let text = std::fs::read_to_string(path)?;
        let mut project =
            Project::from_json(&text).map_err(|e| ProjectError::Invalid(e.to_string()))?;

        if project.format_version > FORMAT_VERSION {
            return Err(ProjectError::TooNew {
                found: project.format_version,
                supported: FORMAT_VERSION,
            });
        }
        if project.tracks.len() > MAX_TRACKS {
            return Err(ProjectError::TooManyTracks {
                found: project.tracks.len(),
                max: MAX_TRACKS,
            });
        }

        let folder = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(crate::paths::absolutize)
            .unwrap_or_else(|| crate::paths::absolutize(Path::new(".")));
        for track in &mut project.tracks {
            if let Some(clip) = &track.clip_path {
                track.clip_path = Some(if clip.is_absolute() {
                    normalize(clip)
                } else {
                    normalize(&folder.join(clip))
                });
            }
            track.gain_db = clamp(track.gain_db, -60.0, 6.0);
            track.pan = clamp(track.pan, -1.0, 1.0);
        }
        project.tempo_bpm = f64::from(clamp(project.tempo_bpm as f32, 20.0, 999.0));
        project.format_version = FORMAT_VERSION;
        Ok(project)
    }
}

/// Clamps into range. NaN becomes zero, or the nearest bound if zero is out of range.
fn clamp(value: f32, low: f32, high: f32) -> f32 {
    if value.is_nan() {
        0.0_f32.clamp(low, high)
    } else {
        value.clamp(low, high)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TrackState;
    use std::path::PathBuf;

    fn sample(folder: &Path) -> Project {
        let mut project = Project::new("Song");
        project.tempo_bpm = 96.0;
        let mut drums = TrackState::new("Drums");
        drums.clip_path = Some(folder.join("audio").join("drums.wav"));
        drums.gain_db = -4.5;
        drums.pan = -0.25;
        let mut bass = TrackState::new("Bass");
        bass.muted = true;
        project.tracks = vec![drums, bass];
        project
    }

    #[test]
    fn save_dialog_names_get_the_project_extension() {
        assert_eq!(
            ensure_extension(Path::new("/x/song")),
            Path::new("/x/song.rustonic")
        );
        assert_eq!(
            ensure_extension(Path::new("/x/song.v2")),
            Path::new("/x/song.v2.rustonic")
        );
        assert_eq!(
            ensure_extension(Path::new("/x/song.rustonic")),
            Path::new("/x/song.rustonic")
        );
        assert_eq!(
            ensure_extension(Path::new("/x/SONG.RUSTONIC")),
            Path::new("/x/SONG.RUSTONIC")
        );
    }

    #[test]
    fn a_saved_project_loads_back_identically() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::paths::absolutize(dir.path());
        let project = sample(&root);
        let file = root.join("song.rustonic");
        project.save_to_file(&file).unwrap();

        let loaded = Project::load_from_file(&file).unwrap();
        assert_eq!(loaded, project);
    }

    #[cfg(unix)]
    #[test]
    fn audio_next_to_the_project_is_stored_relative_and_survives_a_move() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::paths::absolutize(dir.path());
        let first = root.join("first");
        std::fs::create_dir_all(&first).unwrap();
        let file = first.join("song.rustonic");
        sample(&first).save_to_file(&file).unwrap();

        // The text of the file contains the short path, not the machine-specific one.
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("\"audio/drums.wav\""), "{text}");
        assert!(!text.contains(root.to_str().unwrap()), "{text}");

        // Move the whole folder: the audio is found next to the project again.
        let second = root.join("second");
        std::fs::rename(&first, &second).unwrap();
        let loaded = Project::load_from_file(&second.join("song.rustonic")).unwrap();
        assert_eq!(
            loaded.tracks[0].clip_path,
            Some(second.join("audio").join("drums.wav"))
        );
    }

    #[test]
    fn saving_leaves_no_temporary_file_and_replaces_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song.rustonic");
        Project::new("One").save_to_file(&file).unwrap();
        Project::new("Two").save_to_file(&file).unwrap();
        assert_eq!(Project::load_from_file(&file).unwrap().name, "Two");
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["song.rustonic"]);
    }

    #[test]
    fn a_missing_file_is_an_io_error() {
        let result = Project::load_from_file(Path::new("/no/such/song.rustonic"));
        assert!(matches!(result, Err(ProjectError::Io(_))));
    }

    #[test]
    fn garbage_is_reported_as_not_a_project() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.rustonic");
        std::fs::write(&file, "hello").unwrap();
        let error = Project::load_from_file(&file).unwrap_err();
        assert!(matches!(error, ProjectError::Invalid(_)));
        assert!(error.to_string().contains("not a valid Rustonic project"));
    }

    #[test]
    fn a_project_from_a_newer_version_is_refused_with_advice() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.rustonic");
        std::fs::write(
            &file,
            r#"{"format_version":99,"name":"x","tempo_bpm":120.0,"tracks":[]}"#,
        )
        .unwrap();
        let error = Project::load_from_file(&file).unwrap_err();
        assert!(matches!(error, ProjectError::TooNew { found: 99, .. }));
        assert!(error.to_string().contains("Update Rustonic"));
    }

    #[test]
    fn too_many_tracks_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.rustonic");
        let mut project = Project::new("x");
        project.tracks = (0..=MAX_TRACKS)
            .map(|i| TrackState::new(format!("T{i}")))
            .collect();
        std::fs::write(&file, project.to_json().unwrap()).unwrap();
        assert!(matches!(
            Project::load_from_file(&file),
            Err(ProjectError::TooManyTracks { .. })
        ));
    }

    #[test]
    fn out_of_range_values_are_brought_back_into_range() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.rustonic");
        std::fs::write(
            &file,
            r#"{"format_version":1,"name":"x","tempo_bpm":5000.0,"tracks":[
                {"name":"T","gain_db":40.0,"pan":-7.0,"muted":false}]}"#,
        )
        .unwrap();
        let loaded = Project::load_from_file(&file).unwrap();
        assert_eq!(loaded.tempo_bpm, 999.0);
        assert_eq!(loaded.tracks[0].gain_db, 6.0);
        assert_eq!(loaded.tracks[0].pan, -1.0);
    }

    #[test]
    fn oversized_files_are_refused_without_reading_them() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("big.rustonic");
        let handle = std::fs::File::create(&file).unwrap();
        handle.set_len(MAX_FILE_BYTES + 1).unwrap();
        assert!(matches!(
            Project::load_from_file(&file),
            Err(ProjectError::TooLarge)
        ));
    }

    #[test]
    fn audio_far_from_the_project_keeps_its_absolute_path() {
        let dir = tempfile::tempdir().unwrap();
        let root = crate::paths::absolutize(dir.path());
        let mut project = Project::new("x");
        let mut t = TrackState::new("T");
        #[cfg(unix)]
        let far = PathBuf::from("/definitely/elsewhere/kick.wav");
        #[cfg(windows)]
        let far = PathBuf::from(r"Z:\definitely\elsewhere\kick.wav");
        t.clip_path = Some(far.clone());
        project.tracks.push(t);
        let file = root.join("x.rustonic");
        project.save_to_file(&file).unwrap();
        assert_eq!(
            Project::load_from_file(&file).unwrap().tracks[0].clip_path,
            Some(far)
        );
    }
}
