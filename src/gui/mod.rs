mod app;
mod eyedropper;

use crate::config::Config;

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    use eframe::egui;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([520.0, 720.0])
            .with_min_inner_size([360.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "cascolor",
        options,
        Box::new(move |creation_context| {
            Ok(Box::new(app::ColorPickerApp::new(
                config,
                creation_context.egui_ctx.clone(),
            )))
        }),
    )?;

    Ok(())
}

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
pub fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    linux::run(config)
}
