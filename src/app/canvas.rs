use super::*;

#[derive(Clone, Copy)]
pub(super) enum CropHandle {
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

impl GhdCropApp {
    /// Draws the image workspace, crop overlay, pixel inspection, and canvas navigation.
    pub(super) fn canvas(&mut self, ui: &mut egui::Ui) {
        // The toolbar/status panels reserve their strips on this Ui's cursor, so the
        // central panel fills only what's left. Context is Arc-backed: cloning it is
        // cheap and lets the closure below keep using `ctx` without fighting the borrow.
        let ctx = ui.ctx().clone();
        self.refresh_preview(&ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(APP_BG).inner_margin(0.0))
            .show(ui, |ui| {
                let rect = ui.available_rect_before_wrap();
                let response = ui.allocate_rect(rect, Sense::click_and_drag());
                let painter = ui.painter_at(rect);
                draw_checkerboard(&painter, rect);

                if let (Some(source), Some(source_texture)) = (&self.source, &self.texture) {
                    let (source_width, source_height) = (source.width(), source.height());
                    // Output size is pure arithmetic, so it is cheap to recompute every frame;
                    // the cached preview texture is stretched to fit instead of being re-sampled.
                    // Invalid sizes are reported by `refresh_preview`, so only the size is needed.
                    let output = output_dimensions(source, &self.settings).ok();
                    let composed = if self.crop_mode {
                        None
                    } else {
                        match (output, self.preview_texture.as_ref()) {
                            (Some((width, height)), Some(texture)) if self.preview.is_some() => {
                                Some((width, height, texture.id()))
                            }
                            _ => None,
                        }
                    };
                    let (display_width, display_height, texture_id) =
                        if let Some((width, height, texture_id)) = composed {
                            (width, height, texture_id)
                        } else {
                            (source_width, source_height, source_texture.id())
                        };
                    // Leave a small inset around fit-to-view images so edge crop grips remain visible.
                    let base_scale = ((rect.width() - 8.0).max(1.0) / display_width as f32)
                        .min((rect.height() - 8.0).max(1.0) / display_height as f32);
                    if self.fullscreen_scale {
                        self.zoom = if display_width as f32 <= rect.width() - 8.0
                            && display_height as f32 <= rect.height() - 8.0
                        {
                            1.0 / base_scale.max(0.001)
                        } else {
                            1.0
                        };
                    }
                    let scale = base_scale * self.zoom;
                    let size =
                        Vec2::new(display_width as f32 * scale, display_height as f32 * scale);
                    let image_rect = Rect::from_center_size(rect.center() + self.pan, size);
                    painter.image(
                        texture_id,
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
                    if self.crop_mode {
                        let crop_rect = Rect::from_min_max(
                            image_rect.min
                                + Vec2::new(crop.x as f32 * scale, crop.y as f32 * scale),
                            image_rect.min
                                + Vec2::new(
                                    (crop.x + crop.width) as f32 * scale,
                                    (crop.y + crop.height) as f32 * scale,
                                ),
                        );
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
                        // `drag_delta` is already the per-frame pointer movement.
                        self.pan += response.drag_delta();
                    }

                    if self.crop_mode {
                        // While adjusting, inspect source pixels behind the crop overlay.
                        if let Some(pointer) = response.hover_pos() {
                            let local = (pointer - image_rect.min) / scale;
                            if local.x >= 0.0
                                && local.y >= 0.0
                                && local.x < source_width as f32
                                && local.y < source_height as f32
                            {
                                let x = local.x.floor() as u32;
                                let y = local.y.floor() as u32;
                                let pixel = source.get_pixel(x, y).0;
                                self.hover_pixel = Some((x, y));
                                self.hover_color = Some(pixel);
                                if response.clicked_by(egui::PointerButton::Primary)
                                    && ctx.input(|input| input.modifiers.alt)
                                {
                                    self.settings.background = pixel;
                                    self.color_hex = format!(
                                        "#{:02X}{:02X}{:02X}",
                                        pixel[0], pixel[1], pixel[2]
                                    );
                                    self.toast("Color picked".into());
                                }
                            } else {
                                self.hover_pixel = None;
                                self.hover_color = None;
                            }
                        } else {
                            self.hover_pixel = None;
                            self.hover_color = None;
                        }
                    } else if let (Some(preview), Some(pointer), Some((out_width, out_height))) =
                        (&self.preview, response.hover_pos(), output)
                    {
                        // The pointer maps to output space; the natural-resolution preview is
                        // sampled proportionally, so stretched previews still report real pixels.
                        let local = (pointer - image_rect.min) / scale;
                        if local.x >= 0.0
                            && local.y >= 0.0
                            && local.x < out_width as f32
                            && local.y < out_height as f32
                        {
                            let x = local.x.floor() as u32;
                            let y = local.y.floor() as u32;
                            let sample_x = (local.x * preview.width() as f32 / out_width as f32)
                                .floor()
                                .clamp(0.0, preview.width() as f32 - 1.0)
                                as u32;
                            let sample_y = (local.y * preview.height() as f32 / out_height as f32)
                                .floor()
                                .clamp(0.0, preview.height() as f32 - 1.0)
                                as u32;
                            let pixel = preview.get_pixel(sample_x, sample_y).0;
                            self.hover_pixel = Some((x, y));
                            self.hover_color = Some(pixel);
                            if response.clicked_by(egui::PointerButton::Primary)
                                && ctx.input(|input| input.modifiers.alt)
                            {
                                self.settings.background = pixel;
                                self.color_hex =
                                    format!("#{:02X}{:02X}{:02X}", pixel[0], pixel[1], pixel[2]);
                                self.toast("Color picked".into());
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
                        FAINT,
                    );
                }

                // Double-click anywhere in the canvas to commit the crop preview and exit editing.
                if self.crop_mode && response.double_clicked_by(egui::PointerButton::Primary) {
                    self.set_crop_mode(false, &ctx);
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
                            self.fullscreen_scale = false;
                        } else if modifiers.alt {
                            self.pan.y += scroll.y;
                            self.fullscreen_scale = false;
                        } else {
                            let factor = (1.0 + scroll.y * 0.002).clamp(0.1, 8.0);
                            self.fullscreen_scale = false;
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

    /// Shows output dimensions, pointer pixel data, and terse navigation hints.
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status")
            .exact_size(26.0)
            // No stroke: the bar is separated from the canvas by its fill alone.
            .frame(
                egui::Frame::new()
                    .fill(PANEL_BG)
                    .inner_margin(egui::Margin::symmetric(12, 3)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(source) = &self.source {
                        let resolution = output_dimensions(source, &self.settings)
                            .map(|(width, height)| format!("{width} × {height}"))
                            .unwrap_or_else(|_| "Invalid output size".into());
                        ui.label(egui::RichText::new(resolution).size(10.5).color(MUTED));
                    } else {
                        ui.label(egui::RichText::new("No image").size(10.5).color(MUTED));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            // Plain ASCII modifier names: the bundled fonts lack the
                            // ⇧/⌥ glyphs (they would render as tofu boxes).
                            egui::RichText::new(
                                "0: fit | Shift/Alt + scroll: pan | Space: fullscreen | Alt+click: pick color",
                            )
                            .size(9.5)
                            .color(FAINT),
                        );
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
}

/// Paints a subdued transparency checkerboard behind the image.
fn draw_checkerboard(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, CHECKER_BASE);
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
                painter.rect_filled(cell, 0.0, CHECKER_TILE);
            }
        }
    }
}

/// Updates the crop from handle drags while enforcing a two-pixel minimum and image bounds.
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

/// Shades excluded pixels and paints the crop outline, thirds guides, and resize grips.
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
    // Lines stay translucent, while the grips use a lighter opaque gray so the
    // interactive handles clearly stand out from the outline.
    painter.rect_stroke(
        crop,
        0.0,
        Stroke::new(1.5, CROP_LINE),
        egui::StrokeKind::Inside,
    );
    // Rule-of-thirds guides stay subtle so the screenshot remains the focal point.
    let guide = Stroke::new(1.0, CROP_GUIDE);
    for fraction in [1.0 / 3.0, 2.0 / 3.0] {
        let x = crop.left() + crop.width() * fraction;
        let y = crop.top() + crop.height() * fraction;
        painter.line_segment(
            [Pos2::new(x, crop.top()), Pos2::new(x, crop.bottom())],
            guide,
        );
        painter.line_segment(
            [Pos2::new(crop.left(), y), Pos2::new(crop.right(), y)],
            guide,
        );
    }
    // Corner grips are bold L chevrons; edge grips are narrow Photoshop-like tabs.
    let grip_stroke = Stroke::new(5.0, CROP_GRIP);
    let arm = 17.0;
    // Half the stroke width: each arm is extended back past the corner by this much so
    // the two bars overlap into a solid L instead of leaving a gap at the outer corner.
    let half = grip_stroke.width / 2.0;
    for (handle, corner) in [
        (CropHandle::TopLeft, crop.left_top()),
        (CropHandle::TopRight, crop.right_top()),
        (CropHandle::BottomLeft, crop.left_bottom()),
        (CropHandle::BottomRight, crop.right_bottom()),
    ] {
        let (sx, sy) = match handle {
            CropHandle::TopLeft => (1.0, 1.0),
            CropHandle::TopRight => (-1.0, 1.0),
            CropHandle::BottomLeft => (1.0, -1.0),
            _ => (-1.0, -1.0),
        };
        // Horizontal arm: starts half a stroke-width before the corner, runs along the edge.
        painter.line_segment(
            [
                corner - Vec2::new(sx * half, 0.0),
                corner + Vec2::new(sx * arm, 0.0),
            ],
            grip_stroke,
        );
        // Vertical arm: same treatment so the corner square is fully filled.
        painter.line_segment(
            [
                corner - Vec2::new(0.0, sy * half),
                corner + Vec2::new(0.0, sy * arm),
            ],
            grip_stroke,
        );
    }
    for (handle, center, size) in [
        (
            CropHandle::Top,
            Pos2::new(crop.center().x, crop.top()),
            Vec2::new(30.0, 7.0),
        ),
        (
            CropHandle::Bottom,
            Pos2::new(crop.center().x, crop.bottom()),
            Vec2::new(30.0, 7.0),
        ),
        (
            CropHandle::Left,
            Pos2::new(crop.left(), crop.center().y),
            Vec2::new(7.0, 30.0),
        ),
        (
            CropHandle::Right,
            Pos2::new(crop.right(), crop.center().y),
            Vec2::new(7.0, 30.0),
        ),
    ] {
        let _ = handle;
        let tab = Rect::from_center_size(center, size);
        painter.rect_filled(tab, 1.5, CROP_GRIP);
    }
}

/// Returns crop corners and edge midpoints in the order expected by hit testing.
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

/// Finds the nearest corner or edge grip, falling back to moving the crop body.
fn nearest_handle(rect: Rect, pointer: Pos2) -> Option<CropHandle> {
    let positions = handle_positions(rect);
    let nearest = positions
        .iter()
        .enumerate()
        .filter_map(|(index, position)| {
            if index == 1 || index == 3 || index == 4 || index == 6 {
                return None;
            }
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
        let edge_hit = [
            (
                Rect::from_center_size(
                    Pos2::new(rect.center().x, rect.top()),
                    Vec2::new(34.0, 14.0),
                ),
                CropHandle::Top,
            ),
            (
                Rect::from_center_size(
                    Pos2::new(rect.center().x, rect.bottom()),
                    Vec2::new(34.0, 14.0),
                ),
                CropHandle::Bottom,
            ),
            (
                Rect::from_center_size(
                    Pos2::new(rect.left(), rect.center().y),
                    Vec2::new(14.0, 34.0),
                ),
                CropHandle::Left,
            ),
            (
                Rect::from_center_size(
                    Pos2::new(rect.right(), rect.center().y),
                    Vec2::new(14.0, 34.0),
                ),
                CropHandle::Right,
            ),
        ];
        edge_hit
            .into_iter()
            .find_map(|(area, handle)| area.contains(pointer).then_some(handle))
            .or_else(|| rect.contains(pointer).then_some(CropHandle::Move))
    }
}
