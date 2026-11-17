//! Shared detail pane: tab strip plus per-tab renderers.

pub mod inspect;
pub mod logs;
pub mod stats;

use eframe::egui::{self, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetailTab {
    #[default]
    Logs,
    Stats,
    Inspect,
}

impl DetailTab {
    pub const ALL: [DetailTab; 3] = [DetailTab::Logs, DetailTab::Stats, DetailTab::Inspect];

    pub fn title(self) -> &'static str {
        match self {
            DetailTab::Logs => "logs",
            DetailTab::Stats => "stats",
            DetailTab::Inspect => "inspect",
        }
    }
}

pub fn tab_bar(ui: &mut Ui, current: &mut DetailTab) {
    ui.horizontal(|ui| {
        for tab in DetailTab::ALL {
            if ui.selectable_label(*current == tab, tab.title()).clicked() {
                *current = tab;
            }
        }
        ui.separator();
        ui.label(
            egui::RichText::new("click a tab to switch")
                .small()
                .color(ui_kit::theme::MUTED),
        );
    });
}
