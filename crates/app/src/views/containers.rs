//! Containers panel.

use docker_core::Panel;
use gpui::prelude::*;
use gpui::{Context, px};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;
use crate::views::{filtered_container_ids, state_label, state_status, truncate};

pub fn render(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let t = cx.theme().clone();
    let ids = filtered_container_ids(app);
    let selected = app.selected_index(Panel::Containers);

    let body = if ids.is_empty() {
        w::empty_state(
            "icons/container.svg",
            "No containers yet",
            "Start one with Docker, or open a project from the left.",
            cx,
        )
        .into_any_element()
    } else {
        let mut list = w::v_flex()
            .id("containers-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        for (idx, id) in ids.iter().enumerate() {
            let Some(c) = app.state.selected_container(id) else {
                continue;
            };
            let is_sel = idx == selected;
            let name = truncate(c.display_name(), 40);
            let image = truncate(&c.image, 40);
            let status = state_label(c.state);
            let st = state_status(c.state);
            list = list.child(
                row(cx, format!("container-{idx}"), is_sel, idx)
                    .child(w::status_dot(st, cx))
                    .child(
                        w::v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                gpui::div()
                                    .text_size(px(ui_kit::theme::SIZE_BASE))
                                    .truncate()
                                    .child(name),
                            )
                            .child(
                                gpui::div()
                                    .text_size(px(ui_kit::theme::SIZE_SMALL))
                                    .text_color(t.muted_foreground)
                                    .truncate()
                                    .child(image),
                            ),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(ui_kit::theme::SIZE_SMALL))
                            .text_color(t.muted_foreground)
                            .child(status.to_owned()),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(ui_kit::theme::SIZE_SMALL))
                            .text_color(t.muted_foreground)
                            .w(px(80.0))
                            .truncate()
                            .child(truncate(&c.status, 24)),
                    ),
            );
        }
        list.into_any_element()
    };

    if app.state.screen_mode == crate::state::ScreenMode::Full {
        return w::v_flex()
            .flex_1()
            .min_w_0()
            .child(crate::views::detail::render(app, cx))
            .into_any_element();
    }

    let left_w = if app.state.screen_mode == crate::state::ScreenMode::Half {
        px(300.0)
    } else {
        px(420.0)
    };
    w::h_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(
            w::v_flex()
                .w(left_w)
                .flex_none()
                .h_full()
                .min_h_0()
                .border_r_1()
                .border_color(t.border)
                .child(crate::views::chrome_header(
                    app,
                    cx,
                    Panel::Containers,
                    ids.len(),
                ))
                .child(body),
        )
        .child(
            w::v_flex()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .h_full()
                .child(crate::views::detail::render(app, cx)),
        )
        .into_any_element()
}

fn row(
    cx: &mut Context<RustyDocker>,
    id: String,
    selected: bool,
    idx: usize,
) -> gpui::Stateful<gpui::Div> {
    let t = cx.theme().clone();
    gpui::div()
        .id(gpui::ElementId::Name(id.into()))
        .h(px(36.0))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .bg(if selected {
            t.muted
        } else {
            gpui::transparent_black()
        })
        .border_l_2()
        .border_color(if selected {
            t.primary
        } else {
            gpui::transparent_black()
        })
        .hover(move |s| s.bg(t.muted))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.set_selected(Panel::Containers, idx);
            // Load logs/stats/inspect for the container the user just clicked.
            this.on_selection_changed(cx);
            cx.notify();
        }))
}
