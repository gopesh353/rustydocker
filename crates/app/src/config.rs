//! User config at `~/.config/rustydocker/config.toml`.
//!
//! OWNER: worker W5 (custom commands + in-app editor).

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText, Ui};
use serde::{Deserialize, Serialize};
use ui_kit::theme;

/// Slider bounds for the list refresh interval (milliseconds).
#[allow(dead_code)] // consumed by the Phase 2 config editor
pub const REFRESH_MIN_MS: u64 = 500;
#[allow(dead_code)] // consumed by the Phase 2 config editor
pub const REFRESH_MAX_MS: u64 = 10_000;

/// Panels a custom command can be scoped to. `None` means every panel.
#[allow(dead_code)] // consumed by the Phase 2 config editor
pub const COMMAND_PANELS: [&str; 4] = ["containers", "images", "volumes", "networks"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// How often resource lists refresh while the window is focused.
    pub refresh_ms: u64,
    /// Include stopped containers in the container panel.
    pub show_stopped: bool,
    /// Terminal used for `docker exec` (e.g. "foot", "kitty -e"). Auto-detected
    /// when missing.
    pub terminal: Option<String>,
    pub custom_commands: Vec<CustomCommand>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            refresh_ms: 2_000,
            show_stopped: true,
            terminal: None,
            custom_commands: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomCommand {
    pub name: String,
    pub command: String,
    /// Restrict to a panel: "containers", "images", "volumes", "networks".
    #[serde(default)]
    pub panel: Option<String>,
}

impl CustomCommand {
    /// A command with an unset (or empty) panel applies everywhere.
    pub fn matches_panel(&self, panel: &str) -> bool {
        match self.panel.as_deref().map(str::trim) {
            None | Some("") => true,
            Some(scope) => scope.eq_ignore_ascii_case(panel),
        }
    }

    /// Custom commands are only useful with a name to show and a command to run.
    #[allow(dead_code)] // consumed by the Phase 2 config editor
    pub fn is_valid(&self) -> bool {
        self.validate().is_ok()
    }

    #[allow(dead_code)] // consumed by the Phase 2 config editor
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("custom command needs a name".to_owned());
        }
        if self.command.trim().is_empty() {
            return Err(format!(
                "custom command \"{}\" needs a command",
                self.name.trim()
            ));
        }
        Ok(())
    }
}

/// What happened in one frame of [`Config::editor_ui_outcome`]. Save/reload are
/// executed by the editor (they are tiny local file operations) and reported
/// here so Phase 2 can show a toast.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(dead_code)] // consumed by the Phase 2 config editor
pub struct EditorOutcome {
    /// Any field or row changed.
    pub changed: bool,
    /// The config was written to disk.
    pub saved: bool,
    /// The config was re-read from disk (replacing in-memory edits).
    pub reloaded: bool,
    /// Why the last save failed.
    pub save_error: Option<String>,
    /// Why a reload fell back to defaults (bad TOML, unreadable file).
    pub reload_warning: Option<String>,
}

impl Config {
    pub fn path() -> PathBuf {
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
            PathBuf::from(dir).join("rustydocker").join("config.toml")
        } else if let Some(home) = std::env::var_os("HOME") {
            PathBuf::from(home)
                .join(".config")
                .join("rustydocker")
                .join("config.toml")
        } else {
            PathBuf::from("rustydocker.toml")
        }
    }

    pub fn load_or_default() -> Self {
        Self::load_reporting(None).0
    }

    pub fn load_from(path: Option<&Path>) -> Self {
        Self::load_reporting(path).0
    }

    /// Like [`Self::load_from`], but also returns a user-facing warning when the
    /// file existed and could not be read or parsed. A missing file is normal
    /// and produces no warning. Unknown keys are tolerated (serde ignores them).
    pub fn load_reporting(path: Option<&Path>) -> (Self, Option<String>) {
        let path = match path {
            Some(path) => path.to_path_buf(),
            None => Self::path(),
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return (Self::default(), None);
            }
            Err(err) => {
                return (
                    Self::default(),
                    Some(format!(
                        "could not read {}: {err}; using defaults",
                        path.display()
                    )),
                );
            }
        };
        match toml::from_str::<Self>(&text) {
            Ok(config) => (config, None),
            Err(err) => (
                Self::default(),
                Some(format!(
                    "could not parse {}: {err}; using defaults",
                    path.display()
                )),
            ),
        }
    }

    #[allow(dead_code)] // wired up by Phase 2 (config editor)
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::path())
    }

    #[allow(dead_code)] // wired up by Phase 2 (config editor)
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("cannot create {}: {err}", parent.display()))?;
        }
        let text = toml::to_string_pretty(self).map_err(|err| err.to_string())?;
        std::fs::write(path, text).map_err(|err| format!("cannot write {}: {err}", path.display()))
    }

    /// Custom commands that apply to `panel`, in config order.
    pub fn commands_for_panel<'a>(
        &'a self,
        panel: &'a str,
    ) -> impl Iterator<Item = &'a CustomCommand> + 'a {
        self.custom_commands
            .iter()
            .filter(move |command| command.matches_panel(panel))
    }

    /// In-app config editor. Returns `true` when the user changed something.
    ///
    /// Phase 2 should call [`Self::editor_ui_outcome`] when it also wants the
    /// save/reload result; this wrapper exists for callers that only care about
    /// dirty state.
    #[allow(dead_code)] // wired up by Phase 2 (config editor)
    pub fn editor_ui(ui: &mut Ui, config: &mut Config) -> bool {
        Self::editor_ui_outcome(ui, config).changed
    }

    /// Full editor: refreshes the view, edits fields, and performs save/reload.
    #[allow(dead_code)] // wired up by Phase 2 (config editor)
    pub fn editor_ui_outcome(ui: &mut Ui, config: &mut Config) -> EditorOutcome {
        let mut outcome = EditorOutcome::default();

        ui.horizontal(|ui| {
            ui.label("refresh");
            let clamped = config.refresh_ms.clamp(REFRESH_MIN_MS, REFRESH_MAX_MS);
            if clamped != config.refresh_ms {
                config.refresh_ms = clamped;
            }
            if ui
                .add(
                    egui::Slider::new(&mut config.refresh_ms, REFRESH_MIN_MS..=REFRESH_MAX_MS)
                        .suffix(" ms"),
                )
                .changed()
            {
                outcome.changed = true;
            }
        });

        if ui
            .checkbox(&mut config.show_stopped, "show stopped containers")
            .changed()
        {
            outcome.changed = true;
        }

        ui.horizontal(|ui| {
            ui.label("terminal");
            let mut terminal = config.terminal.clone().unwrap_or_default();
            let response = ui.add(
                egui::TextEdit::singleline(&mut terminal)
                    .hint_text("auto-detect")
                    .desired_width(220.0),
            );
            if response.changed() {
                config.terminal = if terminal.trim().is_empty() {
                    None
                } else {
                    Some(terminal)
                };
                outcome.changed = true;
            }
        });

        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("CUSTOM COMMANDS").small().color(theme::MUTED));
            if ui.button("+ add").clicked() {
                config.custom_commands.push(CustomCommand {
                    name: String::new(),
                    command: String::new(),
                    panel: None,
                });
                outcome.changed = true;
            }
        });

        if config.custom_commands.is_empty() {
            ui.label(
                RichText::new("no custom commands yet")
                    .small()
                    .color(theme::MUTED),
            );
        }

        let mut remove: Option<usize> = None;
        egui::Grid::new("rustydocker-custom-commands")
            .num_columns(4)
            .spacing([8.0, 4.0])
            .striped(true)
            .show(ui, |ui| {
                ui.label(RichText::new("name").small().color(theme::MUTED));
                ui.label(RichText::new("command").small().color(theme::MUTED));
                ui.label(RichText::new("panel").small().color(theme::MUTED));
                ui.end_row();

                for (index, command) in config.custom_commands.iter_mut().enumerate() {
                    let valid = command.is_valid();
                    let name_hint = if valid { None } else { Some(theme::RED) };
                    let mut edit = egui::TextEdit::singleline(&mut command.name)
                        .desired_width(130.0)
                        .hint_text("name");
                    if let Some(color) = name_hint {
                        edit = edit.text_color(color);
                    }
                    if ui.add(edit).changed() {
                        outcome.changed = true;
                    }

                    let mut edit = egui::TextEdit::singleline(&mut command.command)
                        .desired_width(240.0)
                        .hint_text("command (run with sh -lc)");
                    if let Some(color) = name_hint {
                        edit = edit.text_color(color);
                    }
                    if ui.add(edit).changed() {
                        outcome.changed = true;
                    }

                    let selected = command
                        .panel
                        .as_deref()
                        .map(str::trim)
                        .filter(|panel| !panel.is_empty())
                        .unwrap_or("any panel")
                        .to_owned();
                    let mut panel = if selected == "any panel" {
                        String::new()
                    } else {
                        selected.clone()
                    };
                    egui::ComboBox::from_id_salt(("custom-command-panel", index))
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut panel, String::new(), "any panel");
                            for name in COMMAND_PANELS {
                                ui.selectable_value(&mut panel, name.to_owned(), name);
                            }
                        });
                    let normalized = if panel.is_empty() { None } else { Some(panel) };
                    if normalized != command.panel {
                        command.panel = normalized;
                        outcome.changed = true;
                    }

                    if ui.small_button("remove").clicked() {
                        remove = Some(index);
                    }
                    ui.end_row();
                }
            });

        if let Some(index) = remove
            && index < config.custom_commands.len()
        {
            config.custom_commands.remove(index);
            outcome.changed = true;
        }

        let invalid = config
            .custom_commands
            .iter()
            .filter(|command| !command.is_valid())
            .count();
        if invalid > 0 {
            ui.label(
                RichText::new(format!(
                    "{invalid} command(s) need a non-empty name and command"
                ))
                .small()
                .color(theme::RED),
            );
        }

        ui.separator();
        ui.horizontal(|ui| {
            let can_save = invalid == 0;
            if ui
                .add_enabled(can_save, egui::Button::new("save"))
                .clicked()
            {
                match config.save() {
                    Ok(()) => outcome.saved = true,
                    Err(err) => outcome.save_error = Some(err),
                }
            }
            if ui.button("reload").clicked() {
                let (loaded, warning) = Self::load_reporting(None);
                *config = loaded;
                outcome.reloaded = true;
                outcome.reload_warning = warning;
                outcome.changed = true;
            }

            if let Some(err) = &outcome.save_error {
                ui.label(RichText::new(err).small().color(theme::RED));
            } else if outcome.saved {
                ui.label(RichText::new("saved").small().color(theme::GREEN));
            }
            if let Some(warning) = &outcome.reload_warning {
                ui.label(RichText::new(warning).small().color(theme::YELLOW));
            } else if outcome.reloaded {
                ui.label(RichText::new("reloaded").small().color(theme::GREEN));
            }
        });

        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "rustydocker-config-test-{}-{unique}-{name}",
            std::process::id()
        ))
    }

    fn sample() -> Config {
        Config {
            refresh_ms: 1_500,
            show_stopped: false,
            terminal: Some("foot".to_owned()),
            custom_commands: vec![
                CustomCommand {
                    name: "top".to_owned(),
                    command: "top -b -n1".to_owned(),
                    panel: Some("containers".to_owned()),
                },
                CustomCommand {
                    name: "whoami".to_owned(),
                    command: "id".to_owned(),
                    panel: None,
                },
            ],
        }
    }

    #[test]
    fn defaults_match_documented_values() {
        let config = Config::default();
        assert_eq!(config.refresh_ms, 2_000);
        assert!(config.show_stopped);
        assert_eq!(config.terminal, None);
        assert!(config.custom_commands.is_empty());
    }

    #[test]
    fn toml_round_trip() {
        let config = sample();
        let text = toml::to_string_pretty(&config).expect("serialize");
        let parsed: Config = toml::from_str(&text).expect("deserialize");
        assert_eq!(parsed, config);
    }

    #[test]
    fn invalid_file_falls_back_with_warning() {
        let path = temp_path("invalid.toml");
        std::fs::write(&path, "refresh_ms = [not valid").expect("write fixture");

        let (config, warning) = Config::load_reporting(Some(&path));
        let _ = std::fs::remove_file(&path);

        assert_eq!(config, Config::default());
        assert!(warning.is_some(), "bad TOML must report a warning");
    }

    #[test]
    fn missing_file_is_default_without_warning() {
        let path = temp_path("missing.toml");
        let (config, warning) = Config::load_reporting(Some(&path));
        assert_eq!(config, Config::default());
        assert!(warning.is_none());
    }

    #[test]
    fn unknown_keys_are_tolerated() {
        let path = temp_path("unknown-keys.toml");
        std::fs::write(
            &path,
            "refresh_ms = 1500\nfuture_flag = true\n[experimental]\nanswer = 42\n",
        )
        .expect("write fixture");

        let (config, warning) = Config::load_reporting(Some(&path));
        let _ = std::fs::remove_file(&path);

        assert_eq!(config.refresh_ms, 1_500);
        assert!(warning.is_none());
    }

    #[test]
    fn save_to_round_trips_through_disk() {
        let path = temp_path("save.toml");
        let config = sample();
        config.save_to(&path).expect("save");

        let (loaded, warning) = Config::load_reporting(Some(&path));
        let _ = std::fs::remove_file(&path);

        assert!(warning.is_none());
        assert_eq!(loaded, config);
    }

    #[test]
    fn custom_commands_filter_by_panel() {
        let config = sample();
        let containers: Vec<&str> = config
            .commands_for_panel("containers")
            .map(|command| command.name.as_str())
            .collect();
        assert_eq!(containers, vec!["top", "whoami"]);

        let images: Vec<&str> = config
            .commands_for_panel("images")
            .map(|command| command.name.as_str())
            .collect();
        assert_eq!(images, vec!["whoami"]);

        let scoped = CustomCommand {
            name: "sh".to_owned(),
            command: "sh".to_owned(),
            panel: Some(" Containers ".to_owned()),
        };
        assert!(scoped.matches_panel("containers"));
        assert!(!scoped.matches_panel("volumes"));
    }

    #[test]
    fn blank_commands_are_invalid() {
        let mut command = CustomCommand {
            name: "  ".to_owned(),
            command: "id".to_owned(),
            panel: None,
        };
        assert!(!command.is_valid());
        command.name = "id".to_owned();
        command.command = " ".to_owned();
        assert!(!command.is_valid());
        command.command = "id".to_owned();
        assert!(command.is_valid());
    }
}
