//! ATLAS without a window.
//!
//! The engine (`audio_probe`) holds the rules and the sound. A version of ATLAS also needs what stands between the two:
//! who is signed in, the queue and how it is kept, the settings, and an answer to everything a screen asks. In the Tauri
//! app that is `app/src/main.rs`. Here it is without Tauri, so that the Swift app has the same (`docs/SWIFT.md`, step 1).
//!
//! `Home` is all of it. A version makes one, hands it its folders, its keychain and where news goes, and asks it by the
//! names the pages use: `home.ask("queue_play", json!({"songs": …, "at": 0}))`. The names, what goes in and what comes out
//! are those of `app/src/main.rs`; `tests/same_commands.rs` holds the two against each other.
//!
//! Every call may wait for the network, so none belongs on a thread that draws.

mod commands;
mod connect;
mod home;
mod silent;
pub mod update;

pub use audio_probe::keys::Locker;
pub use audio_probe::media::Answer;
pub use commands::{ELSEWHERE, FIRST_HERE, NAMES, WRITES};
pub use home::{Home, Places};
pub use silent::Silent;
