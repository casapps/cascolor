// Shared library code for cascolor

pub mod clipboard;
pub mod color;
pub mod config;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub mod gui;
pub mod i18n;
pub mod lifecycle;
pub mod logging;
pub mod migrations;
pub mod runtime;
pub mod theme;
pub mod tui;
pub mod version;
