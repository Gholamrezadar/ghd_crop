use super::*;
use std::time::Duration;

impl GhdCropApp {
    /// Shows format, quality, resolution mode, presets, and manual dimensions.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = true;
        let mut done = false;
        egui::Window::new(egui::RichText::new("Export settings").size(14.0).strong())
            .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, -36.0))
            .open(&mut open)
            .frame(egui::Frame::window(&ctx.style()).fill(PANEL_BG))
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
                // File format controls, with JPEG quality shown only when relevant.
                ui.label(egui::RichText::new("File format").strong().color(TEXT));
                egui::ComboBox::from_id_salt("format-choice")
                    .selected_text(format_name(self.settings.format))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.settings.format,
                            OutputFormat::Png,
                            "PNG · lossless",
                        );
                        ui.selectable_value(
                            &mut self.settings.format,
                            OutputFormat::Jpeg,
                            "JPEG · compact",
                        );
                        ui.selectable_value(
                            &mut self.settings.format,
                            OutputFormat::Webp,
                            "WebP · lossless",
                        );
                        ui.selectable_value(
                            &mut self.settings.format,
                            OutputFormat::Ico,
                            "ICO · icon",
                        );
                    });
                if self.settings.format == OutputFormat::Jpeg {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label("JPEG quality");
                        ui.add(
                            egui::Slider::new(&mut self.settings.jpeg_quality, 1..=100).suffix("%"),
                        );
                    });
                }
                // Output sizing controls support original, scaled, preset, and exact dimensions.
                ui.add_space(14.0);
                ui.label(
                    egui::RichText::new("Output dimensions")
                        .strong()
                        .color(TEXT),
                );
                egui::ComboBox::from_id_salt("resolution-choice")
                    .selected_text(resolution_name(self.settings.resolution))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.settings.resolution,
                            ResolutionMode::Original,
                            "Original / crop size",
                        );
                        ui.selectable_value(
                            &mut self.settings.resolution,
                            ResolutionMode::Scale { factor: 2.0 },
                            "Scale factor",
                        );
                        ui.selectable_value(
                            &mut self.settings.resolution,
                            ResolutionMode::Preset {
                                width: 1920,
                                height: 1080,
                            },
                            "Preset size",
                        );
                        ui.selectable_value(
                            &mut self.settings.resolution,
                            ResolutionMode::Manual {
                                width: 1280,
                                height: 720,
                            },
                            "Manual X / Y",
                        );
                    });
                match &mut self.settings.resolution {
                    ResolutionMode::Scale { factor } => {
                        ui.horizontal(|ui| {
                            ui.label("Scale");
                            ui.add(
                                egui::DragValue::new(factor)
                                    .range(0.01..=16.0)
                                    .speed(0.05)
                                    .suffix("×"),
                            );
                            for (label, value) in [("½", 0.5), ("1×", 1.0), ("2×", 2.0)] {
                                if ui.small_button(label).clicked() {
                                    *factor = value;
                                }
                            }
                        });
                    }
                    ResolutionMode::Preset { width, height } => {
                        egui::ComboBox::from_id_salt("resolution-preset")
                            .selected_text(format!("{width} × {height}"))
                            .show_ui(ui, |ui| {
                                for (w, h) in
                                    [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)]
                                {
                                    ui.selectable_value(
                                        &mut (*width, *height),
                                        (w, h),
                                        format!("{w} × {h}"),
                                    );
                                }
                            });
                    }
                    ResolutionMode::Manual { width, height } => {
                        ui.horizontal(|ui| {
                            ui.label("X");
                            ui.add(egui::DragValue::new(width).range(1..=16_384));
                            ui.label("Y");
                            ui.add(egui::DragValue::new(height).range(1..=16_384));
                        });
                    }
                    ResolutionMode::Original => {}
                }
                if self.settings.format == OutputFormat::Ico {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(
                            "ICO supports images up to 256 × 256. Choose a size above if needed.",
                        )
                        .size(11.0)
                        .color(MUTED),
                    );
                }
                ui.add_space(12.0);
                if ui.button("Done").clicked() {
                    done = true;
                }
            });
        self.show_settings =
            open && !done && !ctx.input(|input| input.key_pressed(egui::Key::Escape));
    }

    /// Confirms before replacing saved export and crop options with factory defaults.
    pub(super) fn reset_confirmation(&mut self, ctx: &egui::Context) {
        if !self.show_reset_confirm {
            return;
        }
        let mut open = true;
        let mut reset = false;
        let mut cancel = false;
        egui::Window::new(egui::RichText::new("Restore defaults?").size(14.0).strong())
            .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, -36.0))
            .open(&mut open)
            .frame(egui::Frame::window(&ctx.style()).fill(PANEL_BG))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                // Explain the reset scope and provide explicit cancel/confirm actions.
                ui.label(
                    "This resets export format, dimensions, crop, padding, and background color.",
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Keep settings").clicked() {
                        cancel = true;
                    }
                    if ui.button("Restore defaults").clicked() {
                        reset = true;
                    }
                });
            });
        self.show_reset_confirm = open && !reset && !cancel;
        if reset {
            self.factory_reset();
        }
    }

    /// Edits padding color and copies supported CSS and hex representations.
    pub(super) fn color_window(&mut self, ctx: &egui::Context) {
        if !self.show_color_picker {
            return;
        }
        let color = &mut self.settings.background;
        let mut egui_color =
            Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]);
        let mut copied: Option<String> = None;
        let mut open = true;
        let mut done = false;
        egui::Window::new(egui::RichText::new("Background color").size(14.0).strong())
            .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, -36.0))
            .open(&mut open)
            .frame(egui::Frame::window(&ctx.style()).fill(PANEL_BG))
            .collapsible(false)
            .resizable(false)
            .default_width(330.0)
            .show(ctx, |ui| {
                // Color editor and padding-alpha note.
                ui.horizontal(|ui| {
                    let color_response = ui.color_edit_button_srgba(&mut egui_color);
                    if color_response.changed() {
                        self.color_hex = format!(
                            "#{:02X}{:02X}{:02X}",
                            egui_color.r(),
                            egui_color.g(),
                            egui_color.b()
                        );
                    }
                    ui.label(
                        egui::RichText::new("Padding · alpha preserved")
                            .size(11.0)
                            .color(MUTED),
                    );
                });
                *color = [
                    egui_color.r(),
                    egui_color.g(),
                    egui_color.b(),
                    egui_color.a(),
                ];
                let [r, g, b, a] = *color;
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Click a value to copy")
                        .size(11.0)
                        .color(MUTED),
                );
                // Clickable color formats write directly to the system clipboard.
                for value in [
                    format!("#{r:02X}{g:02X}{b:02X}"),
                    format!("#{r:02X}{g:02X}{b:02X}{a:02X}"),
                    format!("rgb({r}, {g}, {b})"),
                    format!("rgba({r}, {g}, {b}, {:.3})", a as f32 / 255.0),
                ] {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new(&value).monospace())
                                .fill(PANEL_BG)
                                .stroke(Stroke::new(1.0, EDGE)),
                        )
                        .clicked()
                    {
                        copied = Some(value);
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Hex");
                    let edit = ui
                        .add(egui::TextEdit::singleline(&mut self.color_hex).desired_width(105.0));
                    if edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                        if let Some(parsed) = parse_hex(&self.color_hex) {
                            *color = parsed;
                        } else {
                            self.error = Some("Enter a 6- or 8-digit hex color".into());
                        }
                    }
                    if ui.small_button("Apply").clicked() {
                        if let Some(parsed) = parse_hex(&self.color_hex) {
                            *color = parsed;
                        } else {
                            self.error = Some("Enter a 6- or 8-digit hex color".into());
                        }
                    }
                    if ui.small_button("Done").clicked() {
                        done = true;
                    }
                });
            });
        self.show_color_picker =
            open && !done && !ctx.input(|input| input.key_pressed(egui::Key::Escape));
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.show_color_picker = false;
        }
        if let Some(value) = copied {
            match arboard::Clipboard::new()
                .and_then(|mut clipboard| clipboard.set_text(value.clone()))
            {
                Ok(()) => self.toast(format!("Copied {value}")),
                Err(error) => self.error = Some(format!("Could not copy color: {error}")),
            }
        }
    }

    /// Shows errors prominently and keeps success confirmations as brief transient feedback.
    pub(super) fn message_overlay(&mut self, ctx: &egui::Context) {
        if let Some(message) = self.error.clone() {
            egui::Area::new(egui::Id::new("error-toast"))
                .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 68.0))
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(94, 42, 48))
                        .stroke(Stroke::new(1.0, Color32::from_rgb(181, 80, 87)))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&message).color(Color32::WHITE));
                                if ui.small_button("×").clicked() {
                                    self.error = None;
                                }
                            });
                        });
                });
        } else if let Some((message, started)) = &self.toast {
            if started.elapsed() < Duration::from_secs(2) {
                egui::Area::new(egui::Id::new("success-toast"))
                    .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -42.0))
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(35, 47, 59))
                            .stroke(Stroke::new(1.0, EDGE))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(message).color(TEXT));
                            });
                    });
                ctx.request_repaint_after(Duration::from_millis(100));
            } else {
                self.toast = None;
            }
        }
    }
}

/// Returns the concise format label used by the settings selector.
fn format_name(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Png => "PNG",
        OutputFormat::Jpeg => "JPEG",
        OutputFormat::Webp => "WebP",
        OutputFormat::Ico => "ICO",
    }
}

/// Returns the active resolution mode label for the settings selector.
fn resolution_name(mode: ResolutionMode) -> &'static str {
    match mode {
        ResolutionMode::Original => "Original / crop size",
        ResolutionMode::Scale { .. } => "Scale factor",
        ResolutionMode::Preset { .. } => "Preset size",
        ResolutionMode::Manual { .. } => "Manual X / Y",
    }
}

/// Parses RGB or RGBA hex input; six-digit values default to full opacity.
fn parse_hex(value: &str) -> Option<[u8; 4]> {
    let value = value.trim().strip_prefix('#').unwrap_or(value.trim());
    if value.len() != 6 && value.len() != 8 {
        return None;
    }
    let r = u8::from_str_radix(&value[0..2], 16).ok()?;
    let g = u8::from_str_radix(&value[2..4], 16).ok()?;
    let b = u8::from_str_radix(&value[4..6], 16).ok()?;
    let a = if value.len() == 8 {
        u8::from_str_radix(&value[6..8], 16).ok()?
    } else {
        255
    };
    Some([r, g, b, a])
}
