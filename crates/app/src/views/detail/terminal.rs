//! Proper in-app container terminal.
//!
//! A real PTY + VT100/xterm emulator rendered inside the app. Type directly;
//! keys are forwarded to `docker exec -it … sh`. No external terminal popup,
//! no separate "Run" field. Monochrome rendering; full-screen apps, scrollback,
//! `Ctrl+C`, etc. work.
//!
//! NOTE: `on_key_down` needs a focused element; clicking the terminal focuses
//! it. Typing inside a terminal is inherently keyboard input, though the app
//! itself remains mouse-first and needs no shortcuts.

use gpui::prelude::*;
use gpui::{Context, SharedString, px};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;

pub fn render(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let Some(term) = app.terminal.as_ref() else {
        let running = app
            .selected_container_id()
            .and_then(|id| app.state.selected_container(&id))
            .is_some_and(|container| container.state == docker_core::ContainerState::Running);
        return w::v_flex()
            .flex_1()
            .justify_center()
            .items_center()
            .gap_3()
            .child(w::title("No terminal open", cx))
            .child(w::muted(
                if running {
                    "Open a shell inside this container."
                } else {
                    "Start or resume the container to open a terminal."
                },
                cx,
            ))
            .when(running, |panel| {
                panel.child(
                    w::button("terminal-open", "Open terminal", w::Btn::Accent, cx).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.exec_shell(cx);
                            window.focus(&this.terminal_focus, cx);
                        }),
                    ),
                )
            })
            .into_any_element();
    };

    let t = cx.theme().clone();
    let mono = t.mono_font_family.clone();
    let lines = term.render_lines();
    let ended = term.ended;
    let cols = term.columns();
    let rows = term.screen_lines();

    let header = w::h_flex()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(t.border)
        .child(w::svg_icon("icons/terminal.svg", 14.0, t.foreground))
        .child(
            gpui::div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(ui_kit::theme::SIZE_SMALL))
                .text_color(t.muted_foreground)
                .child(if ended {
                    "Shell closed".to_string()
                } else {
                    format!(
                        "Shell in container · {rows}×{cols} · scrollback {}",
                        term.display_offset()
                    )
                }),
        );

    let mut scroll = w::v_flex()
        .id("terminal-scroll")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p_3()
        .font_family(mono.clone())
        .text_size(px(12.0))
        .line_height(px(18.0))
        .text_color(t.foreground)
        .bg(t.background);
    for line in lines {
        scroll = scroll.child(gpui::div().child(SharedString::from(line)));
    }

    let body = gpui::div()
        .id("terminal-focus")
        .track_focus(&app.terminal_focus)
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .cursor_text()
        .on_click(cx.listener(|this, _, window, cx| window.focus(&this.terminal_focus, cx)))
        // proper terminal: forward every key to the PTY
        .on_key_down(cx.listener(|this, event, _, cx| this.terminal_key(event, cx)))
        // scrollback
        .on_scroll(cx.listener(|this, event: &gpui::ScrollEvent, _, cx| {
            let raw = match event.delta {
                gpui::ScrollDelta::Lines(p) => p.y,
                gpui::ScrollDelta::Pixels(p) => p.y.as_f32() / 18.0,
            };
            let lines = -raw.round() as i32;
            if lines != 0 {
                this.terminal_scroll(lines, cx);
            }
        }))
        .child(header)
        .child(scroll);

    w::v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h_full()
        .child(body)
        .into_any_element()
}
