//! Stats pane: one sparkline per metric plus a numeric grid.

use docker_core::Request;
use eframe::egui::{self, RichText, Ui};
use ui_kit::theme;
use ui_kit::widgets::sparkline;

use crate::state::AppState;
use crate::views::human_bytes;

pub fn show(ui: &mut Ui, state: &mut AppState, container_id: &str, out: &mut Vec<Request>) {
    // Opening the stats tab starts the stream, like lazydocker.
    if state.stats_container.as_deref() != Some(container_id) {
        state.stats_container = Some(container_id.to_owned());
        state.stats_history.clear();
        state.stats = None;
        out.push(Request::WatchStats {
            container: container_id.to_owned(),
        });
    }

    ui.horizontal(|ui| {
        if ui.button("restart").clicked() {
            state.stats_history.clear();
            state.stats = None;
            out.push(Request::WatchStats {
                container: container_id.to_owned(),
            });
        }
        ui.label(
            RichText::new(format!("{} samples · 1 Hz", state.stats_history.len()))
                .small()
                .color(theme::MUTED),
        );
    });

    let cpu: Vec<f32> = state
        .stats_history
        .iter()
        .map(|point| point.cpu_percent)
        .collect();
    let memory: Vec<f32> = state
        .stats_history
        .iter()
        .map(|point| point.mem_bytes as f32 / (1024.0 * 1024.0))
        .collect();
    let memory_max = memory.iter().copied().fold(1.0_f32, f32::max).max(16.0);

    ui.add_space(6.0);
    ui.label(RichText::new("CPU %").small().color(theme::MUTED));
    sparkline(ui, 74.0, &cpu, 100.0, theme::ACCENT);
    ui.add_space(8.0);
    ui.label(RichText::new("MEMORY (MiB)").small().color(theme::MUTED));
    sparkline(ui, 74.0, &memory, memory_max, theme::GREEN);

    ui.add_space(10.0);
    ui.separator();

    let stats = state.stats.unwrap_or_default();
    egui::Grid::new("stats-grid")
        .num_columns(2)
        .spacing([28.0, 6.0])
        .show(ui, |ui| {
            stat(ui, "cpu", format!("{:.1}%", stats.cpu_percent));
            stat(
                ui,
                "memory",
                format!(
                    "{} / {} ({:.1}%)",
                    human_bytes(stats.mem_used as i64),
                    human_bytes(stats.mem_limit as i64),
                    stats.mem_percent
                ),
            );
            stat(
                ui,
                "network",
                format!(
                    "rx {} · tx {}",
                    human_bytes(stats.net_rx as i64),
                    human_bytes(stats.net_tx as i64)
                ),
            );
            stat(
                ui,
                "block io",
                format!(
                    "read {} · write {}",
                    human_bytes(stats.blk_read as i64),
                    human_bytes(stats.blk_write as i64)
                ),
            );
            stat(ui, "pids", stats.pids.to_string());
        });

    if state.stats.is_none() {
        ui.add_space(8.0);
        ui.label(
            RichText::new("waiting for the first sample…")
                .small()
                .color(theme::MUTED),
        );
    }
}

fn stat(ui: &mut Ui, label: &str, value: String) {
    ui.label(RichText::new(label).small().color(theme::MUTED));
    ui.label(RichText::new(value).monospace().color(theme::TEXT));
    ui.end_row();
}
