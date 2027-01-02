//! The notifications: what there is a note for, what is in the list, and for how long. Against made-up answers of Doctor, Atlas and
//! Navidrome, and once against pretend ones.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]
#![recursion_limit = "256"]

mod common;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use audio_probe::credits::Credits;
use audio_probe::fixes::Fixes;
use audio_probe::inbox::Inbox;
use audio_probe::notices::{Asked, Heard, Left, List, Notices, Update};
use audio_probe::subsonic::Server;
use audio_probe::wishes::Now;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

/// Thursday, December 24, 2026, 12:30 in New York.
const NOW: Now = Now { time: 1_798_133_400, ahead: -300 };
const HOUR: i64 = 3_600;
const DAY: i64 = 86_400;

/// A folder of this test's own, gone when it ends.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn later(seconds: i64) -> Now {
    Now { time: NOW.time + seconds, ..NOW }
}

fn import(id: &str, at: i64, title: &str, more: Value) -> Value {
    let mut one = json!({"id": id, "at": at as f64 + 0.5, "name": "A folder", "albums": [{"albumartist": "Tame Impala", "album": title, "year": 2020, "tracks": 12}], "replaced": null, "dup": "skip", "undoable": true});
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

/// Navidrome has an album of each of these names.
fn albums(titles: &[&str]) -> Value {
    titles.iter().map(|title| json!({"id": format!("al-{title}"), "name": title, "artist": "Tame Impala", "year": 2020})).collect()
}

fn came(imports: Vec<Value>, here: &[&str]) -> Heard {
    Heard { past: Some((json!({"imports": imports}), albums(here))), ..Heard::default() }
}

fn folder(key: &str, state: &str) -> Value {
    json!({"key": key, "name": key, "state": state, "job": null, "single": ""})
}

fn waits(keys: &[&str]) -> Heard {
    Heard { inbox: Some((json!({"items": keys.iter().map(|key| folder(key, "ready")).collect::<Vec<_>>()}), json!([]))), ..Heard::default() }
}

fn release(n: u32, title: &str, artist: &str, date: &str, kind: &str) -> Value {
    json!({"mbid": format!("{n:08x}-1111-4111-8111-{n:012x}"), "title": title, "artist": artist, "arids": ["mb-1"], "date": date, "type": kind, "secondary": [], "owned": null, "wanted": null, "song": false})
}

fn out(groups: Vec<Value>) -> Heard {
    Heard { wishes: Some(json!({"mine": {"mb-1": "ar-1"}, "releases": {"ts": NOW.time, "groups": groups}, "wants": {"items": []}})), ..Heard::default() }
}

/// A list that has heard each source before, with nothing in it.
fn new_list() -> List {
    let mut list = List::default();
    let nothing = Heard { fixes: Some(0), inbox: waits(&[]).inbox, past: came(vec![], &[]).past, wishes: out(vec![]).wishes, jobs: None };
    list.hear(&nothing, NOW);
    assert_eq!(list.told(&Asked::default(), NOW), json!({"new": 0, "waits": [], "days": [], "notes": []}));
    list
}

fn told(list: &mut List, now: Now) -> Value {
    list.told(&Asked::default(), now)
}

/// The list in short: "Today: The Slow Rush came in (now)".
fn lines(told: &Value) -> Vec<String> {
    let days = told["days"].as_array().unwrap().iter();
    days.flat_map(|day| day["rows"].as_array().unwrap().iter().map(move |row| format!("{}: {} ({}{})", day["name"].as_str().unwrap(), row["title"].as_str().unwrap(), row["when"].as_str().unwrap(), if row["new"] == true { ", new" } else { "" }))).collect()
}

fn notes(told: &Value) -> Vec<String> {
    told["notes"].as_array().unwrap().iter().map(|note| format!("{}: {} / {}", note["label"].as_str().unwrap(), note["title"].as_str().unwrap(), note["more"].as_str().unwrap())).collect()
}

#[test]
fn an_album_that_came_in_has_a_note_and_a_row() {
    let mut list = new_list();
    let left = list.hear(&came(vec![import("h-1", NOW.time - 20, "The Slow Rush", json!({}))], &["The Slow Rush"]), NOW);
    assert_eq!(left, Left { held: false, bare: vec![("in/h-1".into(), "al-The Slow Rush".into())] }, "its format is not known yet");
    let all = told(&mut list, NOW);
    assert_eq!(
        all["notes"],
        json!([{"ids": ["in/h-1"], "kind": "arrived", "label": "Inbox · Just came in", "title": "The Slow Rush", "more": "Tame Impala · 12 songs", "covers": ["al-The Slow Rush"], "album": "al-The Slow Rush", "sleeve": null, "wants": null}])
    );
    assert_eq!(all["new"], 1);
    assert_eq!(all["days"], json!([{"name": "Today", "rows": [{"ids": ["in/h-1"], "kind": "arrived", "title": "The Slow Rush came in", "more": "Tame Impala · 12 songs", "when": "now", "new": true, "album": "al-The Slow Rush", "sleeve": null}]}]));
    // One note each. It stays new until it was seen.
    assert_eq!((told(&mut list, NOW)["notes"].clone(), told(&mut list, NOW)["new"].clone()), (json!([]), json!(1)));
    list.seen(&["in/h-1".to_string()]);
    assert_eq!(lines(&told(&mut list, later(150))), ["Today: The Slow Rush came in (2 min)"]);
}

#[test]
fn what_was_there_before_is_old() {
    let mut list = List::default();
    let imports = vec![import("h-1", NOW.time - 20, "Currents", json!({})), import("h-2", NOW.time - 40 * DAY, "Lonerism", json!({})), import("h-3", NOW.time - 3 * DAY, "Innerspeaker", json!({}))];
    let all = Heard { fixes: Some(4), inbox: waits(&["a", "b"]).inbox, past: came(imports, &["Currents"]).past, wishes: out(vec![release(1, "Deadbeat", "Tame Impala", "2026-12-20", "album")]).wishes, jobs: None };
    assert_eq!(list.hear(&all, NOW), Left::default(), "nobody asks how good the old ones are");
    let told = told(&mut list, NOW);
    assert_eq!((told["new"].clone(), told["notes"].clone()), (json!(0), json!([])));
    assert_eq!(
        lines(&told),
        ["Today: 2 albums wait to be imported (now)", "Today: 4 fixes are suggested (now)", "Today: Currents came in (now)", "The last 7 days: Innerspeaker came in (Mon)", "The last 7 days: New from Tame Impala (Sun)"]
    );
}

#[test]
fn what_comes_in_together_is_one_note() {
    let mut list = new_list();
    let three = |at: i64| vec![import("h-1", at, "Currents", json!({})), import("h-2", at + 5, "Lonerism", json!({})), import("h-3", at + 9, "Innerspeaker", json!({}))];
    // Doctor has more to do: nothing is said yet. Nor is it while Navidrome has not read them in.
    let mut heard = came(three(NOW.time - 30), &["Currents", "Lonerism", "Innerspeaker"]);
    heard.inbox = Some((json!({"items": [], "running": null, "queued": [{"id": "j-4"}]}), json!([])));
    assert!(list.hear(&heard, NOW).held);
    assert!(list.hear(&came(three(NOW.time - 30), &[]), NOW).held);
    assert_eq!(told(&mut list, NOW)["notes"], json!([]));
    // One of them alone would be a note of its own.
    assert!(list.hear(&came(three(NOW.time - 30), &["Lonerism"]), NOW).held);
    assert_eq!(told(&mut list, NOW)["notes"], json!([]));
    assert!(!list.hear(&came(three(NOW.time - 30), &["Currents", "Lonerism", "Innerspeaker"]), NOW).held);
    let all = told(&mut list, NOW);
    assert_eq!(notes(&all), ["Inbox · Just came in: 3 albums came in / Innerspeaker, Lonerism, Currents"]);
    assert_eq!((all["notes"][0]["covers"].clone(), all["notes"][0]["album"].clone()), (json!(["al-Innerspeaker", "al-Lonerism", "al-Currents"]), Value::Null));
    assert_eq!(lines(&all).len(), 3, "up to three have a row each");

    // A fourth, while that note still stands: one note for the four, and one row.
    let mut four = three(NOW.time - 30);
    four.push(import("h-4", NOW.time + 20, "The Slow Rush", json!({})));
    list.hear(&came(four, &["Currents", "Lonerism", "Innerspeaker", "The Slow Rush"]), later(30));
    let asked = Asked { open: vec!["in/h-1".into(), "in/h-2".into(), "in/h-3".into()], ..Asked::default() };
    let all = list.told(&asked, later(30));
    assert_eq!(notes(&all), ["Inbox · Just came in: 4 albums came in / The Slow Rush, Innerspeaker, Lonerism, Currents"]);
    assert_eq!((lines(&all), all["new"].clone()), (vec!["Today: 4 albums came in (now, new)".to_string()], json!(1)));
    // What stands open and has no company gets no note anew.
    assert_eq!(list.told(&asked, later(31))["notes"], json!([]));
}

#[test]
fn an_import_waits_for_navidrome_ten_minutes_at_most() {
    let mut list = new_list();
    let one = || came(vec![import("h-1", NOW.time, "Currents", json!({}))], &[]);
    assert!(list.hear(&one(), later(599)).held);
    assert!(!list.hear(&one(), later(600)).held);
    let told = told(&mut list, later(600));
    assert_eq!((notes(&told), told["notes"][0]["album"].clone()), (vec!["Inbox · Just came in: Currents / Tame Impala · 12 songs".to_string()], Value::Null));
}

#[test]
fn an_import_says_what_became_of_it() {
    let mut list = new_list();
    let imports = vec![
        import("h-1", NOW.time - 700, "Currents", json!({"merged": [{"moved": 2, "kept": 0}]})),
        import("h-2", NOW.time - 2 * HOUR, "Lonerism", json!({"replaced": "l:was"})),
        import("h-3", NOW.time - 2 * DAY, "Innerspeaker", json!({})),
        import("h-4", NOW.time - 5, "Gone", json!({"undone": NOW.time})),
    ];
    list.hear(&came(imports.clone(), &["Currents", "Lonerism", "Innerspeaker"]), NOW);
    let all = told(&mut list, NOW);
    let more: Vec<&Value> = all["days"].as_array().unwrap().iter().flat_map(|day| day["rows"].as_array().unwrap()).map(|row| &row["more"]).collect();
    assert_eq!(more, ["Tame Impala · 2 songs joined the album you had", "Tame Impala · 12 songs · In place of the copy you had", "Tame Impala · 12 songs"]);
    // It came while nobody looked: two days later it is in the list, and there is no note for it.
    assert_eq!(notes(&all), ["Inbox · Just came in: 2 albums came in / Currents, Lonerism"]);
    // One that was taken back is gone from the list.
    let undone: Vec<Value> = imports.into_iter().map(|mut one| { one["undone"] = NOW.time.into(); one }).collect();
    list.hear(&came(undone, &[]), NOW);
    assert_eq!(told(&mut list, NOW)["days"], json!([]));
}

#[test]
fn a_release_is_told_with_the_day_it_came_out() {
    let mut list = new_list();
    let mut owned = release(4, "Currents", "Tame Impala", "2026-12-23", "album");
    owned["owned"] = "l:here".into();
    list.hear(&out(vec![release(1, "Deadbeat", "Tame Impala", "2026-12-24", "album"), release(2, "Early", "MGMT", "2026-10-30", "ep"), release(3, "Ahead", "MGMT", "2027-01-08", "album"), owned]), NOW);
    let all = told(&mut list, NOW);
    assert_eq!(notes(&all), ["Inbox · Releases: New from Tame Impala / Deadbeat · album · out today"], "not one of two months ago, nor one that is ahead or here");
    let id = "00000001-1111-4111-8111-000000000001";
    assert_eq!((all["notes"][0]["sleeve"].clone(), all["notes"][0]["wants"].clone()), (json!(id), json!({"id": id, "title": "Deadbeat", "artist": "Tame Impala", "wanted": null})));
    assert_eq!(told(&mut list, later(DAY))["days"][0]["rows"][0]["more"], "Deadbeat · album · out yesterday");
    // An EP is called that. Two of them are one note, by who made them.
    list.hear(&out(vec![release(5, "Small", "MGMT", "2026-12-24", "ep"), release(6, "Large", "Beach House", "2026-12-22", "album")]), NOW);
    let all = told(&mut list, NOW);
    assert_eq!(notes(&all).len(), 1);
    assert!(notes(&all)[0].starts_with("Inbox · Releases: 2 new releases / "), "{:?}", notes(&all));
    assert!(all["days"][0]["rows"].as_array().unwrap().iter().any(|row| row["more"] == "Small · EP · out today"), "{all}");
    // One that is on the wishlist says so.
    let mut wanted = release(7, "Wanted", "MGMT", "2026-12-24", "album");
    wanted["wanted"] = "w-7".into();
    list.hear(&out(vec![wanted]), NOW);
    assert_eq!(told(&mut list, NOW)["notes"][0]["wants"]["wanted"], "w-7");
    // While it is not known whose music is in the library, nothing is: it would be told of everybody on a song.
    let mut nobody = out(vec![release(8, "Guest", "Somebody", "2026-12-24", "album")]);
    nobody.wishes.as_mut().unwrap()["mine"] = json!({});
    list.hear(&nobody, NOW);
    assert_eq!(told(&mut list, NOW)["notes"], json!([]));
}

#[test]
fn what_waits_is_one_row_that_counts() {
    let mut list = new_list();
    list.hear(&waits(&["a", "b"]), NOW);
    let all = told(&mut list, NOW);
    assert_eq!((notes(&all), lines(&all)), (vec!["Inbox · Waiting: 2 albums wait to be imported / ".to_string()], vec!["Today: 2 albums wait to be imported (now, new)".to_string()]));
    list.seen(&["waiting".to_string()]);
    // One was imported: nothing new. Another came: new again.
    list.hear(&waits(&["b"]), later(HOUR));
    let all = told(&mut list, later(HOUR));
    assert_eq!((notes(&all), lines(&all)), (vec![], vec!["Today: 1 album waits to be imported (1 h)".to_string()]));
    list.hear(&waits(&["b", "c"]), later(HOUR));
    assert_eq!(lines(&told(&mut list, later(HOUR))), ["Today: 2 albums wait to be imported (now, new)"]);
    // Cleared it stays away until there is more, and with nothing there it is gone.
    list.clear();
    list.hear(&waits(&["b", "c"]), later(HOUR));
    assert_eq!(told(&mut list, later(HOUR))["days"], json!([]));
    list.hear(&waits(&["b", "c", "d"]), later(HOUR));
    assert_eq!(lines(&told(&mut list, later(HOUR))), ["Today: 3 albums wait to be imported (now, new)"]);
    list.hear(&waits(&[]), later(HOUR));
    assert_eq!(told(&mut list, later(HOUR))["days"], json!([]));
}

#[test]
fn fixes_are_new_when_there_are_more() {
    let mut list = new_list();
    let fixes = |count: u64| Heard { fixes: Some(count), ..Heard::default() };
    list.hear(&fixes(3), NOW);
    assert_eq!(notes(&told(&mut list, NOW)), ["Inbox · Fixes: 3 fixes are suggested / "]);
    list.seen(&["fixes".to_string()]);
    list.hear(&fixes(1), later(DAY));
    assert_eq!(lines(&told(&mut list, later(DAY))), ["Yesterday: 1 fix is suggested (Thu)"]);
    list.hear(&fixes(2), later(DAY));
    assert_eq!(lines(&told(&mut list, later(DAY))), ["Today: 2 fixes are suggested (now, new)"]);
}

#[test]
fn an_update_waits_on_top_until_it_runs() {
    let mut list = new_list();
    let asked = |ready: u64, running: u64| Asked {
        ready: (ready > 0).then(|| Update { number: ready, words: format!("0.6.{ready} · Update {ready}") }),
        running: Some(Update { number: running, words: format!("0.6.{running} · Update {running}") }),
        ..Asked::default()
    };
    let all = list.told(&asked(79, 78), NOW);
    assert_eq!(all["waits"], json!([{"ids": ["update/79"], "kind": "update", "title": "An update is available", "more": "0.6.79 · Update 79", "when": "", "new": true, "album": null, "sleeve": null}]));
    assert_eq!((all["new"].clone(), all["days"].clone()), (json!(1), json!([])));
    list.seen(&["update/79".to_string()]);
    list.clear();
    let all = list.told(&asked(79, 78), NOW);
    assert_eq!((all["new"].clone(), all["waits"].as_array().unwrap().len()), (json!(0), 1), "it still waits");
    let all = list.told(&asked(0, 79), later(HOUR));
    assert_eq!((lines(&all), all["days"][0]["rows"][0]["more"].clone()), (vec!["Today: ATLAS was updated (now)".to_string()], json!("0.6.79 · Update 79 · What's new")));
    assert_eq!((all["waits"].clone(), all["notes"].clone()), (json!([]), json!([])));
    assert_eq!(lines(&list.told(&asked(80, 79), later(2 * HOUR))), ["Today: ATLAS was updated (1 h)"], "said once");
}

#[test]
fn the_list_goes_back_thirty_days() {
    let mut list = new_list();
    let imports: Vec<Value> = [(0, "A"), (1, "B"), (6, "C"), (7, "D"), (29, "E")].iter().map(|(days, title)| import(title, NOW.time - days * DAY - 60, title, json!({}))).collect();
    list.hear(&came(imports.clone(), &["A"]), NOW);
    assert_eq!(
        lines(&told(&mut list, NOW)),
        ["Today: A came in (1 min, new)", "Yesterday: B came in (Wed, new)", "The last 7 days: C came in (Fri, new)", "Earlier: D came in (Dec 17, new)", "Earlier: E came in (Nov 25, new)"]
    );
    list.hear(&came(imports.clone(), &["A"]), later(DAY));
    assert_eq!(lines(&told(&mut list, later(DAY))).len(), 4);
    // Cleared is cleared, although Doctor still tells of them.
    list.clear();
    list.hear(&came(imports, &["A"]), later(DAY));
    assert_eq!(told(&mut list, later(DAY))["days"], json!([]));
}

#[test]
fn the_list_is_kept_and_asks_only_what_is_due() {
    static IS_GONE: AtomicBool = AtomicBool::new(false);
    let stands = AtomicUsize::new(0);
    let is = FakeNavidrome::start(move |call: &Call| match call.path.as_str() {
        _ if IS_GONE.load(Ordering::SeqCst) => Reply::page(502, "text/plain", b"nobody there"),
        "/doctor/api/inbox" => {
            let asks = stands.fetch_add(1, Ordering::SeqCst);
            Reply::json(&json!({"items": [folder("a", "ready")], "recent": if asks < 2 { json!([]) } else { json!([{"id": "j-1"}]) }, "queued": [], "running": null, "counts": {}}).to_string())
        }
        "/doctor/api/inbox/history" => Reply::json(&json!({"imports": [import("h-1", NOW.time - 20, "Currents", json!({}))]}).to_string()),
        "/atlas/api/wants" => Reply::json(r#"{"items": [], "bundles": []}"#),
        path if path.contains("getAlbumList2") => Reply::json(r#"{"subsonic-response":{"status":"ok","version":"1.16.1","albumList2":{"album":[{"id":"al-1","name":"Currents","artist":"Tame Impala","year":2020}]}}}"#),
        path if path.contains("getAlbum") => Reply::json(
            r#"{"subsonic-response":{"status":"ok","version":"1.16.1","album":{"id":"al-1","name":"Currents","artist":"Tame Impala","song":[{"id":"s-1","title":"Let It Happen","suffix":"flac","bitDepth":24,"samplingRate":44100}]}}}"#,
        ),
        _ => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
    });
    let (server, folder, credits) = (Server::new(&is.base, "joey-test", "zebra-7").unwrap(), Folder(std::env::temp_dir().join(format!("atlas-notices-test-{}", std::process::id()))), Credits::default());
    credits.open(folder.0.join("credits"));
    let file = folder.0.join("settings").join("notices.json");
    // Doctor was heard before, and told of no import then.
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, r#"{"known": ["in/", "wait/", "wait/a"]}"#).unwrap();
    let (inbox, fixes, asked) = (Inbox::default(), Fixes::default(), Asked::default());
    let notices = Notices::default();
    notices.open(file.clone());
    let all = notices.ask(&server, &inbox, &credits, &fixes, None, &asked, NOW);
    assert_eq!((notes(&all), all["waiting"].clone()), (vec!["Inbox · Just came in: Currents / Tame Impala · 12 songs · FLAC 24/44.1".to_string()], json!(1)));
    let history = || is.calls().iter().filter(|call| call.path.ends_with("/history")).count();
    notices.ask(&server, &inbox, &credits, &fixes, None, &asked, NOW);
    assert_eq!(history(), 1, "Doctor did nothing since");
    notices.ask(&server, &inbox, &credits, &fixes, None, &asked, NOW);
    assert_eq!(history(), 2);

    assert_eq!(notices.tell("seen", &["in/h-1".to_string()]), Ok(Value::Null));
    assert!(notices.tell("shout", &[]).is_err());
    // What is kept is there at once, and nobody is asked for it.
    let asks = is.calls().len();
    let all = notices.ask(&server, &inbox, &credits, &fixes, None, &Asked { kept: true, ..Asked::default() }, NOW);
    assert_eq!((lines(&all).len(), all["waiting"].clone(), is.calls().len()), (2, Value::Null, asks));

    // Another start, without a connection: the list is there, and nobody says how many wait.
    IS_GONE.store(true, Ordering::SeqCst);
    let again = Notices::default();
    again.open(file.clone());
    let all = again.ask(&server, &Inbox::default(), &credits, &Fixes::default(), None, &asked, later(HOUR));
    assert_eq!((lines(&all), all["waiting"].clone()), (vec!["Today: 1 album waits to be imported (1 h)".to_string(), "Today: Currents came in (1 h)".to_string()], Value::Null));
    // A damaged file is a new list.
    fs::write(&file, "{").unwrap();
    assert_eq!(List::read(&file), List::default());
}
