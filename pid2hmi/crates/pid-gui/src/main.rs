//! Aplicacao nativa de revisao humana (pid-gui).

use eframe::egui;
use pid_gui::ReviewApp;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        initial_window_size: Some(egui::vec2(1200.0, 800.0)),
        ..Default::default()
    };
    eframe::run_native(
        "pid-gui - Revisao humana de instrumentos P&ID",
        options,
        Box::new(|_cc| Ok(Box::new(ReviewApp::new()))),
    )
}
