//! Modern styled widgets shared by the shell and every panel.
//!
//! Everything here paints in the palette from [`crate::theme`]; views never
//! hard-code colours.

use egui::{
    Align2, Color32, FontFamily, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2,
    vec2,
};

use crate::theme;

// ── Badge / pill ─────────────────────────────────────────────────────────────

/// A small coloured pill badge, e.g. "running", "stopped".
pub fn badge(ui: &mut Ui, label: &str, fg: Color32, bg: Color32) -> Response {
    let font = FontId::new(11.0, FontFamily::Proportional);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let size = galley.size() + vec2(14.0, 6.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, 4.0, bg);
        painter.galley(rect.center() - galley.size() / 2.0, galley, fg);
    }
    response
}

/// A keycap chip, e.g. `?` or `shift+d`, sized to its text.
pub fn keycap(ui: &mut Ui, key: &str) -> Response {
    let font = FontId::new(11.0, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(key.to_owned(), font, theme::TEXT);
    let size = galley.size() + vec2(14.0, 6.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, 4.0, theme::SURFACE);
        painter.rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, theme::BORDER),
            StrokeKind::Inside,
        );
        painter.galley(rect.center() - galley.size() / 2.0, galley, theme::TEXT);
    }
    response
}

/// A coloured state bullet followed by a label.
pub fn dot_label(ui: &mut Ui, color: Color32, text: &str) -> Response {
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
        if ui.is_rect_visible(rect) {
            ui.painter().circle_filled(rect.center(), 4.0, color);
        }
        ui.label(egui::RichText::new(text).color(theme::TEXT_SECONDARY));
        response
    })
    .inner
}

/// `CONTAINERS` on the left, muted count/details on the right.
pub fn section_header(ui: &mut Ui, text: &str, right: &str) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(text)
                .size(11.5)
                .color(theme::MUTED)
                .strong(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(right).size(11.5).color(theme::MUTED));
        });
    });
}

/// Centred title + one-line hint used whenever a list or pane has no data.
pub fn empty_state(ui: &mut Ui, title: &str, hint: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(48.0);
        ui.label(
            egui::RichText::new(title)
                .color(theme::TEXT_SECONDARY)
                .size(14.0),
        );
        ui.add_space(6.0);
        ui.label(egui::RichText::new(hint).color(theme::MUTED).size(12.0));
    });
}

/// One full-width, fixed-height list row. Returns the row rect and its
/// interaction so callers can paint columns and react to clicks.
pub fn fixed_row(ui: &mut Ui, height: f32, selected: bool) -> (Rect, Response) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if selected {
            theme::ACCENT_DIM
        } else if response.hovered() {
            theme::PANEL_ALT
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 5.0, fill);
        }
        if selected {
            // Accent bar on the left edge for selected rows
            ui.painter().rect_filled(
                Rect::from_min_size(rect.left_top(), vec2(3.0, rect.height())),
                2.0,
                theme::ACCENT,
            );
        }
    }
    (rect, response)
}

/// Draw left-aligned text inside a row, truncated by character budget.
pub fn row_text_left(ui: &Ui, rect: Rect, x: f32, text: &str, color: Color32, max_chars: usize) {
    let font = FontId::new(13.0, FontFamily::Proportional);
    let clipped = truncate(text, max_chars);
    ui.painter().text(
        rect.left_center() + vec2(x, 0.0),
        Align2::LEFT_CENTER,
        clipped,
        font,
        color,
    );
}

/// Draw right-aligned text inside a row.
pub fn row_text_right(ui: &Ui, rect: Rect, x: f32, text: &str, color: Color32) {
    let font = FontId::new(12.0, FontFamily::Proportional);
    ui.painter().text(
        rect.right_center() - vec2(x, 0.0),
        Align2::RIGHT_CENTER,
        text,
        font,
        color,
    );
}

/// Draw a state bullet inside a row.
pub fn row_dot(ui: &Ui, rect: Rect, x: f32, color: Color32) {
    ui.painter()
        .circle_filled(rect.left_center() + vec2(x, 0.0), 4.0, color);
}

/// Line sparkline with filled area underneath. `values` are clamped to `0..=max`;
/// the plot fills the available width and the given height.
pub fn sparkline(ui: &mut Ui, height: f32, values: &[f32], max: f32, color: Color32) -> Response {
    let width = ui.available_width().max(40.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, theme::BG);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, theme::BORDER),
        StrokeKind::Inside,
    );

    let inner = rect.shrink2(vec2(6.0, 6.0));
    // Three faint grid lines keep the graph readable without a legend.
    for step in 1..4 {
        let y = inner.top() + inner.height() * step as f32 / 4.0;
        painter.line_segment(
            [pos2(inner.left(), y), pos2(inner.right(), y)],
            Stroke::new(1.0, theme::PANEL_ALT),
        );
    }

    let max = max.max(1.0);
    if values.len() >= 2 {
        let step = inner.width() / (values.len() - 1) as f32;
        // Build points for the line
        let points: Vec<egui::Pos2> = values
            .iter()
            .enumerate()
            .map(|(index, value)| {
                pos2(
                    inner.left() + index as f32 * step,
                    inner.bottom() - (value.clamp(0.0, max) / max) * inner.height(),
                )
            })
            .collect();

        // Draw filled area under the curve
        let fill_color = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 25);
        for window in points.windows(2) {
            let a = window[0];
            let b = window[1];
            let mesh_rect =
                egui::Rect::from_min_max(pos2(a.x, a.y.min(b.y)), pos2(b.x, inner.bottom()));
            painter.rect_filled(mesh_rect, 0.0, fill_color);
        }

        // Draw the line
        for window in points.windows(2) {
            painter.line_segment([window[0], window[1]], Stroke::new(1.5, color));
        }
    } else {
        painter.text(
            inner.center(),
            Align2::CENTER_CENTER,
            "collecting samples…",
            FontId::new(11.5, FontFamily::Proportional),
            theme::MUTED,
        );
    }
    response
}

/// Char-safe truncation with an ellipsis for dense rows.
pub fn truncate(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    // Find the byte index just past the max_chars-th character.
    match text.char_indices().nth(max_chars) {
        Some((idx, _)) => {
            let mut out = text[..idx].to_owned();
            out.push('…');
            out
        }
        None => text.to_owned(),
    }
}
