//! Containers panel: fixed-height list plus logs/stats/inspect detail.

use docker_core::{
    ContainerAction, ContainerState, ContainerSummary, InspectTarget, LogOptions, Request,
};
use eframe::egui::{self, Align, Key, RichText, Ui};
use ui_kit::theme;
use ui_kit::widgets::{
    empty_state, fixed_row, row_dot, row_text_left, row_text_right, section_header,
};

use crate::state::{AppState, Confirm, Toast};
use crate::views::{PanelView, detail, filter_box, fuzzy_match, state_color, truncate};

#[derive(Default)]
pub struct ContainersView {
    selected: Option<String>,
    tab: detail::DetailTab,
    /// Container whose logs we already started for the current selection.
    watched: Option<String>,
    scroll_to_selection: bool,
}

impl ContainersView {
    pub fn new() -> Self {
        let tab = match std::env::var("RUSTYDOCKER_TAB").as_deref() {
            Ok("stats") => detail::DetailTab::Stats,
            Ok("inspect") => detail::DetailTab::Inspect,
            _ => detail::DetailTab::Logs,
        };
        Self {
            selected: None,
            tab,
            watched: None,
            scroll_to_selection: false,
        }
    }
    pub fn selected_id(&self) -> Option<String> {
        self.selected.clone()
    }

    fn filtered<'a>(&self, state: &'a AppState) -> Vec<&'a ContainerSummary> {
        let filter = state.filter.trim();
        state
            .containers
            .iter()
            .filter(|c| state.show_stopped || c.state.is_running())
            .filter(|c| fuzzy_match(c.display_name(), filter) || fuzzy_match(&c.image, filter))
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
        self.select(state, rows[next].id.clone());
    }

    fn jump(&mut self, state: &AppState, to_end: bool) {
        let rows = self.filtered(state);
        let target = if to_end { rows.last() } else { rows.first() };
        if let Some(container) = target {
            self.select(state, container.id.clone());
        }
    }

    fn select(&mut self, _state: &AppState, id: String) {
        if self.selected.as_deref() != Some(id.as_str()) {
            self.watched = None;
            self.scroll_to_selection = true;
        }
        self.selected = Some(id);
    }
}

/// Width reserved on the right of a row for the status column.
const STATUS_WIDTH: f32 = 128.0;

impl PanelView for ContainersView {
    fn draw_list(&mut self, ui: &mut Ui, state: &mut AppState, _out: &mut Vec<Request>) {
        section_header(
            ui,
            "CONTAINERS",
            &format!(
                "{} running / {}",
                state.running_count(),
                state.containers.len()
            ),
        );
        filter_box(ui, state);
        ui.separator();

        // A project action can ask for a specific container's logs.
        if let Some(id) = state.pending_container.take() {
            self.selected = Some(id.clone());
            self.tab = detail::DetailTab::Logs;
            self.watched = Some(id);
            self.scroll_to_selection = true;
        }
        let rows = self.filtered(state);
        // QA hook: `RUSTYDOCKER_SELECT=1` preselects the first row.
        if self.selected.is_none()
            && std::env::var_os("RUSTYDOCKER_SELECT").is_some()
            && let Some(first) = rows.first()
        {
            self.selected = Some(first.id.clone());
        }
        let selected = self.selected.clone();
        let mut clicked: Option<String> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if rows.is_empty() {
                    empty_state(ui, "nothing here", "start a container or clear the filter");
                    return;
                }
                for container in rows {
                    let is_selected = selected.as_deref() == Some(container.id.as_str());
                    let (rect, response) = fixed_row(ui, 22.0, is_selected);
                    if ui.is_rect_visible(rect) {
                        row_dot(ui, rect, 9.0, state_color(container.state));
                        let left_color = if is_selected {
                            theme::TEXT
                        } else {
                            theme::MUTED
                        };
                        let right =
                            if state.stats_container.as_deref() == Some(container.id.as_str()) {
                                match &state.stats {
                                    Some(stats) => format!(
                                        "cpu {:.1}% · mem {:.0}%",
                                        stats.cpu_percent, stats.mem_percent
                                    ),
                                    None => truncate(&container.status, 16),
                                }
                            } else {
                                truncate(&container.status, 16)
                            };
                        let budget =
                            ((rect.width() - STATUS_WIDTH - 34.0) / 7.0).clamp(6.0, 48.0) as usize;
                        row_text_left(ui, rect, 22.0, container.display_name(), left_color, budget);
                        row_text_right(ui, rect, 8.0, &right, theme::MUTED);
                    }
                    if response.clicked() {
                        clicked = Some(container.id.clone());
                    }
                    if is_selected && self.scroll_to_selection {
                        ui.scroll_to_rect(rect, Some(Align::Center));
                    }
                }
            });

        if let Some(id) = clicked {
            self.select(state, id);
        }
        self.scroll_to_selection = false;
    }

    fn draw_main(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>) {
        let Some(selected) = self.selected.clone() else {
            empty_state(
                ui,
                "no container selected",
                "click a container on the left to see logs, stats and inspect",
            );
            return;
        };
        let Some(container) = state.selected_container(&selected).cloned() else {
            self.selected = None;
            self.watched = None;
            empty_state(
                ui,
                "container is gone",
                "the list refreshes every couple of seconds",
            );
            return;
        };

        ui.add_space(2.0);
        if self.tab != detail::DetailTab::Stats {
            state.stats_container = None;
        }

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
            let paused = container.state == ContainerState::Paused;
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
            if ui.button("attach").clicked() {
                attach(self, state, &container.id, out);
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
            meta(
                ui,
                "created",
                &crate::views::relative_age(container.created),
            );
        });

        ui.add_space(4.0);
        ui.separator();
        detail::tab_bar(ui, &mut self.tab);
        ui.add_space(4.0);

        // Opening the logs tab streams immediately, like lazydocker.
        if self.tab == detail::DetailTab::Logs && self.watched.as_deref() != Some(&container.id) {
            self.watched = Some(container.id.clone());
            out.push(Request::WatchLogs {
                container: container.id.clone(),
                opts: LogOptions::default(),
            });
        }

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
        if ui.input(|i| i.key_pressed(Key::G) && i.modifiers.shift) {
            self.jump(state, true);
        }
        if ui.input(|i| i.key_pressed(Key::G) && !i.modifiers.shift) {
            self.jump(state, false);
        }

        let Some(id) = self.selected.clone() else {
            return;
        };
        let Some(container) = state.selected_container(&id).cloned() else {
            return;
        };

        if ui.input(|i| i.key_pressed(Key::M)) {
            self.tab = detail::DetailTab::Logs;
            self.watched = Some(id.clone());
            out.push(Request::WatchLogs {
                container: id.clone(),
                opts: LogOptions::default(),
            });
        }
        if ui.input(|i| i.key_pressed(Key::A)) {
            attach(self, state, &id, out);
        }
        if ui.input(|i| i.key_pressed(Key::I)) {
            self.tab = detail::DetailTab::Inspect;
            out.push(Request::Inspect(InspectTarget::Container(id.clone())));
        }
        if ui.input(|i| i.key_pressed(Key::W)) {
            match container.first_http_url() {
                Some(url) => {
                    let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
                    state.push_toast(Toast::ok(format!("opening {url}")));
                }
                None => state.push_toast(Toast::error("no published HTTP port")),
            }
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
            let paused = container.state == ContainerState::Paused;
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
        "click rows to select · buttons above act on the selection · / filter"
    }

    fn clear_selection(&mut self) {
        self.selected = None;
        self.watched = None;
    }
}

/// `a`: read-only in-app attach. The daemon socket is not exposed to the UI, so
/// attach is rendered as a following log stream instead of a PTY.
fn attach(view: &mut ContainersView, state: &mut AppState, id: &str, out: &mut Vec<Request>) {
    view.tab = detail::DetailTab::Logs;
    view.watched = Some(id.to_owned());
    out.push(Request::WatchLogs {
        container: id.to_owned(),
        opts: LogOptions {
            tail: 500,
            follow: true,
            timestamps: true,
            since: None,
        },
    });
    state.push_toast(Toast::ok("attached (read-only)"));
}

fn open_shell(state: &mut AppState, id: &str) {
    let argv = vec![
        "docker".to_owned(),
        "exec".to_owned(),
        "-it".to_owned(),
        id.to_owned(),
        "/bin/sh".to_owned(),
    ];
    let toast = match crate::terminal::launch(&argv) {
        Ok(term) => Toast::ok(format!("shell opened in {term}")),
        Err(err) => Toast::error(format!("cannot open a terminal: {err}")),
    };
    state.push_toast(toast);
}

fn meta(ui: &mut Ui, key: &str, value: &str) {
    ui.label(RichText::new(key).small().color(theme::MUTED));
    let budget = (ui.available_width() / 7.0).max(8.0) as usize;
    ui.label(
        RichText::new(truncate(value, budget))
            .small()
            .color(theme::TEXT),
    );
    ui.add_space(10.0);
}
