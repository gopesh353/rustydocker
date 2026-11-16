//! Compose projects panel. OWNER: worker W5.

use docker_core::{ComposeAction, ComposeProject, Request};
use eframe::egui::{self, Key, RichText, Ui};
use ui_kit::theme;

use crate::state::AppState;
use crate::views::{
    PanelView, empty_state, right_label, section, state_color, state_dot, truncate,
};

#[derive(Default)]
pub struct ProjectsView {
    selected: Option<String>,
}

impl ProjectsView {
    fn filtered<'a>(&self, state: &'a AppState) -> Vec<&'a ComposeProject> {
        let filter = state.filter.trim().to_ascii_lowercase();
        state
            .projects
            .iter()
            .filter(|project| {
                filter.is_empty() || project.name.to_ascii_lowercase().contains(&filter)
            })
            .collect()
    }
}

impl PanelView for ProjectsView {
    fn draw_list(&mut self, ui: &mut Ui, state: &mut AppState, _out: &mut Vec<Request>) {
        ui.horizontal(|ui| {
            section(ui, "PROJECTS");
            right_label(ui, format!("{}", state.projects.len()));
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
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("no compose projects")
                            .small()
                            .color(theme::MUTED),
                    );
                    ui.label(
                        RichText::new("projects are discovered from container labels")
                            .small()
                            .color(theme::MUTED),
                    );
                }
                for project in rows {
                    let is_selected = selected.as_deref() == Some(project.name.as_str());
                    let label = format!(
                        "{:<24} {} services",
                        truncate(&project.name, 24),
                        project.services.len()
                    );
                    if ui
                        .selectable_label(
                            is_selected,
                            RichText::new(label).color(if is_selected {
                                theme::TEXT
                            } else {
                                theme::MUTED
                            }),
                        )
                        .clicked()
                    {
                        self.selected = Some(project.name.clone());
                    }
                }
            });
    }

    fn draw_main(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>) {
        let Some(selected) = self.selected.clone() else {
            empty_state(
                ui,
                "no project selected",
                "compose projects group containers by label · U up · D down",
            );
            return;
        };
        let Some(project) = state.projects.iter().find(|p| p.name == selected).cloned() else {
            self.selected = None;
            empty_state(
                ui,
                "project is gone",
                "the list refreshes every couple of seconds",
            );
            return;
        };

        ui.label(
            RichText::new(&project.name)
                .size(15.0)
                .strong()
                .color(theme::TEXT),
        );
        ui.label(
            RichText::new(&project.working_dir)
                .small()
                .color(theme::MUTED),
        );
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
        });
        ui.separator();
        for service in &project.services {
            ui.horizontal(|ui| {
                ui.label(RichText::new(state_dot(service.state)).color(state_color(service.state)));
                ui.label(RichText::new(&service.name).color(theme::TEXT));
                if let Some(image) = &service.image {
                    ui.label(
                        RichText::new(truncate(image, 42))
                            .small()
                            .color(theme::MUTED),
                    );
                }
            });
        }
    }

    fn handle_keys(&mut self, ui: &Ui, state: &mut AppState, _out: &mut Vec<Request>) {
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        let rows: Vec<String> = self
            .filtered(state)
            .into_iter()
            .map(|project| project.name.clone())
            .collect();
        if rows.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_deref()
            .and_then(|name| rows.iter().position(|row| row == name));
        let down = ui.input(|i| i.key_pressed(Key::J) || i.key_pressed(Key::ArrowDown));
        let up = ui.input(|i| i.key_pressed(Key::K) || i.key_pressed(Key::ArrowUp));
        if down {
            let next = match current {
                Some(index) => (index + 1).min(rows.len() - 1),
                None => 0,
            };
            self.selected = Some(rows[next].clone());
        }
        if up {
            let next = match current {
                Some(index) => index.saturating_sub(1),
                None => 0,
            };
            self.selected = Some(rows[next].clone());
        }
    }

    fn hint(&self) -> &'static str {
        "u up service · U up project · D down project · m logs · / filter"
    }
}
