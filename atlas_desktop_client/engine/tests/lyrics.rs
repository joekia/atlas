//! A song's lyrics: what a page is told of Navidrome's answer.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use audio_probe::lyrics;
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

fn texts(told: &Value) -> Vec<String> {
    told["lines"].as_array().unwrap().iter().map(|line| line["text"].as_str().unwrap().to_string()).collect()
}

fn times(told: &Value) -> Vec<(i64, i64)> {
    told["lines"].as_array().unwrap().iter().map(|line| (line["at"].as_i64().unwrap(), line["end"].as_i64().unwrap())).collect()
}

#[test]
fn lines_with_their_moments_come_in_the_order_they_are_sung() {
    let sets = json!([{"kind": "main", "lang": "en", "synced": true, "line": [
        {"start": 5000, "value": "  Hold on, hold on  "},
        {"start": 1000, "value": "Paper boats on the tide"},
        {"start": 8000, "value": ""},
        {"start": 9000, "end": 9500, "value": "수면 위로"},
    ]}]);
    let told = lyrics::read(&sets);
    assert_eq!((told["timing"].as_str(), told["lang"].as_str()), (Some("lines"), Some("en")));
    assert_eq!(texts(&told), ["Paper boats on the tide", "Hold on, hold on", "수면 위로"]);
    // A line ends when the next one starts, also when the next has no words: that is a gap in the
    // singing. The last ends when it says, or five seconds on.
    assert_eq!(times(&told), [(1000, 5000), (5000, 8000), (9000, 9500)]);
    let alone = lyrics::read(&json!([{"synced": true, "line": [{"start": 2000, "value": "Only this"}]}]));
    assert_eq!(times(&alone), [(2000, 7000)]);
}

#[test]
fn words_timed_one_by_one_are_shown_by_the_line_and_the_lead_is_the_line() {
    let cue = |start: i64| json!({"start": start, "end": start + 200, "value": "x"});
    let sets = json!([{"kind": "main", "lang": "en", "synced": true,
        "agents": [{"id": "lead", "role": "main"}, {"id": "guest", "role": "voice"}, {"id": "backing", "role": "bg"}],
        "line": [{"start": 1000, "value": "from the plain lines"}],
        "cueLine": [
            {"index": 1, "start": 5000, "end": 8000, "value": "Hold on (to me)", "agentId": "guest", "cue": [cue(5000)]},
            {"index": 1, "start": 6100, "end": 8600, "value": "ooh, hold on", "agentId": "backing", "cue": [cue(6100)]},
            {"index": 0, "start": 1000, "end": 4000, "value": "Paper boats", "agentId": "lead", "cue": [cue(1000)]},
            {"index": 2, "start": 9000, "end": 9900, "value": "la la", "agentId": "backing", "cue": [cue(9000)]},
        ]}]);
    let told = lyrics::read(&sets);
    assert_eq!(told["timing"], "lines");
    // The backing voice's line beside the lead's is left out. Where it sings alone, it stays.
    assert_eq!(texts(&told), ["Paper boats", "Hold on (to me)", "la la"]);
    assert_eq!(times(&told), [(1000, 4000), (5000, 8000), (9000, 9900)]);
}

#[test]
fn the_lead_with_the_finest_timing_is_picked_and_a_shift_is_taken_off() {
    let sets = json!([
        {"kind": "translation", "lang": "de", "synced": true, "line": [{"start": 0, "value": "Papierboote"}]},
        {"kind": "main", "lang": "xxx", "synced": false, "line": [{"value": "Plain boats"}]},
        {"kind": "main", "lang": "en", "synced": true, "offset": 300, "line": [{"start": 200, "value": "Early"}, {"start": 1300, "value": "Timed boats"}]},
        {"kind": "main", "lang": "fr", "synced": true, "line": [{"start": 0, "value": "Second of the same kind"}]},
    ]);
    let told = lyrics::read(&sets);
    assert_eq!((told["timing"].as_str(), told["lang"].as_str()), (Some("lines"), Some("en")));
    assert_eq!(texts(&told), ["Early", "Timed boats"]);
    // 300 ms sooner, and never before the song starts.
    assert_eq!(times(&told), [(0, 1000), (1000, 6000)]);
}

#[test]
fn words_with_no_times_are_plain_and_no_words_are_none() {
    let plain = lyrics::read(&json!([{"lang": "und", "synced": false, "line": [{"value": "One"}, {"value": " "}, {"value": "Two"}]}]));
    assert_eq!(plain, json!({"timing": "plain", "lang": "", "lines": [{"at": null, "end": null, "text": "One"}, {"at": null, "end": null, "text": "Two"}]}));
    // Marked as timed, but no line has a time: plain. Only empty lines: none.
    let untimed = lyrics::read(&json!([{"synced": true, "line": [{"value": "One"}]}]));
    assert_eq!((untimed["timing"].as_str(), texts(&untimed)), (Some("plain"), vec!["One".to_string()]));
    let silent = lyrics::read(&json!([{"synced": true, "line": [{"start": 0, "value": ""}]}]));
    assert_eq!(silent, json!({"timing": "none", "lang": "", "lines": []}));
    for nothing in [json!([]), json!(null), json!("words"), json!([{"kind": "translation", "line": [{"value": "Nur das"}]}])] {
        assert_eq!(lyrics::read(&nothing)["timing"], "none", "{nothing}");
    }
}

#[test]
fn a_line_that_is_too_long_is_cut_and_times_may_be_written_as_fractions() {
    let long = "é".repeat(900);
    let told = lyrics::read(&json!([{"synced": true, "line": [{"start": 1500.0, "value": long}, {"start": "soon", "value": "No time"}]}]));
    assert_eq!(told["lines"].as_array().unwrap().len(), 1);
    assert_eq!((told["lines"][0]["text"].as_str().unwrap().chars().count(), told["lines"][0]["at"].as_i64()), (500, Some(1500)));
}

#[test]
fn navidrome_is_asked_for_the_words_with_their_times() {
    let navidrome = FakeNavidrome::start(|call| match (call.path.as_str(), call.param("id")) {
        ("/rest/getLyricsBySongId", Some("s-1")) if call.param("enhanced") == Some("true") => {
            Reply::ok(r#""lyricsList":{"structuredLyrics":[{"lang":"en","synced":true,"line":[{"start":1000,"value":"Paper boats"}]}]}"#)
        }
        ("/rest/getLyricsBySongId", Some("s-2")) => Reply::ok(r#""lyricsList":{}"#),
        _ => Reply::refused(70, "not found"),
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let told = lyrics::page(&server, "s-1").unwrap();
    assert_eq!(told, json!({"timing": "lines", "lang": "en", "lines": [{"at": 1000, "end": 6000, "text": "Paper boats"}]}));
    // A song with no words is not a failure. A song that is not there is.
    assert_eq!(lyrics::page(&server, "s-2").unwrap()["timing"], "none");
    assert!(lyrics::page(&server, "s-9").is_err());
}
