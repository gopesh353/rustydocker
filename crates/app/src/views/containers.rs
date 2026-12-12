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
    let selected = app.selected_container_id();

    let body = if let Some(error) = &app.container_list_error {
        w::v_flex()
            .p_4()
            .gap_3()
            .child(w::title("Couldn’t load containers", cx))
            .child(w::muted(error.clone(), cx))
            .child(
                w::button("retry-containers", "Retry", w::Btn::Accent, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_all(cx))),
            )
            .into_any_element()
    } else if ids.is_empty() {
        if !app.containers_loaded {
            w::empty_state("icons/container.svg", "Loading containers…", "", cx).into_any_element()
        } else if !app.state.filter.trim().is_empty() && !app.state.containers.is_empty() {
            w::empty_state(
                "icons/container.svg",
                "No matching containers",
                "Try another search or clear the search box.",
                cx,
            )
            .into_any_element()
        } else if !app.state.containers.is_empty() {
            w::v_flex()
                .items_center()
                .p_4()
                .gap_3()
                .child(w::title("No running containers", cx))
                .child(
                    w::button(
                        "show-stopped",
                        "Show stopped containers",
                        w::Btn::Subtle,
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.show_stopped = true;
                        cx.notify();
                    })),
                )
                .into_any_element()
        } else {
            example(app, cx, true).into_any_element()
        }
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
            let is_sel = Some(id) == selected.as_ref();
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

    if app.state.screen_mode == crate::state::ScreenMode::Full
        && !ids.is_empty()
        && app.container_list_error.is_none()
        && app.example_progress.is_none()
        && app.example_error.is_none()
    {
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
                .when(
                    !app.state.containers.is_empty()
                        && (app.example_progress.is_some() || app.example_error.is_some()),
                    |panel| panel.child(example(app, cx, false)),
                )
                .child(body),
        )
        .child(w::v_flex().flex_1().min_w_0().min_h_0().h_full().when(
            app.container_list_error.is_none() && !ids.is_empty(),
            |panel| panel.child(crate::views::detail::render(app, cx)),
        ))
        .into_any_element()
}

fn example(app: &RustyDocker, cx: &mut Context<RustyDocker>, empty: bool) -> impl IntoElement {
    let title = if empty {
        "No containers yet"
    } else {
        "Example container"
    };
    let mut content = w::v_flex().p_4().gap_3().child(w::title(title, cx));
    if let Some(progress) = app.example_progress {
        return content.child(w::muted(progress, cx));
    }
    let label = if let Some(error) = &app.example_error {
        content = content.child(w::muted(
            format!("Could not start the example. {error}"),
            cx,
        ));
        "Retry example"
    } else {
        content = content.child(w::muted(
            "Download and run a small example website on this machine.",
            cx,
        ));
        "Run example"
    };
    content.child(
        w::h_flex().child(
            w::button("run-example", label, w::Btn::Accent, cx)
                .on_click(cx.listener(|this, _, _, cx| this.run_example(cx))),
        ),
    )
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
