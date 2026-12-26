//! The Rustonic window.

mod app;
mod files;
mod format;
mod loader;
mod meter;
mod session;
mod style;
mod waveform;
mod widgets;

use app::RustonicApp;
use eframe::egui;
use std::path::PathBuf;

/// Opens the window and runs until it is closed. `files` are added as tracks on start.
pub fn run(files: Vec<PathBuf>) -> Result<(), String> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Rustonic")
        .with_inner_size([1180.0, 860.0])
        .with_min_inner_size([820.0, 600.0]);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../../assets/branding/icon.png"))
    {
        viewport = viewport.with_icon(icon);
    }

    eframe::run_native(
        "Rustonic",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(RustonicApp::new(cc, files)))),
    )
    .map_err(|error| format!("the window could not be opened: {error}"))
}
