//! Which songs are mixed into each other: the queue, the store, Atlas and the lyrics together, against a pretend
//! Navidrome.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio_probe::deck::Mixes;
use audio_probe::media::{Desk, Patience};
use audio_probe::mixing::{Has, Mixer};
use audio_probe::queue::Queue;
use audio_probe::smart::Key;
use audio_probe::subsonic::Server;
use common::*;
use serde_json::json;

const USER: &str = "somebody";
const PASSWORD: &str = "sesame";

#[derive(Clone)]
struct App {
    queue: Arc<Mutex<Queue>>,
    desk: Arc<Desk>,
    server: Option<Arc<Server>>,
}

impl Has for App {
    fn queue<R>(&self, what: impl FnOnce(&mut Queue) -> R) -> R {
        what(&mut self.queue.lock().unwrap())
    }

    fn desk(&self) -> Arc<Desk> {
        self.desk.clone()
    }

    fn server(&self) -> Option<Arc<Server>> {
        self.server.clone()
    }
}

/// Two songs of random bytes, their keys at Atlas, and words with times for one of them. `silent` has Atlas and the
/// lyrics fail.
fn navidrome(silent: Arc<AtomicBool>) -> FakeNavidrome {
    FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/stream" => match call.param("id") {
            Some("a") => Reply::file(call, "audio/flac", &noise(700_000, 5)),
            Some("b") => Reply::file(call, "audio/flac", &noise(500_000, 6)),
            _ => Reply::refused(70, "not found"),
        },
        _ if silent.load(Ordering::SeqCst) => Reply::page(502, "text/plain", b"down"),
        "/atlas/api/songkeys" => Reply::json(r#"{"songs":{"a":{"use":"Am"},"b":{"use":"C"}}}"#),
        "/rest/getLyricsBySongId" if call.param("id") == Some("a") => {
            Reply::ok(r#""lyricsList":{"structuredLyrics":[{"lang":"eng","synced":true,"line":[{"start":9000,"value":"one"},{"start":60000,"value":"two"}]}]}"#)
        }
        "/rest/getLyricsBySongId" => Reply::ok(r#""lyricsList":{}"#),
        _ => Reply::refused(70, "not found"),
    })
}

fn app(navidrome: &FakeNavidrome) -> App {
    let songs = json!([{"id": "a", "title": "a", "artist": "x", "bpm": 120}, {"id": "b", "title": "b", "artist": "y", "bpm": 124}]);
    let mut queue = Queue::new();
    queue.play(&songs, 0).unwrap();
    queue.set_mixed(true);
    let desk = Desk::new(3).patient(Patience { wait: Duration::from_millis(500), retry_first: Duration::from_millis(10), retry_longest: Duration::from_millis(40) });
    App { queue: Arc::new(Mutex::new(queue)), desk: Arc::new(desk), server: Some(Arc::new(Server::new(&navidrome.base, USER, PASSWORD).unwrap())) }
}

/// Has the first song played, which is what brings it into the store.
fn play(app: &App) {
    let server = app.server.clone().unwrap();
    let mut some = [0; 1000];
    app.desk.reader(&server, "a", Arc::default()).read_exact(&mut some).unwrap();
    let began = Instant::now();
    while !app.desk.song_here(&server, "a").is_some_and(|(here, total)| here == total) {
        assert!(began.elapsed() < Duration::from_secs(10), "the song does not come");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_pair_is_handed_over_once_the_song_that_plays_is_all_here() {
    let navidrome = navidrome(Arc::default());
    let app = app(&navidrome);
    let mixer = Mixer(app.clone());
    assert!(mixer.pair("a").is_none(), "nothing of the song is here yet");
    assert!(mixer.stands("a", "b") && !mixer.stands("a", "c") && !mixer.stands("b", "a"));
    play(&app);
    let pair = mixer.pair("a").expect("it is all here");
    let (mut now, mut next, mut reader, mut other) = (Vec::new(), Vec::new(), pair.now, pair.next.reader);
    reader.read_to_end(&mut now).unwrap();
    other.read_to_end(&mut next).unwrap();
    assert!(now == noise(700_000, 5) && next == noise(500_000, 6) && pair.next.name == "b" && !pair.next.joined);
    let hints = (pair.hints)();
    assert_eq!((hints.bpm, hints.key), ((Some(120.0), Some(124.0)), (Key::read("Am"), Key::read("C"))));
    // The last line has no end of its own: five seconds. Nobody wrote down the other song's words.
    assert_eq!(hints.sung, (Some(65.0), None));
    // The keys are asked for once.
    let _ = (mixer.pair("a").unwrap().hints)();
    assert_eq!(navidrome.calls().iter().filter(|call| call.path == "/atlas/api/songkeys").count(), 1);
    // Switched off, it no longer stands.
    app.queue(|queue| queue.set_mixed(false));
    assert!(mixer.pair("a").is_none() && !mixer.stands("a", "b"));
}

#[test]
fn without_atlas_and_lyrics_there_is_a_pair_all_the_same_and_a_stop_is_a_stop() {
    let navidrome = navidrome(Arc::new(AtomicBool::new(true)));
    let app = app(&navidrome);
    play(&app);
    let mixer = Mixer(app.clone());
    let pair = mixer.pair("a").unwrap();
    let hints = (pair.hints)();
    assert_eq!((hints.bpm, hints.key, hints.sung), ((Some(120.0), Some(124.0)), (None, None), (None, None)));
    pair.next.stop.store(true, Ordering::SeqCst);
    let (mut now, mut next) = (pair.now, pair.next.reader);
    assert!(now.read(&mut [0; 10]).is_err() && next.read(&mut [0; 10]).is_err());
    // Nobody is signed in.
    assert!(Mixer(App { server: None, ..app }).pair("a").is_none());
}

/// Joey, Dec 25: "I jump in the first song closer to the end". What was jumped over has not come yet then, and nobody
/// needs it to mix the end of the song.
#[test]
fn a_pair_is_handed_over_when_only_what_was_jumped_over_is_missing() {
    let (song, other) = (noise(30 << 20, 5), noise(500_000, 6));
    // From here on the song comes at once, and so does its first part. All that lies between them would take 24 seconds.
    let place = 24u64 << 20;
    let (one, two) = (song.clone(), other.clone());
    let navidrome = FakeNavidrome::start(move |call| match (call.path.as_str(), call.param("id")) {
        ("/rest/stream", Some("a")) => {
            if call.range().is_some_and(|(from, _)| from > 0 && from < place) {
                std::thread::sleep(Duration::from_secs(1));
            }
            Reply::file(call, "audio/flac", &one)
        }
        ("/rest/stream", Some("b")) => Reply::file(call, "audio/flac", &two),
        _ => Reply::refused(70, "not found"),
    });
    let app = app(&navidrome);
    let server = app.server.clone().unwrap();
    let mut player = app.desk.reader(&server, "a", Arc::default());
    player.read_exact(&mut [0; 1000]).unwrap();
    let mixer = Mixer(app.clone());
    assert!(mixer.pair("a").is_none(), "what comes next in the song is not here");
    player.seek(SeekFrom::Start(place)).unwrap();
    player.read_exact(&mut [0; 1000]).unwrap();
    let began = Instant::now();
    let pair = loop {
        if let Some(pair) = mixer.pair("a") {
            break pair;
        }
        assert!(began.elapsed() < Duration::from_secs(10), "there is no pair, though the rest of the song is here");
        std::thread::sleep(Duration::from_millis(5));
    };
    // Both are read while the player goes on, and neither is kept waiting for the other.
    let (mut now, mut next) = (pair.now, pair.next.reader);
    let mixes = std::thread::spawn(move || {
        let (mut end, mut start) = (Vec::new(), Vec::new());
        now.seek(SeekFrom::Start(place)).unwrap();
        now.read_to_end(&mut end).unwrap();
        next.read_to_end(&mut start).unwrap();
        (end, start)
    });
    let mut rest = Vec::new();
    player.read_to_end(&mut rest).unwrap();
    let (end, start) = mixes.join().unwrap();
    assert!(end == song[place as usize..] && start == other && rest == song[place as usize + 1000..]);
    assert!(began.elapsed() < Duration::from_secs(10));
}

/// The player waits for a part of its song that it has jumped to, and just then the next song is asked for to be mixed.
/// That makes the next one the song asked for last, and the player must not be left waiting for it.
#[test]
fn a_player_that_waits_for_a_part_gets_it_though_the_next_song_was_asked_for_after_it() {
    let songs = [noise(5 << 20, 5), noise(1 << 20, 6)];
    let song = songs[0].clone();
    let navidrome = FakeNavidrome::start(move |call| {
        std::thread::sleep(Duration::from_millis(300));
        Reply::file(call, "audio/flac", &songs[usize::from(call.param("id") == Some("b"))])
    });
    let desk = Arc::new(Desk::new(3).patient(Patience { wait: Duration::from_secs(20), retry_first: Duration::from_millis(10), retry_longest: Duration::from_millis(40) }));
    let server = Arc::new(Server::new(&navidrome.base, USER, PASSWORD).unwrap());
    let (mut player, mut other) = (desk.reader(&server, "a", Arc::default()), desk.reader(&server, "b", Arc::default()));
    let mut some = [0; 1000];
    player.read_exact(&mut some).unwrap();
    // The part after the first one is on its way now.
    let began = Instant::now();
    let jumped = std::thread::spawn(move || {
        player.seek(SeekFrom::Start(4 << 20)).unwrap();
        let mut some = [0; 1000];
        player.read_exact(&mut some).unwrap();
        some
    });
    std::thread::sleep(Duration::from_millis(100));
    other.read_exact(&mut some).unwrap();
    assert!(jumped.join().unwrap() == song[4 << 20..(4 << 20) + 1000]);
    assert!(began.elapsed() < Duration::from_secs(10), "the player was kept waiting: {:?}", began.elapsed());
}
