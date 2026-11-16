//! Palette and global style. One accent, near-black surfaces, monospace only.
//!
//! OWNER: worker W2. Keep this the single source of colour truth; views must
//! not hard-code `Color32::from_rgb` outside this module.

use egui::{Color32, Context, FontFamily, FontId, TextStyle, Vec2};

pub const BG: Color32 = Color32::from_rgb(0x0d, 0x0f, 0x12);
pub const PANEL: Color32 = Color32::from_rgb(0x12, 0x15, 0x1a);
pub const PANEL_ALT: Color32 = Color32::from_rgb(0x16, 0x19, 0x1f);
pub const BORDER: Color32 = Color32::from_rgb(0x23, 0x28, 0x30);
pub const TEXT: Color32 = Color32::from_rgb(0xe6, 0xe8, 0xea);
pub const MUTED: Color32 = Color32::from_rgb(0x7c, 0x85, 0x92);
pub const ACCENT: Color32 = Color32::from_rgb(0x5f, 0xd7, 0xde);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x1d, 0x3c, 0x42);
pub const GREEN: Color32 = Color32::from_rgb(0x7f, 0xd8, 0x8f);
pub const YELLOW: Color32 = Color32::from_rgb(0xe6, 0xc0, 0x7b);
pub const RED: Color32 = Color32::from_rgb(0xf2, 0x7c, 0x7c);

pub fn apply(ctx: &Context) {
    ctx.set_theme(egui::ThemePreference::Dark);

    ctx.all_styles_mut(|style| {
        style.visuals = visuals();
        style.text_styles = [
            (TextStyle::Heading, FontId::new(14.0, FontFamily::Monospace)),
            (TextStyle::Body, FontId::new(12.5, FontFamily::Monospace)),
            (
                TextStyle::Monospace,
                FontId::new(12.5, FontFamily::Monospace),
            ),
            (TextStyle::Button, FontId::new(12.5, FontFamily::Monospace)),
            (TextStyle::Small, FontId::new(10.5, FontFamily::Monospace)),
        ]
        .into_iter()
        .collect();

        style.spacing.item_spacing = Vec2::new(8.0, 4.0);
        style.spacing.button_padding = Vec2::new(8.0, 4.0);
    });
}

fn visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(0x08, 0x0a, 0x0d);
    visuals.faint_bg_color = PANEL_ALT;
    visuals.code_bg_color = PANEL_ALT;
    visuals.selection.bg_fill = ACCENT_DIM;
    visuals.selection.stroke.color = TEXT;
    visuals.hyperlink_color = ACCENT;
    visuals.window_stroke.color = BORDER;
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.fg_stroke.color = TEXT;
    visuals.widgets.noninteractive.bg_stroke.color = BORDER;
    visuals.widgets.inactive.bg_fill = PANEL_ALT;
    visuals.widgets.inactive.fg_stroke.color = TEXT;
    visuals.widgets.inactive.bg_stroke.color = BORDER;
    visuals.widgets.hovered.bg_fill = ACCENT_DIM;
    visuals.widgets.hovered.fg_stroke.color = TEXT;
    visuals.widgets.hovered.bg_stroke.color = ACCENT;
    visuals.widgets.active.bg_fill = ACCENT_DIM;
    visuals.widgets.active.fg_stroke.color = ACCENT;
    visuals.striped = false;
    visuals
}
