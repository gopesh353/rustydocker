//! Live logs, virtualized, mono.

use docker_core::LogStream;
use gpui::prelude::*;
use gpui::{Context, UniformListScrollHandle, px, uniform_list};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;

pub fn render(
    app: &RustyDocker,
    cx: &mut Context<RustyDocker>,
    _container: &str,
) -> impl IntoElement {
    let t = cx.theme().clone();
    let mono_family = t.mono_font_family.clone();
    let logs = &app.state.logs;
    let needle = app.state.logs_search.trim().to_ascii_lowercase();

    // snapshot filtered lines
    let mut lines: Vec<(Option<i64>, LogStream, String)> = Vec::new();
    for line in logs.lines() {
        if !needle.is_empty() && !line.text.to_ascii_lowercase().contains(&needle) {
            continue;
        }
        lines.push((line.ts, line.stream, line.text.clone()));
    }

    let count = lines.len();
    let empty = if count == 0 {
        let message = if needle.is_empty() || logs.lines().next().is_none() {
            "No logs yet. Output from this container will appear here."
        } else {
            "No logs match your search."
        };
        Some(w::empty_state("icons/scroll-text.svg", message, "", cx))
    } else {
        None
    };
    let lines = std::sync::Arc::new(lines);
    let scroll: UniformListScrollHandle = app.logs_scroll.clone();
    let fg = t.foreground;
    let muted = t.muted_foreground;
    // Stderr lines stay monochrome; colour is reserved for status dots.
    let err = t.muted_foreground;

    let search = w::h_flex()
        .px_3()
        .py_2()
        .gap_2()
        .border_b_1()
        .border_color(t.border)
        .child(
            gpui::div()
                .flex_1()
                .child(gpui_kit::component::input::Input::new(&app.logs_search).cleanable(true)),
        )
        .child(w::muted(format!("{count} lines"), cx))
        .child(
            w::button(
                "follow",
                if app.state.logs_follow {
                    "Auto-scroll on"
                } else {
                    "Auto-scroll off"
                },
                if app.state.logs_follow {
                    w::Btn::Accent
                } else {
                    w::Btn::Ghost
                },
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.logs_follow = !this.state.logs_follow;
                if this.state.logs_follow {
                    this.logs_scroll.scroll_to_bottom();
                }
                cx.notify();
            })),
        );

    let list = uniform_list("logs", count, move |range, _window, _cx| {
        let mut out = Vec::with_capacity(range.len());
        for ix in range {
            let (ts, stream, text) = lines[ix].clone();
            let stamp = ts.map(|_| String::new()).unwrap_or_default();
            let _ = stamp;
            let color = match stream {
                LogStream::Stderr => err,
                LogStream::Stdout => fg,
            };
            out.push(
                gpui::div()
                    .h(px(18.0))
                    .px_3()
                    .font_family(mono_family.clone())
                    .text_size(px(12.0))
                    .text_color(color)
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(gpui::div().text_color(muted).child(stream_badge(stream)))
                    .child(gpui::div().flex_1().min_w_0().truncate().child(text)),
            );
        }
        out
    })
    .track_scroll(&scroll)
    .flex_1()
    .w_full();

    w::v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h_full()
        .child(search)
        .children(empty)
        .when(count > 0, |body| body.child(list))
        .into_any_element()
}

fn stream_badge(stream: LogStream) -> &'static str {
    match stream {
        LogStream::Stdout => "out",
        LogStream::Stderr => "err",
    }
}
