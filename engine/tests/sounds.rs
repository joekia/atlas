//! How a song's words sound, under the lines that are in another script.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use audio_probe::lyrics;
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

/// A line timed by the word, as Navidrome has it: its pieces make up the line, a space between them where one ends with it.
fn sung(index: usize, start: i64, pieces: &[(&str, i64)]) -> Value {
    let (mut value, mut at, mut cues) = (String::new(), start, Vec::new());
    for (text, long) in pieces {
        let from = value.len();
        value.push_str(text);
        cues.push(json!({"start": at, "end": at + long, "byteStart": from, "byteEnd": from + text.trim_end().len() - 1, "value": text.trim_end()}));
        at += long;
    }
    json!({"index": index, "start": start, "end": at, "value": value.trim_end(), "cue": cues})
}

/// A set of lines, timed by the word.
fn set(kind: &str, lang: &str, lines: &[Value]) -> Value {
    let plain: Vec<Value> = lines.iter().map(|line| json!({"start": line["start"], "value": line["value"]})).collect();
    json!({"kind": kind, "lang": lang, "synced": true, "line": plain, "cueLine": lines})
}

fn sounds(told: &Value) -> Vec<Option<&str>> {
    told["lines"].as_array().unwrap().iter().map(|line| line["sound"].as_str()).collect()
}

fn pieces(line: &Value) -> Vec<(i64, i64, &str)> {
    line["sounds"].as_array().map_or(Vec::new(), |pieces| pieces.iter().map(|piece| (piece["at"].as_i64().unwrap(), piece["end"].as_i64().unwrap(), piece["text"].as_str().unwrap())).collect())
}

#[test]
fn what_navidrome_has_is_put_under_its_line_word_by_word() {
    let words = [sung(0, 1000, &[("我", 200), ("喜欢", 800), ("海", 400)]), sung(1, 4000, &[("Oh ", 300), ("yeah", 300)])];
    let sound = [sung(0, 1000, &[("wo ", 200), ("xi huan ", 800), ("hai", 400)]), sung(1, 4000, &[("Oh ", 300), ("yeah", 300)])];
    let told = lyrics::shown(&lyrics::read(&json!([set("main", "xxx", &words), set("pronunciation", "zh-latn-pinyin", &sound)])));
    // A line in our letters gets none.
    assert_eq!((sounds(&told), told["sound"].clone()), (vec![Some("wo xi huan hai"), None], json!(true)));
    // Two words in one piece share its time, the longer one having more of it.
    assert_eq!(pieces(&told["lines"][0]), [(1000, 1200, "wo "), (1200, 1466, "xi "), (1466, 2000, "huan "), (2000, 2400, "hai")]);
    assert_eq!(told["lines"][0]["text"], "我喜欢海");
}

#[test]
fn it_goes_by_the_moment_a_line_starts_and_moves_with_the_words() {
    let main = json!({"kind": "main", "synced": true, "offset": 200, "line": [{"start": 1000, "value": "海"}, {"start": 3000, "value": "山"}, {"start": 5000, "value": "空"}]});
    let other = json!({"kind": "pronunciation", "lang": "ja-latn", "synced": true, "line": [{"start": 3020, "value": "yama"}, {"start": 5300, "value": "sora"}, {"start": 1000, "value": "umi"}]});
    let told = lyrics::read(&json!([main, other]));
    // The last one is too far off to be the same line.
    assert_eq!(sounds(&told), [Some("umi"), Some("yama"), None]);
    // Lines that light up as a whole have no pieces.
    assert!(told["lines"].as_array().unwrap().iter().all(|line| line.get("sounds").is_none()));
}

#[test]
fn lines_without_times_belong_together_by_their_place() {
    let main = json!({"kind": "main", "synced": false, "line": [{"value": "海"}, {"value": ""}, {"value": "山"}]});
    let with = |lines: Value| sounds(&lyrics::read(&json!([main, {"kind": "pronunciation", "lang": "ja-latn", "synced": false, "line": lines}]))).iter().map(|one| one.map(str::to_string)).collect::<Vec<_>>();
    assert_eq!(with(json!([{"value": "umi"}, {"value": "yama"}])), [Some("umi".to_string()), Some("yama".to_string())]);
    // One is missing, and nobody knows which.
    assert_eq!(with(json!([{"value": "yama"}])), [None, None]);
}

#[test]
fn kana_over_kanji_and_a_translation_are_no_sound() {
    let main = json!({"kind": "main", "synced": true, "line": [{"start": 1000, "value": "海へ"}]});
    let set = |kind: &str, value: &str| json!({"kind": kind, "synced": true, "line": [{"start": 1000, "value": value}]});
    assert_eq!(sounds(&lyrics::read(&json!([main, set("pronunciation", "うみへ"), set("translation", "To the sea")]))), [None]);
    // The one in our letters is taken, whichever comes first.
    assert_eq!(sounds(&lyrics::read(&json!([main, set("pronunciation", "うみへ"), set("pronunciation", "umi e")]))), [Some("umi e")]);
}

fn with_atlas(sets: Value, status: u16, answer: Value) -> (Value, FakeNavidrome) {
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getLyricsBySongId" => Reply::ok(&format!(r#""lyricsList":{{"structuredLyrics":{sets}}}"#)),
        "/atlas/api/readings" => Reply::page(status, "application/json", answer.to_string().as_bytes()),
        _ => Reply::refused(70, "not found"),
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    (lyrics::page(&server, "s-1").unwrap(), navidrome)
}

fn asked(navidrome: &FakeNavidrome) -> Vec<Value> {
    navidrome.calls().iter().filter(|call| call.path == "/atlas/api/readings").map(|call| {
        assert!(call.request_line.starts_with("POST ") && call.raw_query.is_empty(), "the words are in no address");
        serde_json::from_slice(&call.body).unwrap()
    }).collect()
}

#[test]
fn atlas_reads_what_navidrome_does_not_have_and_each_piece_is_lit_with_its_letters() {
    // "ne" and "bo" are pieces of one word, and "shi" stands for a sign and the kana after it.
    let words = [sung(0, 1000, &[("не", 200), ("бо ", 300), ("да", 500)]), sung(1, 3000, &[("Hello", 400)]), sung(2, 5000, &[("君が", 600), ("好", 200), ("き。", 400)])];
    let (told, navidrome) = with_atlas(json!([set("main", "en", &words)]), 200, json!({"of": "ja", "lines": [[[0, 4, "nebo"], [5, 7, "da"]], null, [[0, 1, "kimi"], [1, 2, "ga"], [2, 5, "suki."]]]}));
    assert_eq!(asked(&navidrome), [json!({"lines": ["небо да", "Hello", "君が好き。"]})]);
    assert_eq!(sounds(&told), [Some("nebo da"), None, Some("kimi ga suki.")]);
    assert_eq!(pieces(&told["lines"][0]), [(1000, 1500, "nebo "), (1500, 2000, "da")]);
    assert_eq!(pieces(&told["lines"][2]), [(5000, 5300, "kimi "), (5300, 5600, "ga "), (5600, 6200, "suki.")]);
    assert!(told.get("no_sound").is_none());
}

#[test]
fn atlas_is_asked_only_when_a_line_is_without() {
    let nothing = json!({"lines": []});
    let (_, navidrome) = with_atlas(json!([set("main", "en", &[sung(0, 1000, &[("Paper", 200)])])]), 200, nothing.clone());
    assert!(asked(&navidrome).is_empty(), "a song in our letters");
    let both = json!([set("main", "ja", &[sung(0, 1000, &[("海", 200)])]), set("pronunciation", "ja-latn", &[sung(0, 1000, &[("umi", 200)])])]);
    let (told, navidrome) = with_atlas(both, 200, nothing);
    assert!(asked(&navidrome).is_empty(), "Navidrome has all of it");
    assert_eq!(sounds(&told), [Some("umi")]);
    // Where Navidrome has some of it, that stays, and Atlas gives the rest.
    let some = json!([{"synced": true, "line": [{"start": 1000, "value": "海"}, {"start": 3000, "value": "山"}]}, {"kind": "pronunciation", "synced": true, "line": [{"start": 1000, "value": "umi"}]}]);
    let (told, _) = with_atlas(some, 200, json!({"lines": [[[0, 1, "kai"]], [[0, 1, "yama"]]]}));
    assert_eq!(sounds(&told), [Some("umi"), Some("yama")]);
}

#[test]
fn without_atlas_the_words_are_there_all_the_same() {
    let main = json!([{"synced": true, "line": [{"start": 1000, "value": "海"}]}]);
    let (told, _) = with_atlas(main.clone(), 503, json!({"error": "Atlas can't read its dictionaries right now."}));
    assert_eq!((sounds(&told), told["lines"][0]["text"].as_str()), (vec![None], Some("海")));
    assert_eq!(told["no_sound"], "Atlas says: Atlas can't read its dictionaries right now.");
    assert!(lyrics::shown(&told).get("sound").is_none());
    // An answer that is about other lines than these, or makes no sense, is none.
    for odd in [json!({"lines": [null, null]}), json!({"lines": [[[0, 9, "umi"]], null]}), json!([1]), json!({"lines": "umi"}), json!({"lines": [[["a", 1]]]})] {
        assert_eq!(sounds(&with_atlas(main.clone(), 200, odd).0), [None]);
    }
    // A piece that says it belongs to letters that are not there is still read, but has no moment of its own.
    let (told, _) = with_atlas(json!([set("main", "ja", &[sung(0, 1000, &[("海", 200)])])]), 200, json!({"lines": [[[0, 9, "umi"]]]}));
    assert_eq!((sounds(&told), told["lines"][0].get("sounds")), (vec![Some("umi")], None));
}
