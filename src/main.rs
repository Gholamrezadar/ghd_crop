use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 600.0])
            .with_min_inner_size([520.0, 360.0]),
        ..Default::default()
    };

    eframe::run_native(
        "ghd_crop",
        options,
        Box::new(|_creation_context| Ok(Box::new(GhdCropApp))),
    )
}

struct GhdCropApp;

impl eframe::App for GhdCropApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(egui::Color32::from_rgb(23, 25, 29)))
            .show(context, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading(egui::RichText::new("ghd_crop").size(30.0));
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("Your screenshot workspace is ready.")
                                .color(egui::Color32::from_rgb(166, 174, 187)),
                        );
                    });
                });
            });
    }
}
