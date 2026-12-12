//! Images panel.

use docker_core::{Panel, PruneKind, Request};
use gpui::prelude::*;
use gpui::{Context, px};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;
use crate::views::{filtered_images, human_bytes, relative_age, truncate};

pub fn render(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let t = cx.theme().clone();
    let muted = t.muted;
    let images = filtered_images(app);
    let selected = app.selected_index(Panel::Images);

    let body = if images.is_empty() {
        w::empty_state(
            "icons/boxes.svg",
            "No images yet",
            "Pull an image with Docker and it will appear here.",
            cx,
        )
        .into_any_element()
    } else {
        let mut list = w::v_flex()
            .id("images-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        for (idx, img) in images.iter().enumerate() {
            let is_sel = idx == selected;
            let img_id = img.id.clone();
            list = list.child(
                gpui::div()
                    .id(gpui::ElementId::Name(format!("image-{idx}").into()))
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
                        this.set_selected(Panel::Images, idx);
                        this.send(Request::ImageLayers(img_id.clone()));
                        cx.notify();
                    }))
                    .child(
                        w::v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                gpui::div()
                                    .text_size(px(ui_kit::theme::SIZE_BASE))
                                    .truncate()
                                    .child(truncate(img.display_name(), 48)),
                            )
                            .child(
                                gpui::div()
                                    .text_size(px(ui_kit::theme::SIZE_SMALL))
                                    .text_color(t.muted_foreground)
                                    .truncate()
                                    .child(truncate(&img.id, 18)),
                            ),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(ui_kit::theme::SIZE_SMALL))
                            .text_color(t.muted_foreground)
                            .child(human_bytes(img.size)),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(ui_kit::theme::SIZE_SMALL))
                            .text_color(t.muted_foreground)
                            .child(relative_age(img.created)),
                    ),
            );
        }
        list.into_any_element()
    };

    let selected_id = images.get(selected).map(|i| i.id.clone());
    let layers_body = render_layers(app, cx, selected_id.as_deref());

    let mut toolbar = w::h_flex()
        .px_3()
        .py_2()
        .gap_2()
        .flex_wrap()
        .border_b_1()
        .border_color(t.border)
        .child(w::muted(
            if images.is_empty() {
                "Nothing to act on yet."
            } else {
                "Click an image to see its layers, or remove the selected one."
            },
            cx,
        ))
        .child(gpui::div().flex_1());
    if !images.is_empty() {
        toolbar = toolbar
            .child(
                w::button_icon(
                    "images-remove",
                    "icons/trash.svg",
                    "Remove selected",
                    w::Btn::Subtle,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.request_delete(cx))),
            )
            .child(
                w::button_icon(
                    "images-prune",
                    "icons/trash.svg",
                    "Review untagged images",
                    w::Btn::Ghost,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.review_cleanup(PruneKind::Images, cx))),
            );
    }

    w::v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(crate::views::chrome_header(
            app,
            cx,
            Panel::Images,
            images.len(),
        ))
        .child(toolbar)
        .child(body)
        .child(layers_body)
        .into_any_element()
}

fn render_layers(
    app: &RustyDocker,
    cx: &mut Context<RustyDocker>,
    selected_id: Option<&str>,
) -> gpui::AnyElement {
    let t = cx.theme().clone();
    let Some(layers) = app.state.layers.as_ref() else {
        return gpui::div().into_any_element();
    };
    if selected_id.is_some() && layers.image != selected_id.unwrap() {
        return gpui::div().into_any_element();
    }
    if layers.layers.is_empty() {
        return gpui::div().into_any_element();
    }
    let col = w::v_flex()
        .h(px(240.0))
        .flex_none()
        .min_h_0()
        .p_3()
        .gap_1()
        .border_t_1()
        .border_color(t.border)
        .child(w::section_label("layers", cx));
    let mut list = w::v_flex()
        .id("image-layers")
        .flex_1()
        .min_h_0()
        .gap_1()
        .overflow_y_scroll();
    for (i, layer) in layers.layers.iter().enumerate() {
        list = list.child(
            w::h_flex()
                .gap_2()
                .text_size(px(ui_kit::theme::SIZE_SMALL))
                .child(
                    gpui::div()
                        .w(px(80.0))
                        .text_color(t.muted_foreground)
                        .font_family(t.mono_font_family.clone())
                        .child(crate::views::truncate(&layer.id, 14)),
                )
                .child(
                    gpui::div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(crate::views::truncate(&layer.created_by, 80)),
                )
                .child(
                    gpui::div()
                        .w(px(70.0))
                        .text_color(t.muted_foreground)
                        .child(crate::views::human_bytes(layer.size)),
                )
                .id(gpui::ElementId::Name(format!("layer-{i}").into())),
        );
    }
    col.child(list).into_any_element()
}
