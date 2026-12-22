use crate::{Edit, Project};

/// Edits to the same value that come this close together are one undo step. This is what makes
/// a fader drag a single step instead of hundreds.
pub const MERGE_WINDOW_SECONDS: f64 = 0.6;

/// Undo and redo stacks.
#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    last_edit_time: f64,
    /// True while the newest undo entry may still absorb the next edit.
    can_merge: bool,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records an edit that has already been applied to the project. `now` is a clock in
    /// seconds, used to decide whether to merge with the previous edit.
    pub fn record(&mut self, edit: Edit, now: f64) {
        if edit.is_noop() {
            return;
        }
        self.redo.clear();

        let recent = now - self.last_edit_time <= MERGE_WINDOW_SECONDS;
        if self.can_merge && recent {
            if let Some(top) = self.undo.last_mut() {
                if top.try_merge(&edit) {
                    self.last_edit_time = now;
                    // A drag that ended where it began leaves nothing to undo.
                    if top.is_noop() {
                        self.undo.pop();
                        self.can_merge = false;
                    }
                    return;
                }
            }
        }
        self.undo.push(edit);
        self.last_edit_time = now;
        self.can_merge = true;
    }

    /// Reverts the newest edit and returns it, so the caller can bring other systems (such as
    /// the audio engine) in line. `None` when there is nothing to undo.
    pub fn undo(&mut self, project: &mut Project) -> Option<Edit> {
        let edit = self.undo.pop()?;
        edit.revert(project);
        self.redo.push(edit.clone());
        self.can_merge = false;
        Some(edit)
    }

    /// Applies the most recently undone edit again and returns it.
    pub fn redo(&mut self, project: &mut Project) -> Option<Edit> {
        let edit = self.redo.pop()?;
        edit.apply(project);
        self.undo.push(edit.clone());
        self.can_merge = false;
        Some(edit)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// What undo would undo, for example "volume change".
    pub fn undo_label(&self) -> Option<&'static str> {
        self.undo.last().map(Edit::describe)
    }

    pub fn redo_label(&self) -> Option<&'static str> {
        self.redo.last().map(Edit::describe)
    }

    /// Forgets all history, for example after opening another project.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.can_merge = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TrackState;

    fn setup() -> (Project, History) {
        let mut project = Project::new("t");
        project.tracks.push(TrackState::new("A"));
        (project, History::new())
    }

    fn gain(project: &mut Project, history: &mut History, new: f32, now: f64) {
        let edit = Edit::Gain {
            track: 0,
            old: project.tracks[0].gain_db,
            new,
        };
        edit.apply(project);
        history.record(edit, now);
    }

    #[test]
    fn undo_and_redo_walk_through_edits() {
        let (mut p, mut h) = setup();
        gain(&mut p, &mut h, -3.0, 0.0);
        gain(&mut p, &mut h, -9.0, 5.0); // far apart: separate steps
        assert_eq!(p.tracks[0].gain_db, -9.0);

        assert!(h.undo(&mut p).is_some());
        assert_eq!(p.tracks[0].gain_db, -3.0);
        assert!(h.undo(&mut p).is_some());
        assert_eq!(p.tracks[0].gain_db, 0.0);
        assert!(h.undo(&mut p).is_none());

        assert!(h.redo(&mut p).is_some());
        assert_eq!(p.tracks[0].gain_db, -3.0);
        assert!(h.redo(&mut p).is_some());
        assert_eq!(p.tracks[0].gain_db, -9.0);
        assert!(h.redo(&mut p).is_none());
    }

    #[test]
    fn a_drag_is_a_single_undo_step() {
        let (mut p, mut h) = setup();
        for i in 1..=50 {
            gain(&mut p, &mut h, -(i as f32), f64::from(i) * 0.016);
        }
        assert_eq!(p.tracks[0].gain_db, -50.0);
        h.undo(&mut p);
        assert_eq!(p.tracks[0].gain_db, 0.0);
        assert!(!h.can_undo());
    }

    #[test]
    fn a_pause_starts_a_new_step() {
        let (mut p, mut h) = setup();
        gain(&mut p, &mut h, -3.0, 0.0);
        gain(&mut p, &mut h, -6.0, 0.3); // within the window: merged
        gain(&mut p, &mut h, -9.0, 2.0); // after a pause: new step
        h.undo(&mut p);
        assert_eq!(p.tracks[0].gain_db, -6.0);
        h.undo(&mut p);
        assert_eq!(p.tracks[0].gain_db, 0.0);
    }

    #[test]
    fn editing_after_an_undo_does_not_merge_into_older_history() {
        let (mut p, mut h) = setup();
        gain(&mut p, &mut h, -3.0, 0.0);
        gain(&mut p, &mut h, -6.0, 10.0);
        h.undo(&mut p); // back to -3
        gain(&mut p, &mut h, -12.0, 10.1); // right after the undo
        h.undo(&mut p);
        assert_eq!(p.tracks[0].gain_db, -3.0);
    }

    #[test]
    fn a_new_edit_clears_redo() {
        let (mut p, mut h) = setup();
        gain(&mut p, &mut h, -3.0, 0.0);
        h.undo(&mut p);
        assert!(h.can_redo());
        gain(&mut p, &mut h, -6.0, 5.0);
        assert!(!h.can_redo());
    }

    #[test]
    fn a_drag_that_returns_to_the_start_leaves_nothing_to_undo() {
        let (mut p, mut h) = setup();
        gain(&mut p, &mut h, -10.0, 0.0);
        gain(&mut p, &mut h, 0.0, 0.1);
        assert!(!h.can_undo());
    }

    #[test]
    fn edits_that_change_nothing_are_not_recorded() {
        let (mut p, mut h) = setup();
        gain(&mut p, &mut h, 0.0, 0.0);
        assert!(!h.can_undo());
    }

    #[test]
    fn mute_toggles_are_separate_steps() {
        let (mut p, mut h) = setup();
        for (old, new, t) in [(false, true, 0.0), (true, false, 0.1)] {
            let e = Edit::Muted { track: 0, old, new };
            e.apply(&mut p);
            h.record(e, t);
        }
        h.undo(&mut p);
        assert!(p.tracks[0].muted);
        h.undo(&mut p);
        assert!(!p.tracks[0].muted);
    }

    #[test]
    fn labels_describe_the_next_step() {
        let (mut p, mut h) = setup();
        assert_eq!(h.undo_label(), None);
        gain(&mut p, &mut h, -3.0, 0.0);
        assert_eq!(h.undo_label(), Some("volume change"));
        h.undo(&mut p);
        assert_eq!(h.redo_label(), Some("volume change"));
    }

    #[test]
    fn clear_forgets_everything() {
        let (mut p, mut h) = setup();
        gain(&mut p, &mut h, -3.0, 0.0);
        h.undo(&mut p);
        h.clear();
        assert!(!h.can_undo() && !h.can_redo());
    }
}
