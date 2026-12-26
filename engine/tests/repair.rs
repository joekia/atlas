//! Repairing one song from the Fixes tab, against a pretend Atlas, Doctor and Navidrome.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]
#![recursion_limit = "256"]

mod common;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use audio_probe::fixes::{self, Fixes};
use audio_probe::media::Desk;
use audio_probe::subsonic::Server;
use audio_probe::wishes::Now;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

const NOW: Now = Now { time: 1_798_133_400, ahead: -300 };

/// The file that waits to go in.
const NEW: &[u8] = b"fLaC, and all of it to the last second";

fn item(id: u64, title: &str, track: u64, ends: Value) -> Value {
    json!({"id": id, "album": 2, "disc": 1, "track": track, "title": title, "length": 186.6, "of": 186.6, "plays": 171.0, "detail": "Plays 2:51 of 3:07", "ends": ends})
}

fn state(items: Vec<Value>) -> Value {
    json!({"token": "t-1", "run": {}, "albums": {"2": {"id": 2, "artist": "Weezer", "title": "Weezer", "year": 2001, "tracks": 10, "formats": ["FLAC"], "bitdepth": 24, "samplerate": 96_000, "wanted": false}},
        "findings": [{"album": 2, "found": [{"kind": "short", "label": "x", "items": items}]}]})
}

fn copy(id: &str, length: u64, folder: &str, quality: &str, size: u64, free: bool, queue: u64) -> Value {
    json!({"copy": id, "length": length, "folder": folder, "quality": quality, "size": size, "free": free, "queue": queue, "speed": 900_000})
}

fn nas(state: Value, repairs: Value) -> (FakeNavidrome, Server) {
    let is = FakeNavidrome::start(move |call: &Call| {
        let said: Value = serde_json::from_slice(&call.body).unwrap_or_default();
        let answer = |body: Value| Reply::json(&json!({"subsonic-response": body}).to_string());
        match (call.request_line.split(' ').next().unwrap(), call.path.as_str()) {
            ("GET", "/doctor/api/state") => Reply::json(&state.to_string()),
            ("GET", "/doctor/api/bin") => Reply::json(&json!({"batches": [{"id": "l:9", "label": "Weezer - Hash Pipe", "origin": "repair", "created": NOW.time as f64 - 60.0, "daysLeft": 14.0, "audio": 1, "size": 90_000_000}]}).to_string()),
            ("GET", "/doctor/api/inbox") => Reply::json("{}"),
            ("GET", "/atlas/api/repair") if repairs.is_null() => Reply::page(404, "application/json", b"{}"),
            ("GET", "/atlas/api/repair") => Reply::json(&json!({"repairs": repairs}).to_string()),
            ("GET", "/atlas/api/repair/21/new") => Reply::file(call, "audio/flac", NEW),
            ("POST", "/atlas/api/repair") if said["action"] == "get" => Reply::page(404, "application/json", br#"{"error":"That copy isn't there any more. Search again."}"#),
            ("POST", "/atlas/api/repair") => Reply::json(r#"{"song":21,"state":"searching"}"#),
            ("POST", "/doctor/api/action") if said["op"] == "repair_put" && said["song"] == 22 => Reply::json(r#"{"ok":true,"msg":"Refused: it is another kind of file.","undo":null}"#),
            ("POST", "/doctor/api/action") if said["op"] == "repair_put" => Reply::json(r#"{"ok":true,"msg":"Hash Pipe is whole again. The old file is in the trash for 14 days.","undo":{"op":"repair_undo","song":"21"}}"#),
            ("POST", "/doctor/api/action") => Reply::json(r#"{"ok":true,"msg":"The old file isn't in the trash any more.","undo":null}"#),
            ("GET", path) if path.contains("getAlbumList2") => answer(json!({"status": "ok", "version": "1.16.1", "albumList2": {"album": [{"id": "al-green", "name": "Weezer", "artist": "Weezer", "year": 2001, "coverArt": "green"}]}})),
            ("GET", path) if path.contains("getAlbum") => answer(json!({"status": "ok", "version": "1.16.1", "album": {"id": "al-green", "name": "Weezer", "song": [{"id": "s-3", "title": "Hash Pipe", "track": 3, "artist": "Weezer", "coverArt": "green", "starred": "2026-01-01T00:00:00Z", "duration": 171}]}})),
            _ => answer(json!({"status": "ok", "version": "1.16.1"})),
        }
    });
    let server = Server::new(&is.base, "joey-test", "zebra-7").unwrap();
    (is, server)
}

fn page(items: Vec<Value>, repairs: Value) -> Value {
    let (_is, server) = nas(state(items), repairs);
    fixes::told(&Fixes::default().ask(&server).unwrap(), NOW)
}

/// What the page says of the repair of Hash Pipe, with Atlas's word for how it stands.
fn row(more: Value) -> Value {
    let mut one = json!({"song": 21, "title": "Hash Pipe", "artist": "Weezer", "of": 186.6, "yours": {"plays": 171.0, "quality": "FLAC 24/96", "size": 60_000_000}});
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    page(vec![item(21, "Hash Pipe", 3, json!("breaks"))], json!([one]))["albums"][0]["wrongs"][0]["songs"][0]["repair"].clone()
}

fn keys(one: &Value) -> Vec<(&str, bool)> {
    one["keys"].as_array().unwrap().iter().map(|key| (key["words"].as_str().unwrap(), key["main"] == true)).collect()
}

#[test]
fn a_song_that_breaks_off_is_to_be_repaired_and_one_that_ends_quietly_is_most_likely_fine() {
    let broken = page(vec![item(21, "Hash Pipe", 3, json!("breaks"))], json!([]));
    let (card, wrong) = (&broken["albums"][0], &broken["albums"][0]["wrongs"][0]);
    assert_eq!([&wrong["words"], &wrong["songs"][0]["words"]], ["1 song breaks off", "Breaks off at 2:51 of 3:07"]);
    assert_eq!(keys(&wrong["songs"][0]["repair"]), [("Repair this song", true)]);
    assert_eq!(keys(card), [("Get a clean copy", false), ("It's fine", false)]);

    let quiet = page(vec![item(21, "Hash Pipe", 3, json!("quiet"))], json!([]));
    let (card, wrong) = (&quiet["albums"][0], &quiet["albums"][0]["wrongs"][0]);
    assert_eq!([&wrong["words"], &wrong["songs"][0]["words"]], ["1 song is shorter than on another edition", "Ends quietly at 2:51. Another edition runs to 3:07"]);
    assert_eq!(keys(&wrong["songs"][0]["repair"]), [("Repair this song", false)]);
    assert_eq!(keys(card), [("It's fine", true), ("Get a clean copy", false)]);

    // One of each, and one that Doctor has not listened to: what holds for all of them is said.
    let both = page(vec![item(21, "Hash Pipe", 3, json!("breaks")), item(22, "Island", 4, json!("quiet")), item(23, "Crab", 5, Value::Null)], json!([]));
    let wrong = &both["albums"][0]["wrongs"][0];
    assert_eq!([&wrong["words"], &wrong["songs"][2]["words"]], ["3 songs end too early", "Ends at 2:51 instead of 3:07"]);
    assert_eq!(keys(&both["albums"][0]), [("Get a clean copy", false), ("It's fine", false)]);

    // An Atlas of before can't repair a song.
    let before = page(vec![item(21, "Hash Pipe", 3, json!("breaks"))], Value::Null);
    assert_eq!(before["albums"][0]["wrongs"][0]["songs"][0]["repair"], Value::Null);
    assert_eq!(keys(&before["albums"][0]), [("Get a clean copy", true), ("It's fine", false)]);
}

#[test]
fn each_step_says_how_far_it_is_and_what_comes_next() {
    let copies = json!([copy("c1", 187, "Weezer (Green Album)", "FLAC 16/44.1", 23_000_000, true, 0), copy("c2", 187, "2001 - Weezer [24-96]", "FLAC 24/96", 71_000_000, false, 3)]);
    let looking = row(json!({"state": "searching", "copies": [], "early": 0, "other": 0, "unsaid": 0}));
    assert_eq!((looking["words"].as_str().unwrap(), keys(&looking)), ("Looking for it on Soulseek.", vec![("Stop", false)]));

    let found = row(json!({"state": "found", "copies": copies, "early": 12, "other": 0, "unsaid": 0}));
    assert_eq!(found["words"], "2 copies are whole. 12 others end too early as well.");
    let first = &found["copies"][0];
    assert_eq!([&first["time"], &first["title"], &first["words"]], ["3:07", "Weezer (Green Album)", "FLAC 16/44.1 · 23 MB · free now"]);
    assert_eq!(found["copies"][1]["words"], "FLAC 24/96 · 71 MB · 4th in line");
    assert_eq!(first["keys"][0]["what"], json!({"act": "repair-get", "song": 21, "copy": "c1", "at": {"album": "al-green", "disc": 1, "track": 3, "title": "Hash Pipe"}}));
    assert_eq!(keys(&found), [("Search again", false), ("Leave it", false)]);

    let failed = row(json!({"state": "failed", "why": "The other side refused it.", "copies": copies, "early": 0, "other": 0, "unsaid": 0}));
    assert_eq!([&failed["words"], &failed["copies"][1]["title"]], ["The other side refused it.", "2001 - Weezer [24-96]"]);

    let coming = |got: u64, place: Value| row(json!({"state": "getting", "copy": copies[0], "got": got, "size": 23_000_000, "place": place, "speed": 0}));
    assert_eq!([&coming(0, json!(null))["words"], &coming(0, json!(2))["words"], &coming(11_500_000, json!(null))["words"]], ["Asked for. Waiting for the other side.", "Asked for. It is 2nd in line there.", "On its way, 50%."]);
    assert_eq!([&coming(11_500_000, json!(null))["far"], &coming(0, json!(2))["note"]], [&json!(0.5), &json!("Weezer (Green Album) · FLAC 16/44.1 · 23 MB")]);
    assert_eq!(keys(&row(json!({"state": "checking"}))), []);
}

#[test]
fn the_new_file_goes_in_only_when_it_is_whole_and_the_same_song() {
    let here = |whole: bool, same: Value, why: &str, quality: &str| row(json!({"state": "here", "new": {"plays": 186.9, "quality": quality, "size": 24_117_248}, "whole": whole, "same": same, "why": why}));
    let good = here(true, json!(true), "", "FLAC 16/44.1");
    assert_eq!([&good["words"], &good["note"]], ["It is here. It is the same song, and it plays to the end.", "Yours is FLAC 24/96, the new one is FLAC 16/44.1."]);
    assert_eq!(keys(&good), [("Put it in", true), ("Throw it away", false)]);
    // Both are heard from the same moment, a little before the old one ends.
    let hear = &good["hear"];
    assert_eq!([&hear[0]["name"], &hear[0]["time"], &hear[0]["from"], &hear[0]["new"]], [&json!("Yours"), &json!("2:51"), &json!(159.0), &Value::Null]);
    assert_eq!([&hear[1]["name"], &hear[1]["time"], &hear[1]["from"], &hear[1]["far"]], [&json!("New"), &json!("3:07"), &json!(159.0), &json!(1.0)]);
    assert!(hear[0]["far"].as_f64().is_some_and(|far| (0.91..0.92).contains(&far)));

    assert_eq!(here(true, Value::Null, "", "FLAC 24/96")["note"], "");
    assert_eq!(keys(&here(true, Value::Null, "", "FLAC 24/96")), [("Put it in", true), ("Throw it away", false)]);
    let other = here(true, json!(false), "It sounds like another song.", "FLAC 24/96");
    assert_eq!((other["words"].as_str().unwrap(), keys(&other)), ("It is here, but it can't go in. It sounds like another song.", vec![("Throw it away", false)]));
    assert_eq!(keys(&here(false, json!(true), "It ends too early as well.", "FLAC 24/96")), [("Throw it away", false)]);
    assert_eq!(keys(&row(json!({"state": "in"}))), [("Undo", false)]);
}

#[test]
fn a_repair_whose_song_is_off_the_list_has_a_row_of_its_own() {
    let one = |song: u64, state: &str| json!({"song": song, "title": format!("Song {song}"), "artist": "Weezer", "of": 100.0, "yours": null, "state": state, "whole": true, "same": true, "copies": []});
    let page = page(vec![item(21, "Hash Pipe", 3, json!("breaks"))], json!([one(21, "found"), one(31, "here"), one(32, "found"), one(33, "in"), one(34, "getting")]));
    let part = &page["parts"][0];
    assert_eq!([&part["name"], &part["count"]], [&json!("repairs"), &json!(2)]);
    assert_eq!([&part["rows"][0]["title"], &part["rows"][0]["words"], &part["rows"][1]["words"]], ["Song 31", "Weezer · The new file is here", "Weezer · The new file is on its way"]);
    // One is under way, so it is looked at often.
    assert_eq!(page["busy"], true);
    // What was swapped can be put back from the list of what was taken out.
    assert_eq!([&page["out"][0]["title"], &page["out"][0]["words"]], ["Weezer - Hash Pipe", "Swapped for a whole one a minute ago · 1 song · 90 MB · 14 days left"]);
}

#[test]
fn atlas_searches_and_doctor_swaps() {
    let (is, server) = nas(state(vec![item(21, "Hash Pipe", 3, json!("breaks"))]), json!([]));
    let fixes = Fixes::default();
    let at = json!({"album": "al-green", "disc": 1, "track": 3, "title": "Hash Pipe"});
    let tell = |act: &str, song: u64| fixes.tell(&server, &json!({"act": act, "song": song, "copy": "c1", "at": at}));
    assert_eq!(tell("repair-search", 21).unwrap(), json!({"said": "", "undo": null}));
    tell("repair-stop", 21).unwrap();
    assert!(tell("repair-get", 21).unwrap_err().ends_with("That copy isn't there any more. Search again."));
    assert_eq!(
        tell("repair-put", 21).unwrap(),
        json!({"said": "Hash Pipe is whole again. The old file is in the trash for 14 days.", "undo": {"act": "repair-undo", "song": 21, "at": at}, "swapped": {"song": 21, "at": at}})
    );
    // What Doctor would not do is not done, though it says so as if all were well.
    assert_eq!(tell("repair-put", 22).unwrap_err(), "It is another kind of file.");
    assert_eq!(tell("repair-undo", 21).unwrap_err(), "The old file isn't in the trash any more.");
    let said: Vec<Value> = is.calls().iter().filter(|call| call.request_line.starts_with("POST")).map(|call| serde_json::from_slice(&call.body).unwrap()).collect();
    assert_eq!(said[..3], [json!({"action": "search", "song": 21}), json!({"action": "stop", "song": 21}), json!({"action": "get", "song": 21, "copy": "c1"})]);
    assert_eq!(said[3], json!({"op": "repair_put", "song": 21, "token": "t-1"}));
}

#[test]
fn the_new_file_is_heard_like_any_song_but_counts_nowhere() {
    let (is, server) = nas(state(vec![]), json!([]));
    let at = json!({"album": "al-green", "disc": 1, "track": 3, "title": "Hash Pipe", "new": {"song": 21, "size": NEW.len(), "quality": "FLAC 16/44.1", "seconds": 187}});
    let song = fixes::hear(&server, &at).unwrap();
    assert_eq!([&song["title"], &song["seconds"], &song["readout"], &song["cover"], &song["loved"]], [&json!("Hash Pipe (the new file)"), &json!(187), &json!("FLAC 16/44.1"), &json!("green"), &json!(false)]);
    let id = song["id"].as_str().unwrap();
    server.now_playing(id).unwrap();
    server.listened(id, 1).unwrap();
    assert_eq!(server.stream_part(id, 0, 3).unwrap().bytes, b"fLaC");
    assert!(!is.calls().iter().any(|call| call.path.contains("scrobble") || call.path.contains("stream")));

    // It comes through the desk as the songs do, and is not kept on disk.
    let dir = std::env::temp_dir().join(format!("atlas-repair-{}", std::process::id()));
    let desk = Arc::new(Desk::new(4).keeping_on_disk(&dir, 1_000_000));
    let server = Arc::new(server);
    let mut all = Vec::new();
    std::io::Read::read_to_end(&mut desk.reader(&server, id, Arc::new(AtomicBool::new(false))), &mut all).unwrap();
    assert_eq!(all, NEW);
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(!desk.song_on_disk(&server, id));
    let _ = std::fs::remove_dir_all(&dir);
}
