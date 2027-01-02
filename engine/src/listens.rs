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
//! calls. The seconds come from the samples the device took. A song that goes over to the other player part way is one play:
//! what each of the two had of it is added up.
//!
//! A listen that Navidrome can't be told of is tried again while its song plays. Where there is a file for them
//! (`keep_in`), it is written down instead, and told once there is a connection (`send_kept`). An answer can get lost
//! after Navidrome counted. So the song is asked for first: when it was last played at this very moment, that is this
//! listen, and it is not told again.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::account::sentence;
use crate::deck::Played;
use crate::shelf::put;
use crate::subsonic::{Server, SubsonicError};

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

/// How long the kept listens wait after Navidrome could not take one.
const AGAIN: Duration = Duration::from_secs(60);
/// The most listens that are kept. Half a year of music without a connection.
const MOST_KEPT: usize = 50_000;

/// A listen Navidrome could not be told of yet. `whose` is the server and who is signed in there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Later {
    whose: String,
    id: String,
    since_ms: u64,
}

#[derive(Debug, Default)]
struct Kept {
    /// None where they are not kept.
    file: Option<PathBuf>,
    /// The oldest first.
    listens: Vec<Later>,
    not_before: Option<Instant>,
    /// True while one is being told.
    sending: bool,
}

impl Kept {
    fn write(&self) -> Result<(), String> {
        let Some(file) = &self.file else { return Ok(()) };
        serde_json::to_vec(&self.listens).map_err(Into::into).and_then(|bytes| put(file, &bytes)).map_err(|why| format!("The kept listens could not be written down: {why}."))
    }
}

fn whose(server: &Server) -> String {
    format!("{} {}", server.address(), server.user())
}

/// The play that is going on, and how many there have been.
#[derive(Debug, Default)]
pub struct Listens {
    now: Mutex<(u64, Option<Play>)>,
    /// The first play of each song that counted since the app was opened: its number, and when it started.
    first: Mutex<HashMap<String, (u64, u64)>>,
    kept: Mutex<Kept>,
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
    /// the reason comes back and the next call tries again, or it is kept for later (`keep_in`).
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
            // Navidrome did not take it, or did and could not say so. One it refuses is no better later.
            Err(why @ (SubsonicError::Unreachable(_) | SubsonicError::Http(_) | SubsonicError::BadAnswer(_))) if self.kept().file.is_some() => {
                let mut kept = self.kept();
                if kept.listens.len() >= MOST_KEPT {
                    kept.listens.remove(0);
                }
                kept.listens.push(Later { whose: whose(server), id, since_ms });
                kept.not_before = Some(Instant::now() + AGAIN);
                let written = kept.write().err().map(|why| format!(" {why}")).unwrap_or_default();
                Err(format!("{} It is kept, and told once there is a connection.{written}", sentence(&why.to_string())))
            }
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

    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// From now on a listen Navidrome can't be told of is written down in this file. The ones in it wait to be told.
    pub fn keep_in(&self, file: &Path) {
        let mut kept = self.kept();
        kept.listens = fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        kept.file = Some(file.to_path_buf());
    }

    /// How many listens are kept for this server and who is signed in there.
    pub fn waiting(&self, server: &Server) -> usize {
        let whose = whose(server);
        self.kept().listens.iter().filter(|one| one.whose == whose).count()
    }

    /// Whether there are kept listens to tell now: none is being told, and the last try was not just before.
    pub fn may_send(&self, server: &Server) -> bool {
        let kept = self.kept();
        !kept.listens.is_empty() && !kept.sending && kept.not_before.is_none_or(|time| Instant::now() >= time) && {
            let whose = whose(server);
            kept.listens.iter().any(|one| one.whose == whose)
        }
    }

    /// Tells Navidrome of the kept listens, the oldest first, and gives how many it has now. It stops when Navidrome can't be
    /// reached: that one and the rest stay. One it refuses stays too, and holds up no other. One whose song is gone from the
    /// library goes.
    pub fn send_kept(&self, server: &Server) -> (usize, Option<String>) {
        let whose = whose(server);
        {
            let mut kept = self.kept();
            if kept.sending {
                return (0, None);
            }
            kept.sending = true;
        }
        let (mut told, mut why) = (0, None);
        let mut refused: Vec<Later> = Vec::new();
        loop {
            // Nothing is held while Navidrome is asked: a listen may be added meanwhile.
            let Some(next) = self.kept().listens.iter().find(|one| one.whose == whose && !refused.contains(one)).cloned() else { break };
            let done = server.last_played(&next.id).and_then(|last| if last.is_some_and(|last| last.abs_diff(next.since_ms) < 1000) { Ok(()) } else { server.listened(&next.id, next.since_ms) });
            match done {
                Ok(()) => told += 1,
                Err(SubsonicError::Refused { code: 70, .. }) => {}
                // Not the sign-in, which every other one would be refused for as well.
                Err(failed @ SubsonicError::Refused { code, .. }) if code != 40 => {
                    why = Some(sentence(&failed.to_string()));
                    refused.push(next);
                    continue;
                }
                Err(failed) => {
                    why = Some(sentence(&failed.to_string()));
                    break;
                }
            }
            let mut kept = self.kept();
            if let Some(at) = kept.listens.iter().position(|one| *one == next) {
                kept.listens.remove(at);
            }
            if let Err(failed) = kept.write() {
                why = Some(failed);
                break;
            }
        }
        let mut kept = self.kept();
        kept.sending = false;
        kept.not_before = why.is_some().then(|| Instant::now() + AGAIN);
        (told, why)
    }

    /// Nothing is playing any more: on signing out. The kept listens stay, for when the same one signs in again.
    pub fn forget(&self) {
        self.now().1 = None;
        self.first().clear();
    }
}

/// The play that is going on, as the players tell of it.
struct Going {
    /// Its number here.
    number: u64,
    song: String,
    length: Option<f64>,
    /// Each player's part of it: the number it has there, and the seconds heard. The last word on one part can come after the
    /// next has started.
    parts: Vec<(u64, f64)>,
    /// True once it is on its way to the other player.
    goes_on: bool,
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
        let mut current: Option<Going> = None;
        for played in inbox {
            let Some(server) = server() else {
                // Nobody is signed in: there is no one to tell.
                current = None;
                continue;
            };
            match played {
                Played::GoesOn => {
                    if let Some(going) = &mut current {
                        going.goes_on = true;
                    }
                }
                Played::Started { play, song, length } => {
                    if let Some(going) = current.as_mut().filter(|going| going.goes_on && going.song == song) {
                        (going.goes_on, going.length) = (false, going.length.or(length));
                        going.parts.push((play, 0.0));
                        continue;
                    }
                    let (number, told) = listens.started(&server, &song, now_ms());
                    current = Some(Going { number, song, length, parts: vec![(play, 0.0)], goes_on: false });
                    match told {
                        Ok(()) => say("listen: Navidrome was told this is playing"),
                        Err(why) => say(&format!("listen: Navidrome could not be told this is playing. {why}")),
                    }
                }
                Played::Heard { play, seconds } => {
                    // What is heard of a play that is over counts for nothing.
                    let Some(going) = &mut current else { continue };
                    let Some(part) = going.parts.iter_mut().find(|(theirs, _)| *theirs == play) else { continue };
                    part.1 = seconds;
                    let heard = going.parts.iter().map(|(_, seconds)| seconds).sum();
                    match listens.heard(&server, going.number, heard, going.length.unwrap_or(f64::NAN)) {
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

