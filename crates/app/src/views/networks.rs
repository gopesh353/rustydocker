//! Networks panel. OWNER: worker W4.

use docker_core::{NetworkAction, NetworkSummary, Request};
use eframe::egui::{self, Key, RichText, Ui};
use ui_kit::theme;

use crate::state::{AppState, Confirm};
use crate::views::{PanelView, empty_state, right_label, section, truncate};

#[derive(Default)]
pub struct NetworksView {
    selected: Option<String>,
}

impl NetworksView {
    fn filtered<'a>(&self, state: &'a AppState) -> Vec<&'a NetworkSummary> {
        let filter = state.filter.trim().to_ascii_lowercase();
        state
            .networks
            .iter()
            .filter(|network| {
                filter.is_empty()
                    || network.name.to_ascii_lowercase().contains(&filter)
                    || network.driver.to_ascii_lowercase().contains(&filter)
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
            .and_then(|id| rows.iter().position(|network| network.id == id));
        let next = match current {
            Some(index) => (index as isize + delta).clamp(0, rows.len() as isize - 1) as usize,
            None => 0,
        };
        self.selected = Some(rows[next].id.clone());
    }
}

impl PanelView for NetworksView {
    fn draw_list(&mut self, ui: &mut Ui, state: &mut AppState, _out: &mut Vec<Request>) {
        ui.horizontal(|ui| {
            section(ui, "NETWORKS");
            right_label(ui, format!("{}", state.networks.len()));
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
                    ui.label(RichText::new("no networks").small().color(theme::MUTED));
                }
                for network in rows {
                    let is_selected = selected.as_deref() == Some(network.id.as_str());
                    let label = format!("{:<26} {}", truncate(&network.name, 26), network.driver);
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
                        self.selected = Some(network.id.clone());
                    }
                }
            });
    }

    fn draw_main(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>) {
        let Some(selected) = self.selected.clone() else {
            empty_state(ui, "no network selected", "j/k to move · d remove");
            return;
        };
        let Some(network) = state.networks.iter().find(|n| n.id == selected).cloned() else {
            self.selected = None;
            empty_state(
                ui,
                "network is gone",
                "the list refreshes every couple of seconds",
            );
            return;
        };

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&network.name)
                    .size(15.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.label(RichText::new(network.short_id()).color(theme::MUTED));
        });
        ui.horizontal(|ui| {
            if ui.button("remove").clicked() {
                state.confirm = Some(Confirm {
                    title: "Remove network".to_owned(),
                    body: format!("Remove {}?", network.name),
                    confirm_label: "remove".to_owned(),
                    request: Request::NetworkAction {
                        id: network.id.clone(),
                        action: NetworkAction::Remove,
                    },
                });
            }
            if ui.button("inspect").clicked() {
                out.push(Request::Inspect(docker_core::InspectTarget::Network(
                    network.id.clone(),
                )));
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            meta(ui, "driver", &network.driver);
            meta(ui, "scope", &network.scope);
            meta(ui, "internal", if network.internal { "yes" } else { "no" });
            meta(ui, "containers", &network.containers.to_string());
            if !network.subnets.is_empty() {
                meta(ui, "subnets", &network.subnets.join(", "));
            }
        });
    }

    fn handle_keys(&mut self, ui: &Ui, state: &mut AppState, _out: &mut Vec<Request>) {
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        if ui.input(|i| i.key_pressed(Key::J) || i.key_pressed(Key::ArrowDown)) {
            self.step(state, 1);
        }
        if ui.input(|i| i.key_pressed(Key::K) || i.key_pressed(Key::ArrowUp)) {
            self.step(state, -1);
        }
        if ui.input(|i| i.key_pressed(Key::D))
            && let Some(id) = self.selected.clone()
            && let Some(network) = state.networks.iter().find(|network| network.id == id)
        {
            state.confirm = Some(Confirm {
                title: "Remove network".to_owned(),
                body: format!("Remove {}?", network.name),
                confirm_label: "remove".to_owned(),
                request: Request::NetworkAction {
                    id: id.clone(),
                    action: NetworkAction::Remove,
                },
            });
        }
        if ui.input(|i| i.key_pressed(Key::B)) {
            state.confirm = Some(Confirm {
                title: "Prune networks".to_owned(),
                body: "Remove all unused networks?".to_owned(),
                confirm_label: "prune".to_owned(),
                request: Request::Prune(docker_core::PruneKind::Networks),
            });
        }
    }

    fn hint(&self) -> &'static str {
        "d remove · b bulk prune · / filter"
    }
}

fn meta(ui: &mut Ui, key: &str, value: &str) {
    ui.label(RichText::new(key).small().color(theme::MUTED));
    ui.label(RichText::new(value).small().color(theme::TEXT));
    ui.add_space(10.0);
}
