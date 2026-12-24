#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use qrdrop_sender::app::QrDropApp;
use qrdrop_sender::util::{app_icon, WINDOW_TITLE};
use std::path::PathBuf;
use std::sync::Arc;

fn main() -> eframe::Result {
    let initial_file = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|p| p.is_file());

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_icon(Arc::new(app_icon()))
            .with_inner_size([1000.0, 560.0])
            .with_min_inner_size([820.0, 520.0])
            .with_app_id("qrdrop"),
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "QRDrop",
        options,
        Box::new(move |cc| Ok(Box::new(QrDropApp::new(cc, initial_file)))),
    )
}
