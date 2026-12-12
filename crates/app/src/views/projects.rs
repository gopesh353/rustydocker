use std::path::Path;

use docker_core::{
    ComposeAction, ComposeProject, ContainerAction, ContainerState, ContainerSummary,
    PROJECT_LABEL, Panel, ProjectKind, Request,
};
use gpui::prelude::*;
use gpui::{Context, Window};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;
use crate::config::SavedProject;
use crate::state::{DetailTab, Toast};
use crate::views::fuzzy_match;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectKey {
    Saved(String),
    Discovered { name: String, directory: String },
}

pub struct ProjectRow<'a> {
    pub key: ProjectKey,
    saved: Option<&'a SavedProject>,
    compose: Option<&'a ComposeProject>,
    container: Option<&'a ContainerSummary>,
    conflict: bool,
}

impl ProjectRow<'_> {
    fn name(&self) -> &str {
        match self.saved {
            Some(saved) => match &saved.folder.kind {
                ProjectKind::Compose { name } => name,
                ProjectKind::Dockerfile => saved
                    .folder
                    .directory
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("Dockerfile project"),
            },
            None => self.compose.expect("discovered project").name.as_str(),
        }
    }

    fn directory(&self) -> &Path {
        if let Some(saved) = self.saved {
            &saved.folder.directory
        } else {
            Path::new(&self.compose.expect("discovered project").working_dir)
        }
    }

    fn dockerfile(&self) -> bool {
        self.saved
            .is_some_and(|saved| matches!(saved.folder.kind, ProjectKind::Dockerfile))
    }

    pub fn buildable(&self) -> Option<&SavedProject> {
        (self.dockerfile() && !self.conflict && !self.has_containers())
            .then_some(self.saved)
            .flatten()
    }

    fn has_containers(&self) -> bool {
        self.container.is_some()
            || self
                .compose
                .is_some_and(|project| !project.services.is_empty())
    }

    fn running_count(&self) -> usize {
        if let Some(container) = self.container {
            usize::from(container.state.is_running())
        } else {
            self.compose.map_or(0, |project| {
                project
                    .services
                    .iter()
                    .filter(|service| service.state.is_running())
                    .count()
            })
        }
    }

    fn container_id(&self) -> Option<&str> {
        if self.conflict {
            return None;
        }
        self.container.map(|c| c.id.as_str()).or_else(|| {
            let services = &self.compose?.services;
            services
                .iter()
                .find(|s| s.state == ContainerState::Running && s.container_id.is_some())
                .or_else(|| services.iter().find(|s| s.container_id.is_some()))
                .and_then(|s| s.container_id.as_deref())
        })
    }

    pub fn request(&self, action: ComposeAction) -> Option<Request> {
        if self.conflict {
            return None;
        }
        if self.dockerfile() {
            let container = self.container?;
            let action = match action {
                ComposeAction::UpProject if !container.state.is_running() => ContainerAction::Start,
                ComposeAction::StopProject if container.state.is_running() => ContainerAction::Stop,
                ComposeAction::RestartProject if container.state.is_running() => {
                    ContainerAction::Restart
                }
                ComposeAction::DownProject if !container.state.is_running() => {
                    ContainerAction::Remove
                }
                _ => return None,
            };
            return Some(Request::ContainerAction {
                id: container.id.clone(),
                action,
            });
        }
        let available = match action {
            ComposeAction::UpProject => true,
            ComposeAction::StopProject | ComposeAction::RestartProject => self.running_count() != 0,
            ComposeAction::DownProject => self.has_containers(),
            _ => false,
        };
        available.then(|| match self.saved {
            Some(saved) => Request::SavedComposeAction {
                folder: saved.folder.clone(),
                action,
            },
            None => Request::ComposeAction {
                project: self.name().to_owned(),
                action,
            },
        })
    }

    pub fn remove_prompt(&self) -> (String, String) {
        let name = self.name();
        if self.dockerfile() {
            (
                "Remove project container".into(),
                format!(
                    "Remove the container for \"{name}\"? Files saved inside it outside mounted storage will be lost."
                ),
            )
        } else {
            (
                "Remove project containers".into(),
                format!(
                    "Stop and remove the containers in \"{name}\" and remove its Compose-managed networks? Docker volumes are kept."
                ),
            )
        }
    }
}

pub fn project_rows(app: &RustyDocker) -> Vec<ProjectRow<'_>> {
    let discovered = &app.state.projects;
    let saved = &app.state.config.project_folders;
    let mut rows = Vec::new();
    for project in saved {
        let (compose, container, conflict) = match &project.folder.kind {
            ProjectKind::Compose { name } => (
                discovered.iter().find(|item| {
                    &item.name == name && Path::new(&item.working_dir) == project.folder.directory
                }),
                None,
                discovered.iter().any(|item| {
                    &item.name == name && Path::new(&item.working_dir) != project.folder.directory
                }),
            ),
            ProjectKind::Dockerfile => {
                let mut matches =
                    app.state.containers.iter().filter(|container| {
                        container.labels.get(PROJECT_LABEL) == Some(&project.id)
                    });
                let first = matches.next();
                (None, first, matches.next().is_some())
            }
        };
        rows.push(ProjectRow {
            key: ProjectKey::Saved(project.id.clone()),
            saved: Some(project),
            compose,
            container,
            conflict,
        });
    }
    for project in discovered {
        if saved.iter().any(|saved| {
            matches!(&saved.folder.kind, ProjectKind::Compose { name } if name == &project.name)
                && Path::new(&project.working_dir) == saved.folder.directory
        }) {
            continue;
        }
        let conflict = discovered
            .iter()
            .any(|item| item.name == project.name && item.working_dir != project.working_dir);
        rows.push(ProjectRow {
            key: ProjectKey::Discovered {
                name: project.name.clone(),
                directory: project.working_dir.clone(),
            },
            saved: None,
            compose: Some(project),
            container: None,
            conflict,
        });
    }
    rows.sort_by(|a, b| {
        a.name()
            .cmp(b.name())
            .then_with(|| a.directory().cmp(b.directory()))
    });
    rows
}

pub fn filtered_projects(app: &RustyDocker) -> Vec<ProjectRow<'_>> {
    let filter = app.state.filter.trim();
    project_rows(app)
        .into_iter()
        .filter(|project| {
            fuzzy_match(project.name(), filter)
                || fuzzy_match(&project.directory().to_string_lossy(), filter)
        })
        .collect()
}

pub fn selected_project(app: &RustyDocker) -> Option<ProjectRow<'_>> {
    let key = app.project_selection.as_ref()?;
    filtered_projects(app)
        .into_iter()
        .find(|project| &project.key == key)
}

pub fn render(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let t = cx.theme().clone();
    let muted = t.muted;
    let projects = filtered_projects(app);
    let count = projects.len();
    let selected = projects
        .iter()
        .find(|project| Some(&project.key) == app.project_selection.as_ref());
    let body = if projects.is_empty() {
        let (title, hint) = if app.state.filter.trim().is_empty() {
            (
                "No projects yet",
                "Add a folder containing a Compose file or Dockerfile.",
            )
        } else {
            (
                "No matching projects",
                "Try a different project name or folder path.",
            )
        };
        w::empty_state("icons/folder-tree.svg", title, hint, cx).into_any_element()
    } else {
        w::v_flex()
            .id("projects-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(projects.iter().enumerate().map(|(index, project)| {
                let key = project.key.clone();
                let selected = Some(&key) == app.project_selection.as_ref();
                let running = project.running_count();
                let kind = if project.dockerfile() {
                    "Dockerfile"
                } else {
                    "Compose"
                };
                let status = if project.conflict {
                    "Project conflict".into()
                } else if let Some(container) = project.container {
                    container.state.label().into()
                } else if let Some(compose) = project.compose {
                    format!("{running} of {} services running", compose.services.len())
                } else {
                    "Ready to start".into()
                };
                let color = if project.conflict {
                    w::Status::Error
                } else if running > 0 {
                    w::Status::Ok
                } else {
                    w::Status::Idle
                };
                gpui::div()
                    .id(gpui::ElementId::Name(format!("project-{index}").into()))
                    .px_3()
                    .py_2()
                    .flex()
                    .items_center()
                    .gap_3()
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
                    .hover(move |style| style.bg(muted))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.project_selection = Some(key.clone());
                        cx.notify();
                    }))
                    .child(
                        w::v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(gpui::div().truncate().child(project.name().to_owned()))
                            .child(
                                gpui::div()
                                    .truncate()
                                    .child(w::muted(project.directory().display().to_string(), cx)),
                            ),
                    )
                    .child(w::muted(kind, cx))
                    .child(w::muted(status, cx))
                    .child(w::status_dot(color, cx))
            }))
            .into_any_element()
    };
    let mut toolbar = w::h_flex()
        .px_3()
        .py_2()
        .gap_2()
        .flex_wrap()
        .border_b_1()
        .border_color(t.border)
        .child(
            w::button("projects-add", "Add project folder…", w::Btn::Accent, cx)
                .on_click(cx.listener(|app, _, window, cx| app.open_project_folder(window, cx))),
        )
        .child(gpui::div().flex_1());

    if let Some(project) = selected {
        let busy = app.state.busy || app.project_ui.is_building();
        if !busy && !project.conflict {
            if project.dockerfile() && !project.has_containers() {
                toolbar = toolbar.child(
                    w::button("projects-build", "Build & run…", w::Btn::Subtle, cx).on_click(
                        cx.listener(|app, _, window, cx| app.open_build_setup(window, cx)),
                    ),
                );
            }
            for (id, label, action) in [
                ("projects-up", "Start", ComposeAction::UpProject),
                ("projects-stop", "Stop", ComposeAction::StopProject),
                ("projects-restart", "Restart", ComposeAction::RestartProject),
            ] {
                if project.request(action.clone()).is_some() {
                    toolbar = toolbar.child(w::button(id, label, w::Btn::Subtle, cx).on_click(
                        cx.listener(move |app, _, _, cx| compose(app, action.clone(), cx)),
                    ));
                }
            }
            if project.request(ComposeAction::DownProject).is_some() {
                let label = if project.dockerfile() {
                    "Remove container…"
                } else {
                    "Remove project containers…"
                };
                toolbar = toolbar.child(
                    w::button("projects-remove", label, w::Btn::Ghost, cx)
                        .on_click(cx.listener(|app, _, _, cx| app.request_delete(cx))),
                );
            }
        }
        if project.container_id().is_some() {
            toolbar = toolbar.child(
                w::button("projects-logs", "View logs", w::Btn::Ghost, cx)
                    .on_click(cx.listener(|app, _, window, cx| open_project_logs(app, window, cx))),
            );
        }
        if project.saved.is_some() && !busy {
            toolbar = toolbar.child(
                w::button("projects-forget", "Forget folder", w::Btn::Ghost, cx)
                    .on_click(cx.listener(|app, _, _, cx| app.forget_project_folder(cx))),
            );
        }
    }

    let operation = selected.and_then(|row| {
        if row.conflict {
            Some("Docker reports conflicting containers or folders for this project.".into())
        } else if let ProjectKey::Saved(id) = &row.key {
            app.project_ui.build_message(id).map(str::to_owned)
        } else {
            None
        }
    });
    w::v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(crate::views::chrome_header(app, cx, Panel::Projects, count))
        .child(toolbar)
        .children(operation.map(|message| w::v_flex().p_3().child(w::muted(message, cx))))
        .child(body)
}

pub fn compose(app: &mut RustyDocker, action: ComposeAction, cx: &mut Context<RustyDocker>) {
    if app.state.busy || app.project_ui.is_building() {
        return;
    }
    if let Some(request) = selected_project(app).and_then(|project| project.request(action)) {
        app.send(request);
        app.state.busy = true;
        cx.notify();
    }
}

pub fn open_project_logs(
    app: &mut RustyDocker,
    window: &mut Window,
    cx: &mut Context<RustyDocker>,
) {
    let Some(container) =
        selected_project(app).and_then(|project| project.container_id().map(str::to_owned))
    else {
        return;
    };
    if app.state.selected_container(&container).is_none() {
        app.refresh_all(cx);
        app.state.push_toast(Toast::error(
            "Docker is refreshing the container list. Open logs again in a moment.",
        ));
        return;
    }

    app.state.filter.clear();
    app.filter
        .update(cx, |input, cx| input.set_value("", window, cx));
    app.state.show_stopped = true;
    if let Some(index) = crate::views::filtered_container_ids(app)
        .iter()
        .position(|id| id == &container)
    {
        app.set_selected(Panel::Containers, index);
        app.state.detail_tab = DetailTab::Logs;
        app.focus_panel(Panel::Containers, cx, window);
    }
}
