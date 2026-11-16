//! Log viewer. OWNER: worker W3 (virtualized, follow, wrap, search, copy).

use docker_core::{LogOptions, LogStream, Request};
use eframe::egui::{self, RichText, Ui};
use ui_kit::theme;

use crate::state::AppState;

pub fn show(ui: &mut Ui, state: &mut AppState, container_id: &str, out: &mut Vec<Request>) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} lines", state.logs.len()))
                .small()
                .color(theme::MUTED),
        );
        if ui.button("tail").clicked() {
            out.push(Request::WatchLogs {
                container: container_id.to_owned(),
                opts: LogOptions::default(),
            });
        }
        if ui.button("clear").clicked() {
            state.logs.clear();
        }
    });
    ui.separator();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            if state.logs.is_empty() {
                ui.label(
                    RichText::new("no logs yet — press tail to stream from the container")
                        .small()
                        .color(theme::MUTED),
                );
                return;
            }
            let start = state.logs.len().saturating_sub(2_000);
            for line in state.logs.lines().skip(start) {
                let color = match line.stream {
                    LogStream::Stderr => theme::RED,
                    LogStream::Stdout => theme::TEXT,
                };
                ui.label(RichText::new(&line.text).monospace().color(color));
            }
        });
}
