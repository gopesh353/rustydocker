//! Panel rendering. Each panel is a function over `&RustyDocker`.

pub mod chrome;
pub mod containers;
pub mod detail;
pub mod helpers;
pub mod images;
pub mod networks;
pub mod overlays;
pub mod projects;
pub mod volumes;

pub use helpers::*;

use crate::app::RustyDocker;
use docker_core::{InspectTarget, Panel, Request};

/// Number of visible rows in `panel` after fuzzy filtering.
pub fn filtered_len(app: &RustyDocker, panel: Panel) -> usize {
    match panel {
        Panel::Projects => filtered_projects(app).len(),
        Panel::Containers => filtered_container_ids(app).len(),
        Panel::Images => filtered_images(app).len(),
        Panel::Volumes => filtered_volumes(app).len(),
        Panel::Networks => filtered_networks(app).len(),
    }
}

pub fn filtered_container_ids(app: &RustyDocker) -> Vec<String> {
    let filter = app.state.filter.trim();
    app.state
        .containers
        .iter()
        .filter(|c| app.state.show_stopped || c.state.is_running())
        .filter(|c| fuzzy_match(c.display_name(), filter) || fuzzy_match(&c.image, filter))
        .map(|c| c.id.clone())
        .collect()
}

pub fn filtered_images(app: &RustyDocker) -> Vec<&docker_core::ImageSummary> {
    let filter = app.state.filter.trim();
    app.state
        .images
        .iter()
        .filter(|i| fuzzy_match(i.display_name(), filter) || fuzzy_match(&i.id, filter))
        .collect()
}

pub fn filtered_volumes(app: &RustyDocker) -> Vec<&docker_core::VolumeSummary> {
    let filter = app.state.filter.trim();
    app.state
        .volumes
        .iter()
        .filter(|v| fuzzy_match(&v.name, filter))
        .collect()
}

pub fn filtered_networks(app: &RustyDocker) -> Vec<&docker_core::NetworkSummary> {
    let filter = app.state.filter.trim();
    app.state
        .networks
        .iter()
        .filter(|n| fuzzy_match(&n.name, filter) || fuzzy_match(&n.driver, filter))
        .collect()
}

pub fn filtered_projects(app: &RustyDocker) -> Vec<&docker_core::ComposeProject> {
    let filter = app.state.filter.trim();
    app.state
        .projects
        .iter()
        .filter(|p| fuzzy_match(&p.name, filter))
        .collect()
}

pub fn inspect_target_for_selection(app: &RustyDocker) -> Option<InspectTarget> {
    match app.state.active {
        Panel::Containers => app.selected_container_id().map(InspectTarget::Container),
        Panel::Images => filtered_images(app)
            .get(app.selected_index(Panel::Images))
            .map(|i| InspectTarget::Image(i.id.clone())),
        Panel::Volumes => filtered_volumes(app)
            .get(app.selected_index(Panel::Volumes))
            .map(|v| InspectTarget::Volume(v.name.clone())),
        Panel::Networks => filtered_networks(app)
            .get(app.selected_index(Panel::Networks))
            .map(|n| InspectTarget::Network(n.id.clone())),
        Panel::Projects => None,
    }
}

pub fn delete_request_for_selection(app: &RustyDocker) -> Option<Request> {
    match app.state.active {
        Panel::Containers => app
            .selected_container_id()
            .map(|id| Request::ContainerAction {
                id,
                action: docker_core::ContainerAction::Remove,
            }),
        Panel::Images => filtered_images(app)
            .get(app.selected_index(Panel::Images))
            .map(|i| Request::ImageAction {
                id: i.id.clone(),
                action: docker_core::ImageAction::Remove,
            }),
        Panel::Volumes => filtered_volumes(app)
            .get(app.selected_index(Panel::Volumes))
            .map(|v| Request::VolumeAction {
                name: v.name.clone(),
                action: docker_core::VolumeAction::Remove,
            }),
        Panel::Networks => filtered_networks(app)
            .get(app.selected_index(Panel::Networks))
            .map(|n| Request::NetworkAction {
                id: n.id.clone(),
                action: docker_core::NetworkAction::Remove,
            }),
        Panel::Projects => filtered_projects(app)
            .get(app.selected_index(Panel::Projects))
            .map(|p| Request::ComposeAction {
                project: p.name.clone(),
                action: docker_core::ComposeAction::DownProject,
            }),
    }
}

pub fn delete_prompt_for_selection(app: &RustyDocker) -> (String, String) {
    let item = |name: Option<String>| {
        name.filter(|n| !n.is_empty())
            .unwrap_or_else(|| "the selected item".to_string())
    };
    match app.state.active {
        Panel::Containers => {
            let name = item(
                app.selected_container_id()
                    .and_then(|id| app.state.selected_container(&id))
                    .map(|container| container.display_name().to_owned()),
            );
            (
                "Remove container".into(),
                format!("Remove \"{name}\"? This cannot be undone."),
            )
        }
        Panel::Images => {
            let name = item(
                filtered_images(app)
                    .get(app.selected_index(Panel::Images))
                    .map(|i| i.display_name().to_owned()),
            );
            (
                "Remove image".into(),
                format!("Remove \"{name}\"? This cannot be undone."),
            )
        }
        Panel::Volumes => {
            let name = item(
                filtered_volumes(app)
                    .get(app.selected_index(Panel::Volumes))
                    .map(|v| v.name.clone()),
            );
            (
                "Remove volume".into(),
                format!("Remove \"{name}\"? Any data stored in it will be lost."),
            )
        }
        Panel::Networks => {
            let name = item(
                filtered_networks(app)
                    .get(app.selected_index(Panel::Networks))
                    .map(|n| n.name.clone()),
            );
            (
                "Remove network".into(),
                format!("Remove \"{name}\"? Containers using it will be disconnected."),
            )
        }
        Panel::Projects => {
            let name = item(
                filtered_projects(app)
                    .get(app.selected_index(Panel::Projects))
                    .map(|p| p.name.clone()),
            );
            (
                "Stop project".into(),
                format!("Stop all services in \"{name}\"?"),
            )
        }
    }
}

use gpui::prelude::*;
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

/// Panel header: title + count + filter + refresh.
pub fn chrome_header(
    app: &RustyDocker,
    cx: &mut gpui::Context<RustyDocker>,
    panel: Panel,
    count: usize,
) -> gpui::Div {
    let t = cx.theme().clone();
    w::v_flex()
        .flex_none()
        .p_3()
        .gap_2()
        .border_b_1()
        .border_color(t.border)
        .child(
            w::h_flex()
                .items_center()
                .gap_2()
                .child(w::title(panel.title(), cx))
                .child(w::muted(format!("{count}"), cx))
                .child(gpui::div().flex_1())
                .child(
                    w::button_icon(
                        format!("refresh-{panel:?}"),
                        "icons/refresh-cw.svg",
                        "Refresh",
                        w::Btn::Ghost,
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.refresh_all(cx))),
                ),
        )
        .child(w::muted(panel_description(panel), cx))
        .child(
            gpui::div()
                .w_full()
                .child(gpui_kit::component::input::Input::new(&app.filter).cleanable(true)),
        )
}

fn panel_description(panel: Panel) -> &'static str {
    match panel {
        Panel::Projects => "Compose projects found on this machine.",
        Panel::Containers => "Apps and services running on this machine.",
        Panel::Images => "Downloaded images that containers are created from.",
        Panel::Volumes => "Storage that keeps data after a container is removed.",
        Panel::Networks => "Private networks that containers use to talk to each other.",
    }
}
