//! Minimal dark, monospace UI kit for rustydocker.
//!
//! `theme` is the single source of colour truth; `widgets` holds the small
//! reusable pieces (keycaps, rows, sparklines, empty states).

pub mod theme;
pub mod widgets;

pub use theme::*;
