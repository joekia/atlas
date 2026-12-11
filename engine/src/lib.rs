//! The start of the Atlas desktop client's audio engine (Phase 0).
//!
//! So far: read a song from a file or from Navidrome, decode it, and prove the decode is exact.
//! Playing to a device comes next and is built only on the Mac and Windows.

pub mod decode;
pub mod source;
pub mod subsonic;
mod bounds;
