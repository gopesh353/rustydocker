//! Minimalist primitives shared across panels.

use gpui::prelude::*;
use gpui::{App, Div, ElementId, Hsla, SharedString, Stateful, px};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::{Icon, IconName, Sizable as _};

// ---- layout ----------------------------------------------------------------

pub fn v_flex() -> Div {
    gpui::div().flex().flex_col()
}

pub fn h_flex() -> Div {
    gpui::div().flex().flex_row()
}

pub fn grow() -> Div {
    gpui::div().flex_1().min_w_0().min_h_0()
}

// ---- surfaces --------------------------------------------------------------

pub fn hairline(cx: &App) -> Div {
    gpui::div()
        .h(px(1.0))
        .w_full()
        .bg(cx.theme().border)
        .flex_none()
}

pub fn v_hairline(cx: &App) -> Div {
    gpui::div()
        .w(px(1.0))
        .h_full()
        .bg(cx.theme().border)
        .flex_none()
}

pub fn card(cx: &App, child: impl IntoElement) -> Div {
    let t = cx.theme();
    gpui::div()
        .border_1()
        .border_color(t.border)
        .bg(t.background)
        .rounded(px(8.0))
        .p_4()
        .child(child)
}

// ---- type ------------------------------------------------------------------

pub fn title(text: impl Into<SharedString>, cx: &App) -> Div {
    gpui::div()
        .text_size(px(crate::theme::SIZE_LARGE))
        .font_weight(gpui::FontWeight::from(crate::theme::WEIGHT_BOLD))
        .text_color(cx.theme().foreground)
        .child(text.into())
}

pub fn label(text: impl Into<SharedString>, cx: &App) -> Div {
    gpui::div()
        .text_size(px(crate::theme::SIZE_BASE))
        .text_color(cx.theme().foreground)
        .child(text.into())
}

pub fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    gpui::div()
        .text_size(px(crate::theme::SIZE_SMALL))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

pub fn section_label(text: impl Into<SharedString>, cx: &App) -> Div {
    let s = text.into().to_uppercase();
    gpui::div()
        .text_size(px(11.0))
        .font_weight(gpui::FontWeight::from(crate::theme::WEIGHT_MEDIUM))
        .text_color(cx.theme().muted_foreground)
        .child(SharedString::from(s))
}

pub fn mono(text: impl Into<SharedString>, cx: &App) -> Div {
    let t = cx.theme();
    gpui::div()
        .font_family(t.mono_font_family.clone())
        .text_size(t.mono_font_size)
        .text_color(t.foreground)
        .child(text.into())
}

// ---- status ----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Warn,
    Error,
    Idle,
    Accent,
}

pub fn status_color(status: Status, cx: &App) -> Hsla {
    let t = cx.theme();
    let dark = t.mode.is_dark();
    match status {
        Status::Ok => crate::theme::dot_success(dark),
        Status::Warn => crate::theme::dot_warning(dark),
        Status::Error => crate::theme::dot_danger(dark),
        Status::Idle => t.muted_foreground,
        Status::Accent => t.primary,
    }
}

pub fn status_dot(status: Status, cx: &App) -> Div {
    gpui::div()
        .size(px(6.0))
        .rounded_full()
        .bg(status_color(status, cx))
        .flex_none()
}

pub fn status_tag(status: Status, text: impl Into<SharedString>, cx: &App) -> Div {
    h_flex()
        .gap_1()
        .items_center()
        .child(status_dot(status, cx))
        .child(
            gpui::div()
                .text_size(px(11.0))
                .text_color(cx.theme().muted_foreground)
                .child(text.into()),
        )
}

pub fn count_badge(n: usize, cx: &App) -> Div {
    gpui::div()
        .text_size(px(11.0))
        .text_color(cx.theme().muted_foreground)
        .child(format!("{n}"))
}

// ---- icons -----------------------------------------------------------------

pub fn svg_icon(path: &'static str, size: f32, color: Hsla) -> gpui::Svg {
    gpui::svg().path(path).size(px(size)).text_color(color)
}

pub fn named_icon(name: IconName, color: Hsla, size: f32) -> Icon {
    Icon::new(name)
        .text_color(color)
        .with_size(gpui_kit::component::Size::Size(px(size)))
}

pub fn icon_button(id: impl Into<ElementId>, path: &'static str, cx: &App) -> Stateful<Div> {
    let t = cx.theme();
    gpui::div()
        .id(id.into())
        .size(px(28.0))
        .rounded(px(5.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_color(t.muted_foreground)
        .hover(move |s| s.bg(t.muted).text_color(t.foreground))
        .child(svg_icon(path, 16.0, t.muted_foreground))
}

// ---- empty state -----------------------------------------------------------

pub fn empty_state(icon: &'static str, title: &str, hint: &str, cx: &App) -> Div {
    let t = cx.theme();
    v_flex()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_2()
        .p_8()
        .child(svg_icon(icon, 28.0, t.muted_foreground))
        .child(
            gpui::div()
                .text_size(px(13.0))
                .text_color(t.foreground)
                .child(SharedString::from(title.to_owned())),
        )
        .child(
            gpui::div()
                .text_size(px(12.0))
                .text_color(t.muted_foreground)
                .child(SharedString::from(hint.to_owned())),
        )
}

// ---- button ----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    Ghost,
    Subtle,
    Accent,
    Danger,
}

fn button_colors(kind: Btn, t: &gpui_kit::component::Theme) -> (Hsla, Hsla, Hsla) {
    match kind {
        // Quiet button: no fill until the pointer is over it.
        Btn::Ghost => (gpui::transparent_black(), t.foreground, t.muted),
        // Neutral filled button for secondary actions.
        Btn::Subtle => (t.muted, t.foreground, t.border),
        // Primary action: white on black in the dark theme.
        Btn::Accent => (t.primary, t.primary_foreground, t.primary_hover),
        // Destructive action, still monochrome. A red dot marks the dialog
        // title so colour stays reserved for status indicators.
        Btn::Danger => (t.foreground, t.background, t.primary_hover),
    }
}

pub fn button(id: impl Into<ElementId>, text: &str, kind: Btn, cx: &App) -> Stateful<Div> {
    let t = cx.theme();
    let (bg, fg, hover) = button_colors(kind, t);
    let border = match kind {
        Btn::Ghost | Btn::Danger => gpui::transparent_black(),
        _ => t.border,
    };
    gpui::div()
        .id(id.into())
        .h(px(30.0))
        .px_3()
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .cursor_pointer()
        .text_size(px(crate::theme::SIZE_SMALL))
        .bg(bg)
        .text_color(fg)
        .border_1()
        .border_color(border)
        .hover(move |s| s.bg(hover))
        .child(SharedString::from(text.to_owned()))
}

/// A button with a leading icon and a plain-language label. Text labels are
/// deliberate: every action is discoverable without memorising an icon.
pub fn button_icon(
    id: impl Into<ElementId>,
    icon: &'static str,
    text: &str,
    kind: Btn,
    cx: &App,
) -> Stateful<Div> {
    let t = cx.theme();
    let (bg, fg, hover) = button_colors(kind, t);
    let border = match kind {
        Btn::Ghost | Btn::Danger => gpui::transparent_black(),
        _ => t.border,
    };
    gpui::div()
        .id(id.into())
        .h(px(30.0))
        .px_3()
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .cursor_pointer()
        .text_size(px(crate::theme::SIZE_SMALL))
        .bg(bg)
        .text_color(fg)
        .border_1()
        .border_color(border)
        .hover(move |s| s.bg(hover))
        .child(svg_icon(icon, 14.0, fg))
        .child(SharedString::from(text.to_owned()))
}
