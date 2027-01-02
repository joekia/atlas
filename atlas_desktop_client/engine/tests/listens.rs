//! Telling Navidrome what is playing and what was listened to, against a pretend Navidrome on this machine.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio_probe::deck::Played;
use audio_probe::listens::{self, ENOUGH_SECONDS, Listens, counts};
use audio_probe::subsonic::Server;
use common::*;

const USER: &str = "joey";
const PASSWORD: &str = "open-sesame-42";

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        Folder(std::env::temp_dir().join(format!("atlas-listens-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sign_in(navidrome: &FakeNavidrome) -> Server {
    Server::new(&navidrome.base, USER, PASSWORD).unwrap()
}

/// A Navidrome that takes every call.
fn willing() -> FakeNavidrome {
    FakeNavidrome::start(|_| Reply::ok(""))
}

/// What Navidrome was told, in order: "playing <id>" or "listened <id> at <time>".
fn told(navidrome: &FakeNavidrome) -> Vec<String> {
    navidrome
        .calls()
        .iter()
        .map(|call| {
            assert_eq!(call.path, "/rest/scrobble");
            let id = call.param("id").unwrap();
            match (call.param("submission"), call.param("time")) {
                (Some("false"), None) => format!("playing {id}"),
                (Some("true"), Some(time)) => format!("listened {id} at {time}"),
                other => panic!("an odd call: {other:?}"),
            }
        })
        .collect()
}

#[test]
fn half_a_song_or_four_minutes_counts_as_a_listen() {
    // A song of 3:20: half is 100 seconds.
    assert!(!counts(0.0, 200.0));
    assert!(!counts(99.9, 200.0));
    assert!(counts(100.0, 200.0), "exactly half");
    assert!(counts(200.0, 200.0));
    // A song of 20 minutes: four minutes are enough.
    assert!(!counts(239.9, 1200.0));
    assert!(counts(ENOUGH_SECONDS, 1200.0), "exactly four minutes");
    // A song of exactly 8 minutes: half is four minutes.
    assert!(!counts(239.9, 480.0));
    assert!(counts(240.0, 480.0));
    // A short one: half of 10 seconds.
    assert!(!counts(4.9, 10.0));
    assert!(counts(5.0, 10.0));
    // A length that is not known: four minutes.
    for unknown in [0.0, -5.0, f64::NAN, f64::INFINITY] {
        assert!(!counts(239.9, unknown), "{unknown}");
        assert!(counts(240.0, unknown), "{unknown}");
    }
    // What was heard, when it is no number, is nothing heard.
    assert!(!counts(f64::NAN, 200.0));
    assert!(!counts(-1.0, 200.0));
}

#[test]
fn a_song_that_starts_is_told_as_playing_and_counted_once_when_enough_is_heard() {
    let navidrome = willing();
    let server = sign_in(&navidrome);
    let listens = Listens::new();
    let (play, said) = listens.started(&server, "s-1", 1_765_500_000_000);
    assert_eq!(said, Ok(()));
    assert_eq!(told(&navidrome), ["playing s-1"]);
    // Not enough yet: nothing is told.
    assert_eq!(listens.heard(&server, play, 10.0, 200.0), Ok(false));
    assert_eq!(listens.heard(&server, play, 99.0, 200.0), Ok(false));
    assert_eq!(told(&navidrome).len(), 1);
    // Enough: told once, with the moment the song started.
    assert_eq!(listens.heard(&server, play, 100.0, 200.0), Ok(true));
    assert_eq!(told(&navidrome), ["playing s-1", "listened s-1 at 1765500000000"]);
    // And never again for this play.
    assert_eq!(listens.heard(&server, play, 110.0, 200.0), Ok(false));
    assert_eq!(listens.heard(&server, play, 200.0, 200.0), Ok(false));
    assert_eq!(told(&navidrome).len(), 2);
}

#[test]
fn each_start_is_a_play_of_its_own() {
    let navidrome = willing();
    let server = sign_in(&navidrome);
    let listens = Listens::new();
    let (first, _) = listens.started(&server, "s-1", 1000);
    assert_eq!(listens.heard(&server, first, 150.0, 200.0), Ok(true));
    // The same song again, as when one repeats: a new play, counted again, from its own start.
    let (second, _) = listens.started(&server, "s-1", 5000);
    assert_ne!(first, second);
    assert_eq!(listens.heard(&server, second, 20.0, 200.0), Ok(false));
    assert_eq!(listens.heard(&server, second, 120.0, 200.0), Ok(true));
    assert_eq!(told(&navidrome), ["playing s-1", "listened s-1 at 1000", "playing s-1", "listened s-1 at 5000"]);
}

#[test]
fn what_is_heard_of_a_play_that_is_over_counts_for_nothing() {
    let navidrome = willing();
    let server = sign_in(&navidrome);
    let listens = Listens::new();
    let (first, _) = listens.started(&server, "s-1", 1000);
    let (second, _) = listens.started(&server, "s-2", 2000);
    // Word of the first play arrives late: the song before was skipped, or its last word was slow.
    assert_eq!(listens.heard(&server, first, 500.0, 200.0), Ok(false));
    assert_eq!(told(&navidrome), ["playing s-1", "playing s-2"]);
    // The second is not counted in its place, and counts by itself later.
    assert_eq!(listens.heard(&server, second, 100.0, 200.0), Ok(true));
    assert_eq!(told(&navidrome).last().unwrap(), "listened s-2 at 2000");
    // A play that never was, and one after signing out.
    assert_eq!(listens.heard(&server, 0, 500.0, 200.0), Ok(false));
    assert_eq!(listens.heard(&server, second + 1, 500.0, 200.0), Ok(false));
    let (third, _) = listens.started(&server, "s-3", 3000);
    listens.forget();
    assert_eq!(listens.heard(&server, third, 500.0, 200.0), Ok(false));
    assert_eq!(told(&navidrome).len(), 4);
    // Play numbers go on after that: an old one is never handed out again.
    let (fourth, _) = listens.started(&server, "s-4", 4000);
    assert!(fourth > third);
}

#[test]
fn a_listen_navidrome_could_not_be_told_of_is_tried_again() {
    let down = Arc::new(AtomicBool::new(true));
    let navidrome = {
        let down = down.clone();
        FakeNavidrome::start(move |call| if down.load(Ordering::SeqCst) && call.param("submission") == Some("true") { Reply::page(502, "text/html", b"Bad Gateway") } else { Reply::ok("") })
    };
    let server = sign_in(&navidrome);
    let listens = Listens::new();
    let (play, said) = listens.started(&server, "s-1", 1000);
    assert_eq!(said, Ok(()));
    assert_eq!(listens.heard(&server, play, 100.0, 200.0), Err("Navidrome's address answered with HTTP 502.".to_string()));
    assert_eq!(listens.heard(&server, play, 110.0, 200.0), Err("Navidrome's address answered with HTTP 502.".to_string()), "it is tried again");
    down.store(false, Ordering::SeqCst);
    assert_eq!(listens.heard(&server, play, 120.0, 200.0), Ok(true));
    assert_eq!(listens.heard(&server, play, 130.0, 200.0), Ok(false), "and then no more");
    let listened: Vec<String> = told(&navidrome).into_iter().filter(|line| line.starts_with("listened")).collect();
    assert_eq!(listened, ["listened s-1 at 1000"; 3], "two that failed and the one that got through");
}

#[test]
fn a_play_stands_when_navidrome_could_not_be_told_it_is_playing() {
    let navidrome = FakeNavidrome::start(|call| if call.param("submission") == Some("false") { Reply::refused(70, "not found") } else { Reply::ok("") });
    let server = sign_in(&navidrome);
    let listens = Listens::new();
    let (play, said) = listens.started(&server, "s-1", 1000);
    assert_eq!(said, Err("Navidrome has nothing with that id.".to_string()));
    assert_eq!(listens.heard(&server, play, 100.0, 200.0), Ok(true));
    // A failure never holds the sign-in.
    let refusing = FakeNavidrome::start(|_| Reply::refused(40, "Wrong username or password"));
    let server = sign_in(&refusing);
    let (play, said) = listens.started(&server, "s-1", 1000);
    let failed = listens.heard(&server, play, 100.0, 200.0).unwrap_err();
    for said in [said.unwrap_err(), failed] {
        assert!(!said.contains(PASSWORD) && !said.contains("open-sesame"), "{said}");
    }
}

#[test]
fn the_calls_are_navidromes_scrobble_with_the_song_as_a_value() {
    let navidrome = willing();
    let server = sign_in(&navidrome);
    // An id with marks in it goes as one value and can't change the call.
    server.now_playing("dc-4eMkl6Pw9FZKaj1QCIz41h:1&submission=true").unwrap();
    server.listened("a b&time=1", 1_765_500_000_123).unwrap();
    let calls = navidrome.calls();
    assert_eq!((calls[0].path.as_str(), calls[0].param("id"), calls[0].param("submission"), calls[0].param("time")), ("/rest/scrobble", Some("dc-4eMkl6Pw9FZKaj1QCIz41h:1&submission=true"), Some("false"), None));
    assert_eq!((calls[1].path.as_str(), calls[1].param("id"), calls[1].param("submission"), calls[1].param("time")), ("/rest/scrobble", Some("a b&time=1"), Some("true"), Some("1765500000123")));
}

// ---- Kept for later

/// A Navidrome that counts, as the real one does: it says when a song was last played. `down`: it can't be reached, "lost":
/// it counts and its answer does not arrive, "gone": it has no such song, "picky": it won't have s-1.
fn counting(state: &Arc<Mutex<&'static str>>) -> FakeNavidrome {
    let (state, last) = (state.clone(), Mutex::new(None::<String>));
    FakeNavidrome::start(move |call| {
        let (state, mut last) = (*state.lock().unwrap(), last.lock().unwrap());
        if state == "down" {
            return Reply::page(502, "text/html", b"Bad Gateway");
        }
        if state == "gone" {
            return Reply::refused(70, "data not found");
        }
        if state == "picky" && call.param("id") == Some("s-1") {
            return Reply::refused(0, "something went wrong");
        }
        if call.path == "/rest/getSong" {
            let played = last.as_ref().map(|last| format!(r#","played":"{last}""#)).unwrap_or_default();
            return Reply::ok(&format!(r#""song":{{"id":"s-1","title":"One"{played}}}"#));
        }
        if call.param("submission") == Some("true") {
            // Only this one time is asked about here.
            *last = (call.param("time") == Some("1765500000123")).then(|| "2025-12-12T00:40:00.123Z".to_string());
        }
        if state == "lost" { Reply::page(504, "text/html", b"Gateway Timeout") } else { Reply::ok("") }
    })
}

fn listened(navidrome: &FakeNavidrome) -> Vec<String> {
    navidrome.calls().iter().filter(|call| call.param("submission") == Some("true")).map(|call| format!("{} at {}", call.param("id").unwrap(), call.param("time").unwrap())).collect()
}

#[test]
fn a_listen_without_a_connection_is_kept_and_told_once_there_is_one() {
    let (state, folder) = (Arc::new(Mutex::new("down")), Folder::new());
    let navidrome = counting(&state);
    let (server, file) = (sign_in(&navidrome), folder.0.join("settings").join("listens-kept.json"));
    let listens = Listens::new();
    listens.keep_in(&file);
    assert!(!listens.may_send(&server));
    for (song, at) in [("s-1", 1000), ("s-2", 2000)] {
        let (play, _) = listens.started(&server, song, at);
        assert!(listens.heard(&server, play, 100.0, 200.0).unwrap_err().ends_with("It is kept, and told once there is a connection."));
        assert_eq!(listens.heard(&server, play, 150.0, 200.0), Ok(false), "it is kept once");
    }
    assert_eq!(listens.waiting(&server), 2);
    // The app is closed and opened again. Somebody else who signs in has none of them.
    let listens = Listens::new();
    listens.keep_in(&file);
    let other = Server::new(&navidrome.base, "somebody", PASSWORD).unwrap();
    assert_eq!((listens.waiting(&server), listens.waiting(&other), listens.may_send(&server), listens.may_send(&other)), (2, 0, true, false));
    // Still nothing: both stay, and it is not tried again at once.
    let (told, why) = listens.send_kept(&server);
    assert_eq!((told, why.is_some(), listens.waiting(&server), listens.may_send(&server)), (0, true, 2, false));
    *state.lock().unwrap() = "up";
    let before = listened(&navidrome).len();
    assert_eq!(listens.send_kept(&server), (2, None));
    assert_eq!(listened(&navidrome)[before..], ["s-1 at 1000", "s-2 at 2000"], "the oldest first, each with its own time");
    assert_eq!((listens.waiting(&server), listens.send_kept(&server)), (0, (0, None)));
    let again = Listens::new();
    again.keep_in(&file);
    assert_eq!(again.waiting(&server), 0);
}

#[test]
fn a_listen_whose_answer_was_lost_is_not_counted_twice() {
    let (state, folder) = (Arc::new(Mutex::new("lost")), Folder::new());
    let navidrome = counting(&state);
    let server = sign_in(&navidrome);
    let listens = Listens::new();
    listens.keep_in(&folder.0.join("listens-kept.json"));
    let (play, _) = listens.started(&server, "s-1", 1_765_500_000_123);
    assert!(listens.heard(&server, play, 100.0, 200.0).is_err());
    *state.lock().unwrap() = "up";
    assert_eq!(listens.send_kept(&server), (1, None));
    assert_eq!((listened(&navidrome).len(), listens.waiting(&server)), (1, 0), "Navidrome had it already");
}

#[test]
fn a_kept_listen_of_a_song_that_is_gone_goes_too() {
    let (state, folder) = (Arc::new(Mutex::new("down")), Folder::new());
    let navidrome = counting(&state);
    let server = sign_in(&navidrome);
    let listens = Listens::new();
    listens.keep_in(&folder.0.join("listens-kept.json"));
    let (play, _) = listens.started(&server, "s-1", 1000);
    assert!(listens.heard(&server, play, 100.0, 200.0).is_err());
    *state.lock().unwrap() = "gone";
    assert_eq!((listens.send_kept(&server), listens.waiting(&server)), ((0, None), 0));
}

#[test]
fn a_kept_listen_that_is_refused_holds_up_no_other() {
    let (state, folder) = (Arc::new(Mutex::new("down")), Folder::new());
    let navidrome = counting(&state);
    let server = sign_in(&navidrome);
    let listens = Listens::new();
    listens.keep_in(&folder.0.join("listens-kept.json"));
    for (song, at) in [("s-1", 1000), ("s-2", 2000)] {
        let (play, _) = listens.started(&server, song, at);
        assert!(listens.heard(&server, play, 100.0, 200.0).is_err());
    }
    *state.lock().unwrap() = "picky";
    let (told, why) = listens.send_kept(&server);
    assert_eq!((told, why.is_some(), listens.waiting(&server), listens.may_send(&server)), (1, true, 1, false), "the refused one stays, for later");
    *state.lock().unwrap() = "up";
    assert_eq!((listens.send_kept(&server), listens.waiting(&server)), ((1, None), 0));
}

// ---- The engine's songs

/// Follows an engine that says what it plays. Gives where to send what the engine says, the lines for the
/// record, the switch that says whether somebody is signed in, and how many of the engine's words have
/// been taken up.
fn following(navidrome: &FakeNavidrome) -> (Sender<Played>, Arc<Mutex<Vec<String>>>, Arc<AtomicBool>, Arc<AtomicUsize>) {
    let server = Arc::new(sign_in(navidrome));
    let (lines, signed_in, taken) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(true)), Arc::new(AtomicUsize::new(0)));
    let (theirs, signed, count) = (lines.clone(), signed_in.clone(), taken.clone());
    // The server is asked for once for each word from the engine.
    let server = move || {
        count.fetch_add(1, Ordering::SeqCst);
        signed.load(Ordering::SeqCst).then(|| server.clone())
    };
    let sender = listens::follow(Arc::new(Listens::new()), server, || 1000, move |line| theirs.lock().unwrap().push(line.to_string()));
    (sender, lines, signed_in, taken)
}

/// Waits until the record has this many lines, and gives them.
fn lines_when(lines: &Mutex<Vec<String>>, count: usize) -> Vec<String> {
    let began = Instant::now();
    while lines.lock().unwrap().len() < count {
        assert!(began.elapsed() < Duration::from_secs(10), "the record has {:?}", lines.lock().unwrap());
        std::thread::sleep(Duration::from_millis(2));
    }
    lines.lock().unwrap().clone()
}

fn started(play: u64, song: &str, length: Option<f64>) -> Played {
    Played::Started { play, song: song.to_string(), length }
}

fn heard(play: u64, seconds: f64) -> Played {
    Played::Heard { play, seconds }
}

const PLAYING: &str = "listen: Navidrome was told this is playing";
const COUNTED: &str = "listen: counted. Navidrome was told this song was listened to";

#[test]
fn a_song_the_engine_plays_is_told_as_playing_and_counted_once_when_enough_went_to_the_device() {
    let navidrome = willing();
    let (engine, lines, _, _) = following(&navidrome);
    for played in [
        started(1, "s-1", Some(200.0)),
        heard(1, 99.0),
        heard(1, 100.0),
        heard(1, 150.0),
        // A play the engine never said had started.
        heard(7, 500.0),
        started(2, "s-2", Some(200.0)),
        // The play before is over: what is heard of it says nothing of this one.
        heard(1, 200.0),
        // A length that is not known: four minutes, and nothing less.
        started(3, "s-3", None),
        heard(3, 239.0),
        started(4, "s-4", None),
        heard(4, 240.0),
        started(5, "s-5", Some(10.0)),
    ] {
        engine.send(played).unwrap();
    }
    assert_eq!(lines_when(&lines, 7), [PLAYING, COUNTED, PLAYING, PLAYING, PLAYING, COUNTED, PLAYING]);
    assert_eq!(told(&navidrome), ["playing s-1", "listened s-1 at 1000", "playing s-2", "playing s-3", "playing s-4", "listened s-4 at 1000", "playing s-5"]);
}

#[test]
fn a_song_that_goes_over_to_the_other_player_is_one_play() {
    let navidrome = willing();
    let (player, lines, _, _) = following(&navidrome);
    for played in [
        started(1, "s-1", Some(200.0)),
        heard(1, 40.0),
        Played::GoesOn,
        started(101, "s-1", Some(200.0)),
        heard(101, 50.0),
        // The engine's last word on its part comes late.
        heard(1, 45.0),
        // Less than half before, and less than half after.
        heard(101, 55.0),
        // And back. It is counted, and not once more.
        Played::GoesOn,
        started(2, "s-1", None),
        heard(2, 100.0),
        // Played once more.
        started(3, "s-1", Some(200.0)),
        heard(3, 99.0),
        // Another song than the one that was to go on.
        Played::GoesOn,
        started(4, "s-2", Some(200.0)),
        heard(4, 99.0),
        started(5, "s-5", None),
    ] {
        player.send(played).unwrap();
    }
    assert_eq!(lines_when(&lines, 5), [PLAYING, COUNTED, PLAYING, PLAYING, PLAYING]);
    assert_eq!(told(&navidrome), ["playing s-1", "listened s-1 at 1000", "playing s-1", "playing s-2", "playing s-5"]);
}

#[test]
fn with_nobody_signed_in_navidrome_is_told_nothing_of_the_engines_songs() {
    let navidrome = willing();
    let (engine, lines, signed_in, taken) = following(&navidrome);
    engine.send(started(9, "s-9", Some(10.0))).unwrap();
    lines_when(&lines, 1);
    signed_in.store(false, Ordering::SeqCst);
    engine.send(started(1, "s-1", Some(10.0))).unwrap();
    engine.send(heard(1, 6.0)).unwrap();
    while taken.load(Ordering::SeqCst) < 3 {
        std::thread::sleep(Duration::from_millis(2));
    }
    signed_in.store(true, Ordering::SeqCst);
    // Signing out ended the play that was going on, and the song that started with nobody signed in is
    // not a play. The next one is.
    engine.send(heard(9, 9.0)).unwrap();
    engine.send(heard(1, 9.0)).unwrap();
    engine.send(started(2, "s-2", Some(10.0))).unwrap();
    assert_eq!(lines_when(&lines, 2), [PLAYING, PLAYING]);
    assert_eq!(told(&navidrome), ["playing s-9", "playing s-2"]);
}

#[test]
fn a_listen_of_an_engine_song_that_could_not_be_told_is_tried_at_the_next_word_and_the_record_says_so() {
    let down = Arc::new(AtomicBool::new(true));
    let navidrome = {
        let down = down.clone();
        FakeNavidrome::start(move |_| if down.load(Ordering::SeqCst) { Reply::page(502, "text/html", b"Bad Gateway") } else { Reply::ok("") })
    };
    let (engine, lines, _, _) = following(&navidrome);
    engine.send(started(1, "s-1", Some(10.0))).unwrap();
    engine.send(heard(1, 5.0)).unwrap();
    lines_when(&lines, 2);
    down.store(false, Ordering::SeqCst);
    engine.send(heard(1, 10.0)).unwrap();
    engine.send(started(2, "s-2", Some(10.0))).unwrap();
    assert_eq!(
        lines_when(&lines, 4),
        [
            "listen: Navidrome could not be told this is playing. Navidrome's address answered with HTTP 502.",
            "listen: Navidrome could not be told of this listen. It is tried again. Navidrome's address answered with HTTP 502.",
            COUNTED,
            PLAYING,
        ]
    );
    assert_eq!(told(&navidrome), ["playing s-1", "listened s-1 at 1000", "listened s-1 at 1000", "playing s-2"]);
}

