//! Global keymap helpers. lazydocker-compatible number keys and tab cycling.
//!
//! OWNER: worker W2 (expanded into a full keymap engine).

use docker_core::Panel;
use eframe::egui::Key;

pub fn panel_for_key(key: Key) -> Option<Panel> {
    match key {
        Key::Num1 => Some(Panel::Projects),
        Key::Num2 => Some(Panel::Containers),
        Key::Num3 => Some(Panel::Images),
        Key::Num4 => Some(Panel::Volumes),
        Key::Num5 => Some(Panel::Networks),
        _ => None,
    }
}

pub fn next_panel(panel: Panel) -> Panel {
    Panel::ALL[(panel.index() + 1) % Panel::ALL.len()]
}

pub fn prev_panel(panel: Panel) -> Panel {
    Panel::ALL[(panel.index() + Panel::ALL.len() - 1) % Panel::ALL.len()]
}
