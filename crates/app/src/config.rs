//! User config at `~/.config/rustydocker/config.toml`.
//!
//! OWNER: worker W5 (custom commands + in-app editor).

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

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
    /// Color scheme: dark (default) or light.
    #[serde(default)]
    pub theme: ThemeChoice,
    /// Include stopped containers in the container panel.
    pub show_stopped: bool,
    /// Terminal used for `docker exec` (e.g. "foot", "kitty -e"). Auto-detected
    /// when missing.
    pub terminal: Option<String>,
    pub custom_commands: Vec<CustomCommand>,
    pub project_folders: Vec<SavedProject>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            refresh_ms: 2_000,
            theme: ThemeChoice::default(),
            show_stopped: true,
            terminal: None,
            custom_commands: Vec::new(),
            project_folders: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedProject {
    pub id: String,
    pub folder: docker_core::ProjectFolder,
    #[serde(default)]
    pub settings: docker_core::RunSettings,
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

    #[allow(dead_code)]
    pub fn load_or_default() -> Self {
        Self::load_reporting(None).0
    }

    #[allow(dead_code)]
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
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("cannot create {}: {err}", parent.display()))?;
        let text = toml::to_string_pretty(self).map_err(|err| err.to_string())?;
        let file_error = |err: std::io::Error| format!("cannot write {}: {err}", path.display());
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(file_error)?;
        file.write_all(text.as_bytes()).map_err(file_error)?;
        file.as_file().sync_all().map_err(file_error)?;
        file.persist(path).map_err(|err| file_error(err.error))?;
        Ok(())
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
}

/// Color scheme persisted in config.toml.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    Dark,
    Light,
}

impl ThemeChoice {
    pub fn is_dark(self) -> bool {
        matches!(self, ThemeChoice::Dark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use docker_core::{BindMount, ProjectFolder, ProjectKind, RunPort, RunSettings};

    #[test]
    fn saves_project_folders_and_loads_older_config() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("custom config.toml");
        std::fs::write(&path, "refresh_ms = 2500\n").unwrap();
        let (mut config, warning) = Config::load_reporting(Some(&path));
        assert!(warning.is_none());
        assert!(config.project_folders.is_empty());

        config.project_folders = vec![
            SavedProject {
                id: "11111111111111111111111111111111".into(),
                folder: ProjectFolder {
                    directory: directory.path().join("compose project"),
                    kind: ProjectKind::Compose {
                        name: "local-app".into(),
                    },
                },
                settings: RunSettings::default(),
            },
            SavedProject {
                id: "22222222222222222222222222222222".into(),
                folder: ProjectFolder {
                    directory: directory.path().join("Dockerfile project"),
                    kind: ProjectKind::Dockerfile,
                },
                settings: RunSettings {
                    ports: vec![RunPort {
                        container: 8080,
                        host: None,
                    }],
                    mounts: vec![BindMount {
                        source: directory.path().join("host data"),
                        destination: "/data".into(),
                        writable: false,
                    }],
                },
            },
        ];
        config.save_to(&path).unwrap();
        let (loaded, warning) = Config::load_reporting(Some(&path));
        assert!(warning.is_none());
        assert_eq!(loaded, config);
    }
}
