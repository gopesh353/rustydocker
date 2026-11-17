//! Panel registry and shared list/main chrome.
//!
//! OWNER: Phase 0. Each view owns its own file; this module only wires them.

pub mod containers;
pub mod detail;
pub mod images;
pub mod networks;
pub mod projects;
pub mod volumes;

use docker_core::{ContainerState, Panel, Request};
use eframe::egui::{self, RichText, Ui};
use ui_kit::theme;

use crate::state::AppState;

/// One lazydocker-style panel: a filtered list on the left and a main pane on
/// the right. Views keep their own selection and scroll state.
pub trait PanelView {
    fn draw_list(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>);
    fn draw_main(&mut self, ui: &mut Ui, state: &mut AppState, out: &mut Vec<Request>);
    fn handle_keys(&mut self, _ui: &Ui, _state: &mut AppState, _out: &mut Vec<Request>) {}
    fn hint(&self) -> &'static str {
        ""
    }
    /// `esc` on the list clears the current selection.
    fn clear_selection(&mut self) {}
}

pub struct Views {
    pub projects: projects::ProjectsView,
    pub containers: containers::ContainersView,
    pub images: images::ImagesView,
    pub volumes: volumes::VolumesView,
    pub networks: networks::NetworksView,
}

impl Default for Views {
    fn default() -> Self {
        Self {
            projects: projects::ProjectsView::default(),
            containers: containers::ContainersView::new(),
            images: images::ImagesView::default(),
            volumes: volumes::VolumesView::default(),
            networks: networks::NetworksView::default(),
        }
    }
}

impl Views {
    pub fn active_mut(&mut self, panel: Panel) -> &mut dyn PanelView {
        match panel {
            Panel::Projects => &mut self.projects,
            Panel::Containers => &mut self.containers,
            Panel::Images => &mut self.images,
            Panel::Volumes => &mut self.volumes,
            Panel::Networks => &mut self.networks,
        }
    }

    pub fn hint(&self, panel: Panel) -> &'static str {
        match panel {
            Panel::Projects => self.projects.hint(),
            Panel::Containers => self.containers.hint(),
            Panel::Images => self.images.hint(),
            Panel::Volumes => self.volumes.hint(),
            Panel::Networks => self.networks.hint(),
        }
    }

    /// The selected container id, used by the custom-command menu.
    pub fn selected_container_id(&self) -> Option<String> {
        self.containers.selected_id()
    }

    pub fn clear_selection(&mut self, panel: Panel) {
        self.active_mut(panel).clear_selection();
    }
}

/// QA hook: `RUSTYDOCKER_SELECT=1` preselects the first row so screenshots show
/// the detail pane instead of the empty state.
pub fn preselect_for_screenshot() -> bool {
    std::env::var_os("RUSTYDOCKER_SELECT").is_some()
}

/// Case-insensitive subsequence match, so `cnr` finds `containers`.
pub fn fuzzy_match(haystack: &str, needle: &str) -> bool {
    let needle = needle.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return true;
    }
    let mut wanted = needle.chars();
    let mut next = wanted.next();
    for ch in haystack.chars() {
        if Some(ch.to_ascii_lowercase()) == next {
            next = wanted.next();
            if next.is_none() {
                return true;
            }
        }
    }
    false
}

/// The one filter field every panel uses; `/` asks it to take focus.
pub fn filter_box(ui: &mut Ui, state: &mut AppState) {
    let response = ui.add(
        egui::TextEdit::singleline(&mut state.filter)
            .hint_text("filter…")
            .desired_width(f32::INFINITY),
    );
    if state.focus_filter {
        response.request_focus();
        state.focus_filter = false;
    }
}

/// Compact age for list rows: `just now`, `5m`, `3h`, `12d`.
pub fn relative_age(unix_seconds: i64) -> String {
    if unix_seconds <= 0 {
        return "—".to_owned();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(unix_seconds);
    let delta = now.saturating_sub(unix_seconds);
    match delta {
        0..=59 => "just now".to_owned(),
        60..=3_599 => format!("{}m", delta / 60),
        3_600..=86_399 => format!("{}h", delta / 3_600),
        86_400..=2_591_999 => format!("{}d", delta / 86_400),
        2_592_000..=31_535_999 => format!("{}mo", delta / 2_592_000),
        _ => format!("{}y", delta / 31_536_000),
    }
}

pub fn empty_state(ui: &mut Ui, title: &str, hint: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(48.0);
        ui.label(RichText::new(title).color(theme::TEXT_SECONDARY).size(14.0));
        ui.add_space(6.0);
        ui.label(RichText::new(hint).color(theme::MUTED).size(12.0));
    });
}

pub fn section(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().color(theme::MUTED));
}

pub fn state_dot(state: ContainerState) -> &'static str {
    match state {
        ContainerState::Running => "●",
        ContainerState::Paused => "◐",
        ContainerState::Restarting => "◌",
        ContainerState::Exited => "○",
        ContainerState::Dead => "✕",
        ContainerState::Removing => "◌",
        ContainerState::Created => "○",
        ContainerState::Stopping => "◌",
        ContainerState::Unknown => "·",
    }
}

pub fn state_color(state: ContainerState) -> egui::Color32 {
    match state {
        ContainerState::Running => theme::GREEN,
        ContainerState::Paused | ContainerState::Restarting | ContainerState::Stopping => {
            theme::YELLOW
        }
        ContainerState::Dead => theme::RED,
        _ => theme::MUTED,
    }
}

/// Right-aligned muted text helper, used by list headers.
pub fn right_label(ui: &mut Ui, text: impl Into<String>) {
    let text = text.into();
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(RichText::new(text).small().color(theme::MUTED));
    });
}

/// Char-safe truncation with an ellipsis for dense rows.
pub fn truncate(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    match text.char_indices().nth(max_chars) {
        Some((idx, _)) => {
            let mut out = text[..idx].to_owned();
            out.push('…');
            out
        }
        None => text.to_owned(),
    }
}

pub fn human_bytes(bytes: i64) -> String {
    let mut value = bytes.max(0) as f64;
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// One fixed-height list row with a left label and a right-hand detail.
pub fn resource_row(
    ui: &mut Ui,
    selected: bool,
    left: &str,
    right: &str,
    dot: Option<egui::Color32>,
    left_color: egui::Color32,
) -> egui::Response {
    let (rect, response) = ui_kit::widgets::fixed_row(ui, 22.0, selected);
    if ui.is_rect_visible(rect) {
        let mut x = 8.0;
        if let Some(color) = dot {
            ui_kit::widgets::row_dot(ui, rect, 9.0, color);
            x = 22.0;
        }
        let right_width = (right.chars().count() as f32 * 7.0 + 18.0).min(rect.width() * 0.5);
        let budget = (((rect.width() - right_width - x - 8.0) / 7.2).max(4.0)) as usize;
        ui_kit::widgets::row_text_left(ui, rect, x, left, left_color, budget);
        ui_kit::widgets::row_text_right(ui, rect, 8.0, right, theme::MUTED);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::{fuzzy_match, relative_age};

    #[test]
    fn fuzzy_matches_subsequences() {
        assert!(fuzzy_match("rustydocker-test-ui", "rtd"));
        assert!(fuzzy_match("postgres:16", "pg16"));
        assert!(!fuzzy_match("alpine", "xyz"));
        assert!(fuzzy_match("anything", ""));
    }

    #[test]
    fn relative_age_uses_readable_units() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        assert_eq!(relative_age(0), "—");
        assert_eq!(relative_age(now - 5), "just now");
        assert_eq!(relative_age(now - 600), "10m");
        assert_eq!(relative_age(now - 7_200), "2h");
        assert_eq!(relative_age(now - 172_800), "2d");
        assert_eq!(relative_age(now - 90 * 86_400), "3mo");
        assert_eq!(relative_age(now - 800 * 86_400), "2y");
    }
}
