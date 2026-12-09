//! Compose projects panel.

use docker_core::{ComposeAction, LogOptions, Panel, Request};
use gpui::prelude::*;
use gpui::{Context, Window, px};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;
use crate::state::{DetailTab, Toast};
use crate::views::{filtered_projects, truncate};

pub fn render(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let t = cx.theme().clone();
    let muted = t.muted;
    let projects = filtered_projects(app);
    let selected = app.selected_index(Panel::Projects);

    let body = if projects.is_empty() {
        w::empty_state(
            "icons/folder-tree.svg",
            "No compose projects yet",
            "Run `docker compose up` in a project folder and it will appear here.",
            cx,
        )
        .into_any_element()
    } else {
        let mut list = w::v_flex()
            .id("projects-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        for (idx, proj) in projects.iter().enumerate() {
            let is_sel = idx == selected;
            let running = proj
                .services
                .iter()
                .filter(|s| s.state.is_running())
                .count();
            let total = proj.services.len();
            list = list.child(
                gpui::div()
                    .id(gpui::ElementId::Name(format!("project-{idx}").into()))
                    .px_3()
                    .py_2()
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
                        this.set_selected(Panel::Projects, idx);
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
                                    .child(truncate(&proj.name, 48)),
                            )
                            .child(
                                gpui::div()
                                    .text_size(px(ui_kit::theme::SIZE_SMALL))
                                    .text_color(t.muted_foreground)
                                    .child(format!("{running} of {total} services running")),
                            ),
                    )
                    .child(w::status_dot(
                        if running == total && total > 0 {
                            w::Status::Ok
                        } else if running > 0 {
                            w::Status::Warn
                        } else {
                            w::Status::Idle
                        },
                        cx,
                    )),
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
            if projects.is_empty() {
                "Nothing to act on yet."
            } else {
                "Select a project, then start or stop all of its services."
            },
            cx,
        ))
        .child(gpui::div().flex_1());
    if !projects.is_empty() {
        toolbar = toolbar
            .child(
                w::button_icon("projects-up", "icons/play.svg", "Start", w::Btn::Accent, cx)
                    .on_click(
                        cx.listener(|this, _, _, cx| compose(this, ComposeAction::UpProject, cx)),
                    ),
            )
            .child(
                w::button_icon(
                    "projects-down",
                    "icons/square.svg",
                    "Stop",
                    w::Btn::Subtle,
                    cx,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| compose(this, ComposeAction::DownProject, cx)),
                ),
            )
            .child(
                w::button_icon(
                    "projects-restart",
                    "icons/rotate-ccw.svg",
                    "Restart",
                    w::Btn::Ghost,
                    cx,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| compose(this, ComposeAction::RestartProject, cx)),
                ),
            )
            .child(
                w::button_icon(
                    "projects-logs",
                    "icons/scroll-text.svg",
                    "View logs",
                    w::Btn::Ghost,
                    cx,
                )
                .on_click(cx.listener(|this, _, window, cx| open_project_logs(this, window, cx))),
            );
    }

    w::v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(crate::views::chrome_header(
            app,
            cx,
            Panel::Projects,
            projects.len(),
        ))
        .child(toolbar)
        .child(body)
        .into_any_element()
}

fn selected_project(app: &RustyDocker) -> Option<&docker_core::ComposeProject> {
    filtered_projects(app)
        .get(app.selected_index(Panel::Projects))
        .copied()
}

pub fn compose(app: &mut RustyDocker, action: ComposeAction, cx: &mut Context<RustyDocker>) {
    if let Some(p) = selected_project(app) {
        app.send(Request::ComposeAction {
            project: p.name.clone(),
            action,
        });
        app.state.busy = true;
        cx.notify();
    }
}

/// Switch to the Containers section and stream the logs of the project's
/// first container. This makes "View logs" work with one click, even for
/// someone who has never used `docker compose logs`.
pub fn open_project_logs(
    app: &mut RustyDocker,
    window: &mut Window,
    cx: &mut Context<RustyDocker>,
) {
    let Some(project) = selected_project(app) else {
        return;
    };
    let Some(container) = project
        .services
        .iter()
        .find_map(|service| service.container_id.clone())
    else {
        app.state
            .push_toast(Toast::error("this project has no running containers"));
        cx.notify();
        return;
    };

    // Make sure the container is visible in the list before selecting it.
    app.state.filter.clear();
    app.filter
        .update(cx, |input, cx| input.set_value("", window, cx));
    app.state.show_stopped = true;

    let ids = crate::views::filtered_container_ids(app);
    if let Some(idx) = ids.iter().position(|id| id == &container) {
        app.set_selected(Panel::Containers, idx);
    }
    app.state.active = Panel::Containers;
    app.state.detail_tab = DetailTab::Logs;
    app.watched = Some(container.clone());
    app.send(Request::WatchLogs {
        container,
        opts: LogOptions::default(),
    });
    cx.notify();
}
