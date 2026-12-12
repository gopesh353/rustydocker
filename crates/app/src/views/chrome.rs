//! Window chrome: title bar, left rail, status bar, toasts.
//!
//! Everything here is pointer-first. There are no keyboard hints: actions are
//! reachable from visible buttons, and the status bar explains what to do next
//! in plain language.

use docker_core::Panel;
use gpui::prelude::*;
use gpui::{App, Context, px};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;

const RAIL_ITEMS: &[(Panel, &str, &str)] = &[
    (Panel::Projects, "Projects", "icons/folder-tree.svg"),
    (Panel::Containers, "Containers", "icons/container.svg"),
    (Panel::Images, "Images", "icons/boxes.svg"),
    (Panel::Volumes, "Volumes", "icons/hard-drive.svg"),
    (Panel::Networks, "Networks", "icons/network.svg"),
];

pub fn title_bar(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let theme_label = if app.state.mode.is_dark() {
        "Theme: Dark"
    } else {
        "Theme: Light"
    };
    gpui_kit::component::TitleBar::new()
        .child(
            w::h_flex()
                .items_center()
                .gap_2()
                .px_3()
                .child(
                    gpui::img("app-logo.png")
                        .w(px(20.0))
                        .h(px(20.0))
                        .flex_none(),
                )
                .child(
                    gpui::div()
                        .text_size(px(ui_kit::theme::SIZE_BASE))
                        .font_weight(gpui::FontWeight::from(ui_kit::theme::WEIGHT_BOLD))
                        .child("rustydocker"),
                ),
        )
        .child(
            w::h_flex()
                .flex_1()
                .justify_end()
                .gap_2()
                .px_3()
                // Keep the title-bar buttons clickable: without this the bar's
                // window-drag handler would treat a press on a button as a drag.
                .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                    window.prevent_default()
                })
                .child(
                    w::button("titlebar-theme", theme_label, w::Btn::Ghost, cx)
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_theme(cx, window))),
                )
                .when(app.state.engine.is_some(), |bar| {
                    bar.child(
                        w::button_icon(
                            "titlebar-cleanup",
                            "icons/trash.svg",
                            "Clean up",
                            w::Btn::Ghost,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_bulk(cx))),
                    )
                })
                .child(
                    w::button_icon(
                        "titlebar-settings",
                        "icons/settings.svg",
                        "Settings",
                        w::Btn::Ghost,
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.open_config(cx))),
                )
                .child(
                    w::button_icon(
                        "titlebar-help",
                        "icons/circle-question-mark.svg",
                        "Help",
                        w::Btn::Ghost,
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_help = true;
                        cx.notify();
                    })),
                ),
        )
}

pub fn rail(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let t = cx.theme().clone();
    let active = app.state.active;
    let muted = t.muted;
    let mut rail = w::v_flex()
        .w(ui_kit::theme::RAIL_WIDTH)
        .h_full()
        .flex_none()
        .bg(t.sidebar)
        .border_r_1()
        .border_color(t.sidebar_border)
        .py_3();

    rail = rail.child(
        w::h_flex()
            .px_4()
            .pb_2()
            .child(w::section_label("workspace", cx)),
    );

    for (panel, title, icon) in RAIL_ITEMS.iter() {
        let panel = *panel;
        let is_active = panel == active;
        let count = if panel == Panel::Projects {
            super::projects::project_rows(app).len()
        } else {
            app.state.panel_len(panel)
        };
        let (fg, bg) = if is_active {
            (t.foreground, t.muted)
        } else {
            (t.muted_foreground, gpui::transparent_black())
        };
        let icon_color = if is_active {
            t.foreground
        } else {
            t.muted_foreground
        };
        rail = rail.child(
            gpui::div()
                .id(gpui::ElementId::Name(format!("rail-{title}").into()))
                .mx_2()
                .my(px(1.0))
                .px_2()
                .h(px(34.0))
                .rounded(px(6.0))
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .bg(bg)
                .text_color(fg)
                .border_l_2()
                .border_color(if is_active {
                    t.foreground
                } else {
                    gpui::transparent_black()
                })
                .hover(move |s| s.bg(muted))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.focus_panel(panel, cx, window)),
                )
                .child(w::svg_icon(icon, 16.0, icon_color))
                .child(
                    gpui::div()
                        .flex_1()
                        .text_size(px(ui_kit::theme::SIZE_BASE))
                        .child(*title),
                )
                .child(w::count_badge(count, cx)),
        );
    }

    rail = rail.child(gpui::div().flex_1());
    rail = rail.child(w::hairline(cx).mx_3().my_2());
    let (engine_status, engine) = match (&app.state.engine, &app.state.error) {
        (_, Some(_)) => (w::Status::Error, "Docker not connected".to_string()),
        (Some(engine), None) => (w::Status::Ok, engine.clone()),
        (None, None) => (w::Status::Warn, "Connecting to Docker…".to_string()),
    };
    rail.child(
        w::v_flex()
            .px_4()
            .gap_1()
            .child(
                w::h_flex()
                    .gap_2()
                    .items_center()
                    .child(w::status_dot(engine_status, cx))
                    .child(
                        gpui::div()
                            .text_size(px(12.0))
                            .text_color(t.muted_foreground)
                            .truncate()
                            .child(engine),
                    ),
            )
            .child(
                gpui::div()
                    .text_size(px(11.0))
                    .text_color(t.muted_foreground)
                    .child(format!("rustydocker {}", env!("CARGO_PKG_VERSION"))),
            ),
    )
}

pub fn status_bar(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let t = cx.theme().clone();
    let panel = app.state.active;
    let (conn, conn_status) = if app.state.busy {
        ("working…".to_string(), w::Status::Warn)
    } else if app.state.error.is_some() {
        ("disconnected".to_string(), w::Status::Error)
    } else if app.state.engine.is_some() {
        ("connected".to_string(), w::Status::Ok)
    } else {
        ("connecting…".to_string(), w::Status::Warn)
    };
    let layout_label = format!("View: {}", app.state.screen_mode.label());
    w::h_flex()
        .h(ui_kit::theme::STATUS_HEIGHT)
        .w_full()
        .flex_none()
        .px_3()
        .items_center()
        .gap_3()
        .bg(t.background)
        .border_t_1()
        .border_color(t.border)
        .child(
            gpui::div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(11.0))
                .text_color(t.muted_foreground)
                .child(panel_hint(panel)),
        )
        .child(legend(cx))
        .when(panel == Panel::Containers, |d| {
            d.child(
                w::button("status-layout", &layout_label, w::Btn::Ghost, cx)
                    .h(px(22.0))
                    .on_click(cx.listener(|this, _, _, cx| this.cycle_screen_mode(cx))),
            )
        })
        .child(
            gpui::div()
                .text_size(px(11.0))
                .text_color(t.muted_foreground)
                .child(format!(
                    "Refreshes every {:.1}s",
                    app.state.config.refresh_ms as f32 / 1000.0
                )),
        )
        .child(w::status_tag(conn_status, conn, cx))
}

fn legend(cx: &App) -> gpui::Div {
    let t = cx.theme();
    let item = |status: w::Status, label: &'static str, cx: &App| {
        w::h_flex()
            .gap_1()
            .items_center()
            .child(w::status_dot(status, cx))
            .child(
                gpui::div()
                    .text_size(px(11.0))
                    .text_color(t.muted_foreground)
                    .child(label),
            )
    };
    w::h_flex()
        .gap_3()
        .items_center()
        .child(item(w::Status::Ok, "running", cx))
        .child(item(w::Status::Warn, "paused", cx))
        .child(item(w::Status::Idle, "stopped", cx))
}

fn panel_hint(panel: Panel) -> &'static str {
    match panel {
        Panel::Projects => "Click a project, then use Start, Stop or View logs.",
        Panel::Containers => "Click a container to see its logs, stats and controls.",
        Panel::Images => "Click an image to see its layers.",
        Panel::Volumes => "Volumes keep data after a container is removed.",
        Panel::Networks => "Networks let containers talk to each other.",
    }
}

pub fn toasts(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let t = cx.theme().clone();
    let mut col = w::v_flex()
        .absolute()
        .bottom_8()
        .right_4()
        .gap_2()
        .w(px(360.0));
    for (i, toast) in app.state.toasts.iter().enumerate() {
        let color = w::status_color(
            if toast.error {
                w::Status::Error
            } else {
                w::Status::Ok
            },
            cx,
        );
        col = col.child(
            w::h_flex()
                .id(gpui::ElementId::Name(format!("toast-{i}").into()))
                .px_3()
                .py_2()
                .rounded(px(8.0))
                .bg(t.popover)
                .border_1()
                .border_color(t.border)
                .gap_2()
                .items_center()
                .child(
                    gpui::div()
                        .size(px(6.0))
                        .rounded_full()
                        .bg(color)
                        .flex_none(),
                )
                .child(gpui::div().text_size(px(12.0)).child(toast.text.clone())),
        );
    }
    col
}
