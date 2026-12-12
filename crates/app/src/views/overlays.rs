//! Overlays: guide, settings, confirm, bulk prune, custom commands.
//!
//! Every overlay has visible close/cancel buttons. The scrim can also be
//! clicked to dismiss, so no overlay depends on a keyboard shortcut.

use docker_core::{PruneKind, Request};
use gpui::prelude::*;
use gpui::{Context, px};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;

pub fn render(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let mut layers = w::v_flex()
        .absolute()
        .inset_0()
        .justify_center()
        .items_center();

    if let Some(confirm) = app.state.confirm.as_ref() {
        let t = cx.theme().clone();
        let title = confirm.title.clone();
        let body = confirm.body.clone();
        let label = confirm.confirm_label.clone();
        let items = match &confirm.request {
            Request::RemoveReviewed { items, .. } => Some(items.as_slice()),
            _ => None,
        };
        let can_accept = items.is_none_or(|items| !items.is_empty());
        let reviewed = items.filter(|items| !items.is_empty()).map(|items| {
            w::v_flex()
                .id("reviewed-cleanup-items")
                .max_h(px(250.0))
                .overflow_y_scroll()
                .gap_2()
                .children(
                    items
                        .iter()
                        .map(|item| gpui::div().child(item.name.clone())),
                )
        });
        layers = layers.child(
            w::v_flex()
                .w(px(440.0))
                .p_4()
                .gap_3()
                .bg(t.popover)
                .border_1()
                .border_color(t.border)
                .rounded(px(10.0))
                .child(
                    w::h_flex()
                        .items_center()
                        .gap_2()
                        .child(w::status_dot(w::Status::Error, cx))
                        .child(w::title(title, cx)),
                )
                .child(w::muted(body, cx))
                .children(reviewed)
                .child(
                    w::h_flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            w::button(
                                "confirm-cancel",
                                if can_accept { "Cancel" } else { "Close" },
                                w::Btn::Ghost,
                                cx,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.confirm_cancel(cx))),
                        )
                        .when(can_accept, |buttons| {
                            buttons.child(
                                w::button("confirm-accept", label.as_str(), w::Btn::Danger, cx)
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.confirm_accept(cx)),
                                    ),
                            )
                        }),
                ),
        );
    }

    if app.show_help {
        layers = layers.child(help_overlay(cx));
    }
    if app.show_config {
        layers = layers.child(config_overlay(app, cx));
    }
    if app.show_bulk {
        layers = layers.child(bulk_overlay(cx));
    }
    if app.show_custom {
        layers = layers.child(custom_overlay(app, cx));
    }
    layers = layers.children(super::project_dialogs::render(app, cx));

    // scrim
    if app.show_help
        || app.show_config
        || app.show_bulk
        || app.show_custom
        || app.project_ui.has_dialog()
        || app.state.confirm.is_some()
    {
        let scrim = gpui::div()
            .id("overlay-scrim")
            .absolute()
            .inset_0()
            .bg(gpui::black().opacity(0.55))
            .on_click(cx.listener(|this, _, window, cx| this.clear_selection(cx, window)));
        return w::v_flex()
            .absolute()
            .inset_0()
            .child(scrim)
            .child(layers)
            .into_any_element();
    }
    layers.into_any_element()
}

const STEPS: &[(&str, &str)] = &[
    (
        "Choose a section",
        "Use the list on the left: Projects, Containers, Images, Volumes or Networks.",
    ),
    (
        "Select an item",
        "Click a row to select it. Details and controls appear on the right.",
    ),
    (
        "Use the buttons",
        "Start, stop, restart, pause, open a terminal or remove the selected item.",
    ),
    (
        "Look inside",
        "Use the Logs, Stats and Inspect tabs to see what is happening.",
    ),
    (
        "Search a list",
        "Type in the search box above a list to filter it by name.",
    ),
    (
        "Clean up",
        "Open Clean up to review the items Docker can remove.",
    ),
];

fn help_overlay(cx: &mut Context<RustyDocker>) -> gpui::AnyElement {
    let t = cx.theme().clone();
    let mut col = w::v_flex()
        .id("help-sheet")
        .w(px(680.0))
        .max_h(px(640.0))
        .p_5()
        .gap_4()
        .bg(t.popover)
        .border_1()
        .border_color(t.border)
        .rounded(px(10.0))
        .overflow_y_scroll()
        .child(
            w::h_flex()
                .items_center()
                .gap_2()
                .child(w::svg_icon(
                    "icons/circle-question-mark.svg",
                    18.0,
                    t.foreground,
                ))
                .child(w::title("How to use rustydocker", cx)),
        )
        .child(w::muted(
            "Everything can be done with the mouse. Nothing to memorise.",
            cx,
        ));

    for (i, (title, body)) in STEPS.iter().enumerate() {
        col = col.child(
            w::h_flex()
                .items_start()
                .gap_3()
                .child(
                    gpui::div()
                        .size(px(22.0))
                        .flex_none()
                        .rounded_full()
                        .border_1()
                        .border_color(t.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.0))
                        .text_color(t.muted_foreground)
                        .child(format!("{}", i + 1)),
                )
                .child(
                    w::v_flex()
                        .gap_1()
                        .child(
                            gpui::div()
                                .text_size(px(ui_kit::theme::SIZE_BASE))
                                .font_weight(gpui::FontWeight::from(ui_kit::theme::WEIGHT_MEDIUM))
                                .child(*title),
                        )
                        .child(w::muted(*body, cx)),
                ),
        );
    }

    col = col.child(w::hairline(cx)).child(
        w::v_flex()
            .gap_2()
            .child(w::section_label("status colours", cx))
            .child(
                w::h_flex()
                    .gap_4()
                    .items_center()
                    .child(w::status_tag(w::Status::Ok, "running", cx))
                    .child(w::status_tag(w::Status::Warn, "paused", cx))
                    .child(w::status_tag(w::Status::Idle, "stopped", cx)),
            ),
    );

    col.child(w::h_flex().justify_end().child(
        w::button("help-close", "Close", w::Btn::Subtle, cx).on_click(cx.listener(
            |this, _, _, cx| {
                this.show_help = false;
                cx.notify();
            },
        )),
    ))
    .into_any_element()
}

fn config_overlay(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> gpui::AnyElement {
    let t = cx.theme().clone();
    let draft = &app.cfg;
    let mut col = w::v_flex()
        .w(px(540.0))
        .max_h(px(600.0))
        .p_5()
        .gap_4()
        .bg(t.popover)
        .border_1()
        .border_color(t.border)
        .rounded(px(10.0))
        .child(
            w::h_flex()
                .items_center()
                .gap_2()
                .child(w::svg_icon("icons/settings.svg", 18.0, t.foreground))
                .child(w::title("Settings", cx)),
        )
        .child(w::muted("Saved to ~/.config/rustydocker/config.toml", cx));

    // refresh interval
    col = col.child(
        w::v_flex()
            .gap_2()
            .child(w::section_label("refresh interval", cx))
            .child(w::muted(
                "How often the lists ask Docker for new information.",
                cx,
            ))
            .child(
                w::h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        gpui::div()
                            .flex_1()
                            .text_size(px(ui_kit::theme::SIZE_SMALL))
                            .text_color(t.muted_foreground)
                            .child(format!("{:.1} seconds", draft.refresh_ms as f32 / 1000.0)),
                    )
                    .child(
                        w::button("refresh-down", "Less often", w::Btn::Subtle, cx).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.cfg.refresh_ms = (this.cfg.refresh_ms + 250).min(10_000);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        w::button("refresh-up", "More often", w::Btn::Subtle, cx).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.cfg.refresh_ms =
                                    this.cfg.refresh_ms.saturating_sub(250).max(500);
                                cx.notify();
                            }),
                        ),
                    ),
            ),
    );

    // show stopped toggle
    let show_stopped = draft.show_stopped;
    col = col.child(
        w::v_flex()
            .gap_2()
            .child(w::section_label("containers", cx))
            .child(w::muted(
                "Include containers that are not running in the Containers list.",
                cx,
            ))
            .child(
                w::h_flex().items_center().gap_2().child(
                    w::button(
                        "toggle-stopped",
                        if show_stopped {
                            "Showing stopped containers"
                        } else {
                            "Hiding stopped containers"
                        },
                        if show_stopped {
                            w::Btn::Accent
                        } else {
                            w::Btn::Ghost
                        },
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.cfg.show_stopped = !this.cfg.show_stopped;
                        cx.notify();
                    })),
                ),
            ),
    );

    // footer
    col = col.child(
        w::h_flex()
            .justify_end()
            .gap_2()
            .child(
                w::button("config-cancel", "Cancel", w::Btn::Ghost, cx).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.show_config = false;
                        cx.notify();
                    },
                )),
            )
            .child(
                w::button("config-save", "Save settings", w::Btn::Accent, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.save_config(cx))),
            ),
    );
    col.into_any_element()
}

fn bulk_overlay(cx: &mut Context<RustyDocker>) -> gpui::AnyElement {
    let t = cx.theme().clone();
    let kinds = [
        ("Stopped containers", PruneKind::Containers),
        ("Untagged images", PruneKind::Images),
        ("Unused local volumes", PruneKind::Volumes),
        ("Unused networks", PruneKind::Networks),
    ];
    let mut col = w::v_flex()
        .w(px(440.0))
        .p_5()
        .gap_3()
        .bg(t.popover)
        .border_1()
        .border_color(t.border)
        .rounded(px(10.0))
        .child(
            w::h_flex()
                .items_center()
                .gap_2()
                .child(w::status_dot(w::Status::Error, cx))
                .child(w::title("Clean up", cx)),
        )
        .child(w::muted(
            "Choose a category to see which items can be removed.",
            cx,
        ));
    for (i, (label, kind)) in kinds.iter().enumerate() {
        let kind = *kind;
        col = col.child(
            w::button_icon(
                format!("prune-{i}"),
                "icons/trash.svg",
                label,
                w::Btn::Subtle,
                cx,
            )
            .w_full()
            .on_click(cx.listener(move |this, _, _, cx| this.review_cleanup(kind, cx))),
        );
    }
    col.child(w::h_flex().justify_end().child(
        w::button("bulk-close", "Close", w::Btn::Ghost, cx).on_click(cx.listener(
            |this, _, _, cx| {
                this.show_bulk = false;
                cx.notify();
            },
        )),
    ))
    .into_any_element()
}

fn custom_overlay(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> gpui::AnyElement {
    let t = cx.theme().clone();
    let panel = app.state.active.title().to_lowercase();
    let container = app.selected_container_id();
    let commands: Vec<(String, String)> = app
        .state
        .config
        .commands_for_panel(&panel)
        .map(|c| (c.name.clone(), c.command.clone()))
        .collect();

    let mut col = w::v_flex()
        .w(px(500.0))
        .max_h(px(540.0))
        .p_5()
        .gap_3()
        .bg(t.popover)
        .border_1()
        .border_color(t.border)
        .rounded(px(10.0))
        .child(w::title("Saved commands", cx))
        .child(w::muted(
            if container.is_some() {
                "Runs inside the selected container.".to_string()
            } else {
                "Select a container first.".to_string()
            },
            cx,
        ));

    if commands.is_empty() {
        col = col.child(w::muted(
            "No custom commands are configured. Add them to ~/.config/rustydocker/config.toml.",
            cx,
        ));
    } else {
        let mut list = w::v_flex().gap_1().flex_1();
        for (i, (name, command)) in commands.iter().enumerate() {
            let name2 = name.clone();
            let command2 = command.clone();
            list = list.child(
                w::button(format!("custom-{i}"), name.as_str(), w::Btn::Subtle, cx)
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.run_custom(name2.clone(), command2.clone(), cx)
                    })),
            );
        }
        col = col.child(list);
    }

    col.child(w::h_flex().justify_end().child(
        w::button("custom-close", "Close", w::Btn::Ghost, cx).on_click(cx.listener(
            |this, _, _, cx| {
                this.show_custom = false;
                cx.notify();
            },
        )),
    ))
    .into_any_element()
}
