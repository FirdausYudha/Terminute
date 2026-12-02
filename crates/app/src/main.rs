//! `hearth-app`: the Tauri 2 desktop shell.
//!
//! Spike scope: open a window that loads the web UI. SSH commands (`russh`),
//! the vault, and theming are wired in as later steps land.
#![forbid(unsafe_code)]
// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running the Hearth application");
}
