//! JSON inspect viewer. OWNER: worker W4 (pretty JSON, search, copy).

use docker_core::{InspectTarget, Request};
use eframe::egui::{self, RichText, Ui};
use ui_kit::theme;

use crate::state::AppState;

pub fn show(ui: &mut Ui, state: &mut AppState, target: InspectTarget, out: &mut Vec<Request>) {
    ui.horizontal(|ui| {
        if ui.button("load").clicked() {
            out.push(Request::Inspect(target.clone()));
        }
        if let Some(view) = &state.inspect
            && ui.button("copy").clicked()
        {
            ui.ctx().copy_text(view.json.clone());
        }
    });
    ui.separator();

    match &state.inspect {
        Some(view) => {
            ui.label(RichText::new(&view.title).small().color(theme::MUTED));
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.monospace(&view.json);
                });
        }
        None => {
            ui.label(
                RichText::new("nothing loaded yet")
                    .small()
                    .color(theme::MUTED),
            );
        }
    }
}
