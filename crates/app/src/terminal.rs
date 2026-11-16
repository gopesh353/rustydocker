//! Launching an external terminal for `docker exec` / custom commands.
//!
//! OWNER: worker W3 (also used by W5's custom commands through the same API).

/// Launch `argv` in a terminal emulator and detach.
///
/// Detection order (first available): `$TERMINAL`, `foot`, `kitty`, `alacritty`,
/// `wezterm`, `gnome-terminal`, `konsole`, `xfce4-terminal`, `xterm`.
/// Returns the program that was spawned, or a human-readable error.
#[allow(dead_code)] // wired up by worker W3
pub fn launch(argv: &[String]) -> Result<String, String> {
    if argv.is_empty() {
        return Err("empty command".to_owned());
    }
    let _ = argv;
    Err("external terminal launcher (W3)".to_owned())
}
