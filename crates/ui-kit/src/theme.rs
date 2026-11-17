//! Palette and global style — modern desktop app look.
//!
//! OWNER: worker W2. Keep this the single source of colour truth; views must
//! not hard-code `Color32::from_rgb` outside this module.

use egui::{Color32, Context, FontFamily, FontId, Margin, Shadow, TextStyle, Vec2};

// ── Surface colours ──────────────────────────────────────────────────────────

pub const BG: Color32 = Color32::from_rgb(0x10, 0x12, 0x16);
pub const PANEL: Color32 = Color32::from_rgb(0x16, 0x19, 0x1e);
pub const PANEL_ALT: Color32 = Color32::from_rgb(0x1c, 0x1f, 0x26);
pub const SURFACE: Color32 = Color32::from_rgb(0x22, 0x26, 0x2e);
pub const BORDER: Color32 = Color32::from_rgb(0x2e, 0x33, 0x3d);
pub const BORDER_LIGHT: Color32 = Color32::from_rgb(0x3a, 0x40, 0x4c);

// ── Text colours ─────────────────────────────────────────────────────────────

pub const TEXT: Color32 = Color32::from_rgb(0xec, 0xed, 0xf0);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xb0, 0xb5, 0xbe);
pub const MUTED: Color32 = Color32::from_rgb(0x7c, 0x85, 0x92);

// ── Accent / status colours ──────────────────────────────────────────────────

pub const ACCENT: Color32 = Color32::from_rgb(0x58, 0xa6, 0xff);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x17, 0x2a, 0x45);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x1f, 0x38, 0x5c);
pub const GREEN: Color32 = Color32::from_rgb(0x56, 0xd3, 0x64);
pub const GREEN_DIM: Color32 = Color32::from_rgb(0x14, 0x30, 0x1a);
pub const YELLOW: Color32 = Color32::from_rgb(0xe3, 0xb3, 0x41);
pub const RED: Color32 = Color32::from_rgb(0xf0, 0x6e, 0x6e);
pub const RED_DIM: Color32 = Color32::from_rgb(0x3a, 0x17, 0x17);

// ── Layout constants ─────────────────────────────────────────────────────────

pub const ROW_HEIGHT: f32 = 30.0;
pub const ICON_SIZE: f32 = 14.0;

pub fn apply(ctx: &Context) {
    ctx.set_theme(egui::ThemePreference::Dark);

    ctx.all_styles_mut(|style| {
        style.visuals = visuals();

        // Use proportional (sans-serif) for UI, monospace only for code/logs
        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(15.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (
                TextStyle::Monospace,
                FontId::new(12.5, FontFamily::Monospace),
            ),
            (
                TextStyle::Button,
                FontId::new(13.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(11.5, FontFamily::Proportional),
            ),
        ]
        .into_iter()
        .collect();

        // Generous spacing — feels like a real desktop app
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(12.0, 5.0);
        style.spacing.window_margin = Margin::same(16);
        style.spacing.menu_margin = Margin::same(8);
        style.spacing.indent = 18.0;

        // Rounded everything
        style.visuals.window_corner_radius = 10.0.into();
        style.visuals.menu_corner_radius = 8.0.into();

        // Window/popup shadows
        style.visuals.window_shadow = Shadow {
            offset: [0, 4],
            blur: 20,
            spread: 2,
            color: Color32::from_black_alpha(100),
        };
        style.visuals.popup_shadow = Shadow {
            offset: [0, 2],
            blur: 12,
            spread: 1,
            color: Color32::from_black_alpha(80),
        };
    });
}

fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(0x0a, 0x0c, 0x10);
    v.faint_bg_color = PANEL_ALT;
    v.code_bg_color = PANEL_ALT;
    v.selection.bg_fill = ACCENT_DIM;
    v.selection.stroke.color = TEXT;
    v.hyperlink_color = ACCENT;
    v.window_stroke.color = BORDER;

    // Non-interactive (labels, frames)
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.fg_stroke.color = TEXT;
    v.widgets.noninteractive.bg_stroke.color = BORDER;
    v.widgets.noninteractive.corner_radius = 6.0.into();

    // Inactive buttons
    v.widgets.inactive.bg_fill = SURFACE;
    v.widgets.inactive.fg_stroke.color = TEXT;
    v.widgets.inactive.bg_stroke.color = BORDER;
    v.widgets.inactive.corner_radius = 6.0.into();

    // Hovered
    v.widgets.hovered.bg_fill = ACCENT_HOVER;
    v.widgets.hovered.fg_stroke.color = TEXT;
    v.widgets.hovered.bg_stroke.color = ACCENT;
    v.widgets.hovered.corner_radius = 6.0.into();

    // Active / pressed
    v.widgets.active.bg_fill = ACCENT_DIM;
    v.widgets.active.fg_stroke.color = ACCENT;
    v.widgets.active.corner_radius = 6.0.into();

    // Open (expanded menus, etc.)
    v.widgets.open.bg_fill = SURFACE;
    v.widgets.open.fg_stroke.color = ACCENT;
    v.widgets.open.corner_radius = 6.0.into();

    v.striped = false;
    v
}
