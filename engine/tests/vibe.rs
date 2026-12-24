//! Talk a vibe: the words go to Atlas, and what it picks comes back whole and in sentences. Against a pretend Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use audio_probe::subsonic::Server;
use audio_probe::vibe;
use common::*;
use serde_json::{Value, json};

/// An Atlas that answers this, beside a Navidrome that has every song but "gone".
fn with(status: u16, answer: Value) -> (FakeNavidrome, Server) {
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/atlas/api/vibe" => Reply::page(status, "application/json", answer.to_string().as_bytes()),
        "/rest/getSong" => match call.param("id").unwrap() {
            "gone" => Reply::refused(70, "Song not found"),
            "broken" => Reply::refused(0, "The database is locked"),
            id => Reply::ok(&format!(r#""song":{{"id":"{id}","title":"Song {id}","artist":"Palace","album":"So Long","duration":200}}"#)),
        },
        _ => Reply::page(404, "text/plain", b""),
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    (navidrome, server)
}

fn part(id: &str, kind: &str, label: &str, more: Value) -> Value {
    let mut one = json!({"id": id, "kind": kind, "label": label});
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

fn asked(answer: Value) -> Value {
    let (_navidrome, server) = with(200, answer);
    vibe::songs(&server, "words", &[], &[]).unwrap()
}

#[test]
fn what_atlas_picks_comes_back_whole_and_in_its_order() {
    let songs: Vec<Value> = (0..15).map(|n| json!({"id": if n == 4 { "gone".to_string() } else { format!("s{n}") }, "fits": if n == 0 { json!([0, 1, 9]) } else { json!([]) }})).collect();
    let (navidrome, server) = with(200, json!({"parts": [part(":land:gb", "land", "Britain", json!({})), part(":like:x", "like", "Panchiko", json!({})), part(":mood:sad", "mood", "Sad", json!({"off": true}))], "missing": [], "songs": songs, "left": 7}));
    let told = vibe::songs(&server, "British, like Panchiko. Sad", &[":mood:sad".to_string()], &["s99".to_string()]).unwrap();
    let ids: Vec<&str> = told["songs"].as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["s0", "s1", "s2", "s3", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "s12", "s13", "s14"], "one that is gone is left out");
    assert_eq!((&told["songs"][0]["title"], &told["songs"][0]["seconds"], &told["songs"][0]["fits"]), (&json!("Song s0"), &json!(200), &json!(["From Britain", "Like Panchiko"])));
    assert_eq!(told["parts"], json!([{"id": ":land:gb", "label": "From Britain", "off": false}, {"id": ":like:x", "label": "Like Panchiko", "off": false}, {"id": ":mood:sad", "label": "Sad", "off": true}]));
    assert_eq!((&told["left"], &told["said"]), (&json!(7), &json!([])));
    let calls = navidrome.calls();
    let sent = calls.iter().find(|call| call.path == "/atlas/api/vibe").unwrap();
    assert!(sent.request_line.starts_with("POST /atlas/api/vibe HTTP"), "the words are not in the address: {}", sent.request_line);
    assert_eq!(serde_json::from_slice::<Value>(&sent.body).unwrap(), json!({"words": "British, like Panchiko. Sad", "off": [":mood:sad"], "seen": ["s99"]}));
    assert!(sent.header("authorization").is_none(), "Atlas gets no sign-in");
}

#[test]
fn each_part_says_what_it_means() {
    let parts: Vec<Value> = [("land", "Britain"), ("by", "Blur"), ("like", "Blur"), ("genre", "lo-fi"), ("mood", "To drive to"), ("words", "the ocean"), ("years", "1990s"), ("voice", "A woman sings"), ("length", "Long songs")]
        .into_iter().flat_map(|(kind, label)| [part("a", kind, label, json!({})), part("b", kind, label, json!({"not": true}))]).collect();
    let told = asked(json!({"parts": parts, "missing": [], "songs": [{"id": "s1", "fits": []}], "left": 0}));
    let labels: Vec<&str> = told["parts"].as_array().unwrap().iter().map(|part| part["label"].as_str().unwrap()).collect();
    assert_eq!(labels, [
        "From Britain", "Not from Britain", "By Blur", "Not by Blur", "Like Blur", "Not like Blur", "Lo-fi", "Not lo-fi", "To drive to", "Not to drive to",
        "“the ocean”", "Not “the ocean”", "1990s", "Not 1990s", "A woman sings", "Not a woman sings", "Long songs", "Not long songs",
    ]);
}

#[test]
fn what_could_not_be_done_is_said() {
    let said = |parts: Value, missing: Value, songs: Value| asked(json!({"parts": parts, "missing": missing, "songs": songs, "left": 0}))["said"].clone();
    let some = json!([{"id": "s1", "fits": []}]);
    assert_eq!(said(json!([]), json!([]), json!([])), json!(["There is nothing to go by in that. Name a mood, a band, a place, a decade or what you are doing."]));
    assert_eq!(said(json!([]), json!(["the smiths"]), json!([])), json!(["The smiths isn't in your library, so there is no telling what it sounds like."]));
    assert_eq!(said(json!([]), json!(["The Smiths", "The Cure", "Suede"]), json!([])), json!(["The Smiths, The Cure and Suede aren't in your library, so there is no telling what they sound like."]));
    let brazil = part("a", "land", "Brazil", json!({"none": true}));
    assert_eq!(said(json!([brazil]), json!([]), some.clone()), json!(["Nobody in your library is known to be from Brazil."]));
    assert_eq!(said(json!([part("a", "years", "1920s", json!({"none": true}))]), json!([]), some.clone()), json!(["No song goes with “1920s”."]));
    assert_eq!(said(json!([part("a", "genre", "K-pop", json!({"guess": true}))]), json!([]), some.clone()), json!(["None of your songs is tagged K-pop. These come closest by their sound."]));
    assert_eq!(said(json!([part("a", "mood", "Sad", json!({}))]), json!([]), json!([])), json!(["No song goes with all of that. Take something out."]));
    assert_eq!(said(json!([part("a", "mood", "Sad", json!({"off": true}))]), json!([]), json!([])), json!(["All of it is left out. Press a part to count it again."]));
    assert_eq!(said(json!([part("a", "land", "Brazil", json!({"none": true, "off": true}))]), json!([]), some), json!([]), "a part that is switched off has nothing to say");
}

#[test]
fn an_atlas_that_can_t_says_why() {
    let why = |status, answer| {
        let (_navidrome, server) = with(status, answer);
        (vibe::songs(&server, "sad", &[], &[]).unwrap_err(), vibe::ready(&server))
    };
    assert_eq!(why(404, json!({"error": "not found"})).0, "Your Atlas can't do this yet. It needs its next update.");
    assert_eq!(why(503, json!({"error": "Atlas hasn't put the songs together yet."})).0, "Atlas says: Atlas hasn't put the songs together yet.");
    let (_navidrome, server) = with(200, json!({"ready": false, "why": "Not yet."}));
    assert_eq!(vibe::ready(&server).unwrap(), json!({"ready": false, "why": "Not yet."}));
    let (_navidrome, server) = with(200, json!({"parts": [], "missing": [], "songs": [{"id": "s1", "fits": []}, {"id": "broken", "fits": []}], "left": 0}));
    assert!(vibe::songs(&server, "sad", &[], &[]).is_err(), "a Navidrome that fails is no shorter list");
}
