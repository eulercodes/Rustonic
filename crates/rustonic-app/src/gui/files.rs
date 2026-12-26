//! Project files in the window: new, open, save, the unsaved-changes dialog, the menus, and the
//! window title.

use super::app::{RustonicApp, MOD_KEY};
use super::style::{color, space};
use crate::theme;
use eframe::egui::{self, Key, Modifiers, RichText, Ui, ViewportCommand};
use rustonic_project::{ensure_extension, paths, Project, FILE_EXTENSION};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Something the user asked for that is carried out after the frame is drawn, because it may
/// open a file dialog and wait for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Todo {
    New,
    /// Open a project. `None` asks which one with a file dialog.
    Open(Option<PathBuf>),
    Save,
    SaveAs,
    AddFiles,
    Quit,
}

/// An action that waits for the user to decide what to do about unsaved changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pending {
    New,
    Open(Option<PathBuf>),
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Save,
    Discard,
    Cancel,
}

pub fn is_project_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(FILE_EXTENSION))
}

/// The window title: the project name, with `*` in front while there are unsaved changes.
pub fn window_title(name: &str, dirty: bool) -> String {
    let mark = if dirty { "*" } else { "" };
    format!("{mark}{name} - Rustonic")
}

/// What to tell the user when audio files could not be loaded after opening a project.
pub fn missing_message(names: &[String]) -> String {
    const SHOWN: usize = 4;
    let list = names
        .iter()
        .take(SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let more = names.len().saturating_sub(SHOWN);
    let tail = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    let what = if names.len() == 1 {
        "1 audio file could not be loaded".to_string()
    } else {
        format!("{} audio files could not be loaded", names.len())
    };
    format!(
        "{what}: {list}{tail}. The tracks are kept. Put the files back where the project expects \
         them and open the project again."
    )
}

/// A file dialog that closes faster than this was not used by a person.
const DIALOG_TOO_FAST: Duration = Duration::from_millis(250);

const NO_DIALOG_MESSAGE: &str = "The file dialog closed immediately. If you did not cancel it, \
    your system may not have a file dialog service (on Linux this is xdg-desktop-portal, which \
    comes with desktop environments). You can still open a project by passing its path on the \
    command line.";

/// True when a dialog that returned nothing probably never appeared, rather than being cancelled.
pub fn dialog_looks_unavailable(elapsed: Duration, picked_something: bool) -> bool {
    !picked_something && elapsed < DIALOG_TOO_FAST
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("the file")
        .to_string()
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("Untitled")
        .to_string()
}

impl RustonicApp {
    // ---------------------------------------------------------------- starting up

    /// Opens a project given on the command line (the first one) and adds any audio files as
    /// tracks.
    pub(super) fn open_startup_files(&mut self, ctx: &egui::Context, files: Vec<PathBuf>) {
        let (projects, audio): (Vec<_>, Vec<_>) =
            files.into_iter().partition(|f| is_project_file(f));
        if let Some(project) = projects.into_iter().next() {
            self.open_project(ctx, project);
        }
        for file in audio {
            self.request_load(ctx, file);
        }
    }

    // ---------------------------------------------------------------- input

    pub(super) fn handle_file_shortcuts(&mut self, ctx: &egui::Context) {
        // Shifted shortcuts are checked first so that Ctrl+Shift+S is not taken as Ctrl+S.
        let pressed = |ctx: &egui::Context, mods: Modifiers, key: Key| {
            ctx.input_mut(|i| i.consume_key(mods, key))
        };
        if pressed(ctx, Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            self.todo.push(Todo::SaveAs);
        } else if pressed(ctx, Modifiers::COMMAND, Key::S) {
            self.todo.push(Todo::Save);
        }
        if pressed(ctx, Modifiers::COMMAND, Key::N) {
            self.todo.push(Todo::New);
        }
        if pressed(ctx, Modifiers::COMMAND, Key::O) {
            self.todo.push(Todo::Open(None));
        }
        if pressed(ctx, Modifiers::COMMAND, Key::I) {
            self.todo.push(Todo::AddFiles);
        }
    }

    /// Stops the window from closing while there are unsaved changes, and asks first.
    pub(super) fn handle_close_request(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|i| i.viewport().close_requested());
        if requested && self.session.is_dirty() && !self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending = Some(Pending::Quit);
        }
    }

    // ---------------------------------------------------------------- menus

    pub(super) fn menu_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if menu_item(ui, "New project", Some("N"), true) {
                    self.todo.push(Todo::New);
                }
                if menu_item(ui, "Open project...", Some("O"), true) {
                    self.todo.push(Todo::Open(None));
                }
                ui.separator();
                if menu_item(ui, "Save", Some("S"), true) {
                    self.todo.push(Todo::Save);
                }
                if menu_item(ui, "Save as...", Some("Shift+S"), true) {
                    self.todo.push(Todo::SaveAs);
                }
                ui.separator();
                if menu_item(ui, "Add audio files...", Some("I"), true) {
                    self.todo.push(Todo::AddFiles);
                }
                if !cfg!(target_os = "macos") {
                    ui.separator();
                    if menu_item(ui, "Quit", None, true) {
                        self.todo.push(Todo::Quit);
                    }
                }
            });
            ui.menu_button("Edit", |ui| {
                let undo = match self.session.undo_label() {
                    Some(what) => format!("Undo {what}"),
                    None => "Undo".to_string(),
                };
                if menu_item(ui, &undo, Some("Z"), self.session.can_undo()) {
                    self.session.undo();
                }
                let redo = match self.session.redo_label() {
                    Some(what) => format!("Redo {what}"),
                    None => "Redo".to_string(),
                };
                if menu_item(ui, &redo, Some("Shift+Z"), self.session.can_redo()) {
                    self.session.redo();
                }
            });
        });
    }

    // ---------------------------------------------------------------- doing things

    pub(super) fn process_todos(&mut self, ctx: &egui::Context) {
        for todo in std::mem::take(&mut self.todo) {
            match todo {
                Todo::AddFiles => self.add_files_dialog(ctx),
                Todo::Save => {
                    self.save(false);
                }
                Todo::SaveAs => {
                    self.save(true);
                }
                Todo::New => self.guard(ctx, Pending::New),
                Todo::Open(path) => self.guard(ctx, Pending::Open(path)),
                Todo::Quit => self.guard(ctx, Pending::Quit),
            }
        }
    }

    /// Carries out `action`, first asking about unsaved changes if there are any.
    fn guard(&mut self, ctx: &egui::Context, action: Pending) {
        if self.session.is_dirty() {
            self.pending = Some(action);
        } else {
            self.perform(ctx, action);
        }
    }

    fn perform(&mut self, ctx: &egui::Context, action: Pending) {
        match action {
            Pending::New => {
                self.session.new_project();
                self.file = None;
                self.reset_loading_state();
                self.notice = None;
            }
            Pending::Open(Some(path)) => self.open_project(ctx, path),
            Pending::Open(None) => {
                let picked = self.run_dialog(|| {
                    rfd::FileDialog::new()
                        .set_title("Open project")
                        .add_filter("Rustonic project", &[FILE_EXTENSION])
                        .pick_file()
                });
                if let Some(path) = picked {
                    self.open_project(ctx, path);
                }
            }
            Pending::Quit => {
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    fn reset_loading_state(&mut self) {
        self.track_meters.clear();
        self.expected_clips.clear();
        self.missing.clear();
    }

    /// Runs a file dialog. If it returns nothing almost at once, tells the user why that may be.
    fn run_dialog<T>(&mut self, dialog: impl FnOnce() -> Option<T>) -> Option<T> {
        let started = Instant::now();
        let result = dialog();
        if dialog_looks_unavailable(started.elapsed(), result.is_some()) {
            self.notice = Some(NO_DIALOG_MESSAGE.to_string());
        }
        result
    }

    fn add_files_dialog(&mut self, ctx: &egui::Context) {
        let picked = self.run_dialog(|| {
            rfd::FileDialog::new()
                .set_title("Add audio files")
                .add_filter("Audio files", &["wav", "flac", "mp3", "ogg", "oga"])
                .pick_files()
        });
        for path in picked.unwrap_or_default() {
            self.request_load(ctx, path);
        }
    }

    pub(super) fn open_project(&mut self, ctx: &egui::Context, path: PathBuf) {
        let path = paths::absolutize(&path);
        let project = match Project::load_from_file(&path) {
            Ok(project) => project,
            Err(error) => {
                self.notice = Some(format!("Could not open {}. {error}", file_name(&path)));
                return;
            }
        };

        let mut wanted: Vec<PathBuf> = Vec::new();
        for track in &project.tracks {
            if let Some(clip) = &track.clip_path {
                if !wanted.contains(clip) {
                    wanted.push(clip.clone());
                }
            }
        }

        self.session.load_project(project);
        // The project is named after its file, even if the file was renamed since it was saved.
        self.session.mark_saved(&file_stem(&path));
        self.file = Some(path);
        self.reset_loading_state();
        self.notice = None;

        for clip in wanted {
            if !self.session.clip_loaded(&clip) {
                self.expected_clips.insert(clip.clone());
                self.request_load(ctx, clip);
            }
        }
    }

    /// Saves the project, asking where when it has no file yet or `save_as` is set. Returns
    /// whether the project was saved.
    pub(super) fn save(&mut self, save_as: bool) -> bool {
        let chosen = match (&self.file, save_as) {
            (Some(path), false) => Some(path.clone()),
            _ => {
                let name = self.session.project_name().to_string();
                let folder = self
                    .file
                    .as_deref()
                    .and_then(Path::parent)
                    .map(Path::to_path_buf);
                let picked = self.run_dialog(|| {
                    let mut dialog = rfd::FileDialog::new()
                        .set_title("Save project")
                        .add_filter("Rustonic project", &[FILE_EXTENSION])
                        .set_file_name(format!("{name}.{FILE_EXTENSION}"));
                    if let Some(folder) = folder {
                        dialog = dialog.set_directory(folder);
                    }
                    dialog.save_file()
                });
                picked.map(|p| ensure_extension(&p))
            }
        };
        let Some(path) = chosen else {
            return false;
        };

        let name = file_stem(&path);
        let mut project = self.session.project().clone();
        project.name = name.clone();
        match project.save_to_file(&path) {
            Ok(()) => {
                self.session.mark_saved(&name);
                self.file = Some(path);
                true
            }
            Err(error) => {
                self.notice = Some(format!("Could not save {}. {error}", file_name(&path)));
                false
            }
        }
    }

    /// The "save changes?" dialog, shown while an action waits on [`Self::pending`].
    pub(super) fn show_unsaved_dialog(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending.clone() else {
            return;
        };
        let name = self.session.project_name().to_string();
        let mut choice = None;

        let modal = egui::Modal::new(egui::Id::unique("unsaved_changes")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(
                RichText::new(format!("Save changes to \u{201c}{name}\u{201d}?"))
                    .size(17.0)
                    .color(color(theme::TEXT)),
            );
            ui.label(
                RichText::new("Your changes will be lost if you do not save them.")
                    .color(color(theme::TEXT_MUTED)),
            );
            ui.add_space(space::M);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    choice = Some(Choice::Save);
                }
                if ui.button("Don't save").clicked() {
                    choice = Some(Choice::Discard);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(Choice::Cancel);
                }
            });
        });
        if modal.should_close() && choice.is_none() {
            choice = Some(Choice::Cancel);
        }

        match choice {
            Some(Choice::Save) => {
                // If the save is cancelled or fails, the question stays open.
                if self.save(false) {
                    self.pending = None;
                    self.perform(ctx, action);
                }
            }
            Some(Choice::Discard) => {
                self.pending = None;
                self.perform(ctx, action);
            }
            Some(Choice::Cancel) => self.pending = None,
            None => {}
        }
    }

    pub(super) fn update_title(&mut self, ctx: &egui::Context) {
        let title = window_title(self.session.project_name(), self.session.is_dirty());
        if title != self.last_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }

    /// Once everything requested for an opened project has finished loading, tells the user
    /// about files that were missing.
    pub(super) fn report_missing_files(&mut self) {
        if self.loader.pending() == 0 && !self.missing.is_empty() {
            self.notice = Some(missing_message(&self.missing));
            self.missing.clear();
        }
    }
}

fn menu_item(ui: &mut Ui, label: &str, shortcut: Option<&str>, enabled: bool) -> bool {
    let mut button = egui::Button::new(label);
    if let Some(keys) = shortcut {
        button = button.shortcut_text(format!("{MOD_KEY}+{keys}"));
    }
    let clicked = ui.add_enabled(enabled, button).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_files_are_recognised_by_extension() {
        assert!(is_project_file(Path::new("a/song.rustonic")));
        assert!(is_project_file(Path::new("SONG.RUSTONIC")));
        assert!(!is_project_file(Path::new("song.wav")));
        assert!(!is_project_file(Path::new("rustonic")));
    }

    #[test]
    fn a_dialog_that_returns_instantly_is_reported_as_unavailable() {
        let fast = Duration::from_millis(20);
        let human = Duration::from_secs(3);
        assert!(dialog_looks_unavailable(fast, false));
        assert!(
            !dialog_looks_unavailable(human, false),
            "a person cancelled"
        );
        assert!(!dialog_looks_unavailable(fast, true), "a file was chosen");
    }

    #[test]
    fn the_title_shows_unsaved_changes() {
        assert_eq!(window_title("Song", false), "Song - Rustonic");
        assert_eq!(window_title("Song", true), "*Song - Rustonic");
    }

    #[test]
    fn missing_files_are_listed_without_flooding_the_message() {
        let one = missing_message(&["kick.wav".to_string()]);
        assert!(one.starts_with("1 audio file could not be loaded: kick.wav."));

        let many: Vec<String> = (1..=7).map(|i| format!("f{i}.wav")).collect();
        let text = missing_message(&many);
        assert!(text.starts_with(
            "7 audio files could not be loaded: f1.wav, f2.wav, f3.wav, f4.wav and 3 more."
        ));
        assert!(!text.contains("f5.wav"));
        assert!(text.contains("open the project again"));
    }
}
