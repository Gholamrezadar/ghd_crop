use super::*;
use std::time::Duration;

const MODAL_TEXT_SIZE: f32 = 12.5;
const MODAL_CONTROL_HEIGHT: f32 = 28.0;

impl GhdCropApp {
    /// Shows the output format and JPEG quality. Resolution lives in the toolbar,
    /// so this dialog no longer duplicates it.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = true;
        let mut done = false;
        egui::Window::new(
            egui::RichText::new("Export settings")
                .size(MODAL_TEXT_SIZE)
                .strong(),
        )
        .default_pos(modal_default_pos(ctx))
        .pivot(egui::Align2::CENTER_CENTER)
        .open(&mut open)
        .frame(modal_frame(ctx, 18))
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .show(ctx, |ui| {
            prepare_modal(ui, 304.0);

            // Format section: output file type, with JPEG quality revealed when relevant.
            section_label(ui, "File format");
            egui::ComboBox::from_id_salt("format-choice")
                .width(304.0)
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
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Quality").color(MUTED));
                    ui.spacing_mut().interact_size.x = 48.0;
                    ui.spacing_mut().slider_width =
                        ui.available_width() - 48.0 - ui.spacing().item_spacing.x;
                    ui.add(
                        egui::Slider::new(&mut self.settings.jpeg_quality, 1..=100).suffix("%"),
                    );
                });
            }

            if self.settings.format == OutputFormat::Ico {
                ui.add_space(14.0);
                // Quiet notice explaining the ICO dimension limit; resolution is set
                // in the toolbar, so point there instead of a control in this dialog.
                egui::Frame::new()
                    .fill(FIELD_BG)
                    .stroke(Stroke::new(1.0, EDGE))
                    .corner_radius(7)
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(
                                "ICO supports images up to 256 × 256. Set the size in the toolbar if needed.",
                            )
                            .size(11.0)
                            .color(MUTED),
                        );
                    });
            }

            // Footer: centered primary action closing the dialog, with breathing room below it.
            ui.add_space(14.0);
            ui.vertical_centered(|ui| {
                if primary_button(ui, "Done").clicked() {
                    done = true;
                }
            });
            ui.add_space(4.0);
        });
        self.show_settings =
            open && !done && !ctx.input(|input| input.key_pressed(egui::Key::Escape));
    }

    /// Confirms before replacing saved export and crop options with factory defaults.
    /// User-built resolution presets survive the reset (see `factory_reset`).
    pub(super) fn reset_confirmation(&mut self, ctx: &egui::Context) {
        if !self.show_reset_confirm {
            return;
        }
        let (mut open, mut reset, mut cancel) = (true, false, false);
        let title = egui::RichText::new("Restore defaults?")
            .size(MODAL_TEXT_SIZE)
            .strong();

        egui::Window::new(title)
            .default_pos(modal_default_pos(ctx))
            .pivot(egui::Align2::CENTER_CENTER)
            .open(&mut open)
            .frame(modal_frame(ctx, 10))
            .collapsible(false)
            .default_width(280.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(280.0);

                // Message, centered under the title
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(
                            "Resets format, size, crop, and color. Your saved presets are kept.",
                        )
                        .size(11.5)
                        .color(MUTED),
                    );
                });
                ui.add_space(8.0);

                // Centered button row (116 and 140 are the fixed button widths)
                ui.horizontal(|ui| {
                    let row_width = 116.0 + ui.spacing().item_spacing.x + 140.0;
                    ui.add_space(((ui.available_width() - row_width) / 2.0).max(0.0));
                    cancel = secondary_button(ui, "Keep settings").clicked();
                    reset = danger_button(ui, "Restore defaults").clicked();
                });
            });

        // Close on any choice, including the title bar X
        self.show_reset_confirm = open && !reset && !cancel;
        if reset {
            self.factory_reset();
        }
    }

    /// Shows a compact reference of every keyboard shortcut, grouped by area.
    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        let mut open = true;
        let mut done = false;
        egui::Window::new(
            egui::RichText::new("Keyboard shortcuts")
                .size(MODAL_TEXT_SIZE)
                .strong(),
        )
        .default_pos(modal_default_pos(ctx))
        .pivot(egui::Align2::CENTER_CENTER)
        .open(&mut open)
        .frame(modal_frame(ctx, 18))
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .show(ctx, |ui| {
            prepare_modal(ui, 304.0);

            // File actions: mirror the toolbar buttons' hover shortcuts.
            section_label(ui, "File");
            shortcut_grid(
                ui,
                "file-shortcuts",
                &[
                    ("Ctrl+O", "Open image"),
                    ("Ctrl+V", "Paste image"),
                    ("Ctrl+S", "Save image"),
                ],
            );
            ui.add_space(4.0);

            // Canvas navigation: zoom, pan, and view toggles.
            section_label(ui, "Canvas");
            shortcut_grid(
                ui,
                "canvas-shortcuts",
                &[
                    ("0", "Fit to view"),
                    ("Wheel", "Zoom"),
                    ("Shift + scroll", "Pan horizontally"),
                    ("Alt + scroll", "Pan vertically"),
                    ("Drag", "Pan"),
                    ("Space", "Fullscreen view"),
                    ("Esc", "Exit fullscreen"),
                ],
            );
            ui.add_space(4.0);

            // Help: how to reopen this reference.
            section_label(ui, "Help");
            shortcut_grid(ui, "help-shortcuts", &[("? or F1", "Toggle this help")]);

            // Footer: single dismiss action, matching the other modals.
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "Done").clicked() {
                    done = true;
                }
            });
        });
        self.show_help = open && !done && !ctx.input(|input| input.key_pressed(egui::Key::Escape));
    }

    /// Edits the background color and copies supported CSS and hex representations.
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
        egui::Window::new(
            egui::RichText::new("Background color")
                .size(MODAL_TEXT_SIZE)
                .strong(),
        )
        .default_pos(modal_default_pos(ctx))
        .pivot(egui::Align2::CENTER_CENTER)
        .open(&mut open)
        .frame(modal_frame(ctx, 18))
        .collapsible(false)
        .resizable(false)
        .default_width(320.0)
        .min_width(320.0)
        .max_width(320.0)
        .show(ctx, |ui| {
            prepare_modal(ui, 284.0);

            // Color preview: swatch opens the picker; caption clarifies alpha behavior.
            ui.horizontal(|ui| {
                let swatch = ui.color_edit_button_srgba(&mut egui_color);
                if swatch.changed() {
                    self.color_hex = format!(
                        "#{:02X}{:02X}{:02X}",
                        egui_color.r(),
                        egui_color.g(),
                        egui_color.b()
                    );
                }
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        egui::RichText::new(format!(
                            "#{:02X}{:02X}{:02X}",
                            egui_color.r(),
                            egui_color.g(),
                            egui_color.b()
                        ))
                        .monospace()
                        .strong()
                        .color(TEXT),
                    );
                    ui.label(
                        egui::RichText::new("Click swatch to edit · alpha preserved")
                            .size(10.5)
                            .color(MUTED),
                    );
                });
            });
            let [r, g, b, a] = [
                egui_color.r(),
                egui_color.g(),
                egui_color.b(),
                egui_color.a(),
            ];
            *color = [r, g, b, a];

            // Hex section: direct text entry with an explicit apply action.
            ui.add_space(10.0);
            section_label(ui, "Hex");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let apply_width = 64.0;
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.color_hex)
                        .desired_width(284.0 - apply_width - 8.0)
                        .margin(egui::Margin::symmetric(8, 6)),
                );
                if edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    if let Some(parsed) = parse_hex(&self.color_hex) {
                        *color = parsed;
                    } else {
                        self.error = Some("Enter a 6- or 8-digit hex color".into());
                    }
                }
                if secondary_fixed_button(ui, "Apply", apply_width).clicked() {
                    if let Some(parsed) = parse_hex(&self.color_hex) {
                        *color = parsed;
                    } else {
                        self.error = Some("Enter a 6- or 8-digit hex color".into());
                    }
                }
            });

            // Copy section: each representation is a full-width click-to-copy row.
            ui.add_space(10.0);
            section_label(ui, "Copy value");
            for value in [
                format!("#{r:02X}{g:02X}{b:02X}"),
                format!("#{r:02X}{g:02X}{b:02X}{a:02X}"),
                format!("rgb({r}, {g}, {b})"),
                format!("rgba({r}, {g}, {b}, {:.3})", a as f32 / 255.0),
            ] {
                let row_width = 284.0;
                let row = ui
                    .scope(|ui| {
                        let widgets = &mut ui.style_mut().visuals.widgets;
                        widgets.inactive.weak_bg_fill = FIELD_BG;
                        widgets.inactive.bg_stroke = Stroke::new(1.0, EDGE);
                        widgets.hovered.weak_bg_fill = PANEL_HI;
                        widgets.hovered.bg_stroke = Stroke::new(1.0, HOVER_STROKE);
                        widgets.active.weak_bg_fill = WIDGET_ACTIVE;
                        widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
                        widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
                        ui.add(
                            egui::Button::new(egui::RichText::new(&value).monospace().size(11.5))
                                .corner_radius(6)
                                .min_size(Vec2::new(row_width, MODAL_CONTROL_HEIGHT)),
                        )
                    })
                    .inner;
                if row.clicked() {
                    copied = Some(value);
                }
            }

            // Footer: centered primary close action with extra breathing room below.
            ui.add_space(14.0);
            ui.vertical_centered(|ui| {
                if primary_button(ui, "Done").clicked() {
                    done = true;
                }
            });
            ui.add_space(6.0);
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
            egui::Area::new(egui::Id::unique("error-toast"))
                .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 68.0))
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(ERROR_BG)
                        .stroke(Stroke::new(1.0, ERROR_STROKE))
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
                egui::Area::new(egui::Id::unique("success-toast"))
                    .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -42.0))
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(TOAST_BG)
                            .stroke(Stroke::new(1.0, EDGE))
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                // Shrink-wrap to the message's natural width, like the error
                                // toast. A bare label would wrap inside the Area's width,
                                // which egui persists from a previous, shorter toast.
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(message).color(TEXT));
                                });
                            });
                    });
                ctx.request_repaint_after(Duration::from_millis(100));
            } else {
                self.toast = None;
            }
        }
    }
}

/// Gives dialogs a centered starting position while keeping them freely draggable.
fn modal_default_pos(ctx: &egui::Context) -> Pos2 {
    ctx.content_rect().center() + Vec2::new(0.0, -36.0)
}

/// Builds the shared rounded, softly shadowed modal frame with the given inner margin.
fn modal_frame(ctx: &egui::Context, inner_margin: i8) -> egui::Frame {
    egui::Frame::window(&ctx.global_style())
        .fill(PANEL_BG)
        .stroke(Stroke::new(1.0, EDGE))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(inner_margin))
        .shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 30,
            spread: 0,
            color: Color32::from_black_alpha(110),
        })
}

/// Sets generous spacing and a fixed content width so modals never grow frame to frame.
fn prepare_modal(ui: &mut egui::Ui, width: f32) {
    ui.set_width(width);
    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
    ui.spacing_mut().interact_size.y = MODAL_CONTROL_HEIGHT;
    ui.spacing_mut().button_padding = Vec2::new(10.0, 5.0);
}

/// Paints a quiet uppercase caption above a group of controls.
fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(10.0)
            .strong()
            .color(MUTED),
    );
}

/// Renders a compact two-column key/description table for the shortcuts reference.
/// Keys are emphasized in the accent color; descriptions stay in body text.
fn shortcut_grid(ui: &mut egui::Ui, id: &str, shortcuts: &[(&str, &str)]) {
    egui::Grid::new(id)
        .spacing(Vec2::new(16.0, 6.0))
        .show(ui, |ui| {
            for (key, description) in shortcuts {
                ui.label(egui::RichText::new(*key).strong().size(11.5).color(ACCENT));
                ui.label(egui::RichText::new(*description).size(11.5).color(TEXT));
                ui.end_row();
            }
        });
}

/// Styled button helper so modal actions share hover/active feedback and corner radius.
#[allow(clippy::too_many_arguments)]
fn styled_button(
    ui: &mut egui::Ui,
    label: &str,
    text_color: Color32,
    idle: Color32,
    hover: Color32,
    active: Color32,
    stroke: Stroke,
    min_size: Vec2,
) -> egui::Response {
    ui.scope(|ui| {
        let widgets = &mut ui.style_mut().visuals.widgets;
        widgets.inactive.weak_bg_fill = idle;
        widgets.inactive.bg_stroke = stroke;
        widgets.inactive.fg_stroke = Stroke::new(1.0, text_color);
        widgets.hovered.weak_bg_fill = hover;
        widgets.hovered.bg_stroke = stroke;
        widgets.hovered.fg_stroke = Stroke::new(1.0, text_color);
        widgets.active.weak_bg_fill = active;
        widgets.active.bg_stroke = stroke;
        widgets.active.fg_stroke = Stroke::new(1.0, text_color);
        ui.add(
            egui::Button::new(egui::RichText::new(label).color(text_color))
                .corner_radius(7)
                .min_size(min_size),
        )
    })
    .inner
}

/// Accent-filled primary action used for the Done footer control.
fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    styled_button(
        ui,
        label,
        ON_ACCENT,
        ACCENT,
        ACCENT_HOVER,
        ACCENT_ACTIVE,
        Stroke::NONE,
        Vec2::new(88.0, 30.0),
    )
}

/// Neutral bordered secondary action.
fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    styled_button(
        ui,
        label,
        TEXT,
        PANEL_HI,
        WIDGET_HOVER,
        WIDGET_ACTIVE,
        Stroke::new(1.0, EDGE),
        Vec2::new(116.0, 24.0),
    )
}

/// Secondary action with an explicit width, for inline form rows.
fn secondary_fixed_button(ui: &mut egui::Ui, label: &str, width: f32) -> egui::Response {
    styled_button(
        ui,
        label,
        TEXT,
        PANEL_HI,
        WIDGET_HOVER,
        WIDGET_ACTIVE,
        Stroke::new(1.0, EDGE),
        Vec2::new(width, MODAL_CONTROL_HEIGHT),
    )
}

/// Destructive confirmation action for resetting settings.
fn danger_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    styled_button(
        ui,
        label,
        DANGER_TEXT,
        DANGER,
        DANGER_HOVER,
        DANGER_ACTIVE,
        Stroke::new(1.0, DANGER_STROKE),
        Vec2::new(140.0, 24.0),
    )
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
