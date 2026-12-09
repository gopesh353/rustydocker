//! RustyDocker GPUI design system.
//!
//! A quiet, hairline-driven minimalist layer on top of `gpui-kit`. Strictly
//! black, white and grey; colour appears only in small status dots. No
//! gradients, no shadows except dialogs; spacing does the work.

extern crate gpui_kit as gpui;

pub mod assets;
pub mod theme;
pub mod widgets;

pub use gpui_kit as kit;
