//! Inspect JSON viewer: flattened, searchable.

use gpui::prelude::*;
use gpui::{Context, px};
use gpui_kit::component::ActiveTheme as _;
use ui_kit::widgets as w;

use crate::app::RustyDocker;

pub fn render(app: &RustyDocker, cx: &mut Context<RustyDocker>) -> impl IntoElement {
    let t = cx.theme().clone();
    let mono = t.mono_font_family.clone();
    let needle = app.state.inspect_search.trim().to_ascii_lowercase();

    let title = app
        .state
        .inspect
        .as_ref()
        .map(|i| i.title.clone())
        .unwrap_or_else(|| "inspect".into());
    let json = app
        .state
        .inspect
        .as_ref()
        .map(|i| i.json.clone())
        .unwrap_or_default();

    // flatten JSON into rows
    let mut rows: Vec<(u16, String, String)> = Vec::new();
    match serde_json::from_str::<serde_json::Value>(&json) {
        Ok(v) => flatten("", &v, 0, &mut rows),
        Err(_) => rows.push((0, String::new(), json.clone())),
    }
    let filtered: Vec<(u16, String, String)> = if needle.is_empty() {
        rows
    } else {
        rows.into_iter()
            .filter(|(_, k, v)| {
                k.to_ascii_lowercase().contains(&needle) || v.to_ascii_lowercase().contains(&needle)
            })
            .collect()
    };

    let search = w::h_flex()
        .px_3()
        .py_2()
        .gap_2()
        .border_b_1()
        .border_color(t.border)
        .child(
            gpui::div()
                .flex_1()
                .child(gpui_kit::component::input::Input::new(&app.inspect_search).cleanable(true)),
        )
        .child(w::muted(format!("{} fields", filtered.len()), cx))
        .child(w::button("copy", "Copy JSON", w::Btn::Ghost, cx).on_click({
            let json = json.clone();
            cx.listener(move |_, _, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(json.clone()));
            })
        }));

    let body = if app.state.inspect.is_none() {
        w::empty_state(
            "icons/code-xml.svg",
            "Nothing to inspect",
            "Select a container to see its raw Docker details.",
            cx,
        )
        .into_any_element()
    } else {
        let mut list = w::v_flex()
            .id("inspect-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_3();
        for (i, (depth, key, value)) in filtered.iter().enumerate() {
            list = list.child(
                gpui::div()
                    .id(gpui::ElementId::Name(format!("kv-{i}").into()))
                    .h(px(18.0))
                    .flex()
                    .items_center()
                    .gap_2()
                    .pl(px(8.0 + 12.0 * *depth as f32))
                    .font_family(mono.clone())
                    .text_size(px(12.0))
                    .child(gpui::div().text_color(t.accent).child(if key.is_empty() {
                        String::new()
                    } else {
                        format!("{key}:")
                    }))
                    .child(
                        gpui::div()
                            .text_color(t.muted_foreground)
                            .truncate()
                            .child(value.clone()),
                    ),
            );
        }
        list.into_any_element()
    };

    w::v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h_full()
        .child(
            w::h_flex()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(t.border)
                .child(
                    gpui::div()
                        .text_size(px(12.0))
                        .text_color(t.muted_foreground)
                        .child(title),
                ),
        )
        .child(search)
        .child(body)
        .into_any_element()
}

fn flatten(
    prefix: &str,
    value: &serde_json::Value,
    depth: u16,
    out: &mut Vec<(u16, String, String)>,
) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                match v {
                    serde_json::Value::Object(_) | serde_json::Value::Array(_) => {
                        out.push((
                            depth,
                            key.clone(),
                            if v.is_object() {
                                "{".into()
                            } else {
                                "[".into()
                            },
                        ));
                        flatten(&key, v, depth + 1, out);
                    }
                    _ => out.push((depth, key, scalar(v))),
                }
            }
        }
        serde_json::Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                let key = format!("{prefix}[{i}]");
                match v {
                    serde_json::Value::Object(_) | serde_json::Value::Array(_) => {
                        out.push((
                            depth,
                            key.clone(),
                            if v.is_object() {
                                "{".into()
                            } else {
                                "[".into()
                            },
                        ));
                        flatten(&key, v, depth + 1, out);
                    }
                    _ => out.push((depth, key, scalar(v))),
                }
            }
        }
        _ => out.push((depth, prefix.to_owned(), scalar(value))),
    }
}

fn scalar(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => "null".into(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => v.to_string(),
    }
}
