//! Networks panel.

use docker_core::{Panel, PruneKind};
use gpui::prelude::*;
use gpui::{Context, px};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;
use crate::views::{filtered_networks, truncate};

pub fn render(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let t = cx.theme().clone();
    let muted = t.muted;
    let networks = filtered_networks(app);
    let selected = app.selected_index(Panel::Networks);

    let body = if networks.is_empty() {
        w::empty_state(
            "icons/network.svg",
            "No networks yet",
            "Docker creates networks automatically for most projects.",
            cx,
        )
        .into_any_element()
    } else {
        let mut list = w::v_flex()
            .id("networks-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        for (idx, net) in networks.iter().enumerate() {
            let is_sel = idx == selected;
            list = list.child(
                gpui::div()
                    .id(gpui::ElementId::Name(format!("network-{idx}").into()))
                    .h(px(38.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .bg(if is_sel {
                        t.muted
                    } else {
                        gpui::transparent_black()
                    })
                    .border_l_2()
                    .border_color(if is_sel {
                        t.primary
                    } else {
                        gpui::transparent_black()
                    })
                    .hover(move |s| s.bg(muted))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_selected(Panel::Networks, idx);
                        cx.notify();
                    }))
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(ui_kit::theme::SIZE_BASE))
                            .truncate()
                            .child(truncate(&net.name, 48)),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(ui_kit::theme::SIZE_SMALL))
                            .text_color(t.muted_foreground)
                            .child(net.driver.clone()),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(ui_kit::theme::SIZE_SMALL))
                            .text_color(t.muted_foreground)
                            .child(net.scope.clone()),
                    ),
            );
        }
        list.into_any_element()
    };

    let mut toolbar = w::h_flex()
        .px_3()
        .py_2()
        .gap_2()
        .flex_wrap()
        .border_b_1()
        .border_color(t.border)
        .child(w::muted(
            if networks.is_empty() {
                "Nothing to act on yet."
            } else {
                "Click a network to select it, then remove it or prune unused networks."
            },
            cx,
        ))
        .child(gpui::div().flex_1());
    if !networks.is_empty() {
        toolbar = toolbar
            .child(
                w::button_icon(
                    "networks-remove",
                    "icons/trash.svg",
                    "Remove selected",
                    w::Btn::Subtle,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.request_delete(cx))),
            )
            .child(
                w::button_icon(
                    "networks-prune",
                    "icons/trash.svg",
                    "Review unused items",
                    w::Btn::Ghost,
                    cx,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.review_cleanup(PruneKind::Networks, cx)),
                ),
            );
    }

    w::v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(crate::views::chrome_header(
            app,
            cx,
            Panel::Networks,
            networks.len(),
        ))
        .child(toolbar)
        .child(body)
        .into_any_element()
}
