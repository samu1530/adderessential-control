// No console window behind the app on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod platform;
mod theme;
mod ui;
mod widgets;
#[cfg(any(windows, feature = "wincheck"))]
mod win;

use eframe::egui;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    // Without Windows there is no helper to talk to, so only the demo makes sense.
    let demo = has("--demo") || !cfg!(windows);
    if !demo {
        if has("--background") {
            platform::run_agent();
            return Ok(());
        }
        if !has("--window") && !platform::agent_running() {
            let _ = platform::start_agent();
        }
        if platform::focus_window() {
            return Ok(());
        }
    }
    let page = args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).cloned();
    let icon = egui::IconData { rgba: art::icon_rgba(64), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Adder Control")
            .with_icon(icon)
            .with_inner_size([1270.0, 632.0])
            .with_min_inner_size([1000.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Adder Control",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(&cc.egui_ctx, demo, page.as_deref())))),
    )
}
