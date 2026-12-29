//! Central UI palette for the whole app.
//!
//! Every structural surface (canvas, toolbar, status bar, panels, fields, borders)
//! is a neutral gray so the workspace reads as gray rather than blue-tinted.
//! Only deliberate accents keep color: the blue `ACCENT` family for selection and
//! primary actions, and the red `DANGER` family for destructive confirmations.
//! Adjust any value here and the entire UI follows — modules never hardcode colors.

use eframe::egui::Color32;

// --- Structural surfaces -------------------------------------------------

/// Canvas backdrop painted beneath the transparency checkerboard.
pub const APP_BG: Color32 = Color32::from_rgb(19, 19, 19);
/// Toolbar, status bar, and modal window backgrounds.
pub const PANEL_BG: Color32 = Color32::from_rgb(30, 30, 30);
/// Raised surfaces: hovered toolbar buttons, secondary-button idle fill.
pub const PANEL_HI: Color32 = Color32::from_rgb(42, 42, 42);
/// Borders, strokes, and dividers.
pub const EDGE: Color32 = Color32::from_rgb(58, 58, 58);
/// Recessed field background inside modals (hex input, copy rows, notices).
pub const FIELD_BG: Color32 = Color32::from_rgb(25, 25, 25);
/// Darkest surface, used for extreme-background widgets.
pub const EXTREME_BG: Color32 = Color32::from_rgb(15, 15, 15);

// --- Text ----------------------------------------------------------------

/// Primary body text.
pub const TEXT: Color32 = Color32::from_rgb(232, 232, 232);
/// Secondary text: labels, hints, icon tint at rest.
pub const MUTED: Color32 = Color32::from_rgb(150, 150, 150);
/// Faintest text: canvas sub-hints and the status-bar navigation hint.
pub const FAINT: Color32 = Color32::from_rgb(108, 108, 108);

// --- Accent (intentionally colored) --------------------------------------

/// Blue accent for selection, primary actions, and shortcut keys.
pub const ACCENT: Color32 = Color32::from_rgb(110, 167, 255);
/// Lighter accent for hovered primary buttons.
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(139, 187, 255);
/// Darker accent for pressed primary buttons.
pub const ACCENT_ACTIVE: Color32 = Color32::from_rgb(86, 145, 235);
/// Text drawn on top of the accent color.
pub const ON_ACCENT: Color32 = Color32::from_rgb(16, 16, 16);

// --- Widget states ---------------------------------------------------------

/// Hovered widget fill.
pub const WIDGET_HOVER: Color32 = Color32::from_rgb(57, 57, 57);
/// Pressed/active widget fill.
pub const WIDGET_ACTIVE: Color32 = Color32::from_rgb(70, 70, 70);
/// Lighter border used on hovered widgets.
pub const HOVER_STROKE: Color32 = Color32::from_rgb(84, 84, 84);
/// Border around the background-color swatch in the toolbar.
pub const SWATCH_BORDER: Color32 = Color32::from_rgb(130, 130, 130);

// --- Canvas ----------------------------------------------------------------

/// Checkerboard base color (transparency indicator).
pub const CHECKER_BASE: Color32 = Color32::from_rgb(23, 23, 23);
/// Checkerboard light tile color.
pub const CHECKER_TILE: Color32 = Color32::from_rgb(27, 27, 27);
/// Translucent crop outline. Premultiplied from gray 88 @ alpha 178 because
/// egui's `from_rgba_unmultiplied` is not a const fn.
pub const CROP_LINE: Color32 = Color32::from_rgba_premultiplied(61, 61, 61, 178);
/// Translucent rule-of-thirds guides. Premultiplied from gray 88 @ alpha 77.
pub const CROP_GUIDE: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 77);
/// Crop corner/edge grips. Deliberately lighter than the outline so the handles
/// read as the interactive part of the overlay.
pub const CROP_GRIP: Color32 = Color32::from_rgb(175, 175, 175);

// --- Danger (intentionally colored) ----------------------------------------

/// Destructive action fill.
pub const DANGER: Color32 = Color32::from_rgb(170, 62, 72);
/// Destructive action hover fill.
pub const DANGER_HOVER: Color32 = Color32::from_rgb(196, 78, 88);
/// Destructive action pressed fill.
pub const DANGER_ACTIVE: Color32 = Color32::from_rgb(144, 52, 60);
/// Destructive action border.
pub const DANGER_STROKE: Color32 = Color32::from_rgb(205, 100, 108);
/// Destructive action text.
pub const DANGER_TEXT: Color32 = Color32::from_rgb(255, 242, 243);

// --- Toasts ------------------------------------------------------------------

/// Error toast background and border.
pub const ERROR_BG: Color32 = Color32::from_rgb(94, 42, 48);
pub const ERROR_STROKE: Color32 = Color32::from_rgb(181, 80, 87);
/// Success toast background (border reuses `EDGE`).
pub const TOAST_BG: Color32 = Color32::from_rgb(42, 42, 42);
