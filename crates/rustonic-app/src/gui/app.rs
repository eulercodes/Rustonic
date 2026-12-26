//! The main window: transport bar, timeline, mixer.

use super::files::{Pending, Todo};
use super::format;
use super::loader::{LoadResult, Loader};
use super::meter::Meter;
use super::session::{Session, MAX_DB, MIN_DB};
use super::style::{color, space, with_alpha, CONTROL_RADIUS, PANEL_RADIUS};
use super::waveform;
use super::widgets::{self, Icon};
use crate::theme;
use eframe::egui::{
    self, Align, Align2, CornerRadius, FontId, Frame, Id, Key, LayerId, Layout, Margin, Modifiers,
    Order, Panel, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use rustonic_audio::AudioOutput;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const HEADER_WIDTH: f32 = 168.0;
const LANE_HEIGHT: f32 = 76.0;
const RULER_HEIGHT: f32 = 26.0;
const STRIP_WIDTH: f32 = 112.0;
const FADER_HEIGHT: f32 = 122.0;
const MIXER_HEIGHT: f32 = 346.0;

/// The modifier key in shortcut text.
pub(super) const MOD_KEY: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

/// Developer feature: `RUSTONIC_SCREENSHOT=out.png` saves a picture of the window and exits.
/// `RUSTONIC_SCREENSHOT_SEEK=5.0` moves the playhead first, and `RUSTONIC_SCREENSHOT_PLAY=1`
/// starts playback before the picture is taken. Used to make README screenshots.
struct ScreenshotJob {
    path: PathBuf,
    seek: Option<f64>,
    play: bool,
    frame: u32,
    requested: bool,
    saved: Arc<AtomicBool>,
}

impl ScreenshotJob {
    fn from_env() -> Option<Self> {
        let path = std::env::var_os("RUSTONIC_SCREENSHOT")?;
        Some(Self {
            path: PathBuf::from(path),
            seek: std::env::var("RUSTONIC_SCREENSHOT_SEEK")
                .ok()
                .and_then(|s| s.parse().ok()),
            play: std::env::var_os("RUSTONIC_SCREENSHOT_PLAY").is_some(),
            frame: 0,
            requested: false,
            saved: Arc::new(AtomicBool::new(false)),
        })
    }
}

pub struct RustonicApp {
    pub(super) session: Session,
    pub(super) loader: Loader,
    output: Option<AudioOutput>,
    audio_error: Option<String>,
    pub(super) notice: Option<String>,
    master_meters: (Meter, Meter),
    pub(super) track_meters: Vec<(Meter, Meter)>,
    last_time: Option<f64>,
    screenshot: Option<ScreenshotJob>,
    /// The project file, once the project has been saved or opened.
    pub(super) file: Option<PathBuf>,
    /// Actions queued by menus and shortcuts, carried out after the frame is drawn.
    pub(super) todo: Vec<Todo>,
    /// An action waiting for the answer to "save changes?".
    pub(super) pending: Option<Pending>,
    pub(super) allow_close: bool,
    /// Audio files of the opened project that are still loading.
    pub(super) expected_clips: HashSet<PathBuf>,
    /// Names of project audio files that could not be loaded.
    pub(super) missing: Vec<String>,
    pub(super) last_title: String,
}

impl RustonicApp {
    pub fn new(cc: &eframe::CreationContext<'_>, files: Vec<PathBuf>) -> Self {
        super::style::apply(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);

        let mut app = Self {
            session: Session::new(),
            loader: Loader::new(),
            output: None,
            audio_error: None,
            notice: None,
            master_meters: (Meter::default(), Meter::default()),
            track_meters: Vec::new(),
            last_time: None,
            screenshot: ScreenshotJob::from_env(),
            file: None,
            todo: Vec::new(),
            pending: None,
            allow_close: false,
            expected_clips: HashSet::new(),
            missing: Vec::new(),
            last_title: String::new(),
        };
        app.start_audio();
        app.open_startup_files(&cc.egui_ctx, files);
        app
    }

    fn start_audio(&mut self) {
        self.session.detach();
        self.output = None;
        match AudioOutput::start() {
            Ok((output, handle)) => {
                self.session.attach(handle, output.sample_rate());
                self.output = Some(output);
                self.audio_error = None;
            }
            Err(error) => self.audio_error = Some(error.to_string()),
        }
    }

    pub(super) fn request_load(&mut self, ctx: &egui::Context, path: PathBuf) {
        // Paths are kept absolute so that a project can store them relative to its own file.
        let path = rustonic_project::paths::absolutize(&path);
        let ctx = ctx.clone();
        self.loader
            .request(path, self.session.sample_rate(), move || {
                ctx.request_repaint()
            });
    }

    fn collect_loaded(&mut self, now: f64) {
        for result in self.loader.poll() {
            match result {
                LoadResult::Loaded { path, clip } => {
                    if self.expected_clips.remove(&path) {
                        // Audio for a track of the opened project.
                        self.session.provide_clip(path, clip);
                        continue;
                    }
                    let name = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Track")
                        .to_string();
                    if self.session.add_clip_track(name, path, clip, now).is_none() {
                        self.notice = Some(
                            "Rustonic supports up to 64 tracks. This file was not added.".into(),
                        );
                    }
                }
                LoadResult::Failed { path, message } => {
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("the file")
                        .to_string();
                    if self.expected_clips.remove(&path) {
                        self.missing.push(name);
                    } else {
                        self.notice = Some(format!("Could not add {name}. {message}"));
                    }
                }
            }
        }
        self.report_missing_files();
    }

    fn handle_input(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        for path in dropped {
            if super::files::is_project_file(&path) {
                self.todo.push(Todo::Open(Some(path)));
            } else {
                self.request_load(ctx, path);
            }
        }
        self.handle_file_shortcuts(ctx);

        if !ctx.egui_wants_keyboard_input() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space)) {
                self.session.toggle_play();
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Home)) {
                self.session.stop();
            }
            // Redo first: Ctrl+Shift+Z must not be taken as a plain Ctrl+Z.
            let redo = ctx.input_mut(|i| {
                i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                    || i.consume_key(Modifiers::COMMAND, Key::Y)
            });
            if redo {
                self.session.redo();
            } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                self.session.undo();
            }
        }
    }

    fn update_meters(&mut self, dt: f32, now: f64) {
        while self.track_meters.len() < self.session.track_count() {
            self.track_meters.push((Meter::default(), Meter::default()));
        }
        let (left, right) = self.session.master_peaks();
        self.master_meters.0.update(left, dt, now);
        self.master_meters.1.update(right, dt, now);
        for (index, meters) in self.track_meters.iter_mut().enumerate() {
            let (left, right) = self.session.track_peaks(index);
            meters.0.update(left, dt, now);
            meters.1.update(right, dt, now);
        }
    }

    /// What to say about a track whose audio is not loaded: still loading, or not found.
    fn missing_state(&self, index: usize) -> Option<&'static str> {
        if !self.session.clip_is_missing(index) {
            return None;
        }
        Some(if self.loader.pending() > 0 {
            "Loading audio..."
        } else {
            "Audio file not found"
        })
    }

    fn meters_active(&self) -> bool {
        self.master_meters.0.is_active()
            || self.master_meters.1.is_active()
            || self
                .track_meters
                .iter()
                .any(|(l, r)| l.is_active() || r.is_active())
    }

    // ---------------------------------------------------------------- transport bar

    fn transport_bar(&mut self, ui: &mut Ui, now: f64) {
        ui.horizontal(|ui| {
            ui.add(
                egui::Image::new(egui::include_image!("../../../../assets/branding/mark.png"))
                    .fit_to_exact_size(Vec2::new(39.0, 26.0)),
            );
            ui.label(
                RichText::new("Rustonic")
                    .size(17.0)
                    .color(color(theme::TEXT)),
            );
            ui.add_space(space::L + space::S);

            if widgets::icon_button(ui, Icon::Stop, false, "Stop and return to start (Home)")
                .clicked()
            {
                self.session.stop();
            }
            let playing = self.session.is_playing();
            let (icon, label) = if playing {
                (Icon::Pause, "Pause (Space)")
            } else {
                (Icon::Play, "Play (Space)")
            };
            if widgets::icon_button(ui, icon, playing, label).clicked() {
                self.session.toggle_play();
            }
            ui.add_space(space::L);

            let position = self.session.position_seconds();
            readout(ui, "Time", &format::time(position), 84.0);
            readout(
                ui,
                "Bar",
                &format::bar_beat(position, self.session.tempo_bpm()),
                56.0,
            );

            let mut bpm = self.session.tempo_bpm();
            Frame::new()
                .fill(color(theme::BACKGROUND))
                .corner_radius(CornerRadius::same(CONTROL_RADIUS))
                .inner_margin(Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new("Tempo")
                                .size(11.0)
                                .color(color(theme::TEXT_MUTED)),
                        );
                        ui.style_mut().override_font_id = Some(FontId::monospace(18.0));
                        let response = ui.add(
                            egui::DragValue::new(&mut bpm)
                                .range(20.0..=999.0)
                                .speed(0.2)
                                .fixed_decimals(1)
                                .suffix(" BPM"),
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::SpinButton,
                                true,
                                "Tempo in beats per minute",
                            )
                        });
                        if response.changed() {
                            self.session.set_tempo(bpm, now);
                        }
                    });
                });

            ui.add_space(space::M);
            self.undo_redo_buttons(ui);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.audio_status(ui);
                ui.add_space(space::L);
                let clipping =
                    self.master_meters.0.is_clipping(now) || self.master_meters.1.is_clipping(now);
                widgets::clip_badge(ui, clipping);
                let (left, right) = &mut self.master_meters;
                widgets::meter_horizontal(ui, Vec2::new(150.0, 18.0), left, right, "Master level");
            });
        });
    }

    fn undo_redo_buttons(&mut self, ui: &mut Ui) {
        let undo_hint = match self.session.undo_label() {
            Some(what) => format!("Undo {what} ({MOD_KEY}+Z)"),
            None => "Nothing to undo".to_string(),
        };
        let undo = ui
            .add_enabled(self.session.can_undo(), egui::Button::new("Undo"))
            .on_hover_text(undo_hint.clone())
            .on_disabled_hover_text(undo_hint);
        if undo.clicked() {
            self.session.undo();
        }

        let redo_hint = match self.session.redo_label() {
            Some(what) => format!("Redo {what} ({MOD_KEY}+Shift+Z)"),
            None => "Nothing to redo".to_string(),
        };
        let redo = ui
            .add_enabled(self.session.can_redo(), egui::Button::new("Redo"))
            .on_hover_text(redo_hint.clone())
            .on_disabled_hover_text(redo_hint);
        if redo.clicked() {
            self.session.redo();
        }
    }

    fn audio_status(&mut self, ui: &mut Ui) {
        match &self.output {
            Some(output) => {
                ui.label(
                    RichText::new(format!(
                        "{}, {} Hz",
                        output.device_name(),
                        output.sample_rate()
                    ))
                    .size(12.0)
                    .color(color(theme::TEXT_MUTED)),
                );
            }
            None => {
                if ui
                    .button("Try again")
                    .on_hover_text("Look for a sound output device again")
                    .clicked()
                {
                    self.start_audio();
                }
                let reason = self.audio_error.clone().unwrap_or_default();
                ui.label(
                    RichText::new("No sound output")
                        .size(12.0)
                        .color(color(theme::WARNING)),
                )
                .on_hover_text(reason);
            }
        }
    }

    // ---------------------------------------------------------------- timeline

    fn timeline(&mut self, ui: &mut Ui, now: f64) {
        self.notice_bar(ui);

        if self.session.track_count() == 0 {
            self.empty_state(ui);
            return;
        }

        let timeline_seconds = self.session.timeline_seconds();
        let position = self.session.position_seconds();
        let width = ui.available_width();

        // Ruler.
        let (ruler_row, _) = ui.allocate_exact_size(Vec2::new(width, RULER_HEIGHT), Sense::hover());
        let ruler = Rect::from_min_max(
            Pos2::new(ruler_row.left() + HEADER_WIDTH + space::S, ruler_row.top()),
            ruler_row.right_bottom(),
        );
        let ruler_response =
            ui.interact(ruler, ui.scope_id().with("ruler"), Sense::click_and_drag());
        self.seek_from_pointer(&ruler_response, ruler, timeline_seconds);
        paint_ruler(ui, ruler, timeline_seconds, position);

        // Lanes.
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for index in 0..self.session.track_count() {
                    let (row, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), LANE_HEIGHT),
                        Sense::hover(),
                    );
                    let header = Rect::from_min_size(
                        row.min,
                        Vec2::new(HEADER_WIDTH, LANE_HEIGHT - space::XS),
                    );
                    let lane = Rect::from_min_max(
                        Pos2::new(row.left() + HEADER_WIDTH + space::S, row.top()),
                        Pos2::new(row.right(), row.bottom() - space::XS),
                    );
                    let response = ui.interact(
                        lane,
                        ui.make_persistent_id(("lane", index)),
                        Sense::click_and_drag(),
                    );
                    self.seek_from_pointer(&response, lane, timeline_seconds);
                    self.paint_header(ui, header, index);
                    self.paint_lane(ui, lane, index, timeline_seconds, position);
                }
            });
        let _ = now;
    }

    fn seek_from_pointer(&mut self, response: &egui::Response, rect: Rect, timeline_seconds: f64) {
        if response.clicked() || response.dragged() {
            if let Some(pointer) = response.interact_pointer_pos() {
                let fraction =
                    f64::from(((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0));
                self.session.seek_seconds(fraction * timeline_seconds);
            }
        }
    }

    fn paint_header(&self, ui: &Ui, header: Rect, index: usize) {
        let track = self.session.track(index);
        let painter = ui.painter_at(header);
        painter.rect_filled(
            header,
            CornerRadius::same(CONTROL_RADIUS),
            color(theme::SURFACE),
        );
        let left = header.left() + space::M;
        painter.text(
            Pos2::new(left, header.top() + space::M),
            Align2::LEFT_TOP,
            &track.name,
            FontId::proportional(13.0),
            color(theme::TEXT),
        );
        if let Some(clip) = self.session.clip(index) {
            painter.text(
                Pos2::new(left, header.top() + space::M + 20.0),
                Align2::LEFT_TOP,
                format!(
                    "{}  {}",
                    format::time(clip.duration_seconds),
                    clip.file_name
                ),
                FontId::monospace(10.0),
                color(theme::TEXT_MUTED),
            );
        }
        if self.session.clip(index).is_none() {
            if let Some(path) = &track.clip_path {
                painter.text(
                    Pos2::new(left, header.top() + space::M + 20.0),
                    Align2::LEFT_TOP,
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("audio"),
                    FontId::monospace(10.0),
                    color(theme::TEXT_MUTED),
                );
            }
            if let Some(state) = self.missing_state(index) {
                painter.text(
                    Pos2::new(left, header.top() + space::M + 38.0),
                    Align2::LEFT_TOP,
                    state,
                    FontId::proportional(11.0),
                    color(theme::WARNING),
                );
            }
        }
        if track.muted {
            painter.text(
                Pos2::new(left, header.bottom() - space::S),
                Align2::LEFT_BOTTOM,
                "Muted",
                FontId::proportional(11.0),
                color(theme::WARNING),
            );
        }
    }

    fn paint_lane(&self, ui: &Ui, lane: Rect, index: usize, timeline_seconds: f64, position: f64) {
        let track = self.session.track(index);
        let painter = ui.painter_at(lane);
        painter.rect_filled(
            lane,
            CornerRadius::same(CONTROL_RADIUS),
            color(theme::SURFACE),
        );

        let pixels_per_second = f64::from(lane.width()) / timeline_seconds;
        if let (Some(state), Some(path)) = (self.missing_state(index), &track.clip_path) {
            painter.text(
                Pos2::new(lane.left() + space::L, lane.center().y - 9.0),
                Align2::LEFT_CENTER,
                state,
                FontId::proportional(12.0),
                color(theme::WARNING),
            );
            painter.text(
                Pos2::new(lane.left() + space::L, lane.center().y + 9.0),
                Align2::LEFT_CENTER,
                path.display().to_string(),
                FontId::monospace(10.0),
                color(theme::TEXT_MUTED),
            );
        }
        if let Some(clip) = self.session.clip(index) {
            let clip_width = (clip.duration_seconds * pixels_per_second) as f32;
            let clip_rect = Rect::from_min_size(
                Pos2::new(lane.left(), lane.top() + 3.0),
                Vec2::new(clip_width.min(lane.width()), lane.height() - 6.0),
            );
            let (fill, ink) = if track.muted {
                (
                    with_alpha(theme::TEXT_MUTED, 18),
                    with_alpha(theme::TEXT_MUTED, 140),
                )
            } else {
                (with_alpha(theme::ACCENT, 28), color(theme::ACCENT))
            };
            painter.rect_filled(clip_rect, CornerRadius::same(CONTROL_RADIUS), fill);
            painter.rect_stroke(
                clip_rect,
                CornerRadius::same(CONTROL_RADIUS),
                Stroke::new(1.0, with_alpha(theme::ACCENT, 90)),
                StrokeKind::Inside,
            );

            let middle = clip_rect.center().y;
            let half = clip_rect.height() * 0.5 - 4.0;
            let columns = clip_rect.width().floor() as i32;
            for column in 0..columns {
                let x = clip_rect.left() + column as f32 + 0.5;
                let start = (f64::from(column) / pixels_per_second / clip.duration_seconds) as f32;
                let end =
                    (f64::from(column + 1) / pixels_per_second / clip.duration_seconds) as f32;
                if let Some((low, high)) = waveform::range(&clip.overview, start, end) {
                    let top = middle - high.clamp(-1.0, 1.0) * half;
                    let bottom = (middle - low.clamp(-1.0, 1.0) * half).max(top + 1.0);
                    painter.line_segment(
                        [Pos2::new(x, top), Pos2::new(x, bottom)],
                        Stroke::new(1.0, ink),
                    );
                }
            }
        }

        let x = lane.left() + (position * pixels_per_second) as f32;
        if x <= lane.right() {
            painter.line_segment(
                [Pos2::new(x, lane.top()), Pos2::new(x, lane.bottom())],
                Stroke::new(2.0, color(theme::ACCENT)),
            );
        }
    }

    fn notice_bar(&mut self, ui: &mut Ui) {
        let Some(message) = self.notice.clone() else {
            return;
        };
        let mut dismiss = false;
        Frame::new()
            .fill(color(theme::SURFACE))
            .stroke(Stroke::new(1.0, color(theme::DANGER)))
            .corner_radius(CornerRadius::same(CONTROL_RADIUS))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                // The message wraps to the width of the window, with Dismiss below it.
                ui.add(egui::Label::new(RichText::new(message).color(color(theme::TEXT))).wrap());
                if ui.button("Dismiss").clicked() {
                    dismiss = true;
                }
            });
        ui.add_space(space::S);
        if dismiss {
            self.notice = None;
        }
    }

    fn empty_state(&mut self, ui: &mut Ui) {
        let shortcut = format!("{MOD_KEY}+I");
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.28).max(space::L));
            ui.label(
                RichText::new("Drop audio files here")
                    .size(22.0)
                    .color(color(theme::TEXT)),
            );
            ui.label(
                RichText::new("WAV, FLAC, MP3 and Ogg Vorbis. Each file becomes a track.")
                    .color(color(theme::TEXT_MUTED)),
            );
            ui.add_space(space::M);
            if ui.button("Add audio files").clicked() {
                self.todo.push(Todo::AddFiles);
            }
            ui.label(
                RichText::new(format!("or press {shortcut}"))
                    .size(12.0)
                    .color(color(theme::TEXT_MUTED)),
            );
        });
    }

    // ---------------------------------------------------------------- mixer

    fn mixer(&mut self, ui: &mut Ui, now: f64) {
        ui.horizontal_top(|ui| {
            let master_width = 108.0;
            let strips_width = (ui.available_width() - master_width - space::L).max(120.0);
            egui::ScrollArea::horizontal()
                .id_salt("mixer_strips")
                .max_width(strips_width)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let mut to_remove = None;
                        for index in 0..self.session.track_count() {
                            if self.strip(ui, index, now) {
                                to_remove = Some(index);
                            }
                        }
                        if let Some(index) = to_remove {
                            self.session.remove_track(index, now);
                        }
                        ui.add_space(space::S);
                        ui.vertical(|ui| {
                            ui.add_space(space::S);
                            if ui.button("Add audio files").clicked() {
                                self.todo.push(Todo::AddFiles);
                            }
                        });
                    });
                });
            self.master_strip(ui, now);
        });
    }

    /// Draws one channel strip. Returns true if the user asked to remove the track.
    fn strip(&mut self, ui: &mut Ui, index: usize, now: f64) -> bool {
        let mut remove_requested = false;
        Frame::new()
            .fill(color(theme::SURFACE_RAISED))
            .stroke(Stroke::new(1.0, color(theme::BORDER)))
            .corner_radius(CornerRadius::same(PANEL_RADIUS))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(STRIP_WIDTH);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = space::XS + 2.0;

                    let (name, file) = (
                        self.session.track(index).name.clone(),
                        self.session.clip(index).map(|c| c.file_name.clone()),
                    );
                    ui.add(
                        egui::Label::new(RichText::new(&name).color(color(theme::TEXT))).truncate(),
                    );
                    let (label, label_color) = match (file, self.missing_state(index)) {
                        (Some(file), _) => (file, theme::TEXT_MUTED),
                        (None, Some(state)) => (state.to_string(), theme::WARNING),
                        (None, None) => ("Empty".to_string(), theme::TEXT_MUTED),
                    };
                    ui.add(
                        egui::Label::new(RichText::new(label).size(11.0).color(color(label_color)))
                            .truncate(),
                    );

                    // Fader and meter side by side.
                    let mut gain_db = self.session.track(index).gain_db;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width = FADER_HEIGHT;
                        let response = ui
                            .add(
                                egui::Slider::new(&mut gain_db, MIN_DB..=MAX_DB)
                                    .vertical()
                                    .show_value(false),
                            )
                            .on_hover_text(format!("{name} volume. Double-click to reset."));
                        if response.double_clicked() {
                            gain_db = 0.0;
                        }
                        if response.changed() || response.double_clicked() {
                            self.session.set_gain_db(index, gain_db, now);
                        }
                        ui.add_space(space::S);
                        let (left, right) = &mut self.track_meters[index];
                        widgets::meter_vertical(
                            ui,
                            Vec2::new(26.0, FADER_HEIGHT),
                            left,
                            right,
                            now,
                            &format!("{name} level"),
                        );
                    });
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(format::db(self.session.track(index).gain_db))
                                .monospace()
                                .size(12.0),
                        );
                    });

                    // Pan.
                    let mut pan = self.session.track(index).pan;
                    ui.spacing_mut().slider_width = STRIP_WIDTH - 8.0;
                    let response = ui
                        .add(
                            egui::Slider::new(&mut pan, -1.0..=1.0)
                                .show_value(false)
                                .trailing_fill(false),
                        )
                        .on_hover_text(format!("{name} pan. Double-click to centre."));
                    if response.double_clicked() {
                        pan = 0.0;
                    }
                    if response.changed() || response.double_clicked() {
                        self.session.set_pan(index, pan, now);
                    }
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Pan {}",
                                format::pan(self.session.track(index).pan)
                            ))
                            .monospace()
                            .size(12.0)
                            .color(color(theme::TEXT_MUTED)),
                        );
                    });

                    // Mute.
                    let mut muted = self.session.track(index).muted;
                    let label = if muted { "Muted" } else { "Mute" };
                    let response = ui.add_sized(
                        [STRIP_WIDTH, 26.0],
                        egui::Button::new(label).selected(muted),
                    );
                    if response.clicked() {
                        muted = !muted;
                        self.session.set_muted(index, muted, now);
                    }

                    let remove = ui
                        .add_sized(
                            [STRIP_WIDTH, 22.0],
                            egui::Button::new(
                                RichText::new("Remove")
                                    .size(11.0)
                                    .color(color(theme::TEXT_MUTED)),
                            ),
                        )
                        .on_hover_text(format!(
                            "Remove {name} from the project. You can undo this."
                        ));
                    if remove.clicked() {
                        remove_requested = true;
                    }
                });
            });
        remove_requested
    }

    fn master_strip(&mut self, ui: &mut Ui, now: f64) {
        Frame::new()
            .fill(color(theme::SURFACE_RAISED))
            .stroke(Stroke::new(1.0, color(theme::BORDER)))
            .corner_radius(CornerRadius::same(PANEL_RADIUS))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(88.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = space::S;
                    ui.label(RichText::new("Master").color(color(theme::TEXT)));
                    ui.label(
                        RichText::new("Output")
                            .size(11.0)
                            .color(color(theme::TEXT_MUTED)),
                    );
                    ui.vertical_centered(|ui| {
                        let (left, right) = &mut self.master_meters;
                        widgets::meter_vertical(
                            ui,
                            Vec2::new(40.0, FADER_HEIGHT + space::XS),
                            left,
                            right,
                            now,
                            "Master level",
                        );
                        let peak = self
                            .master_meters
                            .0
                            .level()
                            .max(self.master_meters.1.level());
                        ui.label(RichText::new(format::peak_db(peak)).monospace().size(12.0));
                    });
                });
            });
    }

    // ---------------------------------------------------------------- overlays and housekeeping

    fn drop_overlay(&self, ctx: &egui::Context) {
        if ctx.input(|i| i.raw.hovered_files.is_empty()) {
            return;
        }
        let painter = ctx.layer_painter(LayerId::new(
            Order::Foreground,
            Id::unique("rustonic_drop_overlay"),
        ));
        let screen = ctx.content_rect();
        painter.rect_filled(
            screen,
            CornerRadius::ZERO,
            with_alpha(theme::BACKGROUND, 215),
        );
        painter.rect_stroke(
            screen.shrink(space::L),
            CornerRadius::same(PANEL_RADIUS),
            Stroke::new(2.0, color(theme::ACCENT)),
            StrokeKind::Inside,
        );
        painter.text(
            screen.center(),
            Align2::CENTER_CENTER,
            "Drop to add as new tracks",
            FontId::proportional(24.0),
            color(theme::TEXT),
        );
    }

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.screenshot else {
            return;
        };
        job.frame += 1;
        let ready = job.frame > 30 && self.loader.pending() == 0;
        if ready && !job.requested {
            if let Some(seconds) = job.seek.take() {
                self.session.seek_seconds(seconds);
                if job.play {
                    self.session.play();
                }
                return;
            }
            job.requested = true;
            let path = job.path.clone();
            let saved = Arc::clone(&job.saved);
            ctx.request_screenshot(move |image| {
                let [width, height] = image.resolution();
                let result = image::save_buffer(
                    &path,
                    image.as_raw(),
                    width as u32,
                    height as u32,
                    image::ColorType::Rgba8,
                );
                match result {
                    Ok(()) => println!("Saved screenshot to {}", path.display()),
                    Err(error) => eprintln!("could not save the screenshot: {error}"),
                }
                saved.store(true, Ordering::SeqCst);
            });
        }
        if job.saved.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

impl eframe::App for RustonicApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let dt = self
            .last_time
            .map_or(0.016, |last| (now - last) as f32)
            .clamp(0.0, 0.1);
        self.last_time = Some(now);

        self.handle_close_request(&ctx);
        self.handle_input(&ctx);
        self.collect_loaded(now);
        self.session.poll();
        self.update_meters(dt, now);

        Panel::top("menu_bar")
            .frame(
                Frame::new()
                    .fill(color(theme::SURFACE))
                    .inner_margin(Margin::symmetric(8, 2)),
            )
            .show(ui, |ui| self.menu_bar(ui));

        Panel::top("transport")
            .frame(
                Frame::new()
                    .fill(color(theme::SURFACE))
                    .stroke(Stroke::new(1.0, color(theme::BORDER)))
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| self.transport_bar(ui, now));

        Panel::bottom("mixer")
            .resizable(false)
            .exact_size(MIXER_HEIGHT)
            .frame(
                Frame::new()
                    .fill(color(theme::SURFACE))
                    .stroke(Stroke::new(1.0, color(theme::BORDER)))
                    .inner_margin(Margin::same(12)),
            )
            .show(ui, |ui| self.mixer(ui, now));

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(color(theme::BACKGROUND))
                    .inner_margin(Margin::same(16)),
            )
            .show(ui, |ui| self.timeline(ui, now));

        self.drop_overlay(&ctx);
        self.show_unsaved_dialog(&ctx);
        self.process_todos(&ctx);
        self.update_title(&ctx);
        self.screenshot_step(&ctx);

        if self.session.is_playing() || self.meters_active() || self.loader.pending() > 0 {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}

fn readout(ui: &mut Ui, caption: &str, value: &str, width: f32) {
    Frame::new()
        .fill(color(theme::BACKGROUND))
        .corner_radius(CornerRadius::same(CONTROL_RADIUS))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.set_min_width(width);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(
                    RichText::new(caption)
                        .size(11.0)
                        .color(color(theme::TEXT_MUTED)),
                );
                ui.label(
                    RichText::new(value)
                        .monospace()
                        .size(18.0)
                        .color(color(theme::TEXT)),
                );
            });
        });
}

fn paint_ruler(ui: &Ui, ruler: Rect, timeline_seconds: f64, position: f64) {
    let painter = ui.painter_at(ruler.expand2(Vec2::new(0.0, 0.0)));
    painter.rect_filled(
        ruler,
        CornerRadius::same(CONTROL_RADIUS),
        color(theme::SURFACE),
    );

    let pixels_per_second = f64::from(ruler.width()) / timeline_seconds;
    let step = format::ruler_step(pixels_per_second, 84.0);
    let mut t = 0.0;
    while t <= timeline_seconds {
        let x = ruler.left() + (t * pixels_per_second) as f32;
        painter.line_segment(
            [
                Pos2::new(x, ruler.bottom() - 8.0),
                Pos2::new(x, ruler.bottom()),
            ],
            Stroke::new(1.0, color(theme::TEXT_MUTED)),
        );
        painter.text(
            Pos2::new(x + 4.0, ruler.center().y - 2.0),
            Align2::LEFT_CENTER,
            format::time(t),
            FontId::monospace(10.0),
            color(theme::TEXT_MUTED),
        );
        t += step;
    }

    // Playhead marker.
    let x = ruler.left() + (position * pixels_per_second) as f32;
    if x <= ruler.right() {
        painter.line_segment(
            [Pos2::new(x, ruler.top()), Pos2::new(x, ruler.bottom())],
            Stroke::new(2.0, color(theme::ACCENT)),
        );
    }
}
