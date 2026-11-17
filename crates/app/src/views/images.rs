//! Images panel. OWNER: worker W4 (remove/prune/layers/inspect).

use docker_core::{ImageAction, ImageSummary, Request};
use eframe::egui::{self, Key, RichText, Ui};
use ui_kit::theme;

use crate::state::{AppState, Confirm};
use crate::views::{PanelView, empty_state, human_bytes, right_label, section, truncate};

#[derive(Default)]
pub struct ImagesView {
    selected: Option<String>,
    /// Image id whose layer history has already been requested.
    layers_for: Option<String>,
}

impl ImagesView {
    fn filtered<'a>(&self, state: &'a AppState) -> Vec<&'a ImageSummary> {
        let filter = state.filter.trim().to_ascii_lowercase();
        state
            .images
            .iter()
            .filter(|image| {
                filter.is_empty()
                    || image.display_name().to_ascii_lowercase().contains(&filter)
                    || image.id.to_ascii_lowercase().contains(&filter)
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
            .and_then(|id| rows.iter().position(|image| image.id == id));
        let next = match current {
            Some(index) => (index as isize + delta).clamp(0, rows.len() as isize - 1) as usize,
            None => 0,
        };
        self.selected = Some(rows[next].id.clone());
    }
}

impl PanelView for ImagesView {
    fn draw_list(&mut self, ui: &mut Ui, state: &mut AppState, _out: &mut Vec<Request>) {
        ui.horizontal(|ui| {
            section(ui, "IMAGES");
            right_label(ui, format!("{}", state.images.len()));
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
                    ui.label(RichText::new("no images").small().color(theme::MUTED));
                }
                for image in rows {
                    let is_selected = selected.as_deref() == Some(image.id.as_str());
                    let label = format!(
                        "{:<28} {:>9}",
                        truncate(image.display_name(), 28),
                        human_bytes(image.size)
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
                        self.selected = Some(image.id.clone());
                    }
                }
            });
    }

    fn draw_main(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>) {
        let Some(selected) = self.selected.clone() else {
            empty_state(ui, "no image selected", "j/k to move · d remove");
            return;
        };
        let Some(image) = state.images.iter().find(|i| i.id == selected).cloned() else {
            self.selected = None;
            empty_state(
                ui,
                "image is gone",
                "the list refreshes every couple of seconds",
            );
            return;
        };

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(image.display_name())
                    .size(15.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.label(RichText::new(image.short_id()).color(theme::MUTED));
        });
        ui.horizontal(|ui| {
            if ui.button("remove").clicked() {
                state.confirm = Some(Confirm {
                    title: "Remove image".to_owned(),
                    body: format!("Remove {}?", image.display_name()),
                    confirm_label: "remove".to_owned(),
                    request: Request::ImageAction {
                        id: image.id.clone(),
                        action: ImageAction::Remove,
                    },
                });
            }
            if ui.button("inspect").clicked() {
                out.push(Request::Inspect(docker_core::InspectTarget::Image(
                    image.id.clone(),
                )));
            }
            ui.label(
                RichText::new(format!(
                    "{} · {} bytes · {} containers",
                    human_bytes(image.size),
                    image.size,
                    image.containers
                ))
                .small()
                .color(theme::MUTED),
            );
        });
        ui.separator();

        if self.layers_for.as_deref() != Some(image.id.as_str()) {
            self.layers_for = Some(image.id.clone());
            out.push(Request::ImageLayers(image.id.clone()));
        }

        let layers = state
            .layers
            .as_ref()
            .filter(|layers| layers.image == image.id || image.id.ends_with(&layers.image));
        match layers {
            Some(layers) if !layers.layers.is_empty() => {
                section(ui, "LAYERS");
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("image-layers")
                            .num_columns(3)
                            .spacing([18.0, 4.0])
                            .striped(true)
                            .show(ui, |ui| {
                                for layer in &layers.layers {
                                    ui.label(
                                        RichText::new(truncate(&layer.id, 20))
                                            .monospace()
                                            .small()
                                            .color(theme::MUTED),
                                    );
                                    ui.label(
                                        RichText::new(truncate(&layer.created_by, 72))
                                            .monospace()
                                            .small()
                                            .color(theme::TEXT),
                                    );
                                    ui.label(
                                        RichText::new(human_bytes(layer.size))
                                            .small()
                                            .color(theme::MUTED),
                                    );
                                    ui.end_row();
                                }
                            });
                    });
            }
            _ => {
                ui.label(
                    RichText::new("loading layer history…")
                        .small()
                        .color(theme::MUTED),
                );
            }
        }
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
            && let Some(image) = state.images.iter().find(|image| image.id == id)
        {
            state.confirm = Some(Confirm {
                title: "Remove image".to_owned(),
                body: format!("Remove {}?", image.display_name()),
                confirm_label: "remove".to_owned(),
                request: Request::ImageAction {
                    id: id.clone(),
                    action: ImageAction::Remove,
                },
            });
        }
        if ui.input(|i| i.key_pressed(Key::B)) {
            state.confirm = Some(Confirm {
                title: "Prune images".to_owned(),
                body: "Remove all dangling images?".to_owned(),
                confirm_label: "prune".to_owned(),
                request: Request::Prune(docker_core::PruneKind::Images),
            });
        }
    }

    fn hint(&self) -> &'static str {
        "d remove · b bulk prune · / filter"
    }
}
