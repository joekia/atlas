//! The start of the Atlas desktop client's audio engine (Phase 0).
//!
//! Read a song from a file or from Navidrome, decode it, prove the decode is exact, and play it to a sound
//! device at the file's own rate.

pub mod decode;
/// Talking to a real sound device. Only on the Mac and on Windows.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod output;
pub mod play;
pub mod source;
/// The Navidrome client. See the `navidrome` feature in Cargo.toml for the one case where it is left out.
#[cfg(feature = "navidrome")]
pub mod subsonic;
mod bounds;
