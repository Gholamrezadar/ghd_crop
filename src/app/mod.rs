mod canvas;
mod dialogs;
mod style;
mod toolbar;

use crate::core::{
    compose_image, export_image, load_settings, output_dimensions, process_image, save_settings,
    CropRect, OutputFormat, ResolutionMode, Settings,
};
use canvas::CropHandle;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use image::RgbaImage;
use std::time::Instant;
use toolbar::ToolbarIcons;

const APP_BG: Color32 = Color32::from_rgb(18, 20, 24);
const PANEL_BG: Color32 = Color32::from_rgb(27, 30, 36);
const PANEL_HI: Color32 = Color32::from_rgb(38, 42, 50);
const EDGE: Color32 = Color32::from_rgb(54, 59, 69);
const TEXT: Color32 = Color32::from_rgb(231, 234, 240);
const MUTED: Color32 = Color32::from_rgb(143, 151, 165);
const ACCENT: Color32 = Color32::from_rgb(110, 167, 255);

/// The settings that change the preview's pixels: crop, padding, and background color.
/// Resolution and format edits only change how the cached preview is displayed, so they
/// never force an expensive re-composite — the preview texture is simply stretched.
type PreviewKey = (Option<CropRect>, i32, [u8; 4]);

/// Returns the structural part of `settings` that the cached preview buffer must reflect.
fn preview_key(settings: &Settings) -> PreviewKey {
    (settings.crop, settings.padding, settings.background)
}

pub struct GhdCropApp {
    source: Option<RgbaImage>,
    texture: Option<egui::TextureHandle>,
    preview: Option<RgbaImage>,
    preview_texture: Option<egui::TextureHandle>,
    /// The structural key the current `preview` buffer was composed from.
    preview_key: Option<PreviewKey>,
    /// The settings last evaluated, so invalid output sizes are reported once per change.
    preview_settings: Option<Settings>,
    settings: Settings,
    zoom: f32,
    pan: Vec2,
    crop_mode: bool,
    crop_drag: Option<(CropHandle, CropRect, Pos2)>,
    show_settings: bool,
    show_color_picker: bool,
    show_reset_confirm: bool,
    show_help: bool,
    color_hex: String,
    toast: Option<(String, Instant)>,
    hover_pixel: Option<(u32, u32)>,
    hover_color: Option<[u8; 4]>,
    error: Option<String>,
    fullscreen_view: bool,
    fullscreen_scale: bool,
    icons: ToolbarIcons,
}

impl GhdCropApp {
    /// Creates the app, applies the visual theme, loads remembered settings, and checks clipboard.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        style::set_visual_style(&cc.egui_ctx);
        let mut app = Self {
            source: None,
            texture: None,
            preview: None,
            preview_texture: None,
            preview_key: None,
            preview_settings: None,
            settings: load_settings(),
            zoom: 1.0,
            pan: Vec2::ZERO,
            crop_mode: false,
            crop_drag: None,
            show_settings: false,
            show_color_picker: false,
            show_reset_confirm: false,
            show_help: false,
            color_hex: String::new(),
            toast: None,
            hover_pixel: None,
            hover_color: None,
            error: None,
            fullscreen_view: false,
            fullscreen_scale: false,
            icons: ToolbarIcons::load(&cc.egui_ctx),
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

    /// Replaces the current image with clipboard pixels and keeps edits/settings non-destructive.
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

    /// Stores source pixels and uploads a GPU texture for display.
    fn set_image(&mut self, image: RgbaImage, ctx: &egui::Context) {
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        );
        self.texture =
            Some(ctx.load_texture("source-image", color_image, egui::TextureOptions::LINEAR));
        self.preview = None;
        self.preview_texture = None;
        self.preview_key = None;
        self.preview_settings = None;
        if let Some(crop) = self.settings.crop {
            self.settings.crop = Some(crop.clamped(image.width(), image.height()));
        }
        self.source = Some(image);
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.crop_mode = false;
        self.error = None;
    }

    /// Switches between source editing and the composed output preview.
    fn set_crop_mode(&mut self, enabled: bool, ctx: &egui::Context) {
        if enabled && self.settings.crop.is_none() {
            if let Some(image) = &self.source {
                self.settings.crop = Some(CropRect {
                    x: 0,
                    y: 0,
                    width: image.width(),
                    height: image.height(),
                });
            }
        }
        self.crop_mode = enabled;
        self.crop_drag = None;
        if !enabled {
            self.refresh_preview(ctx);
        } else {
            self.preview = None;
            self.preview_texture = None;
            self.preview_key = None;
            self.preview_settings = None;
        }
    }

    /// Caches a composed preview at natural resolution, re-compositing only when crop, padding,
    /// or background change. Resolution edits stretch the cached texture instead of re-sampling.
    fn refresh_preview(&mut self, ctx: &egui::Context) {
        let Some(source) = self.source.as_ref() else {
            self.preview = None;
            self.preview_texture = None;
            self.preview_key = None;
            self.preview_settings = None;
            return;
        };
        if self.crop_mode {
            return;
        }
        let key = preview_key(&self.settings);
        let structure_changed = self.preview_key.as_ref() != Some(&key);
        let settings_changed = self.preview_settings.as_ref() != Some(&self.settings);
        if !structure_changed && !settings_changed {
            return;
        }
        // Validate the output size with pure arithmetic before doing any pixel work, so an
        // invalid resolution surfaces an error without destroying the cached preview buffer.
        if let Err(error) = output_dimensions(source, &self.settings) {
            self.preview_settings = Some(self.settings.clone());
            if structure_changed {
                self.preview_key = Some(key);
                self.preview = None;
                self.preview_texture = None;
            }
            self.error = Some(error.to_string());
            return;
        }
        if structure_changed {
            match compose_image(source, &self.settings) {
                Ok(preview) => {
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(
                        [preview.width() as usize, preview.height() as usize],
                        preview.as_raw(),
                    );
                    self.preview_texture = Some(ctx.load_texture(
                        "composed-preview",
                        color_image,
                        egui::TextureOptions::LINEAR,
                    ));
                    self.preview = Some(preview);
                }
                Err(error) => {
                    self.preview = None;
                    self.preview_texture = None;
                    self.error = Some(error.to_string());
                }
            }
            self.preview_key = Some(key);
        }
        self.preview_settings = Some(self.settings.clone());
    }

    /// Opens the native save dialog and exports a fresh composition from the untouched source.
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

    /// Stores a short-lived success message for non-blocking feedback.
    fn toast(&mut self, message: String) {
        self.toast = Some((message, Instant::now()));
    }

    /// Restores factory settings and persists them; the currently loaded image remains untouched.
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

    /// Handles global keyboard commands while letting focused text fields keep normal editing keys.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let input = ctx.input(|input| input.clone());
        if !ctx.wants_keyboard_input() && input.key_pressed(egui::Key::N) && input.modifiers.command
        {
            self.source = None;
            self.texture = None;
            self.preview = None;
            self.preview_texture = None;
            self.preview_key = None;
            self.preview_settings = None;
            self.crop_mode = false;
            self.settings.crop = None;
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
            self.fullscreen_scale = false;
        }
        if !ctx.wants_keyboard_input()
            && input.key_pressed(egui::Key::Space)
            && self.source.is_some()
        {
            self.fullscreen_view = !self.fullscreen_view;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen_view));
            self.fullscreen_scale = self.fullscreen_view;
            if !self.fullscreen_view {
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
            }
        }
        if self.fullscreen_view
            && !ctx.wants_keyboard_input()
            && input.key_pressed(egui::Key::Escape)
        {
            self.fullscreen_view = false;
            self.fullscreen_scale = false;
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        // `?` (Shift+/) or F1 toggles the keyboard-shortcuts reference.
        if !ctx.wants_keyboard_input()
            && (input.key_pressed(egui::Key::Questionmark) || input.key_pressed(egui::Key::F1))
        {
            self.show_help = !self.show_help;
        }
    }
}

impl eframe::App for GhdCropApp {
    /// Composes the window from toolbar, status strip, canvas, and secondary dialogs.
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);
        // Toolbar: compact, icon-led actions for the screenshot-to-export loop.
        if !self.fullscreen_view {
            self.toolbar(ctx);
            // Status: dimensions and live pixel readout stay anchored below the canvas.
            self.status_bar(ctx);
        }
        // Canvas: the image is the workspace's primary focus.
        self.canvas(ctx);
        // Dialogs: keep secondary controls in centered, quiet overlays.
        self.settings_window(ctx);
        self.color_window(ctx);
        self.reset_confirmation(ctx);
        self.help_window(ctx);
        self.message_overlay(ctx);
    }
}

/// Starts the egui desktop client; CLI selection remains in the small binary entry point.
pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ghd_crop",
        options,
        Box::new(|creation_context| Ok(Box::new(GhdCropApp::new(creation_context)))),
    )
}
