use std::path::PathBuf;

use docker_core::{
    BindMount, ProjectFolder, ProjectKind, Request, RunEnvironment, RunPort, RunSettings,
};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, PathPromptOptions, Window, px};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{Input, InputContentType, InputState};
use ui_kit::widgets as w;

use super::projects::{ProjectKey, selected_project};
use crate::app::RustyDocker;
use crate::config::SavedProject;
use crate::state::Toast;

#[derive(Default)]
pub struct ProjectUi {
    dialog: Option<Dialog>,
    build: Option<BuildStatus>,
}

impl ProjectUi {
    pub fn has_dialog(&self) -> bool {
        self.dialog.is_some()
    }

    pub fn close_dialog(&mut self) -> bool {
        self.dialog.take().is_some()
    }

    pub fn is_building(&self) -> bool {
        self.build
            .as_ref()
            .is_some_and(|build| build.pending.is_some())
    }

    pub fn build_message(&self, id: &str) -> Option<&str> {
        self.build
            .as_ref()
            .filter(|build| build.id == id)
            .map(|build| build.message.as_str())
    }
}

enum Dialog {
    Folder(FolderDialog),
    Setup(Setup),
}

struct FolderDialog {
    ticket: String,
    field: Entity<InputState>,
    picking: bool,
    validating: bool,
    error: Option<String>,
}

struct BuildStatus {
    id: String,
    message: String,
    pending: Option<RunSettings>,
}

struct Setup {
    id: String,
    name: String,
    ports: Vec<PortRow>,
    environment: Vec<EnvironmentRow>,
    mounts: Vec<MountRow>,
    error: Option<String>,
}

struct PortRow {
    container: Entity<InputState>,
    host: Entity<InputState>,
}

struct EnvironmentRow {
    name: Entity<InputState>,
    value: Entity<InputState>,
}

struct MountRow {
    source: Entity<InputState>,
    destination: Entity<InputState>,
    writable: bool,
}

#[derive(Clone, Copy)]
enum RowType {
    Port,
    Environment,
    Mount,
}

impl Setup {
    fn new(project: &SavedProject, window: &mut Window, cx: &mut Context<RustyDocker>) -> Self {
        Self {
            id: project.id.clone(),
            name: project
                .folder
                .directory
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("Dockerfile project")
                .to_owned(),
            ports: project
                .settings
                .ports
                .iter()
                .map(|port| PortRow {
                    container: field("Container port", &port.container.to_string(), window, cx),
                    host: field(
                        "Host port (automatic)",
                        &port.host.map_or_else(String::new, |port| port.to_string()),
                        window,
                        cx,
                    ),
                })
                .collect(),
            environment: Vec::new(),
            mounts: project
                .settings
                .mounts
                .iter()
                .map(|mount| MountRow {
                    source: field("Host path", &mount.source.to_string_lossy(), window, cx),
                    destination: field("Container path", &mount.destination, window, cx),
                    writable: mount.writable,
                })
                .collect(),
            error: None,
        }
    }

    fn settings(&self, cx: &gpui::App) -> Result<(RunSettings, RunEnvironment), String> {
        let parse_port = |value: &str| {
            value
                .trim()
                .parse::<u16>()
                .ok()
                .filter(|port| *port != 0)
                .ok_or_else(|| "Enter a port between 1 and 65535.".to_owned())
        };
        let ports = self
            .ports
            .iter()
            .map(|port| {
                let host = port.host.read(cx).value();
                Ok(RunPort {
                    container: parse_port(port.container.read(cx).value().as_ref())?,
                    host: (!host.trim().is_empty())
                        .then(|| parse_port(host.as_ref()))
                        .transpose()?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mounts = self
            .mounts
            .iter()
            .map(|mount| BindMount {
                source: PathBuf::from(mount.source.read(cx).value().as_ref()),
                destination: mount.destination.read(cx).value().trim().to_owned(),
                writable: mount.writable,
            })
            .collect();
        let environment = self
            .environment
            .iter()
            .map(|row| {
                (
                    row.name.read(cx).value().trim().to_owned(),
                    row.value.read(cx).value().to_string(),
                )
            })
            .collect();
        Ok((RunSettings { ports, mounts }, RunEnvironment(environment)))
    }

    fn add_row(&mut self, kind: RowType, window: &mut Window, cx: &mut Context<RustyDocker>) {
        match kind {
            RowType::Port => self.ports.push(PortRow {
                container: field("Container port", "", window, cx),
                host: field("Host port (automatic)", "", window, cx),
            }),
            RowType::Environment => self.environment.push(EnvironmentRow {
                name: field("Name, e.g. APP_MODE", "", window, cx),
                value: cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder("Value")
                        .masked(true)
                }),
            }),
            RowType::Mount => self.mounts.push(MountRow {
                source: field("Host path", "", window, cx),
                destination: field("Container path, e.g. /data", "", window, cx),
                writable: false,
            }),
        }
    }
}

fn field(
    placeholder: &'static str,
    initial: &str,
    window: &mut Window,
    cx: &mut Context<RustyDocker>,
) -> Entity<InputState> {
    cx.new(|cx| {
        let mut input = InputState::new(window, cx).placeholder(placeholder);
        if !initial.is_empty() {
            input.set_value(initial.to_owned(), window, cx);
        }
        input
    })
}

impl RustyDocker {
    pub fn open_project_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_ui.has_dialog() || self.state.engine.is_none() {
            return;
        }
        self.project_ui.dialog = Some(Dialog::Folder(FolderDialog {
            ticket: uuid::Uuid::new_v4().simple().to_string(),
            field: field("Path to the project folder", "", window, cx),
            picking: false,
            validating: false,
            error: None,
        }));
        self.browse_project_folder(cx);
    }

    fn browse_project_folder(&mut self, cx: &mut Context<Self>) {
        let Some(Dialog::Folder(dialog)) = self.project_ui.dialog.as_mut() else {
            return;
        };
        if dialog.picking || dialog.validating {
            return;
        }
        dialog.picking = true;
        let ticket = dialog.ticket.clone();
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Add project folder".into()),
        });
        cx.spawn(async move |app, cx| {
            let picked = paths.await;
            let _ = app.update(cx, |app, cx| {
                let Some(Dialog::Folder(dialog)) = app.project_ui.dialog.as_mut() else {
                    return;
                };
                if dialog.ticket != ticket {
                    return;
                }
                dialog.picking = false;
                match picked {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            app.validate_project_folder(path, cx);
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => {
                        dialog.error = Some(
                            "The folder picker is unavailable. Enter the folder path to continue."
                                .into(),
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn validate_typed_folder(&mut self, cx: &mut Context<Self>) {
        let Some(Dialog::Folder(dialog)) = self.project_ui.dialog.as_ref() else {
            return;
        };
        let text = dialog.field.read(cx).value();
        self.validate_project_folder(PathBuf::from(text.trim()), cx);
    }

    fn validate_project_folder(&mut self, directory: PathBuf, cx: &mut Context<Self>) {
        let Some(Dialog::Folder(dialog)) = self.project_ui.dialog.as_mut() else {
            return;
        };
        if dialog.validating || dialog.picking || self.state.engine.is_none() {
            return;
        }
        if !directory.is_absolute() {
            dialog.error = Some("Enter the full path to the project folder.".into());
            cx.notify();
            return;
        }
        dialog.error = None;
        dialog.validating = true;
        let ticket = dialog.ticket.clone();
        self.send(Request::ValidateProjectFolder { ticket, directory });
        cx.notify();
    }

    pub fn project_folder_validated(
        &mut self,
        ticket: &str,
        result: Result<ProjectFolder, String>,
        cx: &mut Context<Self>,
    ) {
        let Some(Dialog::Folder(dialog)) = self.project_ui.dialog.as_mut() else {
            return;
        };
        if dialog.ticket != ticket {
            return;
        }
        dialog.validating = false;
        let folder = match result {
            Ok(folder) => folder,
            Err(error) => {
                dialog.error = Some(error);
                return;
            }
        };
        let mut config = self.state.config.clone();
        if let Some(saved) = config
            .project_folders
            .iter()
            .find(|saved| saved.folder.directory == folder.directory)
        {
            self.project_selection = Some(ProjectKey::Saved(saved.id.clone()));
            self.project_ui.close_dialog();
            self.state
                .push_toast(Toast::ok("That folder is already in Projects."));
            return;
        }
        if let ProjectKind::Compose { name } = &folder.kind
            && config.project_folders.iter().any(|saved| matches!(&saved.folder.kind, ProjectKind::Compose { name: other } if name == other))
        {
            dialog.error = Some(format!("A different saved folder already uses Compose project name \"{name}\"."));
            return;
        }
        let id = uuid::Uuid::new_v4().simple().to_string();
        config.project_folders.push(SavedProject {
            id: id.clone(),
            folder,
            settings: RunSettings::default(),
        });
        if let Err(error) = config.save_to(&self.config_path) {
            dialog.error = Some(format!("Could not save the project folder. {error}"));
            return;
        }
        self.state.config = config;
        self.project_selection = Some(ProjectKey::Saved(id));
        self.project_ui.close_dialog();
        self.state.push_toast(Toast::ok("Project folder added."));
        self.send(Request::Refresh(docker_core::Panel::Projects));
        cx.notify();
    }

    pub fn forget_project_folder(&mut self, cx: &mut Context<Self>) {
        let Some(ProjectKey::Saved(id)) = selected_project(self).map(|project| project.key) else {
            return;
        };
        if self.state.busy || self.project_ui.is_building() {
            return;
        }
        let mut config = self.state.config.clone();
        config.project_folders.retain(|project| project.id != id);
        match config.save_to(&self.config_path) {
            Ok(()) => {
                self.state.config = config;
                self.project_selection = None;
                self.state
                    .push_toast(Toast::ok("Folder removed from Projects."));
            }
            Err(error) => self.state.push_toast(Toast::error(format!(
                "Could not forget the folder. {error}"
            ))),
        }
        cx.notify();
    }

    pub fn open_build_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_ui.has_dialog() || self.project_ui.is_building() || self.state.busy {
            return;
        }
        let Some(saved) = selected_project(self).and_then(|project| project.buildable().cloned())
        else {
            return;
        };
        self.project_ui.dialog = Some(Dialog::Setup(Setup::new(&saved, window, cx)));
        cx.notify();
    }

    fn submit_build(&mut self, cx: &mut Context<Self>) {
        if self.project_ui.is_building() || self.state.engine.is_none() {
            return;
        }
        let Some(Dialog::Setup(setup)) = self.project_ui.dialog.as_mut() else {
            return;
        };
        let Some(project) = self
            .state
            .config
            .project_folders
            .iter()
            .find(|project| project.id == setup.id)
        else {
            return;
        };
        let (settings, environment) = match setup.settings(cx) {
            Ok(value) => value,
            Err(error) => {
                setup.error = Some(error);
                cx.notify();
                return;
            }
        };
        setup.error = None;
        self.project_ui.build = Some(BuildStatus {
            id: project.id.clone(),
            message: "Preparing Docker build…".into(),
            pending: Some(settings.clone()),
        });
        self.send(Request::BuildProject {
            id: project.id.clone(),
            directory: project.folder.directory.clone(),
            settings,
            environment,
        });
        cx.notify();
    }

    pub fn project_build_progress(&mut self, id: &str, message: String) {
        if let Some(build) = self
            .project_ui
            .build
            .as_mut()
            .filter(|build| build.id == id)
        {
            build.message = message;
        }
    }

    pub fn project_build_finished(
        &mut self,
        id: &str,
        result: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        let Some(build) = self
            .project_ui
            .build
            .as_mut()
            .filter(|build| build.id == id)
        else {
            return;
        };
        let Some(settings) = build.pending.take() else {
            return;
        };
        match result {
            Ok(_) => {
                self.project_ui.build = None;
                if matches!(&self.project_ui.dialog, Some(Dialog::Setup(setup)) if setup.id == id) {
                    self.project_ui.close_dialog();
                }
                let mut config = self.state.config.clone();
                if let Some(project) = config
                    .project_folders
                    .iter_mut()
                    .find(|project| project.id == id)
                {
                    project.settings = settings;
                    match config.save_to(&self.config_path) {
                        Ok(()) => self.state.config = config,
                        Err(error) => self.state.push_toast(Toast::error(format!(
                            "Container started. Could not save run settings. {error}"
                        ))),
                    }
                }
                self.state
                    .push_toast(Toast::ok("Project container started."));
            }
            Err(error) => {
                build.message = error.clone();
                if let Some(Dialog::Setup(setup)) = self
                    .project_ui
                    .dialog
                    .as_mut()
                    .filter(|dialog| matches!(dialog, Dialog::Setup(setup) if setup.id == id))
                {
                    setup.error = Some(error);
                }
            }
        }
        self.refresh_all(cx);
    }
}

pub fn render(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> Option<AnyElement> {
    match app.project_ui.dialog.as_ref()? {
        Dialog::Folder(folder) => Some(render_folder(folder, cx).into_any_element()),
        Dialog::Setup(setup) => Some(render_setup(setup, &app.project_ui, cx).into_any_element()),
    }
}

fn shell(title: &str, cx: &Context<RustyDocker>) -> gpui::Div {
    let theme = cx.theme();
    w::v_flex()
        .occlude()
        .w(px(680.0))
        .max_w_full()
        .max_h_full()
        .gap_3()
        .p_4()
        .bg(theme.popover)
        .border_1()
        .border_color(theme.border)
        .rounded(px(10.0))
        .child(w::title(title.to_owned(), cx))
}

fn close_button(text: &str, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    w::button("project-dialog-close", text, w::Btn::Ghost, cx).on_click(cx.listener(
        |app, _, _, cx| {
            app.project_ui.close_dialog();
            cx.notify();
        },
    ))
}

fn render_folder(folder: &FolderDialog, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let busy = folder.picking || folder.validating;
    shell("Add project folder", cx)
        .child(w::muted(
            "Choose a folder containing a Compose file or Dockerfile.",
            cx,
        ))
        .child(
            w::h_flex()
                .gap_2()
                .child(
                    gpui::div()
                        .flex_1()
                        .child(Input::new(&folder.field).disabled(busy)),
                )
                .when(!busy, |row| {
                    row.child(
                        w::button("project-folder-browse", "Browse…", w::Btn::Subtle, cx)
                            .on_click(cx.listener(|app, _, _, cx| app.browse_project_folder(cx))),
                    )
                }),
        )
        .children(
            folder
                .error
                .as_ref()
                .map(|error| w::muted(error.clone(), cx)),
        )
        .when(folder.validating, |dialog| {
            dialog.child(w::muted("Checking project folder…", cx))
        })
        .child(
            w::h_flex()
                .justify_end()
                .gap_2()
                .child(close_button("Cancel", cx))
                .when(!busy, |buttons| {
                    buttons.child(
                        w::button("project-folder-add", "Add folder", w::Btn::Accent, cx)
                            .on_click(cx.listener(|app, _, _, cx| app.validate_typed_folder(cx))),
                    )
                }),
        )
}

fn render_setup(setup: &Setup, ui: &ProjectUi, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let busy = ui.is_building();
    let mut content = w::v_flex()
        .id("project-run-fields")
        .min_h_0()
        .overflow_y_scroll()
        .gap_3();
    if busy {
        content = content.child(w::muted(
            ui.build_message(&setup.id)
                .unwrap_or("Building image…")
                .to_owned(),
            cx,
        ));
    } else {
        content = content
            .child(section("Ports", "Published on the Docker host’s loopback address. Leave the host port blank to choose one automatically.", "Add port", RowType::Port, cx))
            .children(setup.ports.iter().enumerate().map(|(index, port)| {
                row()
                    .child(gpui::div().flex_1().child(Input::new(&port.container)))
                    .child(gpui::div().flex_1().child(Input::new(&port.host)))
                    .child(remove_row(RowType::Port, index, cx))
            }))
            .child(section("Environment variables", "Values are passed to this container.", "Add variable", RowType::Environment, cx))
            .children(setup.environment.iter().enumerate().map(|(index, variable)| {
                row()
                    .child(gpui::div().flex_1().child(Input::new(&variable.name)))
                    .child(gpui::div().flex_1().child(Input::new(&variable.value).content_type(InputContentType::Password).mask_toggle()))
                    .child(remove_row(RowType::Environment, index, cx))
            }))
            .child(section("Mounts", "Share a file or folder with the container. Mounts start as read-only.", "Add mount", RowType::Mount, cx))
            .children(setup.mounts.iter().enumerate().map(|(index, mount)| {
                row()
                    .child(gpui::div().flex_1().child(Input::new(&mount.source)))
                    .child(gpui::div().flex_1().child(Input::new(&mount.destination)))
                    .child(w::button(format!("project-mount-mode-{index}"), if mount.writable { "Writable" } else { "Read-only" }, w::Btn::Subtle, cx)
                        .on_click(cx.listener(move |app, _, _, cx| {
                            if let Some(Dialog::Setup(setup)) = app.project_ui.dialog.as_mut()
                                && let Some(mount) = setup.mounts.get_mut(index)
                            {
                                mount.writable = !mount.writable;
                                cx.notify();
                            }
                        })))
                    .child(remove_row(RowType::Mount, index, cx))
            }))
            .children(setup.error.as_ref().map(|error| w::muted(error.clone(), cx)));
    }
    shell("Build & run", cx)
        .max_h(px(500.0))
        .child(w::muted(setup.name.clone(), cx))
        .child(content)
        .child(
            w::h_flex()
                .flex_none()
                .justify_end()
                .gap_2()
                .child(close_button(if busy { "Hide" } else { "Cancel" }, cx))
                .when(!busy, |buttons| {
                    buttons.child(
                        w::button("project-run", "Build & run", w::Btn::Accent, cx)
                            .on_click(cx.listener(|app, _, _, cx| app.submit_build(cx))),
                    )
                }),
        )
}

fn row() -> gpui::Div {
    w::h_flex().gap_2().items_center()
}

fn section(
    title: &'static str,
    help: &'static str,
    label: &'static str,
    kind: RowType,
    cx: &mut Context<RustyDocker>,
) -> impl IntoElement {
    w::v_flex()
        .gap_1()
        .child(
            w::h_flex()
                .items_center()
                .justify_between()
                .child(w::title(title, cx))
                .child(
                    w::button(label, label, w::Btn::Subtle, cx).on_click(cx.listener(
                        move |app, _, window, cx| {
                            if let Some(Dialog::Setup(setup)) = app.project_ui.dialog.as_mut() {
                                setup.add_row(kind, window, cx);
                                cx.notify();
                            }
                        },
                    )),
                ),
        )
        .child(w::muted(help, cx))
}

fn remove_row(kind: RowType, index: usize, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let section = match kind {
        RowType::Port => "port",
        RowType::Environment => "environment",
        RowType::Mount => "mount",
    };
    w::button(
        format!("project-{section}-remove-{index}"),
        "Remove",
        w::Btn::Ghost,
        cx,
    )
    .on_click(cx.listener(move |app, _, _, cx| {
        if let Some(Dialog::Setup(setup)) = app.project_ui.dialog.as_mut() {
            match kind {
                RowType::Port if index < setup.ports.len() => {
                    setup.ports.remove(index);
                }
                RowType::Environment if index < setup.environment.len() => {
                    setup.environment.remove(index);
                }
                RowType::Mount if index < setup.mounts.len() => {
                    setup.mounts.remove(index);
                }
                _ => {}
            }
            cx.notify();
        }
    }))
}
