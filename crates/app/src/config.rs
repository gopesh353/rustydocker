//! User config at `~/.config/rustydocker/config.toml`.
//!
//! OWNER: worker W5 (custom commands + in-app editor).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomCommand {
    pub name: String,
    pub command: String,
    /// Restrict to a panel: "containers", "images", "volumes", "networks".
    #[serde(default)]
    pub panel: Option<String>,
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
        Self::load_from(None)
    }

    pub fn load_from(path: Option<&std::path::Path>) -> Self {
        let path = match path {
            Some(path) => path.to_path_buf(),
            None => Self::path(),
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    #[allow(dead_code)] // wired up by worker W5 (in-app config editor)
    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("cannot create {}: {err}", parent.display()))?;
        }
        let text = toml::to_string_pretty(self).map_err(|err| err.to_string())?;
        std::fs::write(&path, text).map_err(|err| format!("cannot write {}: {err}", path.display()))
    }
}
