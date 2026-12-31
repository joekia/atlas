//! What a song's words mean, under the lines that are in another language.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::{Arc, Mutex};

use audio_probe::lyrics;
use audio_probe::offline::Snapshots;
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

fn english(told: &Value) -> Vec<Option<&str>> {
    told["lines"].as_array().unwrap().iter().map(|line| line["english"].as_str()).collect()
}

fn timed(kind: &str, lang: &str, lines: &[(i64, &str)]) -> Value {
    json!({"kind": kind, "lang": lang, "synced": true, "line": lines.iter().map(|(start, value)| json!({"start": start, "value": value})).collect::<Vec<_>>()})
}

#[test]
fn navidromes_own_translation_stands_under_its_line() {
    let main = timed("main", "ru", &[(1000, "Там, за рекой"), (3000, "Oh yeah"), (5000, "Дом")]);
    let sets = json!([main, timed("translation", "zh-hans", &[(1000, "在河那边")]), timed("translation", "en-US", &[(1020, "There, over the river"), (3000, "Oh, yeah!"), (9000, "Home")])]);
    let told = lyrics::shown(&lyrics::read(&sets));
    // A line that is in English already does not say it twice, and one that is somewhere else is left out.
    assert_eq!(english(&told), [Some("There, over the river"), None, None]);
    assert_eq!([&told["english"], &told["english_by"]], [&json!(true), &json!("theirs")]);
    // One into Chinese is no help.
    let told = lyrics::shown(&lyrics::read(&json!([main, timed("translation", "zh-hans", &[(1000, "在河那边")])])));
    assert_eq!((english(&told), told.get("english"), told.get("english_by")), (vec![None, None, None], None, None));
    // Lines without times go by their place.
    let plain = |kind: &str, lang: &str, lines: [&str; 2]| json!({"kind": kind, "lang": lang, "synced": false, "line": [{"value": lines[0]}, {"value": lines[1]}]});
    let told = lyrics::read(&json!([plain("main", "es", ["La casa", "El mar"]), plain("translation", "en", ["The house", "The sea"])]));
    assert_eq!(english(&told), [Some("The house"), Some("The sea")]);
}

fn with_atlas(sets: Value, status: u16, answer: Value) -> (Value, Vec<Value>) {
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getLyricsBySongId" => Reply::ok(&format!(r#""lyricsList":{{"structuredLyrics":{sets}}}"#)),
        "/atlas/api/readings" => Reply::page(200, "application/json", br#"{"lines": [[[0, 3, "dom"]], null]}"#),
        "/atlas/api/english" => Reply::page(status, "application/json", answer.to_string().as_bytes()),
        _ => Reply::refused(70, "not found"),
    });
    let told = lyrics::page(&Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap(), "s-1").unwrap();
    let asked = navidrome.calls().iter().filter(|call| call.path == "/atlas/api/english").map(|call| serde_json::from_slice(&call.body).unwrap()).collect();
    (told, asked)
}

#[test]
fn atlas_has_it_for_the_other_songs_and_it_is_marked_as_a_machines() {
    let main = json!([timed("main", "ru", &[(1000, "Дом"), (3000, "Oh yeah")])]);
    let (told, asked) = with_atlas(main.clone(), 200, json!({"of": "ru", "state": "made", "by": "a model", "lines": ["The house", null]}));
    assert_eq!(asked, [json!({"id": "s-1", "lines": ["Дом", "Oh yeah"]})]);
    assert_eq!((english(&told), &told["english_by"], &told["lines"][0]["sound"]), (vec![Some("The house"), None], &json!("machine"), &json!("dom")));
    // None yet, none at all, an Atlas from before it could, or an answer about other lines: the words are shown without.
    for (status, answer) in [(200, json!({"state": "waiting", "lines": []})), (200, json!({"state": "none", "of": "en"})), (404, json!({"error": "not found"})), (200, json!({"state": "made", "lines": ["The house"]})), (200, json!([1]))] {
        let (told, _) = with_atlas(main.clone(), status, answer);
        assert_eq!((english(&told), told.get("no_english"), told.get("english_by")), (vec![None, None], None, None));
    }
    assert_eq!(with_atlas(main.clone(), 200, json!({"state": "waiting", "lines": []})).0["english_waits"], true);
    assert_eq!(with_atlas(main.clone(), 200, json!({"state": "none", "of": "en"})).0.get("english_waits"), None);
    let (told, _) = with_atlas(main, 503, json!({"error": "Not now."}));
    assert_eq!((english(&told), &told["no_english"]), (vec![None, None], &json!("Atlas says: Not now.")));
}

#[test]
fn atlas_is_not_asked_when_navidrome_has_it_or_there_are_no_words() {
    let both = json!([timed("main", "ru", &[(1000, "Дом"), (3000, "Oh yeah")]), timed("translation", "en", &[(1000, "The house")])]);
    let (told, asked) = with_atlas(both, 200, json!({"state": "made", "lines": ["A home", null]}));
    assert_eq!((asked.len(), english(&told), &told["english_by"]), (0, vec![Some("The house"), None], &json!("theirs")));
    assert!(with_atlas(json!([]), 200, json!({})).1.is_empty());
}

/// An Atlas that is started again, or too busy to answer in time, took the English away that had been saved for the way.
#[test]
fn an_atlas_that_does_not_answer_once_takes_nothing_away() {
    let sets = Arc::new(Mutex::new(json!([timed("main", "ru", &[(1000, "Дом"), (3000, "Oh yeah")])])));
    let (is_up, now) = (Arc::new(Mutex::new(true)), sets.clone());
    let up = is_up.clone();
    let navidrome = FakeNavidrome::start(move |call| match (call.path.as_str(), *up.lock().unwrap()) {
        ("/rest/getLyricsBySongId", _) => Reply::ok(&format!(r#""lyricsList":{{"structuredLyrics":{}}}"#, now.lock().unwrap())),
        ("/atlas/api/readings", true) => Reply::page(200, "application/json", br#"{"lines": [[[0, 3, "dom"]], null]}"#),
        ("/atlas/api/english", true) => Reply::page(200, "application/json", json!({"state": "made", "lines": ["The house", null]}).to_string().as_bytes()),
        _ => Reply::page(503, "application/json", br#"{"error":"Not now."}"#),
    });
    let folder = std::env::temp_dir().join(format!("atlas-english-{}", std::process::id()));
    let (server, pages) = (Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap(), Snapshots::default());
    pages.open(&folder, 16);
    let made = lyrics::kept(&pages, &server, "s-1").unwrap();
    assert_eq!((english(&made), &made["lines"][0]["sound"]), (vec![Some("The house"), None], &json!("dom")));
    *is_up.lock().unwrap() = false;
    assert_eq!(lyrics::kept(&pages, &server, "s-1").unwrap(), made);
    // Twice in a row, and what is saved for the way has it still.
    assert_eq!(lyrics::kept(&pages, &server, "s-1").unwrap(), made);
    // Other words since then: what was under the old ones says nothing about them.
    *sets.lock().unwrap() = json!([timed("main", "ru", &[(1000, "Сад"), (3000, "Oh yeah")])]);
    let told = lyrics::kept(&pages, &server, "s-1").unwrap();
    assert_eq!((english(&told), &told["no_english"], told["lines"][0].get("sound")), (vec![None, None], &json!("Atlas says: Not now."), None));
    std::fs::remove_dir_all(folder).unwrap();
}
