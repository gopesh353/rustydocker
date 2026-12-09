//! Live stats: readouts + a minimal area sparkline on gpui canvas.

use gpui::prelude::*;
use gpui::{Context, Pixels, Point, px};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;
use crate::views::human_bytes;

pub fn render(
    app: &RustyDocker,
    cx: &mut Context<RustyDocker>,
    _container: &str,
) -> impl IntoElement {
    let t = cx.theme().clone();
    let stats = app.state.stats;

    let Some(s) = stats else {
        return w::empty_state(
            "icons/chart-line.svg",
            "Waiting for stats",
            "Updates once a second while the container is running.",
            cx,
        )
        .into_any_element();
    };

    let cpu_series: Vec<f32> = app
        .state
        .stats_history
        .iter()
        .map(|p| p.cpu_percent)
        .collect();
    let mem_series: Vec<f32> = app
        .state
        .stats_history
        .iter()
        .map(|p| p.mem_bytes as f32)
        .collect();
    let accent = t.primary;
    let muted = t.muted_foreground;

    let readout = |label: &str, value: String, cx: &mut Context<RustyDocker>| {
        let border = cx.theme().border;
        let fg = cx.theme().foreground;
        w::v_flex()
            .flex_1()
            .p_3()
            .rounded(px(8.0))
            .border_1()
            .border_color(border)
            .child(
                gpui::div()
                    .text_size(px(10.0))
                    .text_color(muted)
                    .child(label.to_owned()),
            )
            .child(
                gpui::div()
                    .text_size(px(18.0))
                    .font_weight(gpui::FontWeight::from(ui_kit::theme::WEIGHT_BOLD))
                    .text_color(fg)
                    .child(value),
            )
    };

    w::v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .p_3()
        .gap_3()
        .child(
            w::h_flex()
                .gap_3()
                .child(readout("CPU", format!("{:.1}%", s.cpu_percent), cx))
                .child(readout(
                    "Memory",
                    format!(
                        "{} / {}",
                        human_bytes(s.mem_used as i64),
                        human_bytes(s.mem_limit as i64)
                    ),
                    cx,
                ))
                .child(readout("Memory %", format!("{:.1}%", s.mem_percent), cx)),
        )
        .child(w::section_label("cpu usage", cx))
        .child(sparkline(cpu_series, accent, muted))
        .child(w::section_label("memory usage", cx))
        .child(sparkline(mem_series, accent, muted))
        .child(
            w::h_flex()
                .gap_3()
                .flex_wrap()
                .child(kv("Network received", human_bytes(s.net_rx as i64), cx))
                .child(kv("Network sent", human_bytes(s.net_tx as i64), cx))
                .child(kv("Disk read", human_bytes(s.blk_read as i64), cx))
                .child(kv("Disk written", human_bytes(s.blk_write as i64), cx))
                .child(kv("Processes", s.pids.to_string(), cx)),
        )
        .into_any_element()
}

fn kv(label: &str, value: String, cx: &mut Context<RustyDocker>) -> gpui::Div {
    let muted = cx.theme().muted_foreground;
    w::h_flex()
        .gap_1()
        .items_center()
        .child(
            gpui::div()
                .text_size(px(11.0))
                .text_color(muted)
                .child(label.to_owned()),
        )
        .child(gpui::div().text_size(px(11.0)).child(value))
}

/// Minimal area sparkline. `gpui::canvas`.
fn sparkline(series: Vec<f32>, stroke: gpui::Hsla, _muted: gpui::Hsla) -> impl IntoElement {
    gpui::div().h(px(72.0)).w_full().child(
        gpui::canvas(
            |bounds, _window, _cx| bounds,
            move |_bounds_paint, _bounds, window, _cx| {
                if series.len() < 2 {
                    return;
                }
                let max = series.iter().cloned().fold(0.0f32, f32::max).max(1.0);
                let min = series.iter().cloned().fold(f32::INFINITY, f32::min);
                let span = (max - min).max(1.0);
                let w = _bounds_paint.size.width.as_f32();
                let h = _bounds_paint.size.height.as_f32();
                let n = series.len();
                let pts: Vec<Point<Pixels>> = series
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let x =
                            _bounds_paint.origin.x + Pixels::from(w * i as f32 / (n - 1) as f32);
                        let y = _bounds_paint.origin.y + Pixels::from(h - (h * (v - min) / span));
                        gpui::point(x, y)
                    })
                    .collect();
                let mut builder = gpui::PathBuilder::stroke(px(1.5));
                builder.move_to(pts[0]);
                for p in &pts[1..] {
                    builder.line_to(*p);
                }
                if let Ok(path) = builder.build() {
                    window.paint_path(path, stroke);
                }
            },
        )
        .size_full(),
    )
}
