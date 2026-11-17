//! Volumes panel. OWNER: worker W4.

use docker_core::{Request, VolumeAction, VolumeSummary};
use eframe::egui::{self, Key, RichText, Ui};
use ui_kit::theme;

use crate::state::{AppState, Confirm};
use crate::views::{PanelView, empty_state, human_bytes, right_label, section, truncate};

#[derive(Default)]
pub struct VolumesView {
    selected: Option<String>,
}

impl VolumesView {
    fn filtered<'a>(&self, state: &'a AppState) -> Vec<&'a VolumeSummary> {
        let filter = state.filter.trim().to_ascii_lowercase();
        state
            .volumes
            .iter()
            .filter(|volume| {
                filter.is_empty() || volume.name.to_ascii_lowercase().contains(&filter)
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
                    ui.label(RichText::new("no volumes").small().color(theme::MUTED));
                }
                for volume in rows {
                    let is_selected = selected.as_deref() == Some(volume.name.as_str());
                    let label = format!(
                        "{:<28} {:>9}",
                        truncate(&volume.name, 28),
                        volume
                            .size
                            .map(human_bytes)
                            .unwrap_or_else(|| volume.driver.clone())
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
                        self.selected = Some(volume.name.clone());
                    }
                }
            });
    }

    fn draw_main(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>) {
        let Some(selected) = self.selected.clone() else {
            empty_state(ui, "no volume selected", "j/k to move · d remove");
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

        ui.label(
            RichText::new(&volume.name)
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
            meta(ui, "mountpoint", &volume.mountpoint);
            if let Some(scope) = &volume.scope {
                meta(ui, "scope", scope);
            }
            if let Some(count) = volume.ref_count {
                meta(ui, "in use by", &format!("{count} containers"));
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
        if ui.input(|i| i.key_pressed(Key::B)) {
            state.confirm = Some(Confirm {
                title: "Prune volumes".to_owned(),
                body: "Remove all unused volumes?".to_owned(),
                confirm_label: "prune".to_owned(),
                request: Request::Prune(docker_core::PruneKind::Volumes),
            });
        }
    }

    fn hint(&self) -> &'static str {
        "d remove · b bulk prune · / filter"
    }
}

fn meta(ui: &mut Ui, key: &str, value: &str) {
    ui.label(RichText::new(key).small().color(theme::MUTED));
    ui.label(
        RichText::new(truncate(value, 80))
            .small()
            .color(theme::TEXT),
    );
    ui.add_space(10.0);
}
