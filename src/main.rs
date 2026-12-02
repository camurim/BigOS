mod app;
mod apps;
mod assistant;
mod kernel;
mod ui;

use app::BigOsApp;

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("BigOS 0.1.0 - Retro Workstation")
        .with_app_id("bigos")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([800.0, 560.0]);

    if let Some(icon) = ui::theme::load_app_icon_data() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "BigOS",
        options,
        Box::new(|cc| Ok(Box::new(BigOsApp::new(cc)))),
    )
}
