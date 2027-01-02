//! The rules of smart playlists: what the editor shows of them, what Navidrome is sent, and what they find in a pretend
//! library. That Navidrome finds the same is tests/rules_real.rs.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::offline::Snapshots;
use audio_probe::rules::{self, Shelf};
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

/// Dec 24, 2026, at noon.
const NOW: i64 = 1_798_113_600;

fn names() -> HashMap<String, String> {
    HashMap::from([("pl-9".to_string(), "Workout".to_string())])
}

fn row(field: &str, way: &str, values: &[&str]) -> Value {
    json!({"field": field, "way": way, "values": values})
}

fn draft(rules: &[Value]) -> Value {
    json!({"any": false, "rules": rules, "sort": "random", "limit": "", "percent": false, "rest": {}})
}

/// One row as Navidrome is sent it.
fn sent(field: &str, way: &str, values: &[&str]) -> Result<Value, String> {
    rules::written(&draft(&[row(field, way, values)])).map(|raw| raw["all"][0].clone())
}

#[test]
fn a_row_goes_to_navidrome_and_comes_back_the_same() {
    for (field, way, values, raw, words) in [
        ("genre", "is", vec!["Rock"], json!({"is": {"genre": "Rock"}}), "Genre is Rock"),
        ("genre", "is", vec!["Rock", "Pop", "House"], json!({"any": [{"is": {"genre": "Rock"}}, {"is": {"genre": "Pop"}}, {"is": {"genre": "House"}}]}), "Genre is Rock, Pop or House"),
        ("genre", "isnot", vec!["Rock", "Pop"], json!({"all": [{"isNot": {"genre": "Rock"}}, {"isNot": {"genre": "Pop"}}]}), "Genre isn't Rock or Pop"),
        ("title", "notcontains", vec!["live"], json!({"notContains": {"title": "live"}}), "Title doesn't contain live"),
        ("title", "startswith", vec!["The"], json!({"startsWith": {"title": "The"}}), "Title starts with The"),
        ("year", "intherange", vec!["1990", "1999"], json!({"inTheRange": {"year": [1990, 1999]}}), "1990 to 1999"),
        ("year", "lt", vec!["1980"], json!({"inTheRange": {"year": [1, 1979]}}), "Before 1980"),
        ("year", "gt", vec!["2010"], json!({"gt": {"year": 2010}}), "After 2010"),
        ("bpm", "intherange", vec!["120", "150"], json!({"inTheRange": {"bpm": [120, 150]}}), "120 to 150 BPM"),
        ("duration", "lt", vec!["3"], json!({"lt": {"duration": 180}}), "Shorter than 3 min"),
        ("duration", "gt", vec!["3:30"], json!({"gt": {"duration": 210}}), "Longer than 3:30"),
        ("playcount", "is", vec!["0"], json!({"is": {"playcount": 0}}), "Never played"),
        ("playcount", "gt", vec!["10"], json!({"gt": {"playcount": 10}}), "More than 10 plays"),
        ("lastplayed", "notinthelast", vec!["6", "months"], json!({"notInTheLast": {"lastplayed": 180}}), "Not played in the last 6 months"),
        ("lastplayed", "inthelast", vec!["1", "weeks"], json!({"inTheLast": {"lastplayed": 7}}), "Played in the last week"),
        ("dateadded", "inthelast", vec!["2", "years"], json!({"inTheLast": {"dateadded": 730}}), "Added in the last 2 years"),
        ("dateadded", "after", vec!["2025-06"], json!({"after": {"dateadded": "2025-06"}}), "Added since 2025-06"),
        ("dateadded", "before", vec!["2025"], json!({"before": {"dateadded": "2025-01-01"}}), "Added before 2025"),
        ("loved", "yes", vec![], json!({"is": {"loved": true}}), "Loved"),
        ("loved", "no", vec![], json!({"is": {"loved": false}}), "Not loved"),
        ("albumloved", "yes", vec![], json!({"is": {"albumloved": true}}), "Its album is loved"),
        ("playlist", "notinplaylist", vec!["pl-9"], json!({"notInPlaylist": {"id": "pl-9"}}), "Not in Workout"),
        ("samplerate", "is", vec!["44100", "192000"], json!({"any": [{"is": {"samplerate": 44100}}, {"is": {"samplerate": 192000}}]}), "44.1 kHz or 192 kHz"),
        ("bitdepth", "isnot", vec!["16"], json!({"isNot": {"bitdepth": 16}}), "Not 16-bit"),
        ("releasetype", "is", vec!["ep"], json!({"is": {"releasetype": "ep"}}), "Release is EP"),
        ("filetype", "is", vec!["flac"], json!({"is": {"filetype": "flac"}}), "FLAC"),
    ] {
        assert_eq!(sent(field, way, &values), Ok(raw.clone()), "{field} {way}");
        let all = json!({"all": [raw], "sort": "random"});
        let back = rules::read(&all, &names());
        assert_eq!((&back["rules"][0]["field"], &back["rules"][0]["way"], &back["rules"][0]["values"]), (&json!(field), &json!(way), &json!(values)), "{field} {way}");
        assert_eq!(rules::told(&all, &names())["parts"], json!([words]), "{field} {way}");
    }
}

#[test]
fn the_ones_joey_has_are_read_as_they_are() {
    // As Navidrome holds them, Dec 24, 2026.
    let workout = json!({"all": [{"inTheRange": {"bpm": [120, 150]}}], "sort": "+random", "limit": 75});
    let back = rules::read(&workout, &names());
    assert_eq!((&back["any"], &back["sort"], &back["limit"], &back["percent"]), (&json!(false), &json!("random"), &json!("75"), &json!(false)));
    assert_eq!(rules::told(&workout, &names()), json!({"any": false, "parts": ["120 to 150 BPM"], "order": "Shuffled, at most 75 songs"}));
    assert_eq!(rules::written(&back), Ok(json!({"all": [{"inTheRange": {"bpm": [120, 150]}}], "sort": "random", "limit": 75})));

    let vaporwave = json!({"any": [{"contains": {"genre": "Dream Pop"}}, {"contains": {"genre": "Vaporwave"}}, {"contains": {"genre": "Chillwave"}}], "sort": "+random", "limitPercent": 100});
    let back = rules::read(&vaporwave, &names());
    assert_eq!((back["rules"].as_array().unwrap().len(), &back["any"], &back["limit"]), (3, &json!(true), &json!("")));
    assert_eq!(rules::written(&back).unwrap()["any"], vaporwave["any"]);

    let hires = json!({"all": [{"is": {"samplerate": 192000}}, {"is": {"bitdepth": 24}}], "sort": "+album", "limit": 2000});
    assert_eq!(rules::told(&hires, &names()), json!({"any": false, "parts": ["192 kHz", "24-bit"], "order": "By album, at most 2000 songs"}));
}

#[test]
fn what_the_editor_has_no_row_for_is_kept() {
    let made = json!({"all": [
        {"is": {"rating": 5}},
        {"any": [{"is": {"genre": "Rock"}}, {"gt": {"year": 2000}}]},
        {"is": {"loved": true}, "contains": {"title": "a"}},
        {"gt": {"duration": 180.5}}
    ], "sort": "rating, -year", "order": "desc", "limitPercent": 10, "refreshDelay": "1h", "offset": 5});
    let back = rules::read(&made, &names());
    let rows = back["rules"].as_array().unwrap();
    assert_eq!(rows.len(), 5, "two in one pair of brackets are two rules");
    assert_eq!(rows.iter().filter(|row| row.get("kept").is_some()).count(), 3);
    assert_eq!((&rows[0]["words"], &rows[1]["words"]), (&json!("rating is 5"), &json!("Genre is Rock, or After 2000")));
    assert_eq!((&back["sort"], &back["limit"], &back["percent"]), (&json!("-rating,year"), &json!("10"), &json!(true)));
    let raw = rules::written(&back).unwrap();
    assert_eq!((&raw["all"][0], &raw["all"][1], &raw["all"][4]), (&made["all"][0], &made["all"][1], &made["all"][3]));
    assert_eq!((&raw["sort"], &raw["limitPercent"], &raw["refreshDelay"], &raw["offset"]), (&json!("-rating,year"), &json!(10), &json!("1h"), &json!(5)));
    assert_eq!(rules::told(&made, &names())["order"], "By rating, year, 10 % of them");
}

#[test]
fn what_is_not_finished_or_wrong_is_said() {
    assert_eq!(rules::written(&draft(&[])).unwrap_err(), "Add a rule first.");
    assert_eq!(sent("genre", "is", &[]).unwrap_err(), "Rule 1 isn't finished. Fill it in or take it out.");
    assert_eq!(sent("genre", "is", &["  "]).unwrap_err(), "Rule 1 isn't finished. Fill it in or take it out.");
    assert_eq!(sent("year", "intherange", &["1990"]).unwrap_err(), "Rule 1 isn't finished. Fill it in or take it out.");
    assert_eq!(sent("year", "is", &["nineties"]).unwrap_err(), "Rule 1: That isn't a number it can go by.");
    assert_eq!(sent("duration", "gt", &["3:75"]).unwrap_err(), "Rule 1: Write the length in minutes, like 3 or 3:30.");
    for day in ["June", "2025-02-31"] {
        assert_eq!(sent("dateadded", "after", &[day]).unwrap_err(), "Rule 1: Write the day like 2025-06-24, or only 2025-06 or 2025.");
    }
    assert_eq!(sent("lastplayed", "inthelast", &["0", "days"]).unwrap_err(), "Rule 1: Make that 1 or more.");
    assert_eq!(sent("rating", "is", &["5"]).unwrap_err(), "Rule 1: There is no such rule.");
    let mut wrong = draft(&[row("loved", "yes", &[])]);
    wrong["limit"] = json!("many");
    assert_eq!(rules::written(&wrong).unwrap_err(), "Write how many songs there may be as a number, or leave it empty.");
    // Written the other way round, twice, or with a comma.
    assert_eq!(sent("year", "intherange", &["1999", "1990"]).unwrap(), json!({"inTheRange": {"year": [1990, 1999]}}));
    assert_eq!(sent("genre", "is", &["Rock", " Rock "]).unwrap(), json!({"is": {"genre": "Rock"}}));
    assert_eq!(sent("duration", "gt", &["2,5"]).unwrap(), json!({"gt": {"duration": 150}}));
}

#[test]
fn everything_offered_can_be_sent() {
    for group in rules::offered()["groups"].as_array().unwrap() {
        for field in group["fields"].as_array().unwrap() {
            for way in field["ways"].as_array().unwrap() {
                let values: &[&str] = match way["takes"].as_str().unwrap() {
                    "some" => &["24"],
                    "one" => &["5"],
                    "two" => &["5", "6"],
                    "ago" => &["3", "months"],
                    "day" => &["2025-06-24"],
                    _ => &[],
                };
                let (field, way) = (field["id"].as_str().unwrap(), way["id"].as_str().unwrap());
                let raw = sent(field, way, values).unwrap_or_else(|why| panic!("{field} {way}: {why}"));
                let back = rules::read(&json!({"all": [raw]}), &names());
                assert_eq!(back["rules"][0]["way"], way, "{field}");
            }
        }
    }
}

/// A pretend Navidrome with four songs and a smart playlist, "pl-1".
fn library(calls_fail: bool) -> (FakeNavidrome, Server, Arc<Mutex<Value>>) {
    let song = |id: &str, title: &str, artist: &str, genres: &[&str], more: Value| {
        let mut song = json!({
            "id": id, "title": title, "artist": artist, "artistId": format!("ar-{artist}"), "album": "One", "albumId": "al-1", "duration": 200.4, "suffix": "flac", "sampleRate": 44100, "bitDepth": 16, "year": 0,
            "tags": {"genre": genres}, "participants": {"artist": [{"name": artist}]}, "createdAt": "2026-12-20T10:00:00Z", "missing": false,
        });
        song.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        song
    };
    let songs = json!([
        song("so-1", "Alpha", "Björk", &["Rock", "Pop"], json!({"year": 1994, "bpm": 120, "playCount": 3, "playDate": "2026-12-23T10:00:00Z", "starred": true, "starredAt": "2026-12-23T10:00:00Z"})),
        song("so-2", "Bravo", "Blur", &["Rock"], json!({"year": 1997, "playCount": 9, "playDate": "2025-01-01T10:00:00Z"})),
        song("so-3", "Charlie", "Blur", &["Indie Rock"], json!({"bpm": 90, "sampleRate": 96000, "bitDepth": 24, "createdAt": "2024-02-01T10:00:00Z"})),
        song("so-4", "delta", "beabadoobee", &[], json!({"year": 2021, "duration": 90.0, "suffix": "mp3", "bitDepth": 0})),
    ]);
    let rules = Arc::new(Mutex::new(json!({"all": [{"is": {"genre": "Rock"}}], "sort": "title"})));
    let kept = rules.clone();
    let navidrome = FakeNavidrome::start(move |call| {
        let method = call.request_line.split(' ').next().unwrap();
        match (method, call.path.as_str()) {
            ("POST", "/auth/login") => Reply::json(r#"{"token":"t"}"#),
            _ if calls_fail => Reply::page(500, "text/plain", b"no"),
            ("GET", "/api/song") => {
                let mut reply = Reply::json(&songs.to_string());
                reply.more.push(("X-Total-Count", "4".to_string()));
                reply
            }
            ("GET", "/rest/getStarred2") => Reply::ok(r#""starred2":{"album":[{"id":"al-1","name":"One"}],"artist":[{"id":"ar-Blur","name":"Blur"}]}"#),
            ("GET", "/rest/getPlaylists") => Reply::ok(r#""playlists":{"playlist":[{"id":"pl-1","name":"Rock","songCount":2,"readonly":true},{"id":"pl-9","name":"Workout","songCount":1}]}"#),
            ("GET", "/api/playlist/pl-1") if kept.lock().unwrap().is_null() => Reply::page(500, "text/plain", b"no"),
            ("GET", "/api/playlist/pl-1") => Reply::json(&json!({"id": "pl-1", "name": "Rock", "rules": *kept.lock().unwrap(), "path": "", "sync": false}).to_string()),
            ("GET", "/api/playlist/pl-9") => Reply::json(r#"{"id":"pl-9","name":"Workout","rules":null}"#),
            ("GET", "/api/playlist/pl-9/tracks") => Reply::json(r#"[{"id":"1","mediaFileId":"so-3","title":"Charlie"}]"#),
            ("GET", "/api/playlist/pl-1/tracks") => Reply::json("[]"),
            ("POST", "/api/playlist") => Reply::json(r#"{"id":"pl-new"}"#),
            ("GET", "/api/playlist/pl-new/tracks") => Reply::json("[]"),
            ("PUT", "/api/playlist/pl-1") => {
                *kept.lock().unwrap() = serde_json::from_slice::<Value>(&call.body).unwrap()["rules"].clone();
                Reply::json("{}")
            }
            _ => Reply::page(404, "text/plain", b"data not found\n"),
        }
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    (navidrome, server, rules)
}

#[test]
fn rules_are_tried_on_the_library() {
    let (navidrome, server, _) = library(false);
    let shelf = Shelf::default();
    let titles = |rules: &[Value]| {
        let mut draft = draft(rules);
        draft["sort"] = json!("title");
        let told = rules::tried(&server, &shelf, &draft, NOW).unwrap();
        told["songs"].as_array().unwrap().iter().map(|song| song["title"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(titles(&[row("genre", "is", &["Rock"])]), "Alpha Bravo");
    assert_eq!(titles(&[row("genre", "contains", &["rock"])]), "Alpha Bravo Charlie");
    assert_eq!(titles(&[row("genre", "isnot", &["Rock"])]), "Charlie delta");
    assert_eq!(titles(&[row("year", "lt", &["1996"])]), "Alpha", "a song without a year is from before nothing");
    assert_eq!(titles(&[row("bpm", "lt", &["100"])]), "Charlie");
    assert_eq!(titles(&[row("lastplayed", "notinthelast", &["6", "months"])]), "Bravo Charlie delta", "one that was never played wasn't played lately either");
    assert_eq!(titles(&[row("dateadded", "before", &["2025"])]), "Charlie");
    assert_eq!(titles(&[row("artistloved", "yes", &[]), row("playcount", "is", &["0"])]), "Charlie");
    assert_eq!(titles(&[row("playlist", "notinplaylist", &["pl-9"]), row("loved", "no", &[])]), "Bravo delta");
    assert_eq!(titles(&[row("bitdepth", "isnot", &["16"])]), "Charlie", "a file that has no depth isn't told apart by it");
    // Rules made elsewhere may have a date in other ways. Navidrome takes each for the moment it stands for: a year is its first.
    let dated = |way: &str, field: &str, when: Value| titles(&[json!({"kept": {way: {field: when}}})]);
    for year in ["2026", "2026-01", "2026-01-01", "2026-01-01 00:00:00", "2026-01-01T00:00:00", "2026-01-01T00:00:00Z", "2025-12-31T19:00:00-05:00", "2025-12-31 19:00:00-05:00"] {
        assert_eq!((dated("after", "lastplayed", json!(year)), dated("before", "lastplayed", json!(year))), ("Alpha".to_string(), "Bravo".to_string()), "{year}: one that was never played is neither");
    }
    for (when, after) in [("2026-12-20", "Alpha Bravo delta"), ("2026-12-20T09:59:59Z", "Alpha Bravo delta"), ("2026-12-20T05:00:00-05:00", ""), ("2026-12-20 12:00:00+05:00", "Alpha Bravo delta"), ("2026-12-21", ""), ("1960", "Alpha Bravo Charlie delta")] {
        assert_eq!(dated("after", "dateadded", json!(when)), after, "{when}");
    }
    // A number that is not written as a text is less than any date there.
    assert_eq!((dated("gt", "lastplayed", json!(2026)), dated("lt", "lastplayed", json!(2026))), ("Alpha Bravo".to_string(), String::new()));
    // What is asked of a text is meant letter by letter.
    assert_eq!((titles(&[row("title", "contains", &["l_h"])]), titles(&[row("title", "startswith", &["%"])]), titles(&[row("title", "endswith", &["TA"])])), (String::new(), String::new(), "delta".to_string()));
    for when in ["June", "2026-13", "2026-02-31", ""] {
        let told = rules::tried(&server, &shelf, &draft(&[json!({"kept": {"after": {"lastplayed": when}}})]), NOW).unwrap();
        assert_eq!((&told["count"], told["why"].as_str().unwrap().is_empty()), (&Value::Null, false), "{when}: Navidrome has no such date");
    }
    // Rows that are not finished don't count, and are named.
    let told = rules::tried(&server, &shelf, &draft(&[row("genre", "is", &[]), row("loved", "yes", &[]), row("year", "is", &["x"])]), NOW).unwrap();
    assert_eq!((&told["count"], &told["seconds"], &told["open"], &told["wrong"][0]["at"]), (&json!(1), &json!(200), &json!([0]), &json!(2)));
    assert_eq!(rules::tried(&server, &shelf, &draft(&[]), NOW).unwrap()["count"], Value::Null);
    // What it could be called, with the words the page has for a playlist.
    let told = rules::tried(&server, &shelf, &draft(&[row("loved", "yes", &[]), json!({"field": "playlist", "way": "inplaylist", "values": ["pl-9"], "words": ["Workout"]})]), NOW).unwrap();
    assert_eq!(told["name"], "Loved, In Workout");
    let told = rules::tried(&server, &shelf, &draft(&[json!({"kept": {"is": {"rating": 5}}})]), NOW).unwrap();
    assert_eq!((&told["count"], told["why"].as_str().unwrap().is_empty()), (&Value::Null, false));
    let mut few = draft(&[row("title", "contains", &["a"])]);
    (few["sort"], few["limit"]) = (json!("-playcount"), json!("1"));
    let told = rules::tried(&server, &shelf, &few, NOW).unwrap();
    assert_eq!((&told["count"], &told["songs"][0]["title"]), (&json!(1), &json!("Bravo")));
    // The library was read once for all of this.
    assert_eq!(navidrome.calls().iter().filter(|call| call.path == "/api/song").count(), 1);
    shelf.forget();
    titles(&[row("loved", "yes", &[])]);
    assert_eq!(navidrome.calls().iter().filter(|call| call.path == "/api/song").count(), 2);
}

#[test]
fn what_there_is_is_offered() {
    let (_navidrome, server, _) = library(false);
    let shelf = Shelf::default();
    let words = |about: &str, typed: &str| {
        let all = rules::offers(&server, &shelf, about, typed, Some("pl-1")).unwrap();
        all.as_array().unwrap().iter().map(|one| format!("{} {}", one["words"].as_str().unwrap(), one["count"])).collect::<Vec<_>>().join(", ")
    };
    assert_eq!(words("genre", ""), "Rock 2, Indie Rock 1, Pop 1");
    assert_eq!(words("genre", "ro"), "Rock 2, Indie Rock 1", "the ones that begin with it first");
    assert_eq!(words("artist", "bjork"), "Björk 1");
    assert_eq!(words("samplerate", ""), "44.1 kHz 3, 96 kHz 1");
    assert_eq!(words("bitdepth", ""), "16-bit 2, 24-bit 1");
    assert_eq!(words("playlist", ""), "Workout 1", "not the one whose rules these are");
    assert!(rules::offers(&server, &shelf, "year", "", None).is_err());
}

#[test]
fn it_is_saved_only_over_what_was_opened() {
    let (navidrome, server, rules) = library(false);
    let opened = rules::open(&server, Some("pl-1")).unwrap();
    assert_eq!((&opened["name"], &opened["draft"]["rules"][0]["words"]), (&json!("Rock"), &json!(["Rock"])));
    let mut draft = opened["draft"].clone();
    draft["limit"] = json!("50");
    assert_eq!(rules::save(&server, Some("pl-1"), " My  rock ", &draft, &opened["was"]).unwrap(), json!({"id": "pl-1", "name": "My rock"}));
    assert_eq!(*rules.lock().unwrap(), json!({"all": [{"is": {"genre": "Rock"}}], "sort": "title", "limit": 50}));
    let puts = || navidrome.calls().iter().filter(|call| call.request_line.starts_with("PUT")).count();
    assert_eq!(puts(), 1);
    assert!(rules::save(&server, Some("pl-1"), "My rock", &draft, &opened["was"]).unwrap_err().contains("changed from somewhere else"));
    assert_eq!(puts(), 1);
    assert_eq!(rules::save(&server, None, "", &draft, &Value::Null).unwrap_err(), "Give it a name first.");
    assert_eq!(rules::save(&server, None, "New", &draft, &Value::Null).unwrap()["id"], "pl-new");
    assert!(rules::open(&server, Some("pl-9")).unwrap_err().contains("ordinary"));
    assert_eq!(rules::open(&server, Some("pl-0")).unwrap_err(), "That playlist isn't there any more.");
    let (_navidrome, broken, _) = library(true);
    assert!(rules::tried(&broken, &Shelf::default(), &draft, NOW).is_err());
}

#[test]
fn a_playlists_page_has_its_rules_in_words() {
    let (_navidrome, server, rules) = library(false);
    let page = audio_probe::playlists::one(&server, &Snapshots::default(), "pl-1").unwrap();
    assert_eq!(page["rules"], json!({"any": false, "parts": ["Genre is Rock"], "order": "By title"}));
    assert_eq!(page["counted"], "0 songs", "what is in it now, not what the list said before it was filled");
    assert_eq!(audio_probe::playlists::one(&server, &Snapshots::default(), "pl-9").unwrap()["rules"], Value::Null);
    // One whose rules could not be read is not one without rules.
    *rules.lock().unwrap() = Value::Null;
    let page = audio_probe::playlists::one(&server, &Snapshots::default(), "pl-1").unwrap();
    assert_eq!((&page["rules"], &page["rules_why"]), (&Value::Null, &json!("Its rules could not be read just now. Navidrome's address answered with HTTP 500.")));
}

/// The library is read in the background when the editor opens. Who opens it once more right away does not wait for that.
#[test]
fn the_editor_does_not_wait_for_a_library_that_is_being_read() {
    let navidrome = FakeNavidrome::start_with_open_lines(|call| match call.path.as_str() {
        "/auth/login" => Reply::json(r#"{"token":"t"}"#),
        "/api/song" => {
            thread::sleep(Duration::from_millis(700));
            Reply::json(r#"[{"id":"so-1","title":"Alpha","duration":60}]"#)
        }
        _ => Reply::ok(r#""starred2":{}"#),
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let shelf = Shelf::default();
    thread::scope(|all| {
        all.spawn(|| shelf.warm(&server));
        thread::sleep(Duration::from_millis(200));
        let began = Instant::now();
        shelf.forget();
        assert!(began.elapsed() < Duration::from_millis(200), "{:?}", began.elapsed());
        // The one that is on its way is new enough: a rule is tried on it.
        assert_eq!(rules::tried(&server, &shelf, &draft(&[row("title", "contains", &["alp"])]), NOW).unwrap()["count"], 1);
    });
    assert_eq!(navidrome.calls().iter().filter(|call| call.path == "/api/song").count(), 1);
    // Opened later, it is read anew.
    shelf.forget();
    shelf.warm(&server);
    assert_eq!(navidrome.calls().iter().filter(|call| call.path == "/api/song").count(), 2);
}
