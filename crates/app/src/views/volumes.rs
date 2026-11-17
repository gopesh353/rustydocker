//! Volumes panel. OWNER: worker W4.

use docker_core::{Request, VolumeAction, VolumeSummary};
use eframe::egui::{self, Key, RichText, Ui};
use ui_kit::theme;

use crate::state::{AppState, Confirm};
use crate::views::{
    PanelView, empty_state, filter_box, fuzzy_match, human_bytes, preselect_for_screenshot,
    resource_row, right_label, section, truncate,
};

#[derive(Default)]
pub struct VolumesView {
    selected: Option<String>,
}

impl VolumesView {
    fn filtered<'a>(&self, state: &'a AppState) -> Vec<&'a VolumeSummary> {
        let filter = state.filter.trim();
        state
            .volumes
            .iter()
            .filter(|volume| fuzzy_match(&volume.name, filter))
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
            .and_then(|name| rows.iter().position(|volume| volume.name == name));
        let next = match current {
            Some(index) => (index as isize + delta).clamp(0, rows.len() as isize - 1) as usize,
            None => 0,
        };
        self.selected = Some(rows[next].name.clone());
    }
}

impl PanelView for VolumesView {
    fn draw_list(&mut self, ui: &mut Ui, state: &mut AppState, _out: &mut Vec<Request>) {
        ui.horizontal(|ui| {
            section(ui, "VOLUMES");
            right_label(ui, format!("{}", state.volumes.len()));
        });
        filter_box(ui, state);
        ui.separator();

        let rows = self.filtered(state);
        if self.selected.is_none()
            && preselect_for_screenshot()
            && let Some(first) = rows.first()
        {
            self.selected = Some(first.name.clone());
        }
        let selected = self.selected.clone();
        let mut clicked: Option<String> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if rows.is_empty() {
                    empty_state(ui, "no volumes", "containers create them on first run");
                }
                for volume in rows {
                    let is_selected = selected.as_deref() == Some(volume.name.as_str());
                    let right = match volume.size {
                        Some(size) => format!(
                            "{} · {}",
                            human_bytes(size),
                            volume
                                .ref_count
                                .map(|count| format!("{count} in use"))
                                .unwrap_or_else(|| "unused".to_owned())
                        ),
                        None => volume.driver.clone(),
                    };
                    let response = resource_row(
                        ui,
                        is_selected,
                        &volume.name,
                        &right,
                        None,
                        if is_selected {
                            theme::TEXT
                        } else {
                            theme::MUTED
                        },
                    );
                    if response.clicked() {
                        clicked = Some(volume.name.clone());
                    }
                }
            });
        if let Some(name) = clicked {
            self.selected = Some(name);
        }
    }

    fn draw_main(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>) {
        let Some(selected) = self.selected.clone() else {
            empty_state(
                ui,
                "no volume selected",
                "click a volume on the left to inspect or remove",
            );
            return;
        };
        let Some(volume) = state.volumes.iter().find(|v| v.name == selected).cloned() else {
            self.selected = None;
            empty_state(
                ui,
                "volume is gone",
                "the list refreshes every couple of seconds",
            );
            return;
        };

        let title_budget = (ui.available_width() / 9.0).max(12.0) as usize;
        ui.label(
            RichText::new(truncate(&volume.name, title_budget))
                .size(15.0)
                .strong()
                .color(theme::TEXT),
        );
        ui.horizontal(|ui| {
            if ui.button("remove").clicked() {
                state.confirm = Some(Confirm {
                    title: "Remove volume".to_owned(),
                    body: format!("Remove {}? This cannot be undone.", volume.name),
                    confirm_label: "remove".to_owned(),
                    request: Request::VolumeAction {
                        name: volume.name.clone(),
                        action: VolumeAction::Remove,
                    },
                });
            }
            if ui.button("inspect").clicked() {
                out.push(Request::Inspect(docker_core::InspectTarget::Volume(
                    volume.name.clone(),
                )));
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            meta(ui, "driver", &volume.driver);
            if let Some(scope) = &volume.scope {
                meta(ui, "scope", scope);
            }
            match (volume.size, volume.ref_count) {
                (Some(size), Some(count)) => {
                    meta(
                        ui,
                        "usage",
                        &format!("{} · {count} containers", human_bytes(size)),
                    );
                }
                (Some(size), None) => meta(ui, "size", &human_bytes(size)),
                (None, Some(count)) => meta(ui, "in use by", &format!("{count} containers")),
                (None, None) => meta(ui, "usage", "not reported by the daemon"),
            }
            meta(ui, "mountpoint", &volume.mountpoint);
        });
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
            && let Some(name) = self.selected.clone()
        {
            state.confirm = Some(Confirm {
                title: "Remove volume".to_owned(),
                body: format!("Remove {name}? This cannot be undone."),
                confirm_label: "remove".to_owned(),
                request: Request::VolumeAction {
                    name,
                    action: VolumeAction::Remove,
                },
            });
        }
        if ui.input(|i| i.key_pressed(Key::I))
            && let Some(name) = self.selected.clone()
        {
            out.push(Request::Inspect(docker_core::InspectTarget::Volume(name)));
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
