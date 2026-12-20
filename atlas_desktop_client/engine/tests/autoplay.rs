//! Autoplay, against a pretend Navidrome: when songs are lined up, which ones, and the setting that is kept.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::collections::HashSet;

use audio_probe::autoplay::{self, AT_A_TIME, STRENGTH, Setting};
use audio_probe::queue::{AHEAD, Queue, Then};
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

/// A song as Subsonic words it. Three songs to an artist.
fn row(kind: &str, n: usize, genre: &str, bpm: u32, seconds: u64) -> Value {
    json!({"id": format!("{kind}{n}"), "title": format!("{kind} {n}"), "artist": format!("{kind} artist {}", n / 3), "duration": seconds, "suffix": "flac", "bpm": bpm, "genres": [{"name": genre}]})
}

/// A library of 120 house songs, 120 polka songs, and a few that are too short or too long for a mix.
/// The songs in the queue ("q…") are house.
fn library() -> FakeNavidrome {
    FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getRandomSongs" => {
            let songs: Vec<Value> = (0..120)
                .map(|n| row("house", n, "House", 122, 200))
                .chain((0..120).map(|n| row("polka", n, "Polka", 85, 200)))
                .chain((0..6).map(|n| row("skit", n, "House", 122, 20)))
                .chain((0..6).map(|n| row("set", n, "House", 122, 3600)))
                .chain((0..3).map(|n| row("q", n, "House", 122, 200)))
                .collect();
            Reply::ok(&format!(r#""randomSongs":{{"song":{}}}"#, json!(songs)))
        }
        "/rest/getSong" => match call.param("id") {
            Some(id) if id.starts_with('q') => Reply::ok(&format!(r#""song":{}"#, row("q", 0, "House", 122, 200))),
            _ => Reply::refused(70, "not found"),
        },
        "/atlas/api/songkeys" => Reply::json(r#"{"songs":{}}"#),
        _ => Reply::refused(70, "not found"),
    })
}

/// A queue of the songs q0, q1 and q2, as a page hands them over, with the one at `at` playing.
fn queue(at: usize) -> Queue {
    let songs: Vec<Value> = (0..3).map(|n| json!({"id": format!("q{n}"), "title": format!("q {n}"), "artist": "q artist 0"})).collect();
    let mut queue = Queue::new();
    assert_eq!(queue.play(&json!(songs), at), Ok(Then::Play));
    queue
}

fn ids(songs: &[Value]) -> Vec<String> {
    songs.iter().map(|song| song["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_setting_starts_on_and_is_kept_as_it_was_set() {
    assert_eq!(Setting::default(), Setting { on: true, strength: STRENGTH });
    let set = Setting::new(false, 35);
    assert_eq!(Setting::read(&set.keep()), set);
    assert_eq!(set.told(), json!({"on": false, "strength": 35}));
    // Over the top is the top. What can't be read, or lacks a part, is what a new app starts with.
    assert_eq!(Setting::new(true, 250).strength, 100);
    assert_eq!(Setting::read(r#"{"on":true,"strength":9000}"#).strength, 100);
    assert_eq!(Setting::read("not a setting"), Setting::default());
    assert_eq!(Setting::read(r#"{"on":false}"#), Setting { on: false, strength: STRENGTH });
    assert_eq!(Setting::read(r#"{"strength":"loud","on":"yes"}"#), Setting::default());
}

#[test]
fn more_is_asked_for_only_when_the_queue_is_about_to_run_out() {
    assert_eq!(AHEAD, 2);
    // Two songs still to come: enough. One, or none: more.
    assert!(autoplay::asked(&queue(0)).is_none());
    assert!(autoplay::asked(&queue(1)).is_some());
    assert!(autoplay::asked(&queue(2)).is_some());
    // Nothing lined up, nothing to follow.
    assert!(autoplay::asked(&Queue::new()).is_none());
    // A queue that repeats never runs out.
    for mode in ["all", "one"] {
        let mut repeats = queue(2);
        repeats.repeat(mode).unwrap();
        assert!(autoplay::asked(&repeats).is_none(), "{mode}");
    }
    // The last song played out and the sound stopped: the next songs are still wanted.
    let mut ended = queue(2);
    assert_eq!(ended.ended(), Then::Stop);
    assert!(autoplay::asked(&ended).is_some());
    // The current song was taken out and nothing is current.
    let mut alone = Queue::new();
    alone.play(&json!([{"id": "only", "title": "only"}]), 0).unwrap();
    alone.remove(0).unwrap();
    assert!(autoplay::asked(&alone).is_none());
}

#[test]
fn songs_that_fit_are_lined_up_after_the_last_one_and_marked() {
    let navidrome = library();
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    for seed in 1..=20u64 {
        let mut queue = queue(2);
        let asked = autoplay::asked(&queue).unwrap();
        let songs = autoplay::more(&server, &asked, 100, seed * 7_777_777).unwrap();
        assert_eq!(songs.len(), AT_A_TIME);
        let picked = ids(&songs);
        // At full strength the songs like the queue's come, and the ones unlike it do not.
        assert!(picked.iter().all(|id| id.starts_with("house")), "{picked:?}");
        // Each is a song as a page knows one, and says that autoplay brought it.
        assert!(songs.iter().all(|song| song["auto"] == true && song["seconds"] == 200 && song["title"].is_string()), "{songs:?}");
        // One song of an artist, and no song twice.
        let artists: HashSet<&str> = songs.iter().map(|song| song["artist"].as_str().unwrap()).collect();
        assert_eq!((artists.len(), picked.iter().collect::<HashSet<_>>().len()), (AT_A_TIME, AT_A_TIME));

        let told = autoplay::line_up(&mut queue, &asked, &songs).unwrap();
        assert_eq!((told["then"].as_str(), told["at"].as_u64()), (Some("stay"), Some(2)));
        let lined = ids(told["songs"].as_array().unwrap());
        assert_eq!(lined[..3], ["q0", "q1", "q2"]);
        assert_eq!(lined[3..], picked[..]);
        assert_eq!(told["songs"][3]["auto"], true);
        // The songs the listener lined up carry no such mark.
        assert!(told["songs"][2].get("auto").is_none());
        // Now there is enough to come, and nothing more is asked for.
        assert!(autoplay::asked(&queue).is_none());
    }
}

#[test]
fn at_no_strength_any_song_comes_and_never_one_that_is_lined_up_or_the_wrong_length() {
    let navidrome = library();
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let (mut house, mut polka) = (0, 0);
    for seed in 1..=40u64 {
        let asked = autoplay::asked(&queue(2)).unwrap();
        for id in ids(&autoplay::more(&server, &asked, 0, seed * 104_729).unwrap()) {
            assert!(!id.starts_with('q') && !id.starts_with("skit") && !id.starts_with("set"), "{id}");
            house += usize::from(id.starts_with("house"));
            polka += usize::from(id.starts_with("polka"));
        }
    }
    assert_eq!(house + polka, 40 * AT_A_TIME);
    // By chance alone the two kinds come about as often.
    assert!(house > 60 && polka > 60, "{house} house, {polka} polka");
}

#[test]
fn half_strength_leans_to_the_songs_that_fit_without_shutting_the_others_out() {
    let navidrome = library();
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let mut house = 0;
    for seed in 1..=40u64 {
        let asked = autoplay::asked(&queue(2)).unwrap();
        house += ids(&autoplay::more(&server, &asked, 50, seed * 104_729).unwrap()).iter().filter(|id| id.starts_with("house")).count();
    }
    assert!(house > 150 && house <= 200, "{house} of 200");
}

#[test]
fn songs_picked_for_a_queue_that_has_changed_are_dropped() {
    let navidrome = library();
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let start = queue(2);
    let asked = autoplay::asked(&start).unwrap();
    let songs = autoplay::more(&server, &asked, STRENGTH, 99).unwrap();
    let extra = json!([{"id": "x", "title": "x"}]);

    // Something else was lined up meanwhile.
    let mut added = start.clone();
    added.add(&extra, false).unwrap();
    assert_eq!(autoplay::line_up(&mut added, &asked, &songs), None);
    assert_eq!(added.len(), 4);
    // Another list took the queue's place.
    let mut replaced = start.clone();
    replaced.play(&extra, 0).unwrap();
    assert_eq!(autoplay::line_up(&mut replaced, &asked, &songs), None);
    // The same songs, but the listener went back to the first: there is enough to come.
    let mut back = start.clone();
    back.jump(0).unwrap();
    assert_eq!(autoplay::line_up(&mut back, &asked, &songs), None);
    // Repeat was switched on.
    let mut repeats = start.clone();
    repeats.repeat("all").unwrap();
    assert_eq!(autoplay::line_up(&mut repeats, &asked, &songs), None);
    // Nothing to line up is nothing done.
    let mut same = start.clone();
    assert_eq!(autoplay::line_up(&mut same, &asked, &[]), None);
    // Only moving on within the same songs keeps them welcome.
    let mut on = queue(1);
    let asked = autoplay::asked(&on).unwrap();
    on.next();
    assert!(autoplay::line_up(&mut on, &asked, &songs).is_some());
    assert_eq!(on.len(), 3 + AT_A_TIME);
}

#[test]
fn when_navidrome_cannot_be_asked_the_reason_is_said_and_nothing_is_lined_up() {
    let navidrome = FakeNavidrome::start(|_| Reply::refused(40, "Wrong username or password"));
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let asked = autoplay::asked(&queue(2)).unwrap();
    assert!(autoplay::more(&server, &asked, STRENGTH, 1).is_err());
}
