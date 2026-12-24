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
mod instance;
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
    if !demo && !instance::acquire() {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        // Wry child views require X11 (including XWayland).
        // SAFETY: executed before GTK and any other threads are started.
        if std::env::var_os("DISPLAY").is_some() {
            unsafe {
                std::env::remove_var("WAYLAND_DISPLAY");
                std::env::set_var("GDK_BACKEND", "x11");
                // Keep WebKit children off the parent GLX swap chain on X11.
                for flag in ["WEBKIT_DISABLE_DMABUF_RENDERER", "WEBKIT_DISABLE_COMPOSITING_MODE"] {
                    if std::env::var_os(flag).is_none() {
                        std::env::set_var(flag, "1");
                    }
                }
            }
        }
        gtk::init().expect("Wavely requires GTK and a graphical session");
    }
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
