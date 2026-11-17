//! Containers panel: list + logs/stats/inspect detail.
//!
//! OWNER: worker W3.

use docker_core::{ContainerAction, ContainerSummary, InspectTarget, LogOptions, Request};
use eframe::egui::{self, Key, RichText, Ui};
use ui_kit::theme;

use crate::state::{AppState, Confirm, Toast};
use crate::views::{
    PanelView, detail, empty_state, right_label, section, state_color, state_dot, truncate,
};

#[derive(Default)]
pub struct ContainersView {
    selected: Option<String>,
    tab: detail::DetailTab,
}

impl ContainersView {
    fn filtered<'a>(&self, state: &'a AppState) -> Vec<&'a ContainerSummary> {
        let filter = state.filter.trim().to_ascii_lowercase();
        state
            .containers
            .iter()
            .filter(|c| state.show_stopped || c.state.is_running())
            .filter(|c| {
                filter.is_empty()
                    || c.display_name().to_ascii_lowercase().contains(&filter)
                    || c.image.to_ascii_lowercase().contains(&filter)
            })
            .collect()
    }

    fn step(&mut self, state: &AppState, delta: isize) {
        let rows = self.filtered(state);
        if rows.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_deref()
            .and_then(|id| rows.iter().position(|c| c.id == id));
        let next = match current {
            Some(index) => (index as isize + delta).clamp(0, rows.len() as isize - 1) as usize,
            None => 0,
        };
        self.selected = Some(rows[next].id.clone());
    }
}

impl PanelView for ContainersView {
    fn draw_list(&mut self, ui: &mut Ui, state: &mut AppState, _out: &mut Vec<Request>) {
        ui.horizontal(|ui| {
            section(ui, "CONTAINERS");
            right_label(
                ui,
                format!(
                    "{} running / {}",
                    state.running_count(),
                    state.containers.len()
                ),
            );
        });
        ui.add(
            egui::TextEdit::singleline(&mut state.filter)
                .hint_text("filter")
                .desired_width(f32::INFINITY),
        );
        ui.separator();

        let selected = self.selected.clone();
        let rows = self.filtered(state);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if rows.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("nothing here").small().color(theme::MUTED));
                }
                for container in rows {
                    let is_selected = selected.as_deref() == Some(container.id.as_str());
                    let label = format!(
                        "{} {:<20} {}",
                        state_dot(container.state),
                        truncate(container.display_name(), 20),
                        container.status
                    );
                    let text = RichText::new(label).color(if is_selected {
                        theme::TEXT
                    } else {
                        theme::MUTED
                    });
                    if ui.selectable_label(is_selected, text).clicked() {
                        self.selected = Some(container.id.clone());
                    }
                }
            });
    }

    fn draw_main(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>) {
        let Some(selected) = self.selected.clone() else {
            empty_state(
                ui,
                "no container selected",
                "j/k to move · m logs · s stop · r restart · p pause · d remove",
            );
            return;
        };
        let Some(container) = state.selected_container(&selected).cloned() else {
            self.selected = None;
            empty_state(
                ui,
                "container is gone",
                "the list refreshes every couple of seconds",
            );
            return;
        };

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(container.display_name())
                    .size(15.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.label(RichText::new(container.state.label()).color(state_color(container.state)));
            ui.label(RichText::new(truncate(&container.image, 48)).color(theme::MUTED));
        });

        ui.horizontal(|ui| {
            let running = container.state.is_running();
            let label = if running { "stop" } else { "start" };
            if ui.button(label).clicked() {
                out.push(Request::ContainerAction {
                    id: container.id.clone(),
                    action: if running {
                        ContainerAction::Stop
                    } else {
                        ContainerAction::Start
                    },
                });
            }
            if ui.button("restart").clicked() {
                out.push(Request::ContainerAction {
                    id: container.id.clone(),
                    action: ContainerAction::Restart,
                });
            }
            let paused = container.state == docker_core::ContainerState::Paused;
            if ui
                .button(if paused { "unpause" } else { "pause" })
                .clicked()
            {
                out.push(Request::ContainerAction {
                    id: container.id.clone(),
                    action: if paused {
                        ContainerAction::Unpause
                    } else {
                        ContainerAction::Pause
                    },
                });
            }
            if ui.button("shell").clicked() {
                open_shell(state, &container.id);
            }
            if ui.button("remove").clicked() {
                state.confirm = Some(Confirm {
                    title: "Remove container".to_owned(),
                    body: format!(
                        "Remove {}? This cannot be undone.",
                        container.display_name()
                    ),
                    confirm_label: "remove".to_owned(),
                    request: Request::ContainerAction {
                        id: container.id.clone(),
                        action: ContainerAction::Remove,
                    },
                });
            }
            if let Some(url) = container.first_http_url()
                && ui.button("open").clicked()
            {
                let _ = std::process::Command::new("xdg-open").arg(url).spawn();
            }
        });

        ui.horizontal_wrapped(|ui| {
            meta(ui, "id", container.short_id());
            if !container.ports.is_empty() {
                let ports = container
                    .ports
                    .iter()
                    .map(|p| p.display())
                    .collect::<Vec<_>>()
                    .join("  ");
                meta(ui, "ports", &ports);
            }
            if let Some(project) = &container.compose_project {
                meta(ui, "project", project);
            }
            if let Some(service) = &container.compose_service {
                meta(ui, "service", service);
            }
        });

        ui.add_space(4.0);
        ui.separator();
        detail::tab_bar(ui, &mut self.tab);
        ui.add_space(4.0);

        match self.tab {
            detail::DetailTab::Logs => detail::logs::show(ui, state, &container.id, out),
            detail::DetailTab::Stats => detail::stats::show(ui, state, &container.id, out),
            detail::DetailTab::Inspect => detail::inspect::show(
                ui,
                state,
                InspectTarget::Container(container.id.clone()),
                out,
            ),
        }
    }

    fn handle_keys(&mut self, ui: &Ui, state: &mut AppState, out: &mut Vec<Request>) {
        if ui.ctx().memory(|m| m.focused().is_some()) {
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

        let Some(id) = self.selected.clone() else {
            return;
        };
        let Some(container) = state.selected_container(&id).cloned() else {
            return;
        };

        if ui.input(|i| i.key_pressed(Key::M)) {
            self.tab = detail::DetailTab::Logs;
            out.push(Request::WatchLogs {
                container: id.clone(),
                opts: LogOptions::default(),
            });
        }
        if ui.input(|i| i.key_pressed(Key::S)) {
            let action = if container.state.is_running() {
                ContainerAction::Stop
            } else {
                ContainerAction::Start
            };
            out.push(Request::ContainerAction {
                id: id.clone(),
                action,
            });
        }
        if ui.input(|i| i.key_pressed(Key::R)) {
            out.push(Request::ContainerAction {
                id: id.clone(),
                action: ContainerAction::Restart,
            });
        }
        if ui.input(|i| i.key_pressed(Key::P)) {
            let paused = container.state == docker_core::ContainerState::Paused;
            out.push(Request::ContainerAction {
                id: id.clone(),
                action: if paused {
                    ContainerAction::Unpause
                } else {
                    ContainerAction::Pause
                },
            });
        }
        if ui.input(|i| i.key_pressed(Key::E)) {
            open_shell(state, &id);
        }
        if ui.input(|i| i.key_pressed(Key::D)) {
            state.confirm = Some(Confirm {
                title: "Remove container".to_owned(),
                body: format!(
                    "Remove {}? This cannot be undone.",
                    container.display_name()
                ),
                confirm_label: "remove".to_owned(),
                request: Request::ContainerAction {
                    id: id.clone(),
                    action: ContainerAction::Remove,
                },
            });
        }
    }

    fn hint(&self) -> &'static str {
        "s start/stop · r restart · p pause · d remove · m logs · E shell · / filter"
    }
}

fn open_shell(state: &mut AppState, id: &str) {
    let argv = vec![
        "docker".to_owned(),
        "exec".to_owned(),
        "-it".to_owned(),
        id.to_owned(),
        "/bin/sh".to_owned(),
    ];
    state.toast = Some(match crate::terminal::launch(&argv) {
        Ok(term) => Toast::ok(format!("shell opened in {term}")),
        Err(err) => Toast::error(format!("cannot open a terminal: {err}")),
    });
}

fn meta(ui: &mut Ui, key: &str, value: &str) {
    ui.label(RichText::new(key).small().color(theme::MUTED));
    ui.label(
        RichText::new(truncate(value, 64))
            .small()
            .color(theme::TEXT),
    );
    ui.add_space(10.0);
}
