//! A playlist for every month: which playlist is a month's, what a new one is called, and what was played most since a
//! month began. Against a pretend Navidrome and a pretend Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use audio_probe::months;
use audio_probe::offline::Snapshots;
use audio_probe::playlists;
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

#[test]
fn a_month_s_playlist_is_told_by_its_name() {
    let made = "2026-12-11T06:15:01.349817045Z";
    for (name, month) in [
        ("DECEMBER", "2026-12"),
        ("december ", "2026-12"),
        ("November", "2026-11"),
        ("January", "2026-01"),
        ("Dec 2025", "2025-12"),
        ("december '24", "2024-12"),
        ("2026 June", "2026-06"),
        ("Sept. 2026", "2026-09"),
        ("2026-04", "2026-04"),
        ("May", "2026-05"),
    ] {
        assert_eq!(months::of(name, made).as_deref(), Some(month), "{name}");
    }
    for name in ["", "Favorites", "Dec", "December songs", "December 5", "December 2026 b", "12-2026", "2026-13", "04-05", "24/192", "Marching", "June July", "2026"] {
        assert_eq!(months::of(name, made), None, "{name}");
    }
    // Without a year it is the month nearest to when it was made.
    assert_eq!(months::of("DECEMBER", "2027-01-01T04:59:00Z").as_deref(), Some("2026-12"), "in the evening of the 31st, by another clock");
    assert_eq!(months::of("JANUARY", "2026-12-30T10:00:00Z").as_deref(), Some("2027-01"), "made a little early");
    assert_eq!(months::of("FEBRUARY", "2027-01-19T10:00:00Z").as_deref(), Some("2026-02"));
    assert_eq!((months::of("DECEMBER", ""), months::of("DECEMBER 2026", "").as_deref()), (None, Some("2026-12")));
}

/// A Navidrome with these playlists: id, name, when it was made. What is made goes in too.
fn with(lists: &[(&str, &str, &str)]) -> (FakeNavidrome, Server) {
    let navidrome = FakeNavidrome::start(keeping(lists));
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    (navidrome, server)
}

fn keeping(lists: &[(&str, &str, &str)]) -> impl Fn(&Call) -> Reply + Send + Sync + use<> {
    let kept = Arc::new(Mutex::new(lists.iter().map(|(id, name, made)| json!({"id": id, "name": name, "created": made, "songCount": 1})).collect::<Vec<_>>()));
    move |call| {
        let mut kept = kept.lock().unwrap();
        match (call.request_line.split(' ').next().unwrap(), call.path.as_str()) {
            ("GET", "/rest/getPlaylists") => Reply::ok(&format!(r#""playlists":{}"#, json!({"playlist": *kept}))),
            ("GET", "/rest/createPlaylist") => {
                let new = json!({"id": "new", "name": call.param("name").unwrap(), "created": "2027-01-02T00:00:00Z"});
                kept.push(new.clone());
                Reply::ok(&format!(r#""playlist":{new}"#))
            }
            ("POST", "/auth/login") => Reply::json(r#"{"token":"t"}"#),
            ("GET", path) if path.ends_with("/tracks") => Reply::json("[]"),
            ("POST", path) if path.ends_with("/tracks") => Reply::json(r#"{"added":1}"#),
            _ => Reply::page(404, "text/plain", b""),
        }
    }
}

#[test]
fn the_playlists_say_which_month_they_are_for() {
    let (_navidrome, server) = with(&[("b", "December 2026", "2026-12-20T00:00:00Z"), ("a", "DECEMBER", "2026-12-11T00:00:00Z"), ("c", "NOVEMBER", "2026-12-01T00:00:00Z"), ("d", "Workout", "2026-12-01T00:00:00Z")]);
    let shelf = playlists::shelf(&server).unwrap();
    let months: Vec<_> = shelf["lists"].as_array().unwrap().iter().map(|list| &list["month"]).collect();
    assert_eq!(months, [&Value::Null, &json!("2026-12"), &json!("2026-11"), &Value::Null], "of two for one month the older has it");
    assert_eq!(playlists::one(&server, &Snapshots::default(), "c").unwrap()["month"], "2026-11");
}

#[test]
fn a_new_month_is_called_as_the_one_before_it() {
    const DAY: &str = "2026-12-11T00:00:00Z";
    for (had, name) in [
        (vec![], "JANUARY"),
        (vec!["Workout"], "JANUARY"),
        (vec!["DECEMBER"], "JANUARY"),
        (vec!["december"], "january"),
        (vec!["June 2026", "Dec '26"], "Jan '27"),
        (vec!["2026-12"], "2027-01"),
        // Last year's says no year, so this one does.
        (vec!["JANUARY", "DECEMBER"], "JANUARY 2027"),
    ] {
        let ids = ["1", "2"];
        let lists: Vec<_> = had.iter().zip(ids).map(|(name, id)| (id, *name, DAY)).collect();
        let (_navidrome, server) = with(&lists);
        assert_eq!(months::make(&server, "2027-01", &[]).unwrap(), json!({"id": "new", "name": name}), "{had:?}");
    }
    let (navidrome, server) = with(&[("1", "DECEMBER", DAY)]);
    for month in ["", "2026", "2026-13", "december", "2026-1"] {
        assert_eq!(months::make(&server, month, &[]).unwrap_err(), "That is not a month.");
    }
    // One made from the phone meanwhile is the one.
    assert_eq!(months::make(&server, "2026-12", &["s".to_string()]).unwrap(), json!({"id": "1", "name": "DECEMBER"}));
    let calls = navidrome.calls();
    assert!(!calls.iter().any(|call| call.path == "/rest/createPlaylist"));
    assert!(calls.iter().any(|call| call.request_line.starts_with("POST") && call.path == "/api/playlist/1/tracks"));
}

/// "Make it" pressed twice, or two songs of "Played most this month" one right after the other, before Navidrome has answered.
#[test]
fn a_month_has_one_playlist_also_after_two_fast_presses() {
    let answer = keeping(&[("1", "DECEMBER", "2026-12-11T00:00:00Z")]);
    let navidrome = FakeNavidrome::start_with_open_lines(move |call| {
        let reply = answer(call);
        thread::sleep(Duration::from_millis(120));
        reply
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let make = |song: &str| months::make(&server, "2027-01", &[song.to_string()]).unwrap();
    let made = thread::scope(|now| {
        let first = now.spawn(|| make("a"));
        thread::sleep(Duration::from_millis(50));
        [make("b"), first.join().unwrap()]
    });
    assert_eq!(made, [json!({"id": "new", "name": "JANUARY"}), json!({"id": "new", "name": "JANUARY"})]);
    let calls = navidrome.calls();
    let many = |is: &dyn Fn(&Call) -> bool| calls.iter().filter(|call| is(call)).count();
    assert_eq!(many(&|call| call.path == "/rest/createPlaylist"), 1);
    assert_eq!(many(&|call| call.request_line.starts_with("POST") && call.path == "/api/playlist/new/tracks"), 2, "both songs are in it");
}

#[test]
fn what_was_played_most_since_the_month_began() {
    let builds = Arc::new(AtomicU64::new(0));
    let asked = builds.clone();
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        // The first time a listen comes in between the two.
        "/atlas/api/lib" => Reply::json(&json!({"listensN": if asked.fetch_add(1, Ordering::SeqCst) == 0 { 9 } else { 10 }, "tracks": [["t1", "One"], ["t2", "Two"], ["t3", "Three"], ["t4", "Four"], ["t5", "Five"]]}).to_string()),
        //                                             at 100 110 120  200 210 220 230 240 250 260
        "/atlas/api/listens" => Reply::json(&json!({"dt": [100, 10, 10, 80, 10, 10, 10, 10, 10, 10], "ti": [0, 0, 0, 1, 2, 2, 1, -1, 3, 4], "to": []}).to_string()),
        "/atlas/api/songkeys" => Reply::json(&json!({"songs": {"n1": {"t": "t1"}, "n2": {"t": "t2"}, "n3": {"t": "t3"}, "n5": {"t": "t5"}, "gone": {"t": "t4"}}}).to_string()),
        "/rest/getSong" if call.param("id") == Some("gone") => Reply::refused(70, "Song not found"),
        "/rest/getSong" => Reply::ok(&format!(r#""song":{}"#, json!({"id": call.param("id").unwrap(), "title": "T", "duration": 200}))),
        _ => Reply::page(404, "text/plain", b""),
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let songs = |since| months::played(&server, since).unwrap().as_array().unwrap().iter().map(|song| format!("{} {}", song["id"].as_str().unwrap(), song["heard"].as_str().unwrap())).collect::<Vec<_>>();
    assert_eq!(songs(200), ["n2 2 plays", "n3 2 plays", "n5 1 play"], "the one heard last goes first");
    assert_eq!(builds.load(Ordering::SeqCst), 2, "the two are of one time");
    assert_eq!(songs(0)[0], "n1 3 plays");
    let before = navidrome.calls().len();
    assert!(songs(500).is_empty());
    assert_eq!(navidrome.calls().len() - before, 2, "a month nothing was played in asks for no songs");
}
