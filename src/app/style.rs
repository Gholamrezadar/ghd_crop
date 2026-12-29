use super::*;

/// Applies the app's restrained dark palette and compact typography to egui.
/// Every color comes from `theme.rs` so the whole UI can be retuned in one place.
pub(super) fn set_visual_style(ctx: &egui::Context) {
    // 0.38 follows the OS theme by default; pin dark so the restrained palette
    // below is always the one in use (the app is dark-only).
    ctx.set_theme(egui::Theme::Dark);
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = APP_BG;
    style.visuals.window_fill = PANEL_BG;
    style.visuals.window_highlight_topmost = false;
    style.visuals.widgets.open.bg_fill = PANEL_BG;
    style.visuals.widgets.open.weak_bg_fill = PANEL_BG;
    style.visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals.extreme_bg_color = EXTREME_BG;
    style.visuals.faint_bg_color = PANEL_BG;
    style.visuals.widgets.noninteractive.bg_fill = PANEL_BG;
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals.widgets.inactive.bg_fill = PANEL_HI;
    style.visuals.widgets.inactive.weak_bg_fill = PANEL_HI;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals.widgets.hovered.bg_fill = WIDGET_HOVER;
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    style.visuals.widgets.active.bg_fill = WIDGET_ACTIVE;
    style.visuals.selection.bg_fill = ACCENT;
    style.visuals.window_corner_radius = egui::CornerRadius::same(10);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(8);
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(16.0));
    ctx.set_style_of(egui::Theme::Dark, style);
}
