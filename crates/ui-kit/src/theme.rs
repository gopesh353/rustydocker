//! Monochrome theme: deep black by default, paper light available.
//!
//! The interface is strictly black, white and grey. The only colour in the UI
//! is reserved for small status dots (running / paused / stopped), so a
//! first-time Docker user can read state at a glance without the rest of the
//! screen competing for attention.

use gpui::{App, Hsla, Pixels, SharedString, px, rgb};
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}

impl Mode {
    fn kit(self) -> ThemeMode {
        match self {
            Mode::Dark => ThemeMode::Dark,
            Mode::Light => ThemeMode::Light,
        }
    }
    pub fn is_dark(self) -> bool {
        matches!(self, Mode::Dark)
    }
}

pub const UI_FONT: &str = "Inter";
pub const MONO_FONT: &str = "JetBrains Mono";

// OpenCode app type design language: Inter (variable) + mono. OpenCode's own
// "OpenMono" ships as WOFF2, which GPUI cannot consume; we bundle JetBrains
// Mono (TTF) for a matching cell-width mono.
const FONTS: &[(&str, &[u8])] = &[
    ("Inter", include_bytes!("../../../assets/fonts/Inter.ttf")),
    (
        "JetBrainsMono-Regular",
        include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"),
    ),
    (
        "JetBrainsMono-Medium",
        include_bytes!("../../../assets/fonts/JetBrainsMono-Medium.ttf"),
    ),
];

/// OpenCode type scale.
pub const SIZE_SMALL: f32 = 13.0;
pub const SIZE_BASE: f32 = 14.0;
pub const SIZE_LARGE: f32 = 16.0;
pub const SIZE_XLARGE: f32 = 20.0;
pub const WEIGHT_REGULAR: f32 = 440.0;
pub const WEIGHT_MEDIUM: f32 = 530.0;
pub const WEIGHT_BOLD: f32 = 670.0;
pub const LINE_HEIGHT_NORMAL: f32 = 1.30;
pub const TRACKING_TIGHT: f32 = -0.16;
pub const TRACKING_TIGHTEST: f32 = -0.32;

/// Install fonts, then apply the theme. Call once at startup after `gpui_kit::init`.
pub fn install(cx: &mut App, mode: Mode) {
    let _ = cx.text_system().add_fonts(
        FONTS
            .iter()
            .map(|(_, bytes)| std::borrow::Cow::Borrowed(*bytes))
            .collect(),
    );
    apply(cx, mode);
}

/// Re-apply our palette over the kit's complete dark/light defaults.
pub fn apply(cx: &mut App, mode: Mode) {
    Theme::change(mode.kit(), None, cx);
    Theme::update(cx, |t| {
        let dark = mode.is_dark();
        let p = palette(dark);
        t.mode = mode.kit();
        t.font_family = SharedString::from(UI_FONT);
        t.mono_font_family = SharedString::from(MONO_FONT);
        t.font_size = px(SIZE_BASE);
        t.mono_font_size = px(SIZE_SMALL);
        t.radius = px(6.0);
        t.radius_lg = px(10.0);
        t.window_radius = px(0.0);
        t.shadow = false;
        t.focus_ring = true;

        t.background = p.background;
        t.foreground = p.foreground;
        t.muted = p.muted;
        t.muted_foreground = p.muted_foreground;
        t.border = p.border;
        t.accent = p.accent;
        t.accent_foreground = p.accent_foreground;
        t.primary = p.accent;
        t.primary_foreground = p.accent_foreground;
        t.primary_hover = p.accent_hover;
        t.secondary = p.muted;
        t.secondary_foreground = p.foreground;
        t.secondary_hover = p.border;
        t.secondary_active = p.border;
        // Neutral: kit components (such as the window close button) must not
        // paint a coloured surface. Status dots use the `dot_*` helpers below.
        t.danger = p.muted_foreground;
        t.danger_foreground = p.accent_foreground;
        t.danger_hover = p.muted_foreground;
        t.danger_active = p.muted_foreground;
        t.success = p.muted_foreground;
        t.success_foreground = p.accent_foreground;
        t.warning = p.muted_foreground;
        t.warning_foreground = p.accent_foreground;
        t.info = p.accent;
        t.info_foreground = p.accent_foreground;
        t.info_hover = p.accent_hover;
        t.info_active = p.accent_hover;
        t.popover = p.surface;
        t.popover_foreground = p.foreground;
        t.ring = p.accent;
        t.selection = p.selection;
        // Input internals: neutral border and caret, never the kit's blue.
        t.input = p.border;
        t.caret = p.foreground;
        t.list_active = p.muted;
        t.list_active_border = p.border;
        t.scrollbar = p.border;
        t.sidebar = p.surface;
        t.sidebar_foreground = p.foreground;
        t.sidebar_border = p.border;
        t.sidebar_accent = p.muted;
        t.sidebar_accent_foreground = p.foreground;
        t.sidebar_primary = p.accent;
        t.sidebar_primary_foreground = p.accent_foreground;
        t.title_bar = p.surface;
        t.title_bar_border = p.border;
        t.table = p.background;
        t.table_head = p.muted;
        t.table_head_foreground = p.muted_foreground;
        t.table_row_border = p.border;
        t.table_hover = p.muted;
    });
}

/// Toggle dark/light and return the now-active mode.
pub fn toggle(cx: &mut App, current: Mode) -> Mode {
    let next = match current {
        Mode::Dark => Mode::Light,
        Mode::Light => Mode::Dark,
    };
    apply(cx, next);
    next
}

#[derive(Clone, Copy)]
struct Palette {
    background: Hsla,
    surface: Hsla,
    muted: Hsla,
    foreground: Hsla,
    muted_foreground: Hsla,
    border: Hsla,
    accent: Hsla,
    accent_foreground: Hsla,
    accent_hover: Hsla,
    selection: Hsla,
}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// The only coloured pixels in the interface: 6px status dots.
pub fn dot_success(dark: bool) -> Hsla {
    c(if dark { 0x4ADE80 } else { 0x16A34A })
}

pub fn dot_warning(dark: bool) -> Hsla {
    c(if dark { 0xFBBF24 } else { 0xD97706 })
}

pub fn dot_danger(dark: bool) -> Hsla {
    c(if dark { 0xF87171 } else { 0xDC2626 })
}

fn palette(dark: bool) -> Palette {
    if dark {
        // Deep black. Every surface is a step of neutral grey; `accent` is
        // white so primary buttons and selected rows stay monochrome.
        Palette {
            background: c(0x080808),
            surface: c(0x0E0E0E),
            muted: c(0x171717),
            foreground: c(0xF2F2F2),
            muted_foreground: c(0x9A9A9A),
            border: c(0x262626),
            accent: c(0xFFFFFF),
            accent_foreground: c(0x080808),
            accent_hover: c(0xD9D9D9),
            selection: c(0x1F1F1F),
        }
    } else {
        Palette {
            background: c(0xFAFAFA),
            surface: c(0xFFFFFF),
            muted: c(0xF0F0F0),
            foreground: c(0x0A0A0A),
            muted_foreground: c(0x6B6B6B),
            border: c(0xE2E2E2),
            accent: c(0x0A0A0A),
            accent_foreground: c(0xFFFFFF),
            accent_hover: c(0x2A2A2A),
            selection: c(0xE8E8E8),
        }
    }
}

// ---- token accessors for app code -----------------------------------------

pub fn active(cx: &App) -> &Theme {
    cx.theme()
}

pub const RAIL_WIDTH: Pixels = px(216.0);
pub const STATUS_HEIGHT: Pixels = px(28.0);
