//! Panel order helpers.
//!
//! RustyDocker is pointer-first, so this module only knows how to move between
//! sections. The user-facing guide lives in the Help overlay.

use docker_core::Panel;

pub fn next_panel(panel: Panel) -> Panel {
    Panel::ALL[(panel.index() + 1) % Panel::ALL.len()]
}

pub fn prev_panel(panel: Panel) -> Panel {
    Panel::ALL[(panel.index() + Panel::ALL.len() - 1) % Panel::ALL.len()]
}
