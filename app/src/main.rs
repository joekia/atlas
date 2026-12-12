//! The Atlas desktop client: the app's window, and the commands its pages call.
//!
//! The pages in `ui/` are plain HTML, CSS and JavaScript. They never talk to Navidrome, Atlas or Doctor
//! themselves: they ask this side, through commands, and this side talks to the servers.

// On Windows, a release build opens no console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;

/// What the app is, for the pages to show.
#[derive(Serialize)]
struct About {
    name: &'static str,
    version: &'static str,
    /// "macos" or "windows".
    system: &'static str,
}

#[tauri::command]
fn about() -> About {
    About { name: "Atlas", version: env!("CARGO_PKG_VERSION"), system: std::env::consts::OS }
}

fn main() {
    let app = tauri::Builder::default().invoke_handler(tauri::generate_handler![about]);
    if let Err(why) = app.run(tauri::generate_context!()) {
        eprintln!("Atlas could not start: {why}");
        std::process::exit(1);
    }
}
