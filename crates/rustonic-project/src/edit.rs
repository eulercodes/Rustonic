use crate::{Project, TrackState};

/// One user-visible change to a project.
///
/// Each variant stores both the old and the new value, so it can be applied and reverted
/// without looking anything else up.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Tempo { old: f64, new: f64 },
    Gain { track: usize, old: f32, new: f32 },
    Pan { track: usize, old: f32, new: f32 },
    Muted { track: usize, old: bool, new: bool },
    AddTrack { index: usize, track: TrackState },
    RemoveTrack { index: usize, track: TrackState },
}

impl Edit {
    /// Makes the change. Returns `false`, changing nothing, if it no longer fits the project
    /// (for example the track does not exist).
    pub fn apply(&self, project: &mut Project) -> bool {
        match self {
            Edit::Tempo { new, .. } => {
                project.tempo_bpm = *new;
                true
            }
            Edit::Gain { track, new, .. } => set(project, *track, |t| t.gain_db = *new),
            Edit::Pan { track, new, .. } => set(project, *track, |t| t.pan = *new),
            Edit::Muted { track, new, .. } => set(project, *track, |t| t.muted = *new),
            Edit::AddTrack { index, track } => insert(project, *index, track),
            Edit::RemoveTrack { index, .. } => remove(project, *index),
        }
    }

    /// Undoes the change. Returns `false`, changing nothing, if it no longer fits.
    pub fn revert(&self, project: &mut Project) -> bool {
        match self {
            Edit::Tempo { old, .. } => {
                project.tempo_bpm = *old;
                true
            }
            Edit::Gain { track, old, .. } => set(project, *track, |t| t.gain_db = *old),
            Edit::Pan { track, old, .. } => set(project, *track, |t| t.pan = *old),
            Edit::Muted { track, old, .. } => set(project, *track, |t| t.muted = *old),
            Edit::AddTrack { index, .. } => remove(project, *index),
            Edit::RemoveTrack { index, track } => insert(project, *index, track),
        }
    }

    /// A short description for menus and tooltips, such as "volume change".
    pub fn describe(&self) -> &'static str {
        match self {
            Edit::Tempo { .. } => "tempo change",
            Edit::Gain { .. } => "volume change",
            Edit::Pan { .. } => "pan change",
            Edit::Muted { new: true, .. } => "mute",
            Edit::Muted { new: false, .. } => "unmute",
            Edit::AddTrack { .. } => "adding a track",
            Edit::RemoveTrack { .. } => "removing a track",
        }
    }

    /// True for a value edit that ends where it started.
    pub fn is_noop(&self) -> bool {
        match self {
            Edit::Tempo { old, new } => old == new,
            Edit::Gain { old, new, .. } | Edit::Pan { old, new, .. } => old == new,
            Edit::Muted { old, new, .. } => old == new,
            Edit::AddTrack { .. } | Edit::RemoveTrack { .. } => false,
        }
    }

    /// Folds `next` into this edit if both change the same value of the same track. The result
    /// keeps this edit's `old` and takes `next`'s `new`. Returns `false` if they do not match.
    pub(crate) fn try_merge(&mut self, next: &Edit) -> bool {
        match (self, next) {
            (Edit::Tempo { new, .. }, Edit::Tempo { new: n, .. }) => {
                *new = *n;
                true
            }
            (
                Edit::Gain { track, new, .. },
                Edit::Gain {
                    track: t, new: n, ..
                },
            ) if track == t => {
                *new = *n;
                true
            }
            (
                Edit::Pan { track, new, .. },
                Edit::Pan {
                    track: t, new: n, ..
                },
            ) if track == t => {
                *new = *n;
                true
            }
            _ => false,
        }
    }
}

fn set(project: &mut Project, track: usize, change: impl FnOnce(&mut TrackState)) -> bool {
    match project.tracks.get_mut(track) {
        Some(t) => {
            change(t);
            true
        }
        None => false,
    }
}

fn insert(project: &mut Project, index: usize, track: &TrackState) -> bool {
    if index > project.tracks.len() {
        return false;
    }
    project.tracks.insert(index, track.clone());
    true
}

fn remove(project: &mut Project, index: usize) -> bool {
    if index >= project.tracks.len() {
        return false;
    }
    project.tracks.remove(index);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        let mut p = Project::new("t");
        p.tracks.push(TrackState::new("A"));
        p.tracks.push(TrackState::new("B"));
        p
    }

    #[test]
    fn value_edits_apply_and_revert() {
        let mut p = project();
        let edits = [
            Edit::Tempo {
                old: 120.0,
                new: 90.0,
            },
            Edit::Gain {
                track: 1,
                old: 0.0,
                new: -6.0,
            },
            Edit::Pan {
                track: 0,
                old: 0.0,
                new: 0.5,
            },
            Edit::Muted {
                track: 1,
                old: false,
                new: true,
            },
        ];
        let before = p.clone();
        for e in &edits {
            assert!(e.apply(&mut p));
        }
        assert_eq!(p.tempo_bpm, 90.0);
        assert_eq!(p.tracks[1].gain_db, -6.0);
        assert_eq!(p.tracks[0].pan, 0.5);
        assert!(p.tracks[1].muted);
        for e in edits.iter().rev() {
            assert!(e.revert(&mut p));
        }
        assert_eq!(p, before);
    }

    #[test]
    fn adding_and_removing_tracks_keep_their_position() {
        let mut p = project();
        let before = p.clone();
        let add = Edit::AddTrack {
            index: 1,
            track: TrackState::new("New"),
        };
        assert!(add.apply(&mut p));
        assert_eq!(p.tracks[1].name, "New");
        assert_eq!(p.tracks[2].name, "B");
        assert!(add.revert(&mut p));
        assert_eq!(p, before);

        let remove = Edit::RemoveTrack {
            index: 0,
            track: p.tracks[0].clone(),
        };
        assert!(remove.apply(&mut p));
        assert_eq!(p.tracks[0].name, "B");
        assert!(remove.revert(&mut p));
        assert_eq!(p, before);
    }

    #[test]
    fn edits_that_no_longer_fit_change_nothing() {
        let mut p = project();
        let before = p.clone();
        assert!(!Edit::Gain {
            track: 9,
            old: 0.0,
            new: 1.0
        }
        .apply(&mut p));
        assert!(!Edit::RemoveTrack {
            index: 9,
            track: TrackState::new("x")
        }
        .apply(&mut p));
        assert!(!Edit::AddTrack {
            index: 9,
            track: TrackState::new("x")
        }
        .apply(&mut p));
        assert_eq!(p, before);
    }

    #[test]
    fn merging_keeps_the_first_old_and_the_last_new() {
        let mut a = Edit::Gain {
            track: 0,
            old: 0.0,
            new: -1.0,
        };
        assert!(a.try_merge(&Edit::Gain {
            track: 0,
            old: -1.0,
            new: -4.0
        }));
        assert_eq!(
            a,
            Edit::Gain {
                track: 0,
                old: 0.0,
                new: -4.0
            }
        );
    }

    #[test]
    fn different_tracks_or_kinds_do_not_merge() {
        let mut a = Edit::Gain {
            track: 0,
            old: 0.0,
            new: -1.0,
        };
        assert!(!a.try_merge(&Edit::Gain {
            track: 1,
            old: 0.0,
            new: -1.0
        }));
        assert!(!a.try_merge(&Edit::Pan {
            track: 0,
            old: 0.0,
            new: 1.0
        }));
        let mut m = Edit::Muted {
            track: 0,
            old: false,
            new: true,
        };
        assert!(!m.try_merge(&Edit::Muted {
            track: 0,
            old: true,
            new: false
        }));
    }

    #[test]
    fn descriptions_read_well() {
        assert_eq!(
            Edit::Muted {
                track: 0,
                old: false,
                new: true
            }
            .describe(),
            "mute"
        );
        assert_eq!(
            Edit::Muted {
                track: 0,
                old: true,
                new: false
            }
            .describe(),
            "unmute"
        );
        assert_eq!(
            Edit::Gain {
                track: 0,
                old: 0.0,
                new: 1.0
            }
            .describe(),
            "volume change"
        );
    }
}
