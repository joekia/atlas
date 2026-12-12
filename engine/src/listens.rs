//! Telling Navidrome what is playing, and what was listened to.
//!
//! Each time a song starts, that is one play. Navidrome is told the song is playing now. Once enough of it
//! has been heard, Navidrome is told it was listened to: once for that play and never twice. Navidrome then
//! counts the play and passes the listen on to ListenBrainz, where the user has that set up.
//!
//! How Navidrome 0.65.0 takes these calls was read from its source (Dec 12): "playing now" counts nothing,
//! and each "listened" call counts one play, with no check for the same listen sent twice. So the once-only
//! rule is kept here. Navidrome's newer call, `reportPlayback`, counts a play by itself when it is told a
//! song stopped past the half-way mark. This app does not send it. If it ever does, one of the two has to
//! stop counting, or every song counts twice.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use std::sync::Mutex;

use crate::account::sentence;
use crate::subsonic::Server;

/// A song counts as listened to once this many seconds of it have been heard, however long it is.
pub const ENOUGH_SECONDS: f64 = 240.0;

/// True when `heard` seconds of a song `length` seconds long count as a listen: half of it, or four minutes,
/// whichever comes first. When the length is not known, four minutes.
pub fn counts(heard: f64, length: f64) -> bool {
    // A length that is no number, or nothing, is not known. An endless one comes out at four minutes too.
    let enough = if length > 0.0 { (length / 2.0).min(ENOUGH_SECONDS) } else { ENOUGH_SECONDS };
    heard >= enough
}

/// One play: a song, from the moment it started.
#[derive(Debug)]
struct Play {
    number: u64,
    id: String,
    since_ms: u64,
    /// True once Navidrome has been told it was listened to, or is being told right now.
    counted: bool,
}

/// The play that is going on, and how many there have been.
#[derive(Debug, Default)]
pub struct Listens {
    now: Mutex<(u64, Option<Play>)>,
}

impl Listens {
    pub fn new() -> Listens {
        Listens::default()
    }

    fn now(&self) -> std::sync::MutexGuard<'_, (u64, Option<Play>)> {
        self.now.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A song started, at `now_ms` (milliseconds since 1970). The play before it is over: what is heard of it
    /// from now on counts for nothing. Gives this play's number, to name it by in `heard`, and whether
    /// Navidrome could be told the song is playing. When it could not, the play still stands and can still
    /// count as a listen.
    pub fn started(&self, server: &Server, id: &str, now_ms: u64) -> (u64, Result<(), String>) {
        let number = {
            let mut now = self.now();
            now.0 += 1;
            let number = now.0;
            now.1 = Some(Play { number, id: id.to_string(), since_ms: now_ms, counted: false });
            number
        };
        // Navidrome is asked with nothing held, so a slow answer keeps no other call waiting.
        (number, server.now_playing(id).map_err(|why| sentence(&why.to_string())))
    }

    /// So many seconds of play number `play` have been heard, of a song `length` seconds long. The first time
    /// that is enough, Navidrome is told the song was listened to, and this gives true. Every other time it
    /// gives false: not enough yet, told already, or a play that is over. When Navidrome could not be told,
    /// the reason comes back and the next call tries again.
    pub fn heard(&self, server: &Server, play: u64, heard: f64, length: f64) -> Result<bool, String> {
        let (id, since_ms) = {
            let mut now = self.now();
            let Some(current) = now.1.as_mut().filter(|current| current.number == play && !current.counted) else { return Ok(false) };
            if !counts(heard, length) {
                return Ok(false);
            }
            // Marked before Navidrome is asked, so that a second call arriving meanwhile does not tell it too.
            current.counted = true;
            (current.id.clone(), current.since_ms)
        };
        match server.listened(&id, since_ms) {
            Ok(()) => Ok(true),
            Err(why) => {
                if let Some(current) = self.now().1.as_mut().filter(|current| current.number == play) {
                    current.counted = false;
                }
                Err(sentence(&why.to_string()))
            }
        }
    }

    /// Nothing is playing any more: on signing out.
    pub fn forget(&self) {
        self.now().1 = None;
    }
}
