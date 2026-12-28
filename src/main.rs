mod app;
mod cli;
mod core;

use anyhow::Result;

fn main() -> Result<()> {
    if let Some(args) = cli::parse()? {
        return cli::run(args);
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "ghd_crop",
        options,
        Box::new(|creation_context| Ok(Box::new(app::GhdCropApp::new(creation_context)))),
    )
    .map_err(|error| anyhow::anyhow!(error.to_string()))?;
    Ok(())
}
