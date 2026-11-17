//! Log viewer. OWNER: worker W3 (virtualized, follow, wrap, search, copy).

use docker_core::{LogOptions, LogStream, Request};
use eframe::egui::{self, RichText, TextStyle, Ui};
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
        let follow = state.logs_follow;
        if ui
            .selectable_label(follow, RichText::new("follow").small())
            .clicked()
        {
            state.logs_follow = !follow;
        }
        if ui.button("clear").clicked() {
            state.logs.clear();
        }
        if ui.button("copy").clicked() {
            let text = state
                .logs
                .lines()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            ui.ctx().copy_text(text);
        }
        ui.add(
            egui::TextEdit::singleline(&mut state.logs_search)
                .hint_text("search")
                .desired_width(200.0),
        );
    });
    ui.separator();

    if state.logs.is_empty() {
        ui.label(
            RichText::new("no logs yet — press tail to stream from the container")
                .small()
                .color(theme::MUTED),
        );
        return;
    }

    let needle = state.logs_search.trim().to_ascii_lowercase();
    let matches: Option<Vec<usize>> = if needle.is_empty() {
        None
    } else {
        Some(
            state
                .logs
                .lines()
                .enumerate()
                .filter(|(_, line)| line.text.to_ascii_lowercase().contains(&needle))
                .map(|(index, _)| index)
                .collect(),
        )
    };
    let rows = matches
        .as_ref()
        .map(Vec::len)
        .unwrap_or_else(|| state.logs.len());
    if rows == 0 {
        ui.label(
            RichText::new(format!("no lines match \"{}\"", state.logs_search.trim()))
                .small()
                .color(theme::MUTED),
        );
        return;
    }

    let row_height = ui.text_style_height(&TextStyle::Monospace);
    let follow = state.logs_follow;
    let logs = &state.logs;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(follow)
        .show_rows(ui, row_height, rows, |ui, range| {
            for row in range {
                let index = matches.as_ref().map(|matches| matches[row]).unwrap_or(row);
                let Some(line) = logs.get(index) else {
                    continue;
                };
                let color = match line.stream {
                    LogStream::Stderr => theme::RED,
                    LogStream::Stdout => theme::TEXT,
                };
                ui.label(RichText::new(&line.text).monospace().color(color));
            }
        });
}
