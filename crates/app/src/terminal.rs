//! Launching an external terminal for `docker exec` / custom commands.
//!
//! OWNER: worker W3 (also used by W5's custom commands through the same API).

use std::process::{Command, Stdio};

/// Launch `argv` in a terminal emulator and detach.
///
/// Detection order (first available): `$TERMINAL`, `foot`, `kitty`, `alacritty`,
/// `wezterm`, `gnome-terminal`, `konsole`, `xfce4-terminal`, `xterm`.
/// Returns the program that was spawned, or a human-readable error.
pub fn launch(argv: &[String]) -> Result<String, String> {
    if argv.is_empty() {
        return Err("empty command".to_owned());
    }

    let mut candidates: Vec<String> = Vec::new();
    if let Ok(term) = std::env::var("TERMINAL")
        && !term.trim().is_empty()
    {
        candidates.push(term);
    }
    for term in [
        "foot",
        "kitty",
        "alacritty",
        "wezterm",
        "gnome-terminal",
        "konsole",
        "xfce4-terminal",
        "xterm",
    ] {
        candidates.push(term.to_owned());
    }

    let mut last_error = String::from("no terminal emulator found");
    for term in candidates {
        if !command_exists(&term) {
            continue;
        }
        match spawn_terminal(&term, argv) {
            Ok(()) => return Ok(term),
            Err(err) => last_error = format!("{term}: {err}"),
        }
    }
    Err(last_error)
}

fn command_exists(program: &str) -> bool {
    if program.contains('/') {
        return std::path::Path::new(program).exists();
    }
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                let candidate = dir.join(program);
                candidate.is_file()
            })
        })
        .unwrap_or(false)
}

fn spawn_terminal(term: &str, argv: &[String]) -> Result<(), String> {
    let base = term.rsplit('/').next().unwrap_or(term);
    let mut command = Command::new(term);
    match base {
        // These take the program and its arguments directly.
        "foot" | "kitty" | "alacritty" | "xterm" | "wezterm" => {
            if base == "wezterm" {
                command.arg("start").arg("--");
            } else if base == "kitty" {
                // kitty needs an explicit executable separator.
            }
            command.args(argv);
        }
        // These need a shell string after `-e` / `--`.
        "gnome-terminal" => {
            command.arg("--");
            command.args(argv);
        }
        _ => {
            command.arg("-e");
            command.args(argv);
        }
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_child| ())
        .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::launch;

    #[test]
    fn rejects_empty_command() {
        assert!(launch(&[]).is_err());
    }
}
