//! JSON inspect viewer. OWNER: worker W4 (pretty JSON, search, copy).

use docker_core::{InspectTarget, Request};
use eframe::egui::{self, RichText, Ui};
use ui_kit::theme;

use crate::state::AppState;

pub fn show(ui: &mut Ui, state: &mut AppState, target: InspectTarget, out: &mut Vec<Request>) {
    let expected_title = format!("{} {}", target.kind(), target.id());
    if let Some(view) = &state.inspect
        && view.title != expected_title
    {
        state.inspect = None;
        state.inspect_search.clear();
    }

    ui.horizontal(|ui| {
        if ui.button("load").clicked() {
            out.push(Request::Inspect(target.clone()));
        }
        if let Some(view) = &state.inspect
            && ui.button("copy").clicked()
        {
            ui.ctx().copy_text(view.json.clone());
        }
        ui.add(
            egui::TextEdit::singleline(&mut state.inspect_search)
                .hint_text("search")
                .desired_width(220.0),
        );
    });
    ui.separator();

    match &state.inspect {
        Some(view) => {
            ui.label(RichText::new(&view.title).small().color(theme::MUTED));
            let needle = state.inspect_search.trim().to_ascii_lowercase();
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if needle.is_empty() {
                        ui.monospace(&view.json);
                        return;
                    }
                    let mut shown = 0usize;
                    for (number, line) in view.json.lines().enumerate() {
                        if !line.to_ascii_lowercase().contains(&needle) {
                            continue;
                        }
                        shown += 1;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{:>5}", number + 1))
                                    .monospace()
                                    .small()
                                    .color(theme::MUTED),
                            );
                            ui.monospace(line);
                        });
                    }
                    if shown == 0 {
                        ui.label(
                            RichText::new(format!(
                                "no lines match \"{}\"",
                                state.inspect_search.trim()
                            ))
                            .small()
                            .color(theme::MUTED),
                        );
                    }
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
