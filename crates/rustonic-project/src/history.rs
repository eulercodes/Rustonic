use crate::Project;

/// An edit that can be applied and reverted. Every user-visible change goes through a command
/// so that undo and redo work everywhere.
pub trait Command {
    fn apply(&mut self, project: &mut Project);
    fn revert(&mut self, project: &mut Project);
}

/// Undo and redo stacks.
#[derive(Default)]
pub struct History {
    undo: Vec<Box<dyn Command>>,
    redo: Vec<Box<dyn Command>>,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn execute(&mut self, mut command: Box<dyn Command>, project: &mut Project) {
        command.apply(project);
        self.undo.push(command);
        self.redo.clear();
    }

    /// Returns `false` when there is nothing to undo.
    pub fn undo(&mut self, project: &mut Project) -> bool {
        match self.undo.pop() {
            Some(mut command) => {
                command.revert(project);
                self.redo.push(command);
                true
            }
            None => false,
        }
    }

    /// Returns `false` when there is nothing to redo.
    pub fn redo(&mut self, project: &mut Project) -> bool {
        match self.redo.pop() {
            Some(mut command) => {
                command.apply(project);
                self.undo.push(command);
                true
            }
            None => false,
        }
    }
}

/// Changes the project tempo.
pub struct SetTempo {
    new: f64,
    old: Option<f64>,
}

impl SetTempo {
    pub fn new(bpm: f64) -> Self {
        Self {
            new: bpm,
            old: None,
        }
    }
}

impl Command for SetTempo {
    fn apply(&mut self, project: &mut Project) {
        self.old = Some(project.tempo_bpm);
        project.tempo_bpm = self.new;
    }

    fn revert(&mut self, project: &mut Project) {
        if let Some(old) = self.old {
            project.tempo_bpm = old;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_tempo() {
        let mut project = Project::new("t");
        let mut history = History::new();
        history.execute(Box::new(SetTempo::new(140.0)), &mut project);
        assert_eq!(project.tempo_bpm, 140.0);
        assert!(history.undo(&mut project));
        assert_eq!(project.tempo_bpm, 120.0);
        assert!(history.redo(&mut project));
        assert_eq!(project.tempo_bpm, 140.0);
        assert!(!history.redo(&mut project));
    }

    #[test]
    fn new_edit_clears_redo() {
        let mut project = Project::new("t");
        let mut history = History::new();
        history.execute(Box::new(SetTempo::new(130.0)), &mut project);
        history.undo(&mut project);
        history.execute(Box::new(SetTempo::new(150.0)), &mut project);
        assert!(!history.redo(&mut project));
    }
}
