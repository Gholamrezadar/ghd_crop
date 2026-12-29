mod canvas;
mod dialogs;
mod style;
mod theme;
mod toolbar;

// Re-export the palette so sibling modules keep reaching colors through `super::*`.
pub use theme::*;

use crate::core::{
    compose_image, export_image, load_settings, output_dimensions, process_image, save_settings,
    target_dimensions, CropRect, OutputFormat, ResolutionMode, Settings,
    DEFAULT_RESOLUTION_PRESETS, MAX_RESOLUTION_PRESETS,
};
use canvas::CropHandle;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use image::RgbaImage;
use std::time::{Duration, Instant};
use toolbar::ToolbarIcons;

/// The settings that change the preview's pixels: crop and background color.
/// Resolution and format edits only change how the cached preview is displayed, so they
/// never force an expensive re-composite — the preview texture is simply stretched.
type PreviewKey = (Option<CropRect>, [u8; 4]);

/// Returns the structural part of `settings` that the cached preview buffer must reflect.
fn preview_key(settings: &Settings) -> PreviewKey {
    (settings.crop, settings.background)
}

/// Adds `size` to the preset list unless it is invalid, already present, or the
/// list is full. Returns true when a new entry was added.
pub(super) fn add_resolution_preset(presets: &mut Vec<(u32, u32)>, size: (u32, u32)) -> bool {
    if size.0 == 0
        || size.1 == 0
        || presets.contains(&size)
        || presets.len() >= MAX_RESOLUTION_PRESETS
    {
        return false;
    }
    presets.push(size);
    true
}

/// Returns the user's preset list with any factory presets they deleted re-added,
/// so a factory reset never destroys custom sizes. User presets keep their order;
/// restored factory defaults are appended at the end.
fn restore_factory_presets(user_presets: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut presets = user_presets.to_vec();
    for default in DEFAULT_RESOLUTION_PRESETS {
        if !presets.contains(&default) {
            presets.push(default);
        }
    }
    presets
}

/// Draws the editable preset rows shared by the toolbar and settings-dialog
/// dropdowns: one selectable `W × H` row per preset with a delete button on the
/// right, then a save button that stores `current_size` as a new preset.
/// `selected` is the preset highlighted as active (0 × 0 highlights none) and
/// `current_size` is what the save button would store (0 × 0 disables it).
/// Returns the size the user picked, if any. Picking a size closes the
/// dropdown; deletes and saves keep it open so several edits can stack up.
pub(super) fn resolution_preset_rows(
    ui: &mut egui::Ui,
    presets: &mut Vec<(u32, u32)>,
    selected: (u32, u32),
    current_size: (u32, u32),
) -> Option<(u32, u32)> {
    let mut picked = None;
    // Snapshot so removing a row mid-loop cannot invalidate the iteration.
    let snapshot = presets.clone();
    for (width, height) in snapshot {
        // Per-row id scope keeps each delete button's auto id unique.
        ui.push_id((width, height), |ui| {
            ui.horizontal(|ui| {
                // Delete button sits left of the size, away from the popup's
                // scrollbar, which hugs the right edge and would overlap it.
                if ui
                    .small_button(egui::RichText::new("×").color(MUTED))
                    .on_hover_text(format!("Remove {width} × {height} from the presets"))
                    .clicked()
                {
                    presets.retain(|&entry| entry != (width, height));
                }
                if ui
                    .selectable_label(selected == (width, height), format!("{width} × {height}"))
                    .clicked()
                {
                    picked = Some((width, height));
                    // The dropdown closes on outside clicks only, so a selection
                    // closes itself (same pattern as egui's own color picker).
                    egui::Popup::close_all(ui.ctx());
                }
            });
        });
    }
    // Save row: stores the current output size as a new `W × H` preset.
    ui.separator();
    let valid = current_size.0 > 0 && current_size.1 > 0;
    let duplicate = presets.contains(&current_size);
    let full = presets.len() >= MAX_RESOLUTION_PRESETS;
    let label = if valid {
        format!("+ {} × {}", current_size.0, current_size.1)
    } else {
        "+ current size".to_string()
    };
    let tooltip = if !valid {
        "Load an image or choose a size first".to_string()
    } else if duplicate {
        "This size is already saved as a preset".to_string()
    } else if full {
        format!("The preset list is full ({MAX_RESOLUTION_PRESETS} entries)")
    } else {
        "Save the current output size as a preset".to_string()
    };
    if ui
        .add_enabled(valid && !duplicate && !full, egui::Button::new(label))
        .on_hover_text(tooltip)
        .clicked()
    {
        add_resolution_preset(presets, current_size);
    }
    picked
}

/// The resolution dropdowns open at least this wide so they read as comfortable
/// targets instead of hugging their content tightly. Only the popup is widened —
/// the font and spacing stay at the app's normal size.
const POPUP_MIN_WIDTH: f32 = 160.0;

/// Makes a dropdown at least `POPUP_MIN_WIDTH` wide. The popup's Area sizes to
/// its content's minimum size each frame, so a minimum width on the content
/// widens the whole dropdown (separators stretch with it). Font and spacing are
/// left untouched. Call at the top of a popup's `show_ui` closure.
pub(super) fn widen_popup(ui: &mut egui::Ui) {
    ui.set_min_width(POPUP_MIN_WIDTH);
}

/// Debounce for auto-saving settings: once the settings have been stable for
/// this long, they are written to disk, so a burst of edits (slider drag,
/// typing) results in a single write instead of one per frame.
const SETTINGS_AUTO_SAVE_DELAY: Duration = Duration::from_millis(500);

/// Pure debounce decision for auto-save. Given the live settings, the last-saved
/// snapshot, and when the settings first diverged, returns the (possibly updated)
/// divergence start time and whether a write should happen now. Extracted from
/// `auto_save_settings` so the timing logic can be unit-tested without a GUI.
fn auto_save_due(
    settings: &Settings,
    saved: Option<&Settings>,
    dirty_since: Option<Instant>,
    now: Instant,
) -> (Option<Instant>, bool) {
    let Some(saved) = saved else {
        return (dirty_since, false);
    };
    if settings == saved {
        // Back in sync with disk: nothing pending.
        return (None, false);
    }
    // Track when the settings first diverged; write once they are stable long enough.
    let started = dirty_since.unwrap_or(now);
    let due = now.duration_since(started) >= SETTINGS_AUTO_SAVE_DELAY;
    (Some(started), due)
}

/// Returns the concise output-format label ("PNG", "JPEG", ...) used by the
/// settings dialog selector and the toolbar's format readout button.
pub(super) fn format_name(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Png => "PNG",
        OutputFormat::Jpeg => "JPEG",
        OutputFormat::Webp => "WebP",
        OutputFormat::Ico => "ICO",
    }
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
    /// The settings as of the last successful write to disk. Auto-save compares
    /// the live settings against this snapshot to detect user edits.
    saved_settings: Option<Settings>,
    /// When the live settings first diverged from `saved_settings`; the debounced
    /// auto-save writes once they have been stable for `SETTINGS_AUTO_SAVE_DELAY`.
    settings_dirty_since: Option<Instant>,
    zoom: f32,
    pan: Vec2,
    crop_mode: bool,
    crop_drag: Option<(CropHandle, CropRect, Pos2)>,
    /// Aspect ratio (width/height) captured when a linked W/H drag begins, so the
    /// proportional partner stays exact instead of drifting from per-frame rounding.
    resolution_ratio: Option<f32>,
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
        let settings = load_settings();
        let saved_settings = Some(settings.clone());
        let mut app = Self {
            source: None,
            texture: None,
            preview: None,
            preview_texture: None,
            preview_key: None,
            preview_settings: None,
            settings,
            saved_settings,
            settings_dirty_since: None,
            zoom: 1.0,
            pan: Vec2::ZERO,
            crop_mode: false,
            crop_drag: None,
            resolution_ratio: None,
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

    /// Opens the native file dialog and loads the chosen image, replacing the
    /// current one. Cropping carries over (clamped to the new size) and the
    /// resolution resets to the new image's native size, exactly like a paste.
    fn open_file_dialog(&mut self, ctx: &egui::Context) {
        let path = rfd::FileDialog::new()
            .set_title("Open image")
            .add_filter(
                "Images",
                &["png", "jpg", "jpeg", "webp", "ico", "bmp", "gif", "tiff"],
            )
            .pick_file();
        let Some(path) = path else { return };
        match image::open(&path) {
            Ok(decoded) => {
                self.set_image(decoded.to_rgba8(), ctx);
                self.toast("Image opened".into());
            }
            Err(error) => {
                self.error = Some(format!("Could not open {}: {error}", path.display()));
            }
        }
    }

    /// Stores source pixels and uploads a GPU texture for display.
    fn set_image(&mut self, image: RgbaImage, ctx: &egui::Context) {
        let (width, height) = (image.width(), image.height());
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            image.as_raw(),
        );
        self.texture =
            Some(ctx.load_texture("source-image", color_image, egui::TextureOptions::LINEAR));
        self.preview = None;
        self.preview_texture = None;
        self.preview_key = None;
        self.preview_settings = None;
        if let Some(crop) = self.settings.crop {
            self.settings.crop = Some(crop.clamped(width, height));
        }
        self.source = Some(image);
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.crop_mode = false;
        self.error = None;
        // Resolution is deliberately not remembered across images: a new paste or
        // open resets it to the new image's native size in Pixels mode, while the
        // crop above carries over (clamped) from the saved settings.
        self.settings.resolution = ResolutionMode::Manual { width, height };
    }

    /// Seeds the unset (0 × 0) "Pixels" sentinel with the loaded image's native
    /// size, so the default output resolution matches the source. Only the
    /// sentinel is touched. Used by a factory reset, which restores the default
    /// (unset) resolution and then re-seeds it against the still-loaded image;
    /// loading a new image resets the resolution directly in `set_image`.
    fn prefill_unset_pixels(&mut self) {
        let Some(source) = self.source.as_ref() else {
            return;
        };
        // Only the unset sentinel (0 × 0) is seeded; real sizes are left alone.
        let unset = matches!(
            self.settings.resolution,
            ResolutionMode::Manual {
                width: 0,
                height: 0
            }
        );
        if unset {
            self.settings.resolution = ResolutionMode::Manual {
                width: source.width(),
                height: source.height(),
            };
        }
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

    /// Caches a composed preview at natural resolution, re-compositing only when crop or
    /// background change. Resolution edits stretch the cached texture instead of re-sampling.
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
                Ok(()) => {
                    self.mark_settings_saved();
                    self.toast(format!("Saved {} × {}", output.width(), output.height()));
                }
                Err(error) => {
                    self.toast("Saved image, but settings could not be remembered".into());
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

    /// Records that the current settings are now on disk, clearing any pending
    /// auto-save. Called after every successful explicit save.
    fn mark_settings_saved(&mut self) {
        self.saved_settings = Some(self.settings.clone());
        self.settings_dirty_since = None;
    }

    /// Persists settings shortly after they change (presets, resolution, format,
    /// crop, ...), so edits survive a relaunch without needing an image save.
    /// Debounced: the write happens once the settings have been stable for
    /// `SETTINGS_AUTO_SAVE_DELAY`, so a burst of edits results in a single write.
    fn auto_save_settings(&mut self) {
        let now = Instant::now();
        let (dirty_since, due) = auto_save_due(
            &self.settings,
            self.saved_settings.as_ref(),
            self.settings_dirty_since,
            now,
        );
        if !due {
            self.settings_dirty_since = dirty_since;
            return;
        }
        match save_settings(&self.settings) {
            Ok(()) => self.mark_settings_saved(),
            Err(error) => {
                // Surface the failure; the next debounce cycle retries.
                self.error = Some(format!("Could not save settings: {error}"));
                self.settings_dirty_since = None;
            }
        }
    }

    /// Restores factory settings and persists them; the currently loaded image remains untouched.
    /// The user's resolution presets are kept — only factory presets the user deleted
    /// are re-added — so a reset never destroys custom sizes.
    fn factory_reset(&mut self) {
        // Keep every preset the user has, then re-add any factory preset they removed.
        // Everything else returns to factory defaults; the merged preset list is kept.
        let presets = restore_factory_presets(&self.settings.resolution_presets);
        self.settings = Settings {
            resolution_presets: presets,
            ..Settings::default()
        };
        self.color_hex = "#000000".into();
        self.crop_mode = false;
        self.pan = Vec2::ZERO;
        self.zoom = 1.0;
        self.error = None;
        // Re-seed the Pixels default against the still-loaded image before saving.
        self.prefill_unset_pixels();
        if let Err(error) = save_settings(&self.settings) {
            self.error = Some(format!(
                "Defaults restored, but could not save settings: {error}"
            ));
        } else {
            self.mark_settings_saved();
            self.toast("Settings restored to defaults".into());
        }
    }

    /// Handles global keyboard commands while letting focused text fields keep normal editing keys.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let input = ctx.input(|input| input.clone());
        // Ctrl+O opens the file dialog (the "+" toolbar button does the same),
        // replacing the old "new / clear" behavior.
        if !ctx.egui_wants_keyboard_input()
            && input.key_pressed(egui::Key::O)
            && input.modifiers.command
        {
            self.open_file_dialog(ctx);
        }
        // egui-winit intercepts Ctrl+V and forwards it as `Event::Paste` (when the
        // clipboard holds text) or `Event::PasteImage` (when it holds only an image,
        // e.g. a Snipping Tool screenshot). The raw `Key::V` press is swallowed either
        // way, so listen for both and run the same image-paste path the toolbar uses.
        let paste_requested = input
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::Paste(_) | egui::Event::PasteImage(_)));
        if !ctx.egui_wants_keyboard_input() && paste_requested {
            if let Err(error) = self.paste_from_clipboard(ctx) {
                self.error = Some(error);
            }
        }
        if !ctx.egui_wants_keyboard_input()
            && input.key_pressed(egui::Key::S)
            && input.modifiers.command
        {
            self.save();
        }
        if !ctx.egui_wants_keyboard_input() && input.key_pressed(egui::Key::Num0) {
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
            self.fullscreen_scale = false;
        }
        if !ctx.egui_wants_keyboard_input()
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
            && !ctx.egui_wants_keyboard_input()
            && input.key_pressed(egui::Key::Escape)
        {
            self.fullscreen_view = false;
            self.fullscreen_scale = false;
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        // `?` (Shift+/) or F1 toggles the keyboard-shortcuts reference.
        if !ctx.egui_wants_keyboard_input()
            && (input.key_pressed(egui::Key::Questionmark) || input.key_pressed(egui::Key::F1))
        {
            self.show_help = !self.show_help;
        }
    }
}

impl eframe::App for GhdCropApp {
    /// Composes the window from toolbar, status strip, canvas, and secondary dialogs.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The root Ui spans the viewport with no margin or background. Side panels
        // reserve their edges from it; dialogs and overlays layer on top through the
        // shared Context (cheap to clone, Arc-backed).
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);
        // Toolbar: compact, icon-led actions for the screenshot-to-export loop.
        if !self.fullscreen_view {
            self.toolbar(ui);
            // Status: dimensions and live pixel readout stay anchored below the canvas.
            self.status_bar(ui);
        }
        // Canvas: the image is the workspace's primary focus.
        self.canvas(ui);
        // Dialogs: keep secondary controls in centered, quiet overlays.
        self.settings_window(&ctx);
        self.color_window(&ctx);
        self.reset_confirmation(&ctx);
        self.help_window(&ctx);
        self.message_overlay(&ctx);
        // Auto-save: persist settings shortly after they change so presets,
        // resolution, and other edits survive a relaunch.
        self.auto_save_settings();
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
        "GHD Crop",
        options,
        Box::new(|creation_context| Ok(Box::new(GhdCropApp::new(creation_context)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saving a preset appends it once and refuses invalid, duplicate, or
    /// overflow entries.
    #[test]
    fn add_resolution_preset_guards() {
        let mut presets = vec![(1920, 1080)];
        assert!(add_resolution_preset(&mut presets, (1280, 720)));
        assert_eq!(presets, vec![(1920, 1080), (1280, 720)]);
        // Duplicates, zero sizes, and a full list are all rejected.
        assert!(!add_resolution_preset(&mut presets, (1920, 1080)));
        assert!(!add_resolution_preset(&mut presets, (0, 720)));
        assert!(!add_resolution_preset(&mut presets, (1280, 0)));
        let mut full: Vec<(u32, u32)> = (0..MAX_RESOLUTION_PRESETS as u32)
            .map(|i| (i + 1, 100))
            .collect();
        assert!(!add_resolution_preset(&mut full, (9999, 100)));
        assert_eq!(full.len(), MAX_RESOLUTION_PRESETS);
    }

    /// The auto-save debounce writes only once the settings have been stable for
    /// the delay, keeps its original divergence timestamp, and clears cleanly when
    /// the settings revert to what is already on disk.
    #[test]
    fn auto_save_debounces_until_settings_are_stable() {
        let base = Settings::default();
        let changed = Settings {
            resolution_presets: vec![(1280, 720), (800, 600)],
            ..Settings::default()
        };
        let t0 = Instant::now();

        // No snapshot yet: never due.
        let (dirty, due) = auto_save_due(&base, None, None, t0);
        assert!(dirty.is_none());
        assert!(!due);

        // Settings match the snapshot: nothing pending, not due.
        let (dirty, due) = auto_save_due(&base, Some(&base), None, t0);
        assert!(dirty.is_none());
        assert!(!due);

        // First divergence: starts the timer but is not due yet.
        let (dirty, due) = auto_save_due(&changed, Some(&base), None, t0);
        assert_eq!(dirty, Some(t0));
        assert!(!due);

        // Still inside the debounce window: not due, timer unchanged.
        let soon = t0 + Duration::from_millis(400);
        let (dirty, due) = auto_save_due(&changed, Some(&base), dirty, soon);
        assert_eq!(dirty, Some(t0));
        assert!(!due);

        // Past the debounce window: due, and the timer keeps its original start.
        let later = t0 + Duration::from_millis(600);
        let (dirty, due) = auto_save_due(&changed, Some(&base), dirty, later);
        assert_eq!(dirty, Some(t0));
        assert!(due);

        // Reverting to the saved settings clears the pending timer.
        let (dirty, due) = auto_save_due(&base, Some(&base), Some(t0), later);
        assert!(dirty.is_none());
        assert!(!due);
    }

    /// A factory reset keeps the user's presets and re-adds any factory preset
    /// they deleted; user presets keep their order and nothing is duplicated.
    #[test]
    fn factory_reset_presets_keeps_user_and_restores_defaults() {
        // A user list that dropped one factory preset and added a custom one.
        let user = vec![(800, 600), (2560, 1440)];
        let merged = restore_factory_presets(&user);
        // User presets come first, in their original order...
        assert_eq!(merged[0], (800, 600));
        assert_eq!(merged[1], (2560, 1440));
        // ...followed by every factory default (the deleted ones re-added).
        for default in DEFAULT_RESOLUTION_PRESETS {
            assert!(merged.contains(&default), "missing default {default:?}");
        }
        // No duplicates anywhere in the merged list.
        let mut sorted = merged.clone();
        sorted.sort();
        let mut deduped = sorted.clone();
        deduped.dedup();
        assert_eq!(sorted.len(), deduped.len());
        // An empty user list is simply restored to the factory defaults.
        assert_eq!(
            restore_factory_presets(&[]),
            DEFAULT_RESOLUTION_PRESETS.to_vec()
        );
        // A list that already holds every default is left unchanged.
        let all = DEFAULT_RESOLUTION_PRESETS.to_vec();
        assert_eq!(restore_factory_presets(&all), all);
    }
}
