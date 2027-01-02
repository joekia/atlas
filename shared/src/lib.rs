//! ATLAS without a window.
//!
//! The engine (`audio_probe`) holds the rules and the sound. A version of ATLAS also needs what stands between the two:
//! who is signed in, the queue and how it is kept, the settings, and an answer to everything a screen asks. Here it is without
//! Tauri, so that the Swift app (`docs/SWIFT.md`, step 1) and the Tauri app (`app/src/main.rs`) run on the same.
//!
//! `Home` is all of it. A version makes one, hands it its folders, its keychain and where news goes, and asks it by the
//! names the pages use: `home.ask("queue_play", json!({"songs": …, "at": 0}))`. `tests/same_commands.rs` sees to it that every
//! name a page asks for is answered here or by the Tauri app itself.
//!
//! Most calls may wait for the network, so they don't belong on a thread that draws.

mod album;
mod commands;
mod connect;
mod downloads;
mod home;
mod silent;
pub mod update;

pub use audio_probe::keys::Locker;
pub use audio_probe::media::Answer;
pub use commands::{ELSEWHERE, NAMES, UPDATES, WRITES};
pub use home::{Home, Places};
pub use silent::Silent;
