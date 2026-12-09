//! Shared pure helpers (filtering, formatting, status mapping).

use docker_core::ContainerState;
use ui_kit::widgets::Status;

/// Case-insensitive subsequence match, so `cnr` finds `containers`.
pub fn fuzzy_match(haystack: &str, needle: &str) -> bool {
    let needle = needle.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return true;
    }
    let mut wanted = needle.chars();
    let mut next = wanted.next();
    for ch in haystack.chars() {
        if Some(ch.to_ascii_lowercase()) == next {
            next = wanted.next();
            if next.is_none() {
                return true;
            }
        }
    }
    false
}

/// Compact age for list rows: `just now`, `5m`, `3h`, `12d`.
pub fn relative_age(unix_seconds: i64) -> String {
    if unix_seconds <= 0 {
        return "—".to_owned();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(unix_seconds);
    let delta = now.saturating_sub(unix_seconds);
    match delta {
        0..=59 => "just now".to_owned(),
        60..=3_599 => format!("{}m", delta / 60),
        3_600..=86_399 => format!("{}h", delta / 3_600),
        86_400..=2_591_999 => format!("{}d", delta / 86_400),
        2_592_000..=31_535_999 => format!("{}mo", delta / 2_592_000),
        _ => format!("{}y", delta / 31_536_000),
    }
}

/// Char-safe truncation with an ellipsis for dense rows.
pub fn truncate(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    match text.char_indices().nth(max_chars) {
        Some((idx, _)) => {
            let mut out = text[..idx].to_owned();
            out.push('…');
            out
        }
        None => text.to_owned(),
    }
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

pub fn state_status(state: ContainerState) -> Status {
    match state {
        ContainerState::Running => Status::Ok,
        ContainerState::Paused | ContainerState::Restarting | ContainerState::Stopping => {
            Status::Warn
        }
        ContainerState::Dead => Status::Error,
        _ => Status::Idle,
    }
}

pub fn state_label(state: ContainerState) -> &'static str {
    match state {
        ContainerState::Running => "running",
        ContainerState::Paused => "paused",
        ContainerState::Restarting => "restarting",
        ContainerState::Stopping => "stopping",
        ContainerState::Removing => "removing",
        ContainerState::Created => "created",
        ContainerState::Exited => "exited",
        ContainerState::Dead => "dead",
        ContainerState::Unknown => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_matches_subsequences() {
        assert!(fuzzy_match("rustydocker-test-ui", "rtd"));
        assert!(fuzzy_match("postgres:16", "pg16"));
        assert!(!fuzzy_match("alpine", "xyz"));
        assert!(fuzzy_match("anything", ""));
    }

    #[test]
    fn human_bytes_scales() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(2048), "2.0 KB");
        assert_eq!(human_bytes(5 * 1024 * 1024), "5.0 MB");
    }
}
