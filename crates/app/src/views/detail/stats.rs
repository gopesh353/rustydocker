//! Stats pane. OWNER: worker W3 (sparklines via painter, 1 Hz stream).

use docker_core::Request;
use eframe::egui::{self, RichText, Ui};
use ui_kit::theme;

use crate::state::AppState;
use crate::views::human_bytes;

pub fn show(ui: &mut Ui, state: &mut AppState, container_id: &str, out: &mut Vec<Request>) {
    let watching = state.stats_container.as_deref() == Some(container_id);
    ui.horizontal(|ui| {
        if ui
            .button(if watching {
                "restart stats"
            } else {
                "start stats"
            })
            .clicked()
        {
            state.stats_container = Some(container_id.to_owned());
            state.stats_history.clear();
            out.push(Request::WatchStats {
                container: container_id.to_owned(),
            });
        }
        ui.label(
            RichText::new(format!("{} samples", state.stats_history.len()))
                .small()
                .color(theme::MUTED),
        );
    });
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
                    "{} / {}  ({:.1}%)",
                    human_bytes(stats.mem_used as i64),
                    human_bytes(stats.mem_limit as i64),
                    stats.mem_percent
                ),
            );
            stat(
                ui,
                "network",
                format!(
                    "rx {}   tx {}",
                    human_bytes(stats.net_rx as i64),
                    human_bytes(stats.net_tx as i64)
                ),
            );
            stat(
                ui,
                "block io",
                format!(
                    "read {}   write {}",
                    human_bytes(stats.blk_read as i64),
                    human_bytes(stats.blk_write as i64)
                ),
            );
            stat(ui, "pids", stats.pids.to_string());
        });

    ui.add_space(8.0);
    let spark: String = state
        .stats_history
        .iter()
        .map(|point| spark_char(point.cpu_percent))
        .collect();
    ui.label(
        RichText::new(if spark.is_empty() {
            "waiting for samples…".to_owned()
        } else {
            spark
        })
        .monospace()
        .color(theme::ACCENT),
    );
}

fn stat(ui: &mut Ui, key: &str, value: String) {
    ui.label(RichText::new(key).small().color(theme::MUTED));
    ui.label(RichText::new(value).monospace().color(theme::TEXT));
    ui.end_row();
}

fn spark_char(cpu_percent: f32) -> char {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let idx = ((cpu_percent / 100.0) * (BARS.len() - 1) as f32).clamp(0.0, 7.0) as usize;
    BARS[idx]
}
