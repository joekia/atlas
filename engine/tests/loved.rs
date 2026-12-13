//! The favourite button, against a pretend Navidrome on this machine.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use audio_probe::loved;
use audio_probe::queue::Queue;
use audio_probe::subsonic::Server;
use common::*;
use serde_json::json;

const USER: &str = "joey";
const PASSWORD: &str = "open-sesame-42";

fn sign_in(navidrome: &FakeNavidrome) -> Server {
    Server::new(&navidrome.base, USER, PASSWORD).unwrap()
}

/// A queue of two songs, the first one current. The second is a favourite already.
fn queue() -> Mutex<Queue> {
    let mut queue = Queue::new();
    queue.play(&json!([{"id": "s-1", "title": "Designer"}, {"id": "s-2", "title": "Find a Way", "loved": true}]), 0).unwrap();
    Mutex::new(queue)
}

/// What Navidrome was asked, in order: "star s-1", "unstar s-1".
fn asked(navidrome: &FakeNavidrome) -> Vec<String> {
    navidrome.calls().iter().map(|call| format!("{} {}", call.path.trim_start_matches("/rest/"), call.param("id").unwrap())).collect()
}

#[test]
fn a_press_stars_the_current_song_and_the_next_press_takes_the_star_off() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let (server, queue) = (sign_in(&navidrome), queue());
    let told = loved::toggle(&server, &queue).unwrap();
    assert_eq!((&told["songs"][0]["loved"], &told["songs"][1]["loved"], &told["at"], &told["then"]), (&json!(true), &json!(true), &json!(0), &json!("stay")));
    let told = loved::toggle(&server, &queue).unwrap();
    assert_eq!(told["songs"][0]["loved"], false);
    // The song that is current is the one: after a move, the other.
    queue.lock().unwrap().jump(1).unwrap();
    let told = loved::toggle(&server, &queue).unwrap();
    assert_eq!((&told["songs"][0]["loved"], &told["songs"][1]["loved"]), (&json!(false), &json!(false)));
    assert_eq!(asked(&navidrome), ["star s-1", "unstar s-1", "unstar s-2"]);
}

#[test]
fn when_navidrome_cant_be_told_the_queue_stays_as_it_was_and_the_reason_is_a_sentence() {
    let down = Arc::new(AtomicBool::new(true));
    let navidrome = {
        let down = down.clone();
        FakeNavidrome::start(move |_| if down.load(Ordering::SeqCst) { Reply::page(502, "text/html", b"Bad Gateway") } else { Reply::ok("") })
    };
    let (server, queue) = (sign_in(&navidrome), queue());
    let why = loved::toggle(&server, &queue).unwrap_err();
    assert!(why.contains("502") && !why.contains(PASSWORD), "{why}");
    assert_eq!(queue.lock().unwrap().loved(), Some(("s-1".to_string(), false)));
    // The next press tries the same thing again.
    down.store(false, Ordering::SeqCst);
    assert_eq!(loved::toggle(&server, &queue).unwrap()["songs"][0]["loved"], true);
    assert_eq!(asked(&navidrome), ["star s-1", "star s-1"]);
}

#[test]
fn with_nothing_current_nothing_is_asked_of_navidrome() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let server = sign_in(&navidrome);
    assert_eq!(loved::toggle(&server, &Mutex::new(Queue::new())).unwrap_err(), "Nothing is playing.");
    assert_eq!(asked(&navidrome), Vec::<String>::new());
}

/// A Navidrome in which the song s-1 has a star and s-2 has none, whatever the queue thinks.
fn starred_s1() -> FakeNavidrome {
    FakeNavidrome::start(|call| match (call.path.as_str(), call.param("id")) {
        ("/rest/getSong", Some("s-1")) => Reply::ok(r#""song":{"id":"s-1","title":"Designer","starred":"2026-12-13T10:00:00Z"}"#),
        ("/rest/getSong", Some("s-2")) => Reply::ok(r#""song":{"id":"s-2","title":"Find a Way"}"#),
        _ => Reply::refused(70, "not found"),
    })
}

#[test]
fn when_a_song_starts_navidrome_is_asked_and_what_it_says_is_what_the_queue_holds() {
    let navidrome = starred_s1();
    let (server, queue) = (sign_in(&navidrome), queue());
    // The queue has s-1 as not loved and s-2 as loved. Navidrome says the opposite of both.
    let told = loved::refresh(&server, &queue).unwrap();
    assert_eq!((&told["songs"][0]["loved"], &told["songs"][1]["loved"], &told["at"], &told["then"]), (&json!(true), &json!(true), &json!(0), &json!("stay")));
    queue.lock().unwrap().jump(1).unwrap();
    let told = loved::refresh(&server, &queue).unwrap();
    assert_eq!((&told["songs"][0]["loved"], &told["songs"][1]["loved"]), (&json!(true), &json!(false)));
    assert_eq!(asked(&navidrome), ["getSong s-1", "getSong s-2"]);
}

#[test]
fn when_navidrome_cant_be_asked_the_queue_keeps_what_it_had() {
    let navidrome = FakeNavidrome::start(|_| Reply::page(502, "text/html", b"Bad Gateway"));
    let (server, queue) = (sign_in(&navidrome), queue());
    queue.lock().unwrap().jump(1).unwrap();
    let why = loved::refresh(&server, &queue).unwrap_err();
    assert!(why.contains("502"), "{why}");
    assert_eq!(queue.lock().unwrap().loved(), Some(("s-2".to_string(), true)));
    // With nothing current, nothing is asked.
    let navidrome = starred_s1();
    assert_eq!(loved::refresh(&sign_in(&navidrome), &Mutex::new(Queue::new())).unwrap_err(), "Nothing is playing.");
    assert_eq!(asked(&navidrome), Vec::<String>::new());
}

