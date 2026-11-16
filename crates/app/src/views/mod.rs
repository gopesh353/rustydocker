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
}

#[derive(Default)]
pub struct Views {
    pub projects: projects::ProjectsView,
    pub containers: containers::ContainersView,
    pub images: images::ImagesView,
    pub volumes: volumes::VolumesView,
    pub networks: networks::NetworksView,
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
}

pub fn empty_state(ui: &mut Ui, title: &str, hint: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(48.0);
        ui.label(RichText::new(title).color(theme::MUTED).size(13.0));
        ui.add_space(4.0);
        ui.label(RichText::new(hint).color(theme::MUTED).small());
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
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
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
