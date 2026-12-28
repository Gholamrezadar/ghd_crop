use super::*;

/// Applies the app's restrained dark palette and compact typography to egui.
pub(super) fn set_visual_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = APP_BG;
    style.visuals.window_fill = PANEL_BG;
    style.visuals.window_highlight_topmost = false;
    style.visuals.widgets.open.bg_fill = PANEL_BG;
    style.visuals.widgets.open.weak_bg_fill = PANEL_BG;
    style.visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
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
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(16.0));
    ctx.set_style(style);
}
