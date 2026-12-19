#![windows_subsystem = "windows"]
mod audio;
mod catalog;
mod engine;
mod settings;
mod shell;
mod ui;
use egui_software_backend::{SoftwareBackendAppConfiguration, run_app_with_software_backend};

fn main() -> anyhow::Result<()> {
    if !shell::unique()? {
        return Ok(());
    }
    let viewport = egui::ViewportBuilder::default()
        .with_title("AudioBridge 2")
        .with_inner_size([570., 750.])
        .with_min_inner_size([500., 530.]);
    let options = SoftwareBackendAppConfiguration::new().viewport_builder(viewport);
    if let Err(e) = run_app_with_software_backend(options, |ctx| ui::App::new(&ctx)) {
        rfd::MessageDialog::new()
            .set_title("AudioBridge")
            .set_description(e.to_string())
            .show();
    }
    Ok(())
}
