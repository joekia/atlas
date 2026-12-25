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
//! The web view's player is counted by the page, which calls `started` and `heard`. The engine's songs are
//! counted here: `follow` takes what the engine says was heard (`deck::Played`) and makes the same two
//! calls. The seconds come from the samples the device took.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

use crate::account::sentence;
use crate::deck::Played;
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
    /// The first play of each song that counted since the app was opened: its number, and when it started.
    first: Mutex<HashMap<String, (u64, u64)>>,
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
        // It was heard, whether Navidrome can be told so or not.
        self.first().entry(id.clone()).or_insert((play, since_ms));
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

    fn first(&self) -> std::sync::MutexGuard<'_, HashMap<String, (u64, u64)>> {
        self.first.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// When a song was first listened to since the app was opened, in seconds since 1970. The play that is going on is
    /// left out. What was listened to comes back from Atlas a while later (`history`): until then this knows better.
    pub fn before(&self, id: &str) -> Option<i64> {
        let now = self.now().1.as_ref().map(|play| play.number);
        self.first().get(id).filter(|(number, _)| Some(*number) != now).and_then(|(_, since_ms)| i64::try_from(since_ms / 1000).ok())
    }

    /// Nothing is playing any more: on signing out.
    pub fn forget(&self) {
        self.now().1 = None;
        self.first().clear();
    }
}

/// Tells Navidrome of the songs the engine plays. What the engine says was heard is sent to the sender
/// this gives back, and a thread of its own tells Navidrome, so that the engine never waits for the
/// network. `server` gives the server that is signed in to, or nothing when nobody is. `now_ms` is the
/// clock: milliseconds since 1970. `say` takes a line for the record. The thread ends when every sender
/// is gone.
pub fn follow(
    listens: Arc<Listens>,
    server: impl Fn() -> Option<Arc<Server>> + Send + 'static,
    now_ms: impl Fn() -> u64 + Send + 'static,
    say: impl Fn(&str) + Send + 'static,
) -> Sender<Played> {
    let (sender, inbox) = mpsc::channel::<Played>();
    std::thread::spawn(move || {
        // The engine's play that is going on: its number there, its number here, and the song's length.
        let mut current: Option<(u64, u64, Option<f64>)> = None;
        for played in inbox {
            let Some(server) = server() else {
                // Nobody is signed in: there is no one to tell.
                current = None;
                continue;
            };
            match played {
                Played::Started { play, song, length } => {
                    let (number, told) = listens.started(&server, &song, now_ms());
                    current = Some((play, number, length));
                    match told {
                        Ok(()) => say("listen: Navidrome was told this is playing"),
                        Err(why) => say(&format!("listen: Navidrome could not be told this is playing. {why}")),
                    }
                }
                Played::Heard { play, seconds } => {
                    // What is heard of a play that is over counts for nothing.
                    let Some((_, number, length)) = current.filter(|(theirs, _, _)| *theirs == play) else { continue };
                    match listens.heard(&server, number, seconds, length.unwrap_or(f64::NAN)) {
                        Ok(true) => say("listen: counted. Navidrome was told this song was listened to"),
                        Ok(false) => {}
                        Err(why) => say(&format!("listen: Navidrome could not be told of this listen. It is tried again. {why}")),
                    }
                }
            }
        }
    });
    sender
}

