//! Networks panel. OWNER: worker W4.

use docker_core::{NetworkAction, NetworkSummary, Request};
use eframe::egui::{self, Key, RichText, Ui};
use ui_kit::theme;

use crate::state::{AppState, Confirm};
use crate::views::{
    PanelView, empty_state, filter_box, fuzzy_match, preselect_for_screenshot, resource_row,
    right_label, section, truncate,
};

#[derive(Default)]
pub struct NetworksView {
    selected: Option<String>,
}

impl NetworksView {
    fn filtered<'a>(&self, state: &'a AppState) -> Vec<&'a NetworkSummary> {
        let filter = state.filter.trim();
        state
            .networks
            .iter()
            .filter(|network| {
                fuzzy_match(&network.name, filter) || fuzzy_match(&network.driver, filter)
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
        filter_box(ui, state);
        ui.separator();

        let rows = self.filtered(state);
        if self.selected.is_none()
            && preselect_for_screenshot()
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
                    empty_state(ui, "no networks", "compose creates one per project");
                }
                for network in rows {
                    let is_selected = selected.as_deref() == Some(network.id.as_str());
                    let right = if network.subnets.is_empty() {
                        network.driver.clone()
                    } else {
                        format!("{} · {}", network.driver, network.subnets.len())
                    };
                    let response = resource_row(
                        ui,
                        is_selected,
                        &network.name,
                        &right,
                        None,
                        if is_selected {
                            theme::TEXT
                        } else {
                            theme::MUTED
                        },
                    );
                    if response.clicked() {
                        clicked = Some(network.id.clone());
                    }
                }
            });
        if let Some(id) = clicked {
            self.selected = Some(id);
        }
    }

    fn draw_main(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>) {
        let Some(selected) = self.selected.clone() else {
            empty_state(
                ui,
                "no network selected",
                "click a network on the left to inspect or remove",
            );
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
        });
        ui.horizontal_wrapped(|ui| {
            if let Some(driver) = &network.ipam_driver {
                meta(ui, "ipam", driver);
            }
            if !network.subnets.is_empty() {
                meta(ui, "subnets", &network.subnets.join(", "));
            }
            if !network.gateways.is_empty() {
                meta(ui, "gateways", &network.gateways.join(", "));
            }
            if !network.ip_ranges.is_empty() {
                meta(ui, "ip range", &network.ip_ranges.join(", "));
            }
        });
        if !network.connected.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new("CONNECTED CONTAINERS")
                    .small()
                    .color(theme::MUTED),
            );
            for name in &network.connected {
                ui.label(RichText::new(name).monospace().small().color(theme::TEXT));
            }
        }
    }

    fn handle_keys(&mut self, ui: &Ui, state: &mut AppState, out: &mut Vec<Request>) {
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
        if ui.input(|i| i.key_pressed(Key::I))
            && let Some(id) = self.selected.clone()
        {
            out.push(Request::Inspect(docker_core::InspectTarget::Network(id)));
        }
    }

    fn hint(&self) -> &'static str {
        "click rows to select · buttons above act on the selection · / filter"
    }

    fn clear_selection(&mut self) {
        self.selected = None;
    }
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
