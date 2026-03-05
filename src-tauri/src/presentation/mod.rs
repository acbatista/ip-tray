//! Presentation layer — system tray UI.
//!
//! Adapts domain/application data into OS-native tray icon, tooltip,
//! and context menu entries. All Tauri-specific code is isolated here.

pub mod tray_manager;

pub use tray_manager::TrayManager;
