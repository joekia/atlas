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
fn a_line_timed_by_the_word_keeps_its_own_times_and_the_lead_is_the_line() {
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
    // The backing voice's words go with the lead's line. Where it sings alone, it has a line of its own.
    let sung: Vec<(i64, bool, bool)> = told["lines"].as_array().unwrap().iter().map(|line| (line["voice"].as_i64().unwrap_or(1), line["back"].is_array(), line["words"].is_array())).collect();
    assert_eq!(sung, [(1, false, true), (2, true, true), (1, false, true)]);
    assert_eq!(texts(&told), ["Paper boats", "Hold on (to me)", "la la"]);
    assert_eq!(times(&told), [(1000, 4000), (5000, 8000), (9000, 9900)]);
}

/// A line with its words timed, from (start, end, the bytes it takes in the line).
fn sung(value: &str, cues: &[(i64, i64, usize, usize)]) -> Value {
    let cues: Vec<Value> = cues.iter().map(|(start, end, from, to)| json!({"start": start, "end": end, "byteStart": from, "byteEnd": to, "value": "?"})).collect();
    json!({"index": 0, "start": 1000, "end": 4000, "value": value, "cue": cues})
}

fn words(line: Value) -> Vec<(i64, i64, String)> {
    let told = lyrics::read(&json!([{"synced": true, "cueLine": [line]}]));
    told["lines"][0]["words"].as_array().map_or(Vec::new(), |words| words.iter().map(|word| (word["at"].as_i64().unwrap(), word["end"].as_i64().unwrap(), word["text"].as_str().unwrap().to_string())).collect())
}

fn word(at: i64, end: i64, text: &str) -> (i64, i64, String) {
    (at, end, text.to_string())
}

#[test]
fn each_word_has_its_moment_and_a_space_ends_it() {
    // "Pa" and "per" are one word in two pieces.
    assert_eq!(words(sung("Paper boats", &[(1000, 1200, 0, 1), (1200, 1500, 2, 4), (1600, 2400, 6, 10)])), [word(1000, 1200, "Pa"), word(1200, 1500, "per "), word(1600, 2400, "boats")]);
    // The spans count bytes, not letters.
    assert_eq!(words(sung("수면 위로", &[(1000, 1500, 0, 5), (1500, 2000, 7, 12)])), [word(1000, 1500, "수면 "), word(1500, 2000, "위로")]);
    // Spans that take the space in with the word say the same.
    assert_eq!(words(sung("Hold on", &[(1000, 1500, 0, 4), (1500, 2000, 5, 6)])), [word(1000, 1500, "Hold "), word(1500, 2000, "on")]);
}

#[test]
fn words_with_no_time_of_their_own_are_not_lost() {
    // What touches a word goes with it. What stands alone is sung in the time between the two beside it.
    assert_eq!(words(sung("Oh, (hold) it now", &[(1000, 1200, 0, 1), (1500, 1800, 5, 8), (3000, 3500, 14, 16)])), [word(1000, 1200, "Oh, "), word(1500, 1800, "(hold) "), word(1800, 3000, "it "), word(3000, 3500, "now")]);
    assert_eq!(words(sung("(ooh) la la", &[(1000, 1200, 1, 3)])), [word(1000, 1200, "(ooh) "), word(1200, 4000, "la la")]);
}

#[test]
fn spans_that_do_not_fit_the_line_are_passed_over() {
    let own = |cues: Value| words(json!({"index": 0, "start": 1000, "end": 4000, "value": "Paper boats", "cue": cues}));
    // Past the line's end, through the middle of a letter, over each other, or not there: the words' own text.
    let whole = own(json!([{"start": 1000, "end": 1500, "value": "Paper", "byteStart": 0, "byteEnd": 4}, {"start": 1500, "value": "boats", "byteStart": 6, "byteEnd": 60}]));
    assert_eq!(whole, [word(1000, 1500, "Paper "), word(1500, 4000, "boats")]);
    assert_eq!(own(json!([{"start": 1000, "value": "Paper "}, {"start": 1500, "value": "boats"}])), [word(1000, 1500, "Paper "), word(1500, 4000, "boats")]);
    assert_eq!(words(sung("é la", &[(1000, 1500, 0, 0), (1500, 2000, 3, 4)])).len(), 2);
    assert_eq!(own(json!([{"start": "soon", "value": "Paper"}])), []);
    // An end before the start is the start.
    assert_eq!(own(json!([{"start": 2000, "end": 1000, "value": "Paper boats"}])), [word(2000, 2000, "Paper boats")]);
}

#[test]
fn a_backing_voice_is_beside_the_lead_and_a_shift_moves_every_word() {
    let sets = json!([{"synced": true, "offset": 200, "agents": [{"id": "a", "role": "main"}, {"id": "b", "role": "bg"}], "cueLine": [
        {"index": 0, "start": 1000, "end": 3000, "value": "Hold on", "agentId": "a", "cue": [{"start": 1000, "end": 1500, "byteStart": 0, "byteEnd": 3}, {"start": 1500, "end": 3000, "byteStart": 5, "byteEnd": 6}]},
        {"index": 0, "start": 2000, "end": 2600, "value": "ooh ooh", "agentId": "b", "cue": [{"start": 2000, "end": 2300, "byteStart": 0, "byteEnd": 2}, {"start": 2300, "end": 2600, "byteStart": 4, "byteEnd": 6}]},
        {"index": 0, "start": 2700, "end": 2900, "value": "yeah", "agentId": "b"},
    ]}]);
    assert_eq!(lyrics::read(&sets)["lines"], json!([{"at": 800, "end": 2800, "text": "Hold on",
        "words": [{"at": 800, "end": 1300, "text": "Hold "}, {"at": 1300, "end": 2800, "text": "on"}],
        "back": [{"at": 1800, "end": 2100, "text": "ooh "}, {"at": 2100, "end": 2400, "text": "ooh "}, {"at": 2500, "end": 2700, "text": "yeah"}]}]));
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

#[test]
fn the_rows_say_when_each_comes_forward_and_where_nobody_sings() {
    let line = |at: i64, end: i64, text: &str| json!({"at": at, "end": end, "text": text});
    let mut sung = line(9000, 10_000, "Hold on");
    sung["words"] = json!([{"at": 9000, "end": 9500, "text": "Hold "}, {"at": 9500, "end": 10_400, "text": "on"}]);
    sung["back"] = json!([{"at": 9800, "end": 10_200, "text": "hold "}, {"at": 10_200, "end": 11_000, "text": "on"}]);
    let mut second = line(12_000, 13_000, "Carry me");
    second["voice"] = json!(2);
    let read = json!({"timing": "lines", "lang": "en", "lines": [line(7000, 8900, "Paper boats"), sung, second, line(18_000, 19_000, "Home"), line(18_500, 18_900, "Home")]});
    let told = lyrics::shown(&read);
    let rows = told["lines"].as_array().unwrap();
    let when: Vec<_> = rows.iter().map(|row| (row["from"].as_i64().unwrap(), row["at"].as_i64().unwrap(), row["end"].as_i64().unwrap(), row["rest"] == true)).collect();
    assert_eq!(
        when,
        [
            // Nobody sings for seven seconds.
            (0, 0, 7000, true),
            // What follows a gap waits for its end, and what follows a line for the line's.
            (7000, 7000, 8900, false),
            (8900, 9000, 11_000, false),
            (11_780, 12_000, 13_000, false),
            // Here it is exactly five.
            (13_000, 13_000, 18_000, true),
            (18_000, 18_000, 19_000, false),
            // One that begins while the other is still sung comes forward when it begins.
            (18_500, 18_500, 18_900, false),
        ]
    );
    assert_eq!((rows[2]["spoken"].clone(), rows[1].get("spoken")), (json!("Hold on (hold on)"), None));
    assert_eq!((rows[3]["other"].clone(), rows[2].get("other")), (json!(true), None));
    assert_eq!((told["says"].clone(), told["lang"].clone()), (json!(""), json!("en")));
}

#[test]
fn what_there_is_to_say_of_the_words_comes_with_them() {
    let says = |read: Value| lyrics::shown(&read)["says"].as_str().unwrap().to_string();
    assert_eq!(says(json!({"timing": "none", "lang": "", "lines": []})), "Navidrome has no lyrics for this song.");
    let plain = json!({"timing": "plain", "lang": "", "lines": [{"at": null, "end": null, "text": "One"}]});
    assert_eq!(lyrics::shown(&plain)["lines"], plain["lines"]);
    assert_eq!(says(plain), "These lyrics have no times, so they do not follow the song.");
}
