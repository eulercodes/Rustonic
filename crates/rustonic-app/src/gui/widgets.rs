//! Custom controls: transport icons and level meters.

use super::meter::{level_to_fraction, Meter};
use super::style::{color, CONTROL_RADIUS};
use crate::theme;
use eframe::egui::{
    self, Align2, CornerRadius, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Stop,
}

/// A square transport button whose icon is drawn as a shape, so it looks the same everywhere.
/// `active` fills it with the accent colour (for example while playing).
pub fn icon_button(ui: &mut Ui, icon: Icon, active: bool, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));

    if ui.is_rect_visible(rect) {
        let visuals = *ui.style().interact(&response);
        let radius = CornerRadius::same(CONTROL_RADIUS);
        let fill = if active {
            color(theme::ACCENT)
        } else {
            visuals.bg_fill
        };
        let painter = ui.painter();
        painter.rect_filled(rect, radius, fill);
        painter.rect_stroke(rect, radius, visuals.bg_stroke, StrokeKind::Inside);
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(2.0),
                radius,
                Stroke::new(2.0, color(theme::ACCENT)),
                StrokeKind::Outside,
            );
        }

        let ink = if active {
            color(theme::BACKGROUND)
        } else {
            color(theme::TEXT)
        };
        let c = rect.center();
        match icon {
            Icon::Play => {
                painter.add(Shape::convex_polygon(
                    vec![
                        Pos2::new(c.x - 5.0, c.y - 9.0),
                        Pos2::new(c.x - 5.0, c.y + 9.0),
                        Pos2::new(c.x + 9.0, c.y),
                    ],
                    ink,
                    Stroke::NONE,
                ));
            }
            Icon::Pause => {
                for dx in [-5.0, 2.0] {
                    painter.rect_filled(
                        Rect::from_min_size(Pos2::new(c.x + dx, c.y - 8.0), Vec2::new(4.0, 16.0)),
                        CornerRadius::same(1),
                        ink,
                    );
                }
            }
            Icon::Stop => {
                painter.rect_filled(
                    Rect::from_center_size(c, Vec2::splat(14.0)),
                    CornerRadius::same(2),
                    ink,
                );
            }
        }
    }
    response.on_hover_text(label)
}

/// Fills `rect` up to `fraction` (0 to 1) along its long side, in zones: normal, loud, and
/// near clipping. Zone boundaries sit at -18 dB and -6 dB on a -60..0 dB scale.
fn paint_bar(ui: &Ui, rect: Rect, fraction: f32, vertical: bool) {
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(2), color(theme::BACKGROUND));

    const LOUD: f32 = 0.7; // -18 dB
    const HOT: f32 = 0.9; // -6 dB
    let zones = [
        (0.0, LOUD, color(theme::SUCCESS)),
        (LOUD, HOT, color(theme::WARNING)),
        (HOT, 1.0, color(theme::DANGER)),
    ];
    for (from, to, zone_color) in zones {
        let top = to.min(fraction);
        if top <= from {
            continue;
        }
        let part = if vertical {
            Rect::from_min_max(
                Pos2::new(rect.left(), rect.bottom() - rect.height() * top),
                Pos2::new(rect.right(), rect.bottom() - rect.height() * from),
            )
        } else {
            Rect::from_min_max(
                Pos2::new(rect.left() + rect.width() * from, rect.top()),
                Pos2::new(rect.left() + rect.width() * top, rect.bottom()),
            )
        };
        painter.rect_filled(part, CornerRadius::ZERO, zone_color);
    }
}

/// Ticks at -6, -12, -24 and -48 dB.
fn paint_ticks(ui: &Ui, rect: Rect, vertical: bool) {
    for db in [-6.0_f32, -12.0, -24.0, -48.0] {
        let f = (db + 60.0) / 60.0;
        let (a, b) = if vertical {
            let y = rect.bottom() - rect.height() * f;
            (Pos2::new(rect.left(), y), Pos2::new(rect.right(), y))
        } else {
            let x = rect.left() + rect.width() * f;
            (Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom()))
        };
        ui.painter()
            .line_segment([a, b], Stroke::new(1.0, color(theme::BACKGROUND)));
    }
}

/// A stereo level meter drawn as two vertical bars. Clicking it clears the clip indicator.
pub fn meter_vertical(
    ui: &mut Ui,
    size: Vec2,
    left: &mut Meter,
    right: &mut Meter,
    now: f64,
    label: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::ProgressIndicator, true, label));
    if response.clicked() {
        left.reset_clip();
        right.reset_clip();
    }
    if ui.is_rect_visible(rect) {
        let gap = 2.0;
        let bar_width = (rect.width() - gap) / 2.0;
        let left_rect = Rect::from_min_size(rect.min, Vec2::new(bar_width, rect.height()));
        let right_rect = Rect::from_min_size(
            Pos2::new(rect.min.x + bar_width + gap, rect.min.y),
            Vec2::new(bar_width, rect.height()),
        );
        paint_bar(ui, left_rect, level_to_fraction(left.level()), true);
        paint_bar(ui, right_rect, level_to_fraction(right.level()), true);
        paint_ticks(ui, rect, true);

        if left.is_clipping(now) || right.is_clipping(now) {
            ui.painter().text(
                Pos2::new(rect.center().x, rect.top() - 7.0),
                Align2::CENTER_CENTER,
                "CLIP",
                FontId::monospace(9.0),
                color(theme::DANGER),
            );
        }
    }
    response.on_hover_text("Peak level. Click to clear the clip indicator.")
}

/// A stereo level meter drawn as two thin horizontal bars.
pub fn meter_horizontal(
    ui: &mut Ui,
    size: Vec2,
    left: &mut Meter,
    right: &mut Meter,
    label: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::ProgressIndicator, true, label));
    if response.clicked() {
        left.reset_clip();
        right.reset_clip();
    }
    if ui.is_rect_visible(rect) {
        let gap = 2.0;
        let bar_height = (rect.height() - gap) / 2.0;
        let top = Rect::from_min_size(rect.min, Vec2::new(rect.width(), bar_height));
        let bottom = Rect::from_min_size(
            Pos2::new(rect.min.x, rect.min.y + bar_height + gap),
            Vec2::new(rect.width(), bar_height),
        );
        paint_bar(ui, top, level_to_fraction(left.level()), false);
        paint_bar(ui, bottom, level_to_fraction(right.level()), false);
        paint_ticks(ui, rect, false);
    }
    response.on_hover_text("Master peak level. Click to clear the clip indicator.")
}

/// A short text marker next to a meter, so that clipping is never shown by colour alone.
pub fn clip_badge(ui: &mut Ui, clipping: bool) {
    let text = if clipping { "CLIP" } else { "    " };
    ui.label(
        egui::RichText::new(text)
            .monospace()
            .size(11.0)
            .color(color(theme::DANGER)),
    );
}
