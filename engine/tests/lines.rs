//! Finding a song by a line of its words, against a pretend Atlas and Navidrome.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use audio_probe::lines;
use audio_probe::subsonic::Server;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

fn hit(n: u32, title: &str, line: &str, at: Value) -> Value {
    json!({"id": format!("s-{n}"), "title": title, "artist": "flipturn", "album": "One", "line": line, "prev": "", "next": "", "at": at, "how": "words", "sound": null})
}

fn nas(status: u16, answer: Value) -> (FakeNavidrome, Server) {
    let is = FakeNavidrome::start(move |call: &Call| {
        if call.path.starts_with("/atlas/api/lyrics/search") {
            return Reply::page(status, "application/json", answer.to_string().as_bytes());
        }
        let id = call.param("id").unwrap_or_default();
        if id == "s-9" {
            return Reply::refused(70, "data not found");
        }
        Reply::json(&json!({"subsonic-response": {"status": "ok", "version": "1.16.1", "song": {"id": id, "title": format!("Song {id}"), "artist": "flipturn", "coverArt": "c", "duration": 200}}}).to_string())
    });
    let server = Server::new(&is.base, "joey-test", "zebra-7").unwrap();
    (is, server)
}

#[test]
fn the_songs_come_whole_with_their_line_and_where_it_is() {
    let mut results = vec![hit(1, "Whales", "Oh, heart of mine", json!(52.69)), hit(2, "Whales", "Oh, heart of mine", json!(52.69)), hit(3, "Early", "My heart of", json!(0.8)), hit(4, "No times", "The heart of it", Value::Null)];
    results.push(json!({"id": "s-5", "title": "If only", "artist": "MASS", "album": "New", "line": "君の目に", "prev": "", "next": "", "at": 118.38, "how": "sound", "sound": "kimi no me ni"}));
    results.push(hit(9, "Gone", "heart of", json!(3.0)));
    let (is, server) = nas(200, json!({"q": "x", "total": 299, "results": results}));
    let found = lines::found(&server, "  heart   of ", false);
    // The same line on two albums is found once, and one that is gone is left out.
    assert_eq!(found["songs"].as_array().unwrap().iter().map(|one| one["song"]["id"].as_str().unwrap()).collect::<Vec<_>>(), ["s-1", "s-3", "s-4", "s-5"]);
    assert_eq!([&found["words"], &found["total"], &found["more"], &found["why"]], [&json!("heart of"), &json!(298), &json!(false), &json!("")]);
    let first = &found["songs"][0];
    assert_eq!([&first["line"], &first["sound"], &first["song"]["cover"]], [&json!([["Oh, ", false], ["heart of", true], [" mine", false]]), &Value::Null, &json!("c")]);
    // It starts a moment before the line, never before the song, and at its start where nobody knows when it is sung.
    assert!((first["from"].as_f64().unwrap() - 50.69).abs() < 1e-9);
    assert_eq!([&found["songs"][1]["from"], &found["songs"][2]["from"]], [&json!(0.0), &Value::Null]);
    assert_eq!([&found["songs"][3]["line"], &found["songs"][3]["sound"]], [&json!([["君の目に", false]]), &json!([["kimi no me ni", false]])]);
    assert!(is.calls()[0].request_line.contains("/atlas/api/lyrics/search?by=nd&q=heart%20of "));
}

#[test]
fn a_few_are_shown_first_and_all_when_asked_for() {
    let many: Vec<Value> = (10..30).map(|n| hit(n, &format!("Song {n}"), "heart", json!(1.0))).collect();
    let (_is, server) = nas(200, json!({"q": "heart", "total": 20, "results": many}));
    let count = |found: &Value| found["songs"].as_array().unwrap().len();
    let (few, all) = (lines::found(&server, "heart", false), lines::found(&server, "heart", true));
    assert_eq!([count(&few), count(&all)], [6, 20]);
    assert_eq!([&few["more"], &all["more"], &few["total"]], [&json!(true), &json!(false), &json!(20)]);
}

#[test]
fn it_says_why_when_nobody_could_look() {
    let (_is, server) = nas(400, json!({"error": "Type at least three letters."}));
    assert_eq!(lines::found(&server, "ab", false)["why"], "");
    let (_is, server) = nas(503, json!({"error": "Atlas is still reading the lyrics. Try again in a moment."}));
    assert_eq!(lines::found(&server, "abc", false)["why"], "Atlas says: Atlas is still reading the lyrics. Try again in a moment.");
}
