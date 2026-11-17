//! Compose projects panel. OWNER: worker W5.

use docker_core::{
    ComposeAction, ComposeProject, ComposeService, ContainerState, InspectTarget, LogOptions,
    Panel, Request,
};
use eframe::egui::{self, Key, RichText, Ui};
use ui_kit::theme;

use crate::state::AppState;
use crate::views::{
    PanelView, empty_state, filter_box, fuzzy_match, resource_row, right_label, section,
    state_color, state_dot, truncate,
};

#[derive(Default)]
pub struct ProjectsView {
    selected: Option<String>,
    /// Service focused inside the selected project (keyboard actions target it).
    service: Option<String>,
    /// Scroll the list to the selected row on the next frame.
    scroll_to_selected: bool,
}

impl ProjectsView {
    fn filtered<'a>(&self, state: &'a AppState) -> Vec<&'a ComposeProject> {
        let filter = state.filter.trim();
        state
            .projects
            .iter()
            .filter(|project| fuzzy_match(&project.name, filter))
            .collect()
    }

    fn project(&self, state: &AppState) -> Option<ComposeProject> {
        let selected = self.selected.as_deref()?;
        state
            .projects
            .iter()
            .find(|project| project.name == selected)
            .cloned()
    }

    fn focused_service<'a>(&self, project: &'a ComposeProject) -> Option<&'a ComposeService> {
        self.service
            .as_deref()
            .and_then(|name| project.services.iter().find(|service| service.name == name))
            .or_else(|| project.services.first())
    }

    fn step(&mut self, state: &AppState, delta: isize) {
        let rows = self.filtered(state);
        if rows.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_deref()
            .and_then(|name| rows.iter().position(|project| project.name == name));
        let next = match current {
            Some(index) => (index as isize + delta).clamp(0, rows.len() as isize - 1) as usize,
            None => 0,
        };
        let next_name = rows[next].name.clone();
        if self.selected.as_deref() != Some(next_name.as_str()) {
            self.selected = Some(next_name);
            self.service = None;
            self.scroll_to_selected = true;
        }
    }

    /// `running` when every service runs, `exited` when none does, and a mixed
    /// state in between (rendered with the half dot).
    fn aggregate(project: &ComposeProject) -> (ContainerState, String) {
        let total = project.services.len();
        let running = project
            .services
            .iter()
            .filter(|service| service.state.is_running())
            .count();
        let state = if total == 0 {
            ContainerState::Unknown
        } else if running == total {
            ContainerState::Running
        } else if running == 0 {
            ContainerState::Exited
        } else {
            ContainerState::Paused
        };
        let detail = if total == running {
            format!("{running}/{total} running")
        } else if running == 0 {
            format!("0/{total} running")
        } else {
            format!("{running}/{total} running (mixed)")
        };
        (state, detail)
    }
}

impl PanelView for ProjectsView {
    fn draw_list(&mut self, ui: &mut Ui, state: &mut AppState, _out: &mut Vec<Request>) {
        ui.horizontal(|ui| {
            section(ui, "PROJECTS");
            right_label(ui, format!("{}", state.projects.len()));
        });
        filter_box(ui, state);
        ui.separator();

        if state.projects.is_empty() {
            ui.add_space(12.0);
            ui.label(
                RichText::new("no compose projects — start one with docker compose up")
                    .small()
                    .color(theme::MUTED),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("projects are discovered from container labels")
                    .small()
                    .color(theme::MUTED),
            );
            self.selected = None;
            self.service = None;
            return;
        }

        let rows = self.filtered(state);
        // Keep the selection while it still exists; otherwise fall back to the
        // first visible project so the main pane is never stuck.
        let still_visible = self
            .selected
            .as_deref()
            .is_some_and(|name| rows.iter().any(|project| project.name == name));
        if !still_visible {
            self.selected = rows.first().map(|project| project.name.clone());
            self.service = None;
        }

        let selected = self.selected.clone();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if rows.is_empty() {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("no project matches the filter")
                            .small()
                            .color(theme::MUTED),
                    );
                }
                for project in rows {
                    let is_selected = selected.as_deref() == Some(project.name.as_str());
                    let (aggregate, detail) = Self::aggregate(project);
                    let right = format!("{} svc", project.services.len());
                    let response = resource_row(
                        ui,
                        is_selected,
                        &project.name,
                        &right,
                        Some(state_color(aggregate)),
                        if is_selected {
                            theme::TEXT
                        } else {
                            theme::MUTED
                        },
                    )
                    .on_hover_text(detail);
                    if response.clicked() {
                        if self.selected.as_deref() != Some(project.name.as_str()) {
                            self.service = None;
                        }
                        self.selected = Some(project.name.clone());
                    }
                    if is_selected && self.scroll_to_selected {
                        response.scroll_to_me(Some(egui::Align::Center));
                        self.scroll_to_selected = false;
                    }
                }
            });
    }

    fn draw_main(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>) {
        if state.projects.is_empty() {
            empty_state(
                ui,
                "no compose projects — start one with docker compose up",
                "projects are discovered from the com.docker.compose.project label",
            );
            return;
        }

        if self.selected.is_none() {
            empty_state(
                ui,
                "no project selected",
                "j/k to move · U up project · D down project · i inspect",
            );
            return;
        }
        let Some(project) = self.project(state) else {
            self.selected = None;
            empty_state(
                ui,
                "project is gone",
                "the list refreshes every couple of seconds",
            );
            return;
        };

        let (aggregate, detail) = Self::aggregate(&project);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&project.name)
                    .size(15.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.label(RichText::new(state_dot(aggregate)).color(state_color(aggregate)))
                .on_hover_text(detail);
            ui.label(
                RichText::new(format!("{} services", project.services.len()))
                    .small()
                    .color(theme::MUTED),
            );
        });

        ui.horizontal(|ui| {
            ui.label(RichText::new("dir").small().color(theme::MUTED));
            ui.label(
                RichText::new(truncate(&project.working_dir, 78))
                    .small()
                    .color(theme::TEXT),
            );
            if !project.working_dir.is_empty()
                && ui
                    .small_button("copy")
                    .on_hover_text("copy working directory")
                    .clicked()
            {
                ui.ctx().copy_text(project.working_dir.clone());
            }
        });

        if !project.config_files.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("config").small().color(theme::MUTED));
                for file in &project.config_files {
                    ui.label(RichText::new(truncate(file, 64)).small().color(theme::TEXT));
                }
            });
        }

        ui.horizontal(|ui| {
            if ui.button("up").clicked() {
                out.push(Request::ComposeAction {
                    project: project.name.clone(),
                    action: ComposeAction::UpProject,
                });
            }
            if ui.button("down").clicked() {
                out.push(Request::ComposeAction {
                    project: project.name.clone(),
                    action: ComposeAction::DownProject,
                });
            }
            if ui.button("restart").clicked() {
                out.push(Request::ComposeAction {
                    project: project.name.clone(),
                    action: ComposeAction::RestartProject,
                });
            }
            if ui.button("inspect").clicked() {
                out.push(Request::Inspect(InspectTarget::Project(
                    project.name.clone(),
                )));
            }
        });

        ui.add_space(4.0);
        ui.separator();
        ui.horizontal(|ui| {
            section(ui, "SERVICES");
            right_label(ui, format!("{}", project.services.len()));
        });

        egui::ScrollArea::vertical()
            .id_salt("project-services")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for service in &project.services {
                    self.service_row(ui, state, out, &project, service);
                }
            });
    }

    fn handle_keys(&mut self, ui: &Ui, state: &mut AppState, out: &mut Vec<Request>) {
        if ui.ctx().memory(|memory| memory.focused().is_some()) {
            return;
        }

        let down = ui.input(|i| i.key_pressed(Key::J) || i.key_pressed(Key::ArrowDown));
        let up = ui.input(|i| i.key_pressed(Key::K) || i.key_pressed(Key::ArrowUp));
        if down {
            self.step(state, 1);
        }
        if up {
            self.step(state, -1);
        }

        let Some(project) = self.project(state) else {
            return;
        };
        let shift = ui.input(|i| i.modifiers.shift);
        let focused_service = self.focused_service(&project).cloned();

        if ui.input(|i| i.key_pressed(Key::I)) {
            out.push(Request::Inspect(InspectTarget::Project(
                project.name.clone(),
            )));
        }

        if ui.input(|i| i.key_pressed(Key::U)) {
            let action = if shift {
                ComposeAction::UpProject
            } else if let Some(service) = &focused_service {
                ComposeAction::UpService {
                    service: service.name.clone(),
                }
            } else {
                return;
            };
            out.push(Request::ComposeAction {
                project: project.name.clone(),
                action,
            });
        }

        if ui.input(|i| i.key_pressed(Key::D)) {
            let action = if shift {
                ComposeAction::DownProject
            } else if let Some(service) = &focused_service {
                ComposeAction::DownService {
                    service: service.name.clone(),
                }
            } else {
                return;
            };
            out.push(Request::ComposeAction {
                project: project.name.clone(),
                action,
            });
        }

        if ui.input(|i| i.key_pressed(Key::R)) {
            let action = if shift {
                ComposeAction::RestartProject
            } else if let Some(service) = &focused_service {
                ComposeAction::RestartService {
                    service: service.name.clone(),
                }
            } else {
                return;
            };
            out.push(Request::ComposeAction {
                project: project.name.clone(),
                action,
            });
        }

        if ui.input(|i| i.key_pressed(Key::M))
            && let Some(container) = focused_service
                .as_ref()
                .and_then(|service| service.container_id.clone())
        {
            jump_to_logs(state, out, container);
        }
    }

    fn hint(&self) -> &'static str {
        "u/U up service/project · d/D stop/down · r restart · m logs · i inspect · / filter"
    }

    fn clear_selection(&mut self) {
        self.selected = None;
        self.service = None;
    }
}

impl ProjectsView {
    fn service_row(
        &mut self,
        ui: &mut Ui,
        state: &mut AppState,
        out: &mut Vec<Request>,
        project: &ComposeProject,
        service: &ComposeService,
    ) {
        let container_id = service
            .container_id
            .as_deref()
            .filter(|id| !id.is_empty())
            .map(str::to_owned);
        let http_url = container_id
            .as_deref()
            .and_then(|id| state.containers.iter().find(|container| container.id == id))
            .and_then(|container| container.first_http_url());
        let running = service.state.is_running();

        ui.horizontal(|ui| {
            ui.label(RichText::new(state_dot(service.state)).color(state_color(service.state)));
            let focused = self.service.as_deref() == Some(service.name.as_str());
            if ui
                .selectable_label(
                    focused,
                    RichText::new(truncate(&service.name, 22)).color(if focused {
                        theme::ACCENT
                    } else {
                        theme::TEXT
                    }),
                )
                .clicked()
            {
                self.service = Some(service.name.clone());
            }
            if let Some(image) = &service.image {
                ui.label(
                    RichText::new(truncate(image, 36))
                        .small()
                        .color(theme::MUTED),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let Some(container_id) = container_id.as_deref() else {
                    ui.label(RichText::new("no container").small().color(theme::MUTED));
                    return;
                };

                let commands: Vec<(String, String)> = state
                    .config
                    .commands_for_panel("containers")
                    .filter(|command| command.validate().is_ok())
                    .map(|command| (command.name.clone(), command.command.clone()))
                    .collect();
                if !commands.is_empty() {
                    ui.menu_button("run", |ui| {
                        for (name, command) in &commands {
                            if ui.button(name).on_hover_text(command.as_str()).clicked() {
                                out.push(Request::RunCustom {
                                    container: container_id.to_owned(),
                                    command: command.clone(),
                                });
                                ui.close();
                            }
                        }
                    });
                }

                if let Some(url) = &http_url
                    && ui.button("open").on_hover_text(url.as_str()).clicked()
                {
                    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
                }

                if ui.button("logs").clicked() {
                    jump_to_logs(state, out, container_id.to_owned());
                }
                if ui.button("restart").clicked() {
                    out.push(Request::ComposeAction {
                        project: project.name.clone(),
                        action: ComposeAction::RestartService {
                            service: service.name.clone(),
                        },
                    });
                }
                if ui.button(if running { "stop" } else { "start" }).clicked() {
                    out.push(Request::ComposeAction {
                        project: project.name.clone(),
                        action: if running {
                            ComposeAction::DownService {
                                service: service.name.clone(),
                            }
                        } else {
                            ComposeAction::UpService {
                                service: service.name.clone(),
                            }
                        },
                    });
                }
            });
        });
    }
}

/// Focus the containers panel on `container` and open its logs tab.
fn jump_to_logs(state: &mut AppState, out: &mut Vec<Request>, container: String) {
    state.active = Panel::Containers;
    state.pending_container = Some(container.clone());
    out.push(Request::Refresh(Panel::Containers));
    out.push(Request::WatchLogs {
        container,
        opts: LogOptions::default(),
    });
}
