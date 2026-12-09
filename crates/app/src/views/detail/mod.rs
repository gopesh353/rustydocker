//! Container detail pane: friendly header, mouse actions, logs / stats / inspect / terminal.

pub mod inspect;
pub mod logs;
pub mod stats;
pub mod terminal;

use docker_core::{ContainerState, Panel};
use gpui::prelude::*;
use gpui::{Context, px};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;
use crate::state::DetailTab;
use crate::views::{state_label, state_status};

pub fn render(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    if app.state.active != Panel::Containers {
        return w::empty_state(
            "icons/info.svg",
            "Select a container",
            "Click a container on the left to see its details.",
            cx,
        )
        .into_any_element();
    }
    let Some(id) = app.selected_container_id() else {
        return w::empty_state(
            "icons/container.svg",
            "Select a container",
            "Click a container on the left to see its logs, stats and controls.",
            cx,
        )
        .into_any_element();
    };

    let container = app.state.selected_container(&id);
    let name = container
        .map(|c| c.display_name().to_owned())
        .unwrap_or_else(|| id.clone());
    let state = container
        .map(|c| c.state)
        .unwrap_or(ContainerState::Unknown);
    let running = state.is_running();
    let paused = matches!(state, ContainerState::Paused);
    let can_open_browser = container.and_then(|c| c.first_http_url()).is_some();
    let status = state_status(state);
    let state_text = state_label(state);
    let short_id = id.chars().take(12).collect::<String>();

    let t = cx.theme().clone();

    // A plain-language header: what this is, whether it is running, and the
    // buttons that act on it. No icon-only controls.
    let header = w::h_flex()
        .items_center()
        .gap_2()
        .px_3()
        .pt_3()
        .pb_1()
        .child(w::status_dot(status, cx))
        .child(
            gpui::div()
                .flex_1()
                .min_w_0()
                .text_size(px(15.0))
                .font_weight(gpui::FontWeight::from(ui_kit::theme::WEIGHT_MEDIUM))
                .truncate()
                .child(name),
        )
        .child(w::muted(state_text, cx))
        .child(w::muted(format!("id {short_id}"), cx));

    let mut actions = w::h_flex().flex_wrap().gap_2().px_3().pb_2();

    if running {
        actions = actions.child(
            w::button_icon(
                "detail-stop",
                "icons/square.svg",
                "Stop",
                w::Btn::Subtle,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.start_stop_selected(cx))),
        );
    } else {
        actions = actions.child(
            w::button_icon(
                "detail-start",
                "icons/play.svg",
                "Start",
                w::Btn::Accent,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.start_stop_selected(cx))),
        );
    }

    actions = actions.child(
        w::button_icon(
            "detail-restart",
            "icons/rotate-ccw.svg",
            "Restart",
            w::Btn::Ghost,
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| this.restart_selected(cx))),
    );

    if running || paused {
        let (icon, label, id) = if paused {
            ("icons/play.svg", "Resume", "detail-resume")
        } else {
            ("icons/pause.svg", "Pause", "detail-pause")
        };
        actions = actions.child(
            w::button_icon(id, icon, label, w::Btn::Ghost, cx)
                .on_click(cx.listener(|this, _, _, cx| this.pause_unpause_selected(cx))),
        );
    }

    if running {
        actions = actions.child(
            w::button_icon(
                "detail-terminal",
                "icons/terminal.svg",
                "Open terminal",
                w::Btn::Ghost,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.exec_shell(cx))),
        );
        actions = actions.child(
            w::button_icon(
                "detail-commands",
                "icons/scroll-text.svg",
                "Run command…",
                w::Btn::Ghost,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.show_custom = true;
                cx.notify();
            })),
        );
        if can_open_browser {
            actions = actions.child(
                w::button_icon(
                    "detail-browser",
                    "icons/globe.svg",
                    "Open in browser",
                    w::Btn::Ghost,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.open_browser(cx))),
            );
        }
    }

    actions = actions.child(
        w::button_icon(
            "detail-remove",
            "icons/trash.svg",
            "Remove",
            w::Btn::Danger,
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| this.request_delete(cx))),
    );

    // Tabs are large, labelled click targets.
    let tab = app.state.detail_tab;
    let tab_hover = t.muted;
    let mut strip = w::h_flex()
        .gap_1()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(t.border);
    for tabv in DetailTab::ALL {
        let is = tabv == tab;
        let (icon, label) = match tabv {
            DetailTab::Logs => ("icons/scroll-text.svg", "Logs"),
            DetailTab::Stats => ("icons/chart-line.svg", "Stats"),
            DetailTab::Inspect => ("icons/code-xml.svg", "Inspect"),
            DetailTab::Terminal => ("icons/terminal.svg", "Terminal"),
        };
        let color = if is { t.foreground } else { t.muted_foreground };
        strip = strip.child(
            gpui::div()
                .id(gpui::ElementId::Name(
                    format!("tab-{}", tabv.title()).into(),
                ))
                .px_2()
                .py_1()
                .rounded(px(5.0))
                .flex()
                .items_center()
                .gap_1()
                .cursor_pointer()
                .text_size(px(ui_kit::theme::SIZE_SMALL))
                .text_color(color)
                .bg(if is {
                    t.muted
                } else {
                    gpui::transparent_black()
                })
                .hover(move |s| s.bg(tab_hover))
                .on_click(cx.listener(move |this, _, _, cx| this.set_tab(tabv, cx)))
                .child(w::svg_icon(icon, 13.0, color))
                .child(label),
        );
    }

    let body = match tab {
        DetailTab::Logs => logs::render(app, cx, &id).into_any_element(),
        DetailTab::Stats => stats::render(app, cx, &id).into_any_element(),
        DetailTab::Inspect => inspect::render(app, cx).into_any_element(),
        DetailTab::Terminal => terminal::render(app, cx).into_any_element(),
    };

    w::v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h_full()
        .child(header)
        .child(actions)
        .child(strip)
        .child(body)
        .into_any_element()
}
