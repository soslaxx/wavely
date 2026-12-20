#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod accounts;
mod audio;
mod backend;
#[allow(dead_code)]
mod config;
mod diagnostics;
mod discord;
mod effects;
mod images;
mod lyrics;
mod model;
mod playback;
mod storage;
mod ui;
mod updates;
mod vk;
use eframe::egui;
fn main() -> eframe::Result {
    let demo = std::env::args().any(|a| a == "--review");
    let state = if demo {
        storage::load_demo()
    } else {
        storage::load_initial()
    };
    diagnostics::set_enabled(state.settings.playback_log);
    let size = if state.settings.remember {
        state.settings.size
    } else {
        [1440., 900.]
    };
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png")).unwrap();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size([900., 600.])
            .with_decorations(false)
            .with_icon(icon)
            .with_title("Wavely"),
        centered: true,
        hardware_acceleration: eframe::HardwareAcceleration::Required,
        ..Default::default()
    };
    eframe::run_native(
        "Wavely",
        opts,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, state, demo)))),
    )
}
