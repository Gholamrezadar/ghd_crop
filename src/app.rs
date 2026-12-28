use crate::core::{
    export_image, load_settings, output_dimensions, process_image, save_settings, CropRect,
    OutputFormat, ResolutionMode, Settings,
};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use image::RgbaImage;
use std::time::{Duration, Instant};

const APP_BG: Color32 = Color32::from_rgb(18, 20, 24);
const PANEL_BG: Color32 = Color32::from_rgb(27, 30, 36);
const PANEL_HI: Color32 = Color32::from_rgb(38, 42, 50);
const EDGE: Color32 = Color32::from_rgb(54, 59, 69);
const TEXT: Color32 = Color32::from_rgb(231, 234, 240);
const MUTED: Color32 = Color32::from_rgb(143, 151, 165);
const ACCENT: Color32 = Color32::from_rgb(110, 167, 255);

#[derive(Clone, Copy)]
enum CropHandle {
    Move,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

pub struct GhdCropApp {
    source: Option<RgbaImage>,
    texture: Option<egui::TextureHandle>,
    settings: Settings,
    zoom: f32,
    pan: Vec2,
    crop_mode: bool,
    crop_drag: Option<(CropHandle, CropRect, Pos2)>,
    last_pan_delta: Vec2,
    show_settings: bool,
    show_color_picker: bool,
    show_reset_confirm: bool,
    color_hex: String,
    toast: Option<(String, Instant)>,
    hover_pixel: Option<(u32, u32)>,
    hover_color: Option<[u8; 4]>,
    error: Option<String>,
}

impl GhdCropApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        set_visual_style(&cc.egui_ctx);
        let mut app = Self {
            source: None,
            texture: None,
            settings: load_settings(),
            zoom: 1.0,
            pan: Vec2::ZERO,
            crop_mode: false,
            crop_drag: None,
            last_pan_delta: Vec2::ZERO,
            show_settings: false,
            show_color_picker: false,
            show_reset_confirm: false,
            color_hex: String::new(),
            toast: None,
            hover_pixel: None,
            hover_color: None,
            error: None,
        };
        app.color_hex = format!(
            "#{:02X}{:02X}{:02X}",
            app.settings.background[0], app.settings.background[1], app.settings.background[2]
        );
        if let Err(error) = app.paste_from_clipboard(&cc.egui_ctx) {
            // An empty clipboard is the normal startup state, not an application error.
            if !error.starts_with("No image found") && !error.starts_with("Clipboard unavailable") {
                app.error = Some(error);
            }
        }
        app
    }

    fn paste_from_clipboard(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let image = arboard::Clipboard::new()
            .map_err(|error| format!("Clipboard unavailable: {error}"))?
            .get_image()
            .map_err(|error| format!("No image found in the clipboard: {error}"))?;
        let pixels = image::RgbaImage::from_raw(
            image.width as u32,
            image.height as u32,
            image.bytes.into_owned(),
        )
        .ok_or_else(|| "Clipboard image had invalid dimensions".to_string())?;
        self.set_image(pixels, ctx);
        self.toast("Image pasted".into());
        Ok(())
    }

    fn set_image(&mut self, image: RgbaImage, ctx: &egui::Context) {
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        );
        self.texture =
            Some(ctx.load_texture("source-image", color_image, egui::TextureOptions::LINEAR));
        if let Some(crop) = self.settings.crop {
            self.settings.crop = Some(crop.clamped(image.width(), image.height()));
        }
        self.crop_mode = self.settings.crop.is_some();
        self.source = Some(image);
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.crop_mode = false;
        self.error = None;
    }

    fn save(&mut self) {
        let Some(source) = self.source.as_ref() else {
            self.error = Some("Paste an image before saving".into());
            return;
        };
        let output = match process_image(source, &self.settings) {
            Ok(image) => image,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        if self.settings.format == OutputFormat::Ico
            && (output.width() > 256 || output.height() > 256)
        {
            self.error = Some("ICO images must be 256 × 256 pixels or smaller".into());
            return;
        }
        let extension = self.settings.format.extension();
        let path = rfd::FileDialog::new()
            .set_title("Save image")
            .add_filter(extension.to_ascii_uppercase(), &[extension])
            .set_file_name(format!("screenshot.{extension}"))
            .save_file();
        let Some(path) = path else { return };
        let path = path.with_extension(extension);
        match export_image(&output, &path, &self.settings) {
            Ok(()) => match save_settings(&self.settings) {
                Ok(()) => self.toast(format!("Saved {} × {}", output.width(), output.height())),
                Err(error) => {
                    self.toast(format!("Saved image, but settings could not be remembered"));
                    self.error = Some(error.to_string());
                }
            },
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn toast(&mut self, message: String) {
        self.toast = Some((message, Instant::now()));
    }

    fn factory_reset(&mut self) {
        self.settings = Settings::default();
        self.color_hex = "#000000".into();
        self.crop_mode = false;
        self.pan = Vec2::ZERO;
        self.zoom = 1.0;
        self.error = None;
        if let Err(error) = save_settings(&self.settings) {
            self.error = Some(format!(
                "Defaults restored, but could not save settings: {error}"
            ));
        } else {
            self.toast("Settings restored to defaults".into());
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let input = ctx.input(|input| input.clone());
        if ctx.wants_keyboard_input() {
            return;
        }
        if !ctx.wants_keyboard_input() && input.key_pressed(egui::Key::N) && input.modifiers.command
        {
            self.source = None;
            self.texture = None;
            self.crop_mode = false;
            self.error = None;
        }
        if !ctx.wants_keyboard_input() && input.key_pressed(egui::Key::V) && input.modifiers.command
        {
            if let Err(error) = self.paste_from_clipboard(ctx) {
                self.error = Some(error);
            }
        }
        if !ctx.wants_keyboard_input() && input.key_pressed(egui::Key::S) && input.modifiers.command
        {
            self.save();
        }
        if !ctx.wants_keyboard_input() && input.key_pressed(egui::Key::Num0) {
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
        }
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar")
            .exact_height(54.0)
            .frame(
                egui::Frame::new()
                    .fill(PANEL_BG)
                    .inner_margin(egui::Margin::symmetric(14, 7))
                    .stroke(Stroke::new(1.0, EDGE)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        egui::RichText::new("ghd_crop")
                            .size(17.0)
                            .strong()
                            .color(TEXT),
                    );
                    ui.add_space(12.0);
                    ui.separator();
                    if toolbar_button(ui, "＋", "New / clear", "Ctrl+N").clicked() {
                        self.source = None;
                        self.texture = None;
                        self.crop_mode = false;
                        self.error = None;
                    }
                    if toolbar_button(ui, "▣", "Paste image from clipboard", "Ctrl+V").clicked() {
                        if let Err(error) = self.paste_from_clipboard(ctx) {
                            self.error = Some(error);
                        }
                    }
                    if toolbar_button(ui, "⇩", "Save image", "Ctrl+S").clicked() {
                        self.save();
                    }
                    ui.separator();
                    if toolbar_button(ui, "⚙", "Export format and resolution", "").clicked() {
                        self.show_settings = true;
                    }
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Padding").size(12.0).color(MUTED));
                    let padding = ui.add(
                        egui::DragValue::new(&mut self.settings.padding)
                            .range(-8192..=8192)
                            .suffix(" px")
                            .speed(1),
                    );
                    padding.on_hover_text("Positive adds a border; negative crops inward");
                    let crop_label = if self.crop_mode { "✓" } else { "⌗" };
                    if toolbar_button(ui, crop_label, "Toggle crop handles", "").clicked() {
                        if self.source.is_some() {
                            if self.settings.crop.is_none() {
                                if let Some(image) = &self.source {
                                    self.settings.crop = Some(CropRect {
                                        x: 0,
                                        y: 0,
                                        width: image.width(),
                                        height: image.height(),
                                    });
                                }
                            }
                            self.crop_mode = !self.crop_mode;
                        }
                    }
                    let color = self.settings.background;
                    let color_response = ui.add(
                        egui::Button::new(" ")
                            .fill(Color32::from_rgba_unmultiplied(
                                color[0], color[1], color[2], color[3],
                            ))
                            .min_size(Vec2::splat(24.0))
                            .stroke(Stroke::new(1.0, Color32::from_rgb(125, 130, 142))),
                    );
                    let color_response =
                        color_response.on_hover_text("Background color and copy formats");
                    if color_response.clicked() {
                        self.show_color_picker = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if toolbar_button(ui, "↺", "Reset all settings", "").clicked() {
                            self.show_reset_confirm = true;
                        }
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(self.settings.format.extension().to_uppercase())
                                .size(11.0)
                                .color(MUTED),
                        );
                    });
                });
            });
    }

    fn canvas(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(APP_BG).inner_margin(0.0))
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                let response = ui.allocate_rect(rect, Sense::click_and_drag());
                response.clone().on_hover_text(
                    "Scroll or Ctrl+scroll to zoom · Shift+scroll to pan horizontally · Alt+scroll to pan vertically · 0 to fit · Alt+click to pick color",
                );
                let painter = ui.painter_at(rect);
                draw_checkerboard(&painter, rect);

                if let (Some(source), Some(texture)) = (&self.source, &self.texture) {
                    let (source_width, source_height) = (source.width(), source.height());
                    let scale = (rect.width() / source_width as f32)
                        .min(rect.height() / source_height as f32)
                        * self.zoom;
                    let size = Vec2::new(source_width as f32 * scale, source_height as f32 * scale);
                    let image_rect = Rect::from_center_size(rect.center() + self.pan, size);
                    painter.image(
                        texture.id(),
                        image_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );

                    let crop = self.settings.crop.unwrap_or(CropRect {
                        x: 0,
                        y: 0,
                        width: source_width,
                        height: source_height,
                    });
                    let crop_rect = Rect::from_min_max(
                        image_rect.min + Vec2::new(crop.x as f32 * scale, crop.y as f32 * scale),
                        image_rect.min
                            + Vec2::new(
                                (crop.x + crop.width) as f32 * scale,
                                (crop.y + crop.height) as f32 * scale,
                            ),
                    );
                    if self.crop_mode {
                        draw_crop_overlay(&painter, image_rect, crop_rect);
                        update_crop_interaction(
                            &mut self.crop_drag,
                            &mut self.settings.crop,
                            &response,
                            crop_rect,
                            scale,
                            source_width,
                            source_height,
                        );
                    } else if response.dragged() {
                        let delta = response.drag_delta();
                        self.pan += delta - self.last_pan_delta;
                        self.last_pan_delta = delta;
                    } else {
                        self.last_pan_delta = Vec2::ZERO;
                    }

                    if let Some(pointer) = response.hover_pos() {
                        let local = (pointer - image_rect.min) / scale;
                        if local.x >= 0.0
                            && local.y >= 0.0
                            && local.x < source_width as f32
                            && local.y < source_height as f32
                        {
                            let x = local.x.floor() as u32;
                            let y = local.y.floor() as u32;
                            self.hover_pixel = Some((x, y));
                            self.hover_color = Some(source.get_pixel(x, y).0);
                            if response.clicked_by(egui::PointerButton::Primary)
                                && ctx.input(|i| i.modifiers.alt)
                            {
                                self.settings.background = source.get_pixel(x, y).0;
                                self.color_hex = format!(
                                    "#{:02X}{:02X}{:02X}",
                                    self.settings.background[0],
                                    self.settings.background[1],
                                    self.settings.background[2]
                                );
                                self.toast("Background color picked".into());
                            }
                        } else {
                            self.hover_pixel = None;
                            self.hover_color = None;
                        }
                    } else {
                        self.hover_pixel = None;
                        self.hover_color = None;
                    }
                } else {
                    self.hover_pixel = None;
                    self.hover_color = None;
                    painter.text(
                        rect.center() - Vec2::new(0.0, 18.0),
                        egui::Align2::CENTER_CENTER,
                        "Paste a screenshot to begin.",
                        egui::FontId::proportional(18.0),
                        MUTED,
                    );
                    painter.text(
                        rect.center() + Vec2::new(0.0, 18.0),
                        egui::Align2::CENTER_CENTER,
                        "Ctrl+V  ·  clipboard image",
                        egui::FontId::proportional(13.0),
                        Color32::from_rgb(91, 100, 114),
                    );
                }

                // Canvas navigation honors modifier gestures while keeping wheel-only zoom fast.
                if response.hovered() {
                    let (scroll, modifiers, pointer) = ctx.input(|input| {
                        (
                            input.smooth_scroll_delta,
                            input.modifiers,
                            input.pointer.hover_pos(),
                        )
                    });
                    if scroll != Vec2::ZERO {
                        if modifiers.shift {
                            self.pan.x += if scroll.x != 0.0 { scroll.x } else { scroll.y };
                        } else if modifiers.alt {
                            self.pan.y += scroll.y;
                        } else {
                            let factor = (1.0 + scroll.y * 0.002).clamp(0.1, 8.0);
                            if let Some(pointer) = pointer {
                                let before = (pointer - rect.center() - self.pan) / self.zoom;
                    self.zoom = (self.zoom * factor).clamp(0.05, 32.0);
                                self.pan = pointer - rect.center() - before * self.zoom;
                            } else {
                                self.zoom = (self.zoom * factor).clamp(0.05, 32.0);
                            }
                        }
                    }
                }
            });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status")
            .exact_height(32.0)
            .frame(
                egui::Frame::new()
                    .fill(PANEL_BG)
                    .inner_margin(egui::Margin::symmetric(15, 5))
                    .stroke(Stroke::new(1.0, EDGE)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(source) = &self.source {
                        let resolution = output_dimensions(source, &self.settings)
                            .map(|(width, height)| format!("{width} × {height}"))
                            .unwrap_or_else(|_| "Invalid output size".into());
                        ui.label(egui::RichText::new(resolution).size(11.5).color(MUTED));
                    } else {
                        ui.label(egui::RichText::new("No image").size(11.5).color(MUTED));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some([r, g, b, _]) = self.hover_color {
                            ui.label(
                                egui::RichText::new(format!("#{r:02X}{g:02X}{b:02X}"))
                                    .monospace()
                                    .size(11.5)
                                    .color(TEXT),
                            );
                            ui.label(egui::RichText::new("■").color(Color32::from_rgb(r, g, b)));
                        }
                        if let Some((x, y)) = self.hover_pixel {
                            ui.label(
                                egui::RichText::new(format!("x {x}  y {y}"))
                                    .monospace()
                                    .size(11.5)
                                    .color(MUTED),
                            );
                        }
                    });
                });
            });
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = true;
        let mut done = false;
        egui::Window::new("Export settings")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .show(ctx, |ui| {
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

    fn reset_confirmation(&mut self, ctx: &egui::Context) {
        if !self.show_reset_confirm {
            return;
        }
        let mut open = true;
        let mut reset = false;
        let mut cancel = false;
        egui::Window::new("Restore defaults?")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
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

    fn color_window(&mut self, ctx: &egui::Context) {
        if !self.show_color_picker {
            return;
        }
        let color = &mut self.settings.background;
        let mut egui_color =
            Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]);
        let mut copied: Option<String> = None;
        let mut open = true;
        let mut done = false;
        egui::Window::new("Background color")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(330.0)
            .show(ctx, |ui| {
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

    fn message_overlay(&mut self, ctx: &egui::Context) {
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

impl eframe::App for GhdCropApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);
        // The compact top toolbar groups the high-frequency image and export controls.
        self.toolbar(ctx);
        // The bottom status strip reports true output dimensions and live pixel inspection.
        self.status_bar(ctx);
        // The central canvas is the visual focus and owns image navigation/crop gestures.
        self.canvas(ctx);
        // Floating dialogs keep secondary settings out of the everyday screenshot workflow.
        self.settings_window(ctx);
        self.color_window(ctx);
        self.reset_confirmation(ctx);
        self.message_overlay(ctx);
    }
}

fn set_visual_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = APP_BG;
    style.visuals.window_fill = PANEL_BG;
    style.visuals.extreme_bg_color = Color32::from_rgb(14, 16, 19);
    style.visuals.faint_bg_color = PANEL_BG;
    style.visuals.widgets.noninteractive.bg_fill = PANEL_BG;
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals.widgets.inactive.bg_fill = PANEL_HI;
    style.visuals.widgets.inactive.weak_bg_fill = PANEL_HI;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(51, 57, 67);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(62, 89, 125);
    style.visuals.selection.bg_fill = ACCENT;
    style.visuals.window_corner_radius = egui::CornerRadius::same(10);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(8);
    ctx.set_style(style);
}

fn toolbar_button<'a>(
    ui: &'a mut egui::Ui,
    icon: &str,
    label: &str,
    shortcut: &str,
) -> egui::Response {
    let response = ui.add(
        egui::Button::new(egui::RichText::new(icon).size(19.0).color(TEXT))
            .min_size(Vec2::new(34.0, 34.0))
            .fill(PANEL_BG)
            .stroke(Stroke::new(1.0, EDGE)),
    );
    let detail = if shortcut.is_empty() {
        label.to_string()
    } else {
        format!("{label}  ·  {shortcut}")
    };
    response.on_hover_text(detail)
}

fn draw_checkerboard(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, Color32::from_rgb(22, 24, 28));
    let tile = 20.0;
    let start_x = (rect.min.x / tile).floor() as i32;
    let start_y = (rect.min.y / tile).floor() as i32;
    for y in start_y..=(rect.max.y / tile).ceil() as i32 {
        for x in start_x..=(rect.max.x / tile).ceil() as i32 {
            if (x + y) % 2 == 0 {
                let cell = Rect::from_min_size(
                    Pos2::new(x as f32 * tile, y as f32 * tile),
                    Vec2::splat(tile),
                )
                .intersect(rect);
                painter.rect_filled(cell, 0.0, Color32::from_rgb(26, 28, 33));
            }
        }
    }
}

fn update_crop_interaction(
    drag: &mut Option<(CropHandle, CropRect, Pos2)>,
    crop: &mut Option<CropRect>,
    response: &egui::Response,
    crop_rect: Rect,
    scale: f32,
    image_width: u32,
    image_height: u32,
) {
    if response.drag_started() {
        if let Some(pointer) = response.interact_pointer_pos() {
            if let Some(handle) = nearest_handle(crop_rect, pointer) {
                *drag = Some((
                    handle,
                    crop.unwrap_or(CropRect {
                        x: 0,
                        y: 0,
                        width: image_width,
                        height: image_height,
                    }),
                    pointer,
                ));
            }
        }
    }
    if response.dragged() {
        if let (Some((handle, start, pointer_start)), Some(pointer)) =
            (*drag, response.interact_pointer_pos())
        {
            let delta = (pointer - pointer_start) / scale;
            let min_x = start.x as f32;
            let min_y = start.y as f32;
            let max_x = (start.x + start.width) as f32;
            let max_y = (start.y + start.height) as f32;
            let mut left = min_x;
            let mut top = min_y;
            let mut right = max_x;
            let mut bottom = max_y;
            if matches!(handle, CropHandle::Move) {
                left = (min_x + delta.x).clamp(0.0, image_width as f32 - start.width as f32);
                top = (min_y + delta.y).clamp(0.0, image_height as f32 - start.height as f32);
                right = left + start.width as f32;
                bottom = top + start.height as f32;
            }
            match handle {
                CropHandle::Left | CropHandle::TopLeft | CropHandle::BottomLeft => {
                    left = (min_x + delta.x).clamp(0.0, max_x - 2.0)
                }
                CropHandle::Move => {}
                _ => {}
            }
            match handle {
                CropHandle::Right | CropHandle::TopRight | CropHandle::BottomRight => {
                    right = (max_x + delta.x).clamp(min_x + 2.0, image_width as f32)
                }
                CropHandle::Move => {}
                _ => {}
            }
            match handle {
                CropHandle::Top | CropHandle::TopLeft | CropHandle::TopRight => {
                    top = (min_y + delta.y).clamp(0.0, max_y - 2.0)
                }
                CropHandle::Move => {}
                _ => {}
            }
            match handle {
                CropHandle::Bottom | CropHandle::BottomLeft | CropHandle::BottomRight => {
                    bottom = (max_y + delta.y).clamp(min_y + 2.0, image_height as f32)
                }
                CropHandle::Move => {}
                _ => {}
            }
            *crop = Some(CropRect {
                x: left.round() as u32,
                y: top.round() as u32,
                width: (right - left).round().max(2.0) as u32,
                height: (bottom - top).round().max(2.0) as u32,
            });
        }
    } else if response.drag_stopped() {
        *drag = None;
    }
}

fn draw_crop_overlay(painter: &egui::Painter, image: Rect, crop: Rect) {
    let shade = Color32::from_black_alpha(155);
    painter.rect_filled(
        Rect::from_min_max(image.min, Pos2::new(image.max.x, crop.min.y)),
        0.0,
        shade,
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(image.min.x, crop.min.y),
            Pos2::new(crop.min.x, crop.max.y),
        ),
        0.0,
        shade,
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(crop.max.x, crop.min.y),
            Pos2::new(image.max.x, crop.max.y),
        ),
        0.0,
        shade,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(image.min.x, crop.max.y), image.max),
        0.0,
        shade,
    );
    painter.rect_stroke(
        crop,
        0.0,
        Stroke::new(1.5, Color32::WHITE),
        egui::StrokeKind::Inside,
    );
    for handle in handle_positions(crop) {
        painter.rect_filled(
            Rect::from_center_size(handle, Vec2::splat(9.0)),
            1.5,
            Color32::WHITE,
        );
        painter.rect_stroke(
            Rect::from_center_size(handle, Vec2::splat(9.0)),
            1.5,
            Stroke::new(1.0, Color32::from_rgb(38, 56, 78)),
            egui::StrokeKind::Inside,
        );
    }
}

fn handle_positions(rect: Rect) -> [Pos2; 8] {
    [
        rect.left_top(),
        Pos2::new(rect.center().x, rect.top()),
        rect.right_top(),
        Pos2::new(rect.left(), rect.center().y),
        Pos2::new(rect.right(), rect.center().y),
        rect.left_bottom(),
        Pos2::new(rect.center().x, rect.bottom()),
        rect.right_bottom(),
    ]
}

fn nearest_handle(rect: Rect, pointer: Pos2) -> Option<CropHandle> {
    let positions = handle_positions(rect);
    let nearest = positions
        .iter()
        .enumerate()
        .filter_map(|(index, position)| {
            let distance = position.distance(pointer);
            (distance < 16.0).then_some((index, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((index, _)) = nearest {
        Some(match index {
            0 => CropHandle::TopLeft,
            1 => CropHandle::Top,
            2 => CropHandle::TopRight,
            3 => CropHandle::Left,
            4 => CropHandle::Right,
            5 => CropHandle::BottomLeft,
            6 => CropHandle::Bottom,
            _ => CropHandle::BottomRight,
        })
    } else {
        rect.contains(pointer).then_some(CropHandle::Move)
    }
}

fn format_name(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Png => "PNG",
        OutputFormat::Jpeg => "JPEG",
        OutputFormat::Webp => "WebP",
        OutputFormat::Ico => "ICO",
    }
}

fn resolution_name(mode: ResolutionMode) -> &'static str {
    match mode {
        ResolutionMode::Original => "Original / crop size",
        ResolutionMode::Scale { .. } => "Scale factor",
        ResolutionMode::Preset { .. } => "Preset size",
        ResolutionMode::Manual { .. } => "Manual X / Y",
    }
}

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
