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

#[test]
fn a_song_in_a_list_gets_the_star_whether_it_plays_or_not() {
    let navidrome = FakeNavidrome::start(|call| if call.param("id") == Some("gone") { Reply::refused(70, "not found") } else { Reply::ok("") });
    let (server, queue) = (sign_in(&navidrome), queue());
    // One that is further on in the queue: the queue says so, and the one that plays stays as it is.
    let told = loved::song(&server, &queue, "s-2", false).unwrap();
    assert_eq!((&told["songs"][0]["loved"], &told["songs"][1]["loved"], &told["at"], &told["then"]), (&json!(false), &json!(false), &json!(0), &json!("stay")));
    let told = loved::song(&server, &queue, "s-2", true).unwrap();
    assert_eq!(told["songs"][1]["loved"], true);
    // One that is not in the queue at all, and one Navidrome doesn't know.
    assert_eq!(loved::song(&server, &queue, "s-9", true).unwrap()["songs"].as_array().unwrap().len(), 2);
    assert!(loved::song(&server, &queue, "gone", true).is_err());
    assert_eq!(asked(&navidrome), ["unstar s-2", "star s-2", "star s-9", "star gone"]);
}

#[test]
fn an_album_and_an_artist_get_the_star_from_their_own_page() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let server = sign_in(&navidrome);
    assert_eq!(loved::mark(&server, "album", "al-1", true).unwrap(), json!({"loved": true}));
    assert_eq!(loved::mark(&server, "artist", "ar-1", false).unwrap(), json!({"loved": false}));
    assert!(loved::mark(&server, "playlist", "pl-1", true).is_err());
    let calls = navidrome.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!((calls[0].path.as_str(), calls[0].param("albumId"), calls[0].param("id")), ("/rest/star", Some("al-1"), None));
    assert_eq!((calls[1].path.as_str(), calls[1].param("artistId"), calls[1].param("id")), ("/rest/unstar", Some("ar-1"), None));
}

#[test]
fn the_favorites_page_has_everything_with_a_star_and_the_newest_first() {
    let navidrome = FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getStarred2" => Reply::ok(
            r#""starred2":{"artist":[{"id":"ar-1","name":"alt-J","albumCount":4,"starred":"2026-01-02T10:00:00Z"}],
            "album":[{"id":"al-1","name":"ZABA","starred":"2026-01-02T10:00:00Z"},{"id":"al-2","name":"hue","starred":"2026-11-02T10:00:00.5Z"}],
            "song":[{"id":"s-1","title":"Cut","duration":100,"starred":"2025-12-31T23:00:00Z"},{"id":"s-2","title":"Drum Show","duration":50,"starred":"2026-12-01T08:00:00Z"},{"id":"s-3","title":"1997","starred":"2026-03-01T08:00:00Z"}]}"#,
        ),
        _ => Reply::refused(70, "not found"),
    });
    let page = loved::page(&sign_in(&navidrome)).unwrap();
    let ids = |kind: &str| page[kind].as_array().unwrap().iter().map(|one| one["id"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" ");
    assert_eq!((ids("songs"), ids("albums"), ids("artists")), ("s-2 s-3 s-1".to_string(), "al-2 al-1".to_string(), "ar-1".to_string()));
    assert_eq!((&page["seconds"], &page["songs"][0]["loved"], &page["albums"][0]["loved"], &page["artists"][0]["albums"]), (&json!(150), &json!(true), &json!(true), &json!(4)));
    // Nothing loved yet: Navidrome sends the box with nothing in it.
    let empty = FakeNavidrome::start(|_| Reply::ok(r#""starred2":{}"#));
    assert_eq!(loved::page(&sign_in(&empty)).unwrap(), json!({"songs": [], "seconds": 0, "albums": [], "artists": []}));
}
