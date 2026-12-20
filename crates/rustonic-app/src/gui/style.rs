//! Applies Rustonic's design tokens to egui: colours, fonts, sizes and the focus ring.

use crate::theme::{self, Rgb};
use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};
use std::sync::Arc;

pub fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

/// A colour with the given opacity, 0 to 255.
pub fn with_alpha(rgb: Rgb, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, alpha)
}

/// Spacing steps from the design system, in points.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
}

pub const CONTROL_RADIUS: u8 = 4;
pub const PANEL_RADIUS: u8 = 8;

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(17.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(13.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(11.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(13.0, FontFamily::Monospace),
            ),
        ]
        .into();

        style.spacing.item_spacing = egui::vec2(space::S, space::S);
        style.spacing.button_padding = egui::vec2(space::M, space::XS + 1.0);
        style.spacing.interact_size.y = 28.0;

        let v = &mut style.visuals;
        v.dark_mode = true;
        v.panel_fill = color(theme::BACKGROUND);
        v.window_fill = color(theme::SURFACE);
        v.window_stroke = Stroke::new(1.0, color(theme::BORDER));
        v.extreme_bg_color = color(theme::BACKGROUND);
        v.faint_bg_color = color(theme::SURFACE);
        v.hyperlink_color = color(theme::ACCENT);
        v.selection.bg_fill = with_alpha(theme::ACCENT, 90);
        // Keyboard focus: a 2 px accent ring, never removed.
        v.selection.stroke = Stroke::new(2.0, color(theme::ACCENT));
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.5 };

        let radius = CornerRadius::same(CONTROL_RADIUS);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = color(theme::SURFACE);
        w.noninteractive.weak_bg_fill = color(theme::SURFACE);
        w.noninteractive.bg_stroke = Stroke::new(1.0, color(theme::BORDER));
        w.noninteractive.fg_stroke = Stroke::new(1.0, color(theme::TEXT));
        w.noninteractive.corner_radius = radius;

        // bg_fill is the trough of sliders, so it is darker than the raised surfaces around it.
        w.inactive.bg_fill = color(theme::BACKGROUND);
        // Buttons: dark enough to stand out from raised surfaces and panels.
        w.inactive.weak_bg_fill = color(theme::BACKGROUND);
        w.inactive.bg_stroke = Stroke::new(1.0, color(theme::BORDER));
        w.inactive.fg_stroke = Stroke::new(1.0, color(theme::TEXT));
        w.inactive.corner_radius = radius;

        let hover_fill = Color32::from_rgb(0x32, 0x37, 0x3D);
        w.hovered.bg_fill = hover_fill;
        w.hovered.weak_bg_fill = hover_fill;
        w.hovered.bg_stroke = Stroke::new(1.0, color(theme::TEXT_MUTED));
        w.hovered.fg_stroke = Stroke::new(1.5, color(theme::TEXT));
        w.hovered.corner_radius = radius;

        w.active.bg_fill = with_alpha(theme::ACCENT, 140);
        w.active.weak_bg_fill = with_alpha(theme::ACCENT, 140);
        w.active.bg_stroke = Stroke::new(1.0, color(theme::ACCENT));
        w.active.fg_stroke = Stroke::new(1.5, color(theme::TEXT));
        w.active.corner_radius = radius;

        w.open = w.active;
    });
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../../assets/fonts/Inter-Regular.otf"
        ))),
    );
    fonts.font_data.insert(
        "JetBrains Mono".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../../../assets/fonts/JetBrainsMono-Regular.ttf"
        ))),
    );
    // The built-in fonts stay as fallbacks for symbols that these two do not have.
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "JetBrains Mono".to_owned());
    ctx.set_fonts(fonts);
}
