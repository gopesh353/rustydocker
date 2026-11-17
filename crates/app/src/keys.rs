//! Keymap: the single binding table used by both the key handling and the help
//! overlay, so the documentation can never drift from the behaviour.

use docker_core::Panel;
use eframe::egui::Key;

/// One documented binding.
pub struct Binding {
    pub keys: &'static str,
    pub label: &'static str,
}

const fn b(keys: &'static str, label: &'static str) -> Binding {
    Binding { keys, label }
}

pub const GLOBAL: &[Binding] = &[
    b(
        "1..5",
        "focus projects / containers / images / volumes / networks",
    ),
    b("[ / ]", "previous / next panel"),
    b("tab", "cycle panels"),
    b("/", "filter the list"),
    b("b", "bulk prune menu"),
    b("c", "custom commands"),
    b("+ / _", "screen mode: normal / half / full"),
    b("F2", "config editor"),
    b("?", "toggle this help"),
    b("esc", "clear filter or close overlay"),
    b("q", "quit"),
];

pub const CONTAINERS: &[Binding] = &[
    b("j / k", "move selection"),
    b("g / G", "jump to top / bottom"),
    b("m", "logs tab"),
    b("a", "attach (read-only log stream)"),
    b("s", "start / stop"),
    b("r", "restart"),
    b("p", "pause / unpause"),
    b("d", "remove"),
    b("E", "exec shell in a terminal"),
    b("i", "inspect tab"),
    b("w", "open first HTTP port"),
];

pub const IMAGES: &[Binding] = &[
    b("j / k", "move selection"),
    b("d", "remove image"),
    b("b", "prune dangling images"),
    b("i", "inspect"),
];

pub const VOLUMES: &[Binding] = &[
    b("j / k", "move selection"),
    b("d", "remove volume"),
    b("b", "prune unused volumes"),
    b("i", "inspect"),
];

pub const NETWORKS: &[Binding] = &[
    b("j / k", "move selection"),
    b("d", "remove network"),
    b("b", "prune unused networks"),
    b("i", "inspect"),
];

pub const PROJECTS: &[Binding] = &[
    b("j / k", "move selection"),
    b("u", "compose up -d"),
    b("d", "compose down"),
    b("r", "compose restart"),
    b("m", "logs for the first service"),
    b("i", "compose config"),
];

pub fn panel_bindings(panel: Panel) -> &'static [Binding] {
    match panel {
        Panel::Projects => PROJECTS,
        Panel::Containers => CONTAINERS,
        Panel::Images => IMAGES,
        Panel::Volumes => VOLUMES,
        Panel::Networks => NETWORKS,
    }
}

/// Grouped bindings for the help overlay, current panel first.
pub fn help_groups(panel: Panel) -> Vec<(&'static str, &'static [Binding])> {
    vec![(panel.title(), panel_bindings(panel)), ("global", GLOBAL)]
}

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
