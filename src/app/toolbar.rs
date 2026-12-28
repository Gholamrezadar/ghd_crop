use super::*;

#[derive(Clone, Copy)]
pub(super) enum ToolbarIcon {
    New,
    Paste,
    Save,
    Settings,
    Crop,
    Reset,
}

const ICON_TEXTURE_SIZE: u32 = 64;
const ICON_DRAW_SIZE: f32 = 18.0;
const ICON_REST_ALPHA: u8 = 170;
const ICON_HOVER_ALPHA: u8 = 235;

/// Holds the rasterized SVG toolbar icons so they are decoded once at startup.
pub(super) struct ToolbarIcons {
    new: Option<egui::TextureHandle>,
    paste: Option<egui::TextureHandle>,
    save: Option<egui::TextureHandle>,
    settings: Option<egui::TextureHandle>,
    crop: Option<egui::TextureHandle>,
    reset: Option<egui::TextureHandle>,
}

impl ToolbarIcons {
    /// Rasterizes the bundled SVG assets into tintable white textures.
    pub(super) fn load(ctx: &egui::Context) -> Self {
        Self {
            new: load_icon(ctx, "new", include_str!("../../assets/icons/new.svg")),
            paste: load_icon(ctx, "paste", include_str!("../../assets/icons/paste.svg")),
            save: load_icon(ctx, "save", include_str!("../../assets/icons/save.svg")),
            settings: load_icon(
                ctx,
                "settings",
                include_str!("../../assets/icons/settings.svg"),
            ),
            crop: load_icon(ctx, "crop", include_str!("../../assets/icons/crop.svg")),
            reset: load_icon(ctx, "reset", include_str!("../../assets/icons/reset.svg")),
        }
    }

    /// Returns the texture for a toolbar action, if its SVG decoded successfully.
    fn texture(&self, icon: ToolbarIcon) -> Option<&egui::TextureHandle> {
        match icon {
            ToolbarIcon::New => self.new.as_ref(),
            ToolbarIcon::Paste => self.paste.as_ref(),
            ToolbarIcon::Save => self.save.as_ref(),
            ToolbarIcon::Settings => self.settings.as_ref(),
            ToolbarIcon::Crop => self.crop.as_ref(),
            ToolbarIcon::Reset => self.reset.as_ref(),
        }
    }
}

impl GhdCropApp {
    /// Draws the compact toolbar; icon actions expose labels and shortcuts on hover.
    pub(super) fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar")
            .exact_height(40.0)
            .frame(
                egui::Frame::new()
                    .fill(PANEL_BG)
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .stroke(Stroke::new(1.0, EDGE)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if toolbar_button(ui, &self.icons, ToolbarIcon::New, "New / clear", "Ctrl+N")
                        .clicked()
                    {
                        self.source = None;
                        self.texture = None;
                        self.preview = None;
                        self.preview_texture = None;
                        self.preview_key = None;
                        self.preview_settings = None;
                        self.crop_mode = false;
                        self.error = None;
                    }
                    if toolbar_button(
                        ui,
                        &self.icons,
                        ToolbarIcon::Paste,
                        "Paste image from clipboard",
                        "Ctrl+V",
                    )
                    .clicked()
                    {
                        if let Err(error) = self.paste_from_clipboard(ctx) {
                            self.error = Some(error);
                        }
                    }
                    if toolbar_button(ui, &self.icons, ToolbarIcon::Save, "Save image", "Ctrl+S")
                        .clicked()
                    {
                        self.save();
                    }
                    ui.separator();
                    if toolbar_button(
                        ui,
                        &self.icons,
                        ToolbarIcon::Settings,
                        "Export format and resolution",
                        "",
                    )
                    .clicked()
                    {
                        self.show_settings = true;
                    }
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Padding").size(10.5).color(MUTED));
                    let padding = ui.add(
                        egui::DragValue::new(&mut self.settings.padding)
                            .range(-8192..=8192)
                            .suffix(" px")
                            .speed(1),
                    );
                    padding.on_hover_text("Positive adds a border; negative crops inward");
                    if toolbar_button(
                        ui,
                        &self.icons,
                        ToolbarIcon::Crop,
                        "Crop · double-click to finish",
                        "",
                    )
                    .clicked()
                    {
                        if self.source.is_some() {
                            self.set_crop_mode(!self.crop_mode, ctx);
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
                        if toolbar_button(
                            ui,
                            &self.icons,
                            ToolbarIcon::Reset,
                            "Reset all settings",
                            "",
                        )
                        .clicked()
                        {
                            self.show_reset_confirm = true;
                        }
                    });
                });
            });
    }
}

/// Creates a compact icon button with an accessible label and optional keyboard shortcut.
fn toolbar_button(
    ui: &mut egui::Ui,
    icons: &ToolbarIcons,
    icon: ToolbarIcon,
    label: &str,
    shortcut: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::click());
    let response = response.on_hover_text(if shortcut.is_empty() {
        label.to_string()
    } else {
        format!("{label}  ·  {shortcut}")
    });
    let background = if response.hovered() {
        PANEL_HI
    } else {
        PANEL_BG
    };
    // Borderless buttons: the fill alone highlights them on hover.
    ui.painter().rect_filled(rect, 6.0, background);
    // Draw the rasterized SVG icon, tinted to match text colors and hover state.
    if let Some(texture) = icons.texture(icon) {
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(ICON_DRAW_SIZE));
        ui.painter().image(
            texture.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            if response.hovered() {
                Color32::from_rgba_unmultiplied(255, 255, 255, ICON_HOVER_ALPHA)
            } else {
                Color32::from_rgba_unmultiplied(MUTED.r(), MUTED.g(), MUTED.b(), ICON_REST_ALPHA)
            },
        );
    }
    response
}

/// Rasterizes an SVG icon string into a tintable white RGBA image.
fn rasterize_icon(svg: &str) -> Result<egui::ColorImage, String> {
    // The bundled icons use `currentColor`; resolve it to white so egui can tint the texture.
    let svg = svg
        .replace("currentColor", "#FFFFFF")
        // Thin the bundled 2px feather strokes so they stay delicate at toolbar size.
        .replace("stroke-width=\"2\"", "stroke-width=\"1.5\"");
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default())
        .map_err(|error| format!("invalid SVG: {error}"))?;
    let size = tree.size();
    let max_dimension = size.width().max(size.height());
    if max_dimension <= 0.0 {
        return Err("SVG has zero dimensions".into());
    }
    let scale = ICON_TEXTURE_SIZE as f32 / max_dimension;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(ICON_TEXTURE_SIZE, ICON_TEXTURE_SIZE)
        .ok_or_else(|| "could not allocate icon pixmap".to_string())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let mut rgba = pixmap.take();
    // resvg returns premultiplied alpha; convert to straight alpha for egui texture upload.
    for pixel in rgba.chunks_exact_mut(4) {
        let alpha = pixel[3];
        if alpha == 0 {
            pixel.copy_from_slice(&[0, 0, 0, 0]);
        } else if alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u16::from(*channel) * 255 + u16::from(alpha) / 2) / u16::from(alpha))
                    .min(255) as u8;
            }
        }
    }
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [ICON_TEXTURE_SIZE as usize; 2],
        &rgba,
    ))
}

/// Uploads one bundled SVG icon as a GPU texture, reporting decode failures without crashing.
fn load_icon(ctx: &egui::Context, name: &str, svg: &str) -> Option<egui::TextureHandle> {
    match rasterize_icon(svg) {
        Ok(image) => Some(ctx.load_texture(
            format!("toolbar-icon-{name}"),
            image,
            egui::TextureOptions::LINEAR,
        )),
        Err(error) => {
            eprintln!("Could not load {name} icon: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ensures every bundled toolbar SVG decodes and produces visible pixels.
    #[test]
    fn bundled_icons_rasterize_to_visible_glyphs() {
        for (name, svg) in [
            ("new", include_str!("../../assets/icons/new.svg")),
            ("paste", include_str!("../../assets/icons/paste.svg")),
            ("save", include_str!("../../assets/icons/save.svg")),
            ("settings", include_str!("../../assets/icons/settings.svg")),
            ("crop", include_str!("../../assets/icons/crop.svg")),
            ("reset", include_str!("../../assets/icons/reset.svg")),
        ] {
            let image = rasterize_icon(svg).unwrap_or_else(|error| panic!("{name}: {error}"));
            let visible = image.pixels.iter().filter(|pixel| pixel.a() > 0).count();
            assert!(visible > 0, "{name} icon rendered empty");
        }
    }
}
