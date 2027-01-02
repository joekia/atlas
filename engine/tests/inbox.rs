//! New music: what a search on Soulseek found, how far the downloads are, what waits in the Inbox, and what Doctor and
//! Atlas are asked to do. Against a pretend Atlas and a pretend Doctor.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]
#![recursion_limit = "256"]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use audio_probe::fixes::Fixes;
use audio_probe::inbox::{self, Inbox};
use audio_probe::subsonic::Server;
use audio_probe::wishes::Now;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

/// December 22, 2026, 23:30 in New York.
const NOW: Now = Now { time: 1_798_000_200, ahead: -300 };

fn id(n: u32) -> String {
    format!("{n:08x}-1111-4111-8111-{n:012x}")
}

fn file(name: &str, size: u64, got: u64, state: &str, more: Value) -> Value {
    let mut one = json!({"id": "f", "name": name, "size": size, "got": got, "state": state, "why": "", "speed": 0, "place": null, "at": NOW.time});
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

fn download(folder: &str, state: &str, at: i64, speed: u64, files: Vec<Value>) -> Value {
    let (mut size, mut got, mut count) = (0, 0, json!({}));
    for file in &files {
        size += file["size"].as_u64().unwrap();
        got += file["got"].as_u64().unwrap();
        let state = file["state"].as_str().unwrap();
        count[state] = (count[state].as_u64().unwrap_or(0) + 1).into();
    }
    json!({"user": "somebody", "dir": format!("music\\{folder}"), "folder": folder, "state": state, "count": count, "size": size, "got": got, "pct": 0.0, "speed": speed, "at": at, "files": files})
}

fn soulseek() -> Value {
    json!({"ok": true, "status": {"connected": true, "loggedIn": true, "files": 4000}, "uploads": {"active": 0, "queued": 0}, "downloads": [
        download("On Its Way", "active", NOW.time, 2_000_000, vec![
            file("01 One.flac", 40_000_000, 40_000_000, "done", json!({})), file("02 Two.flac", 40_000_000, 10_000_000, "active", json!({"speed": 2_000_000})),
            file("03 Three.flac", 40_000_000, 0, "queued", json!({"place": 4})), file("cover.jpg", 400_000, 0, "queued", json!({"place": 0})),
        ]),
        download("In Line", "queued", NOW.time, 0, vec![file("01.mp3", 9_000_000, 0, "queued", json!({"place": 31})), file("02.mp3", 9_000_000, 0, "queued", json!({"place": 30}))]),
        download("Just Asked", "queued", NOW.time, 0, vec![file("01.m4a", 9_000_000, 0, "queued", json!({}))]),
        download("Some Of It", "partial", NOW.time, 0, vec![file("01.flac", 9_000_000, 9_000_000, "done", json!({})), file("02.flac", 9_000_000, 3, "failed", json!({"why": "timed out"})), file("03.flac", 9_000_000, 3, "failed", json!({"why": "timed out"}))]),
        download("None Of It", "failed", NOW.time, 0, vec![file("01.flac", 9_000_000, 0, "failed", json!({"why": "refused"}))]),
        download("Done Just Now", "done", NOW.time - 700, 0, vec![file("01.flac", 9_000_000, 9_000_000, "done", json!({}))]),
        download("Done Long Ago", "done", NOW.time - 1000, 0, vec![file("01.flac", 9_000_000, 9_000_000, "done", json!({}))]),
    ]})
}

fn folder(key: &str, state: &str, changed: i64, more: Value) -> Value {
    let mut one = json!({"key": key, "name": format!("Folder {key}"), "files": 12, "size": 412_000_000_u64, "changed": changed as f64 + 0.25, "state": state, "best": null, "quality": {"format": "FLAC", "bitdepth": 24, "samplerate": 96_000}, "error": null, "job": null, "looking": false});
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

fn best(n: u32, pct: u32, more: Value) -> Value {
    let mut one = json!({"n": 0, "pct": pct, "id": id(n), "album": format!("Album {n}"), "artist": "Mira Vale", "year": 2019, "missing": 0, "misplaced": 0, "rg": id(100 + n), "dups": 0});
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

fn the_inbox() -> Value {
    json!({"version": "2.14.0", "trashDays": 14.0, "counts": {"all": 9}, "running": {"op": "undo", "hid": "h-back", "name": "h-back"}, "queued": [{"op": "restore", "bid": "i:thrown", "name": "x"}], "recent": [
        {"op": "undo", "hid": "h-1", "state": "failed", "msg": "Couldn't undo it: the first try."}, {"op": "undo", "hid": "h-1", "state": "done", "msg": "Undone."}, {"op": "undo", "hid": "h-2", "state": "failed", "msg": "Couldn't undo it: that album is not in the library any more."},
        {"op": "restore", "bid": "i:left", "state": "failed", "msg": "Error: a folder of that name is in the way."}, {"op": "undo", "hid": "h-back", "state": "failed", "msg": "Couldn't undo it: before."},
    ], "items": [
        folder("old", "ready", NOW.time - 90_000, json!({"best": [best(1, 98, json!({}))]})),
        folder("new", "ready", NOW.time - 600, json!({"best": [best(2, 97, json!({}))], "bundle": {"downloads": 3, "songs": 12, "from": ["a", "b", "c"]}})),
        folder("going", "ready", NOW.time - 7200, json!({"best": [best(3, 97, json!({}))], "job": {"op": "import", "state": "running"}})),
        folder("have", "dupe", NOW.time - 7300, json!({"best": [best(4, 99, json!({"dups": 1}))], "job": {"op": "import", "state": "done", "msg": "You have more than one copy of this album already."}})),
        folder("short", "look", NOW.time - 7400, json!({"best": [best(5, 84, json!({"missing": 2}))], "job": {"op": "import", "state": "done", "msg": "Imported Mira Vale – Album 5 (1 album(s) in the folder skipped)."}})),
        folder("astray", "look", NOW.time - 7500, json!({"best": [best(6, 95, json!({"misplaced": 1}))]})),
        folder("two", "look", NOW.time - 7600, json!({"best": [best(7, 95, json!({})), best(8, 71, json!({}))], "job": {"op": "import", "state": "failed", "msg": "Error: beets stopped."}})),
        folder("what", "nomatch", NOW.time - 7700, json!({"best": [{"n": 0, "none": true, "tags": {}}], "quality": null})),
        folder("wait", "waiting", NOW.time - 7800, json!({})),
        folder("bare", "empty", NOW.time - 7900, json!({"files": 0})),
    ]})
}

fn past() -> Value {
    let one = |id: &str, at: i64, album: &str, more: Value| {
        let mut one = json!({"id": id, "at": at as f64 + 0.5, "name": "A folder", "albums": [{"albumId": 1, "albumartist": "Weezer", "album": album, "tracks": 10}], "replaced": null, "dup": "skip", "undoable": true});
        one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        one
    };
    json!({"days": 14.0, "imports": [
        one("h-1", NOW.time - 60, "Weezer", json!({})), one("h-gone", NOW.time - 90, "Undone", json!({"undone": 1_797_990_000})), one("h-2", NOW.time - 4000, "Pinkerton", json!({"replaced": "l:was", "dup": "replace"})),
        one("h-back", NOW.time - 90_000, "Maladroit", json!({"dup": "keep"})), one("h-3", NOW.time - 900_000, "Raditude", json!({"merged": [{"moved": 2, "kept": 0, "trashed": 8}], "dup": "keep", "undoable": false})),
        one("h-4", NOW.time - 900_000, "x", json!({"albums": []})),
        one("h-7", NOW.time - 900_000, "Green", json!({"merged": [{"moved": 1, "kept": 3, "trashed": 0}], "dup": "keep"})), one("h-8", NOW.time - 900_000, "Red", json!({"merged": [{"moved": 0, "kept": 0, "trashed": 9}], "dup": "keep"})),
        // Two albums of the same name by the same people. Navidrome has not read in the one of 2001 yet.
        one("h-5", NOW.time - 900_000, "Hana", json!({"albums": [{"albumartist": "Duo", "album": "Hana", "year": 1994}]})), one("h-6", NOW.time - 900_000, "Hana", json!({"albums": [{"albumartist": "Duo", "album": "Hana", "year": 2001}, {"albumartist": "Duo", "album": "B-Sides"}]})),
    ]})
}

fn trash() -> Value {
    let one = |id: &str, origin: &str, left: f64| json!({"id": id, "label": format!("{}Label {id}", if origin == "leftovers" { "leftovers of " } else { "" }), "origin": origin, "where": "inbox", "created": NOW.time as f64 - 90_000.0, "daysLeft": left, "audio": 1, "size": 8_000_000});
    // Only covers and the like were left over.
    let mut bare = one("i:covers", "leftovers", 9.0);
    bare["audio"] = 0.into();
    json!({"days": 14.0, "batches": [one("i:thrown", "inbox", 13.2), one("l:was", "replace", 13.0), one("i:file", "file", 0.4), one("i:left", "leftovers", 1.0), one("l:out", "library", 5.0), bare]})
}

fn searches() -> Value {
    json!({"ok": true, "running": 1, "total": 2, "searches": [
        {"id": id(70), "q": "mira vale", "done": false, "people": 1, "started": NOW.time - 3}, {"id": id(71), "q": "weezer", "done": true, "people": 250, "started": NOW.time - 90_000},
    ]})
}

/// deepcrate has asked for "In Line" and for a song in "Just Asked". What it is only looking for has nothing on its way.
fn wants() -> Value {
    let one = |id: &str, title: &str, artist: &str, more: Value| {
        let mut one = json!({"id": id, "kind": "album", "title": title, "artist": artist, "mbid": self::id(200), "have": null, "dl": {"state": "downloading"}});
        one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        one
    };
    json!({"items": [
        one("w-line", "In-Line!", "MUSIC", json!({})), one("w-shorter", "Line", "Music", json!({})), one("w-song", "01", "Just Asked", json!({"kind": "song", "dl": {"state": "queued"}})),
        one("w-looking", "Some of It", "Music", json!({"dl": {"state": "searching"}})), one("w-mine", "None of It", "Music", json!({"hold": true})), one("w-here", "Done Just Now", "Music", json!({"have": "a1"})),
        one("w-other", "On Its Way", "Somebody Else", json!({})), one("w-part", "On Its Wa", "Music", json!({})), one("w-bare", "", "Music", json!({})),
    ]})
}

fn result(n: usize, rank: f64, quality: &str, more: Value) -> Value {
    let mut one = json!({"user": "somebody", "dir": format!("share\\Weezer\\{n}"), "folder": format!("Copy {n}"), "parent": "Weezer", "songs": 10, "files": 11, "size": 300_000_000, "length": 2500, "quality": quality, "rank": rank,
        "free": true, "queue": 0, "speed": 1_500_000, "depth": 16, "rate": 44_100, "kbps": 900, "list": [{"name": "01.flac", "size": 30_000_000, "length": 205}]});
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

fn track(at: u32, title: &str) -> Value {
    json!({"title": title, "index": at, "medium": 1, "medium_index": at, "length": 200.4})
}

fn on_disk(name: &str, title: &str) -> Value {
    json!({"file": name, "rel": format!("CD/{name}"), "title": title, "track": 1, "length": 201.0, "format": "FLAC", "bitdepth": 16, "samplerate": 44_100, "gone": false})
}

fn item() -> Value {
    let info = |n: u32, more: Value| {
        let mut one = json!({"id": id(n), "album": "Blue", "artist": "Weezer", "year": 1994, "label": "Geffen", "country": "US", "media": "CD", "albumdisambig": null, "mediums": 1, "releasegroup_id": id(60), "source": "MusicBrainz", "tracks": 3, "files": 4});
        one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        one
    };
    let had = json!([{"id": 460, "albumartist": "Weezer", "album": "Weezer", "year": 1994, "tracks": 10, "format": "MP3", "bitrate": 320_000}]);
    json!({"key": "abc123", "name": "Weezer - Blue", "files": 4, "size": 120_000_000, "changed": 1.0, "error": null, "lookedUp": NOW.time as f64 - 60.0, "stale": false, "searched": {"id": null, "artist": "Weezer", "album": "Blue"}, "job": null, "looking": false,
        "all": [{"rel": "CD/01.flac", "size": 30_000_000, "audio": true}, {"rel": "cover.jpg", "size": 400_000, "audio": false}],
        "lookup": {"albums": [{"n": 0, "dir": ".", "tags": {"artist": "Weezer", "album": "Blue Album"}, "files": [on_disk("01.flac", "My Name Is Jonas"), on_disk("02.flac", "No One Else")], "asisDups": [], "candidates": [
            {"pct": 88, "missing": 1, "misplaced": 1, "penalties": ["missing_tracks", "album", "track_title"], "dups": had, "info": info(9, json!({})),
                "rows": [{"track": track(1, "My Name Is Jonas"), "file": on_disk("01.flac", "My Name Is Jonas"), "lengthDiff": 0.6}, {"track": track(2, "No One Else"), "file": on_disk("01 (1).flac", "My Name Is Jonas"), "lengthDiff": -11.4, "looksLike": {"title": "My Name Is Jonas", "index": 1, "medium": 1, "medium_index": 1, "copy": true}},
                    {"track": track(3, "Buddy Holly"), "file": null, "lengthDiff": 0}],
                "extra": [on_disk("99 Bonus.flac", "Bonus")]},
            {"pct": 71, "missing": 0, "misplaced": 0, "penalties": [], "dups": [], "info": info(10, json!({"id": "2noRn2Aes5aoNVsU6iWThc", "source": "Spotify", "releasegroup_id": null, "mediums": 2, "albumdisambig": "Deluxe"})), "rows": [{"track": {"title": "Hash Pipe", "index": 12, "medium": 2, "medium_index": 1, "length": 0}, "file": null}], "extra": []},
        ]}]}})
}

/// What the pretend Atlas and Doctor do not have an answer to: nothing, one of them, or both.
fn nas(without: &'static [&'static str]) -> (FakeNavidrome, Server) {
    let starts = AtomicUsize::new(1);
    let is = FakeNavidrome::start(move |call: &Call| {
        let said: Value = serde_json::from_slice(&call.body).unwrap_or_default();
        let no = |status: u16, body: Value| Reply::page(status, "application/json", body.to_string().as_bytes());
        if without.iter().any(|one| call.path.starts_with(one)) {
            return no(502, json!({"error": "slskd didn't answer.", "msg": "It is starting."}));
        }
        match (call.request_line.split(' ').next().unwrap(), call.path.as_str()) {
            ("GET", "/doctor/api/inbox") => Reply::json(&the_inbox().to_string()),
            ("GET", "/doctor/api/inbox/history") => Reply::json(&past().to_string()),
            ("GET", "/doctor/api/bin") => Reply::json(&trash().to_string()),
            ("GET", "/doctor/api/inbox/item/abc123") => Reply::json(&item().to_string()),
            // It went into another folder, which answers for it.
            ("GET", "/doctor/api/inbox/item/went1n") => {
                let mut whole = item();
                whole["bundle"] = json!({"downloads": 4, "songs": 9, "from": ["a", "b", "c", "d"]});
                Reply::json(&whole.to_string())
            }
            ("GET", "/doctor/api/inbox/item/gone") => no(404, json!({"error": "gone"})),
            // Doctor starts again after the first thing it was told, and has another token from then on.
            ("GET", "/doctor/api/state") => Reply::json(&json!({"token": format!("token-{}", starts.fetch_add(1, Ordering::SeqCst))}).to_string()),
            ("POST", "/doctor/api/action") if said["token"] == "token-1" || said["id"] == "never" => no(409, json!({"ok": false, "stale": true, "msg": "Doctor restarted since this page loaded."})),
            ("POST", "/doctor/api/action") if said["id"] == "spotify" => Reply::json(r#"{"ok":true,"msg":"That Spotify link isn't to an album."}"#),
            ("POST", "/doctor/api/action") if said["dup"] == "replace" && said["replace"].as_array().unwrap().is_empty() => no(400, json!({"ok": false, "msg": "Error: nothing was replaced."})),
            ("POST", "/doctor/api/action") => Reply::json(r#"{"ok":true,"msg":"Importing Weezer…","undo":null}"#),
            ("GET", "/atlas/api/slskd") => Reply::json(&soulseek().to_string()),
            ("GET", "/atlas/api/wants") => Reply::json(&wants().to_string()),
            ("GET", "/atlas/api/slskd/searches") => Reply::json(&searches().to_string()),
            ("GET", path) if path == format!("/atlas/api/slskd/search/{}", id(70)) => Reply::json(
                &json!({"ok": true, "id": id(70), "q": "weezer", "done": false, "people": 3, "results": [
                    result(1, 3.0, "MP3 320", json!({"kbps": 320, "depth": 0, "rate": 0, "speed": 9_000_000, "size": 90_000_000})), result(2, 4.0, "FLAC 16/44.1", json!({"dir": "music\\On Its Way"})),
                    result(3, 5.0, "FLAC 24/96", json!({"depth": 24, "rate": 96_000, "free": false, "queue": 1, "speed": 0, "size": 900_000_000})), result(4, 4.0, "FLAC 16/44.1", json!({"kbps": 950, "free": false, "queue": 12, "speed": 40_000, "songs": 1, "length": 0})),
                ]})
                .to_string(),
            ),
            ("GET", path) if path.starts_with("/atlas/api/slskd/search/") => no(404, json!({"error": "slskd answered 404."})),
            ("POST", "/atlas/api/slskd") => match said["action"].as_str().unwrap() {
                "search" if said["q"] == "x" => no(400, json!({"error": "Type at least three letters to search."})),
                "search" => Reply::json(&json!({"ok": true, "id": id(72), "q": said["q"]}).to_string()),
                "browse" => Reply::json(r#"{"ok":true,"songs":2,"files":3,"size":61000000,"list":[{"name":"01.flac","size":30000000,"length":205},{"name":"02.flac","size":30000000,"length":0}],"other":[{"name":"cover.jpg","size":1000000,"length":0}]}"#),
                action => Reply::json(&json!({"ok": true, "msg": format!("Did {action}.")}).to_string()),
            },
            ("GET", path) if path.contains("getAlbumList2") => Reply::json(
                &json!({"subsonic-response": {"status": "ok", "version": "1.16.1", "albumList2": {"album": [
                    {"id": "al-other", "name": "Weezer", "artist": "Somebody Else"}, {"id": "al-deluxe", "name": "Weezer (Deluxe)", "artist": "Weezer"}, {"id": "al-1", "name": "weezer", "artist": "Weezer"}, {"id": "al-2", "name": "Pinkerton [2016]", "artist": "Weezer"},
                    {"id": "al-3", "name": "Raditude Live", "artist": "Weezer"}, {"id": "al-4", "name": "Hana", "artist": "Duo", "year": 1994},
                ]}}})
                .to_string(),
            ),
            _ => no(404, json!({"error": "not found"})),
        }
    });
    let server = Server::new(&is.base, "joey-test", "zebra-7").unwrap();
    (is, server)
}

fn told(server: &Server) -> Value {
    inbox::told(&Inbox::default().ask(server, &Fixes::default()).unwrap(), NOW)
}

fn each<'a>(all: &'a Value, name: &str) -> Vec<&'a Value> {
    all.as_array().unwrap().iter().map(|one| &one[name]).collect()
}

fn sent(is: &FakeNavidrome) -> Vec<Value> {
    is.calls().iter().filter(|call| call.request_line.starts_with("POST")).map(|call| serde_json::from_slice(&call.body).unwrap()).collect()
}

#[test]
fn what_waits_in_the_inbox() {
    let (_is, server) = nas(&[]);
    let page = told(&server);
    let waiting = &page["waiting"];
    assert_eq!(each(waiting, "key"), ["new", "going", "have", "short", "astray", "two", "what", "wait", "bare", "old"]);
    assert_eq!(each(waiting, "words"), ["Ready", "Ready", "You have this already", "2 songs missing", "1 file is on the wrong track", "Needs a look", "Nobody knows this release", "Being looked up", "There is no music in it", "Ready"]);
    assert_eq!(waiting[0], json!({
        "key": "new", "title": "Album 2", "artist": "Mira Vale", "into": null, "folder": "Folder new", "sleeve": id(102), "state": "ready", "words": "Ready", "facts": "2019 · 12 songs · 3 downloads in one · FLAC 24/96 · 412 MB · 10 minutes ago", "percent": 97, "doing": "", "failed": "", "bundle": null,
    }));
    // An import that Doctor calls done and yet did not do says why.
    assert_eq!(each(waiting, "failed")[..4], ["", "", "You have more than one copy of this album already.", "1 album in this folder was skipped, and is still here."]);
    assert_eq!([&waiting[1]["doing"], &waiting[5]["failed"], &waiting[5]["title"], &waiting[5]["percent"]], [&json!("Importing"), &json!("beets stopped."), &json!("Album 7 and 1 more"), &json!(71)]);
    // Without a match, the folder's own name is all there is.
    assert_eq!([&waiting[6]["title"], &waiting[6]["artist"], &waiting[6]["percent"], &waiting[6]["facts"]], [&json!("Folder what"), &Value::Null, &Value::Null, &json!("12 songs · 412 MB · 2 hours ago")]);
    // What Doctor is at already needs no press, and is not counted.
    assert_eq!([&page["ready"], &page["count"]], [&json!(["new", "old"]), &json!({"waiting": 7, "ready": 2})]);
    assert_eq!(page["about"], json!(["2 ready", "1 you have already", "4 need a look", "1 being looked up"]));
    assert_eq!(Inbox::default().count(&server).unwrap(), page["count"]);
}

#[test]
fn what_an_import_left_in_the_inbox_is_said_on_its_folder() {
    let left = |said: &str| {
        let page = json!({"inbox": {"items": [folder("x", "look", NOW.time, json!({"best": [best(1, 98, json!({}))], "job": {"op": "import", "state": "done", "msg": said}}))]}});
        inbox::told(&page, NOW)["waiting"][0]["failed"].as_str().unwrap().to_string()
    };
    assert_eq!(left("Added 3 songs to Palace – So Long Forever: it now has 12 of 12 songs. 1 stayed in the Inbox, because it isn’t on the release you have: “Live”."), "1 stayed in the Inbox, because it isn’t on the release you have: “Live”.");
    assert_eq!(left("Imported Mira Vale – Glasswork (2 album(s) in the folder skipped). The copy you had is in the trash."), "2 albums in this folder were skipped, and are still here.");
    // With nothing left there is nothing to say, also of an album with such a name.
    assert_eq!([left("Imported Mira Vale – Glasswork."), left("Imported Mira Vale – Glasswork (Deluxe). Kept the animated cover from the copy you had.")], ["", ""]);
}

#[test]
fn a_download_is_told_of_before_doctor_has_checked_it() {
    let coming = |name: &str, state: &str, ago: i64| json!({"name": name, "files": 1, "size": 55_000_000, "since": (NOW.time - ago) as f64 + 0.5, "state": state, "due": if state == "settling" { json!(NOW.time + 60) } else { Value::Null }});
    let page = |items: Value, coming: Value| inbox::told(&json!({"soulseek": soulseek(), "searches": [], "inbox": {"trashDays": 14.0, "items": items, "coming": coming}}), NOW);
    // Soulseek still sends songs for "On Its Way" and "In Line". Those are told of among what is on its way.
    let all = page(json!([folder("new", "ready", NOW.time - 600, json!({"best": [best(2, 97, json!({}))]}))]), json!([coming("Dogpark - September", "settling", 5), coming("On Its Way", "settling", 1), coming("In Line", "settling", 1), coming("Some Of It", "checking", 180), coming("Odd", "failed", 240)]));
    let waiting = &all["waiting"];
    assert_eq!(each(waiting, "title"), ["Dogpark - September", "Some Of It", "Odd", "Album 2"]);
    assert_eq!(each(waiting, "doing"), ["Doctor checks it soon", "Doctor is checking it", "", ""]);
    assert_eq!(each(waiting, "words"), ["", "", "Doctor could not check it", "Ready"]);
    assert_eq!(waiting[0], json!({
        "key": "coming/Dogpark - September", "title": "Dogpark - September", "artist": null, "folder": "Dogpark - September", "sleeve": null, "state": "coming", "words": "", "facts": "1 song · 55 MB · just now", "percent": null, "doing": "Doctor checks it soon", "failed": "",
    }));
    // It is no album that waits for somebody yet.
    assert_eq!([&all["about"], &all["ready"], &all["count"]], [&json!(["1 ready", "2 being checked"]), &json!(["new"]), &json!({"waiting": 1, "ready": 1})]);
    // It is asked for again soon while one is checked, and not for one that could not be.
    let busy = |state: &str| inbox::told(&json!({"inbox": {"items": [], "coming": [coming("One", state, 5)]}}), NOW)["busy"].clone();
    assert_eq!([busy("settling"), busy("checking"), busy("failed")], [true, true, false]);
}

#[test]
fn how_far_each_download_is() {
    let (_is, server) = nas(&[]);
    let page = told(&server);
    let moving = &page["moving"];
    // One that is for the wishlist goes by its name there. The others go by their folder's.
    assert_eq!(each(moving, "title"), ["On Its Way", "In-Line!", "01", "Some Of It", "None Of It", "Done Just Now"]);
    assert_eq!(each(moving, "want"), [&Value::Null, &json!("w-line"), &json!("w-song"), &Value::Null, &Value::Null, &Value::Null]);
    assert_eq!([&moving[1]["artist"], &moving[1]["sleeve"], &moving[2]["sleeve"], &moving[0]["artist"]], [&json!("MUSIC"), &json!(id(200)), &Value::Null, &Value::Null]);
    assert_eq!(each(moving, "words"), [
        "1 of 4 here · under a minute left · 2.0 MB/s", "Number 30 in line at somebody", "Waiting for somebody", "1 of 3 here, 2 not: timed out", "Nothing came: refused", "All here 11 minutes ago",
    ]);
    assert_eq!(each(moving, "percent"), [41, 0, 0, 33, 0, 100]);
    assert_eq!(moving[0]["facts"], "FLAC · 4 files · 120 MB · from somebody");
    assert_eq!(each(&moving[0]["files"], "words"), ["Here", "25%", "Number 4 in line", "Waiting"]);
    assert_eq!(each(&moving[0]["files"], "percent"), [100, 25, 0, 0]);
    assert_eq!(page["soulseek"], json!({"on": true, "words": "Signed in to Soulseek", "gone": false}));
}

#[test]
fn what_came_in_and_what_was_thrown_out() {
    let (_is, server) = nas(&[]);
    let page = told(&server);
    let came = &page["came"];
    assert_eq!(each(came, "title"), ["Weezer", "Pinkerton", "Maladroit", "Raditude", "A folder", "Green", "Red", "Hana", "Hana and 1 more"]);
    // Navidrome's own album, by its name and its artist. A name in front of other words is another album.
    assert_eq!(each(came, "album"), [&json!("al-1"), &json!("al-2"), &Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null, &json!("al-4"), &Value::Null]);
    assert_eq!(each(came, "words")[..7], ["", "In place of the copy you had", "Beside the copy you had", "2 songs joined the album you had", "", "Beside the copy you had: 3 songs did not fit into it", "You had all of its songs already"]);
    assert_eq!(each(came, "day")[..5], ["A minute ago", "An hour ago", "Yesterday", "December 12", "December 12"]);
    // One that is on its way back already is not sent back twice.
    assert_eq!(each(came, "undo")[..5], [true, true, false, false, true]);
    assert_eq!(came[2]["doing"], "Putting it back in the Inbox");
    // What could not be brought back says so, until it is tried again.
    assert_eq!(each(came, "failed")[..4], ["", "Couldn't undo it: that album is not in the library any more.", "", ""]);
    assert_eq!(page["out"], json!([
        {"id": "i:thrown", "title": "Label i:thrown", "words": "Thrown out yesterday · 1 song · 8 MB · 14 days left", "doing": "Putting it back", "failed": ""},
        {"id": "i:file", "title": "Label i:file", "words": "Taken out of a folder yesterday · 1 song · 8 MB · 1 day left", "doing": "", "failed": ""},
        {"id": "i:left", "title": "Label i:left", "words": "Left over after an import yesterday · 1 song · 8 MB · 1 day left", "doing": "", "failed": "a folder of that name is in the way."},
    ]));
    assert_eq!(page["days"], 14);
    assert_eq!(page["searches"], json!([
        {"id": id(70), "words": "mira vale", "line": "Searching · 1 person so far", "running": true}, {"id": id(71), "words": "weezer", "line": "250 people · yesterday", "running": false},
    ]));
    assert_eq!(page["busy"], true);
}

/// A song that joins an album from years ago: Navidrome's newest ones do not have it.
#[test]
fn what_went_into_an_old_album_has_its_cover_too() {
    let newest: Vec<Value> = (0..80).map(|n| json!({"id": format!("al-{n}"), "name": format!("New {n}"), "artist": "Somebody"})).collect();
    let is = FakeNavidrome::start(move |call: &Call| match call.path.as_str() {
        "/doctor/api/inbox" => Reply::json(r#"{"items":[]}"#),
        "/doctor/api/inbox/history" => Reply::json(&json!({"imports": [{"id": "h", "at": NOW.time, "name": "x", "albums": [{"albumartist": "Weezer", "album": "Pinkerton"}]}]}).to_string()),
        path if path.contains("getAlbumList2") => {
            let albums = if call.request_line.contains("type=newest") { json!(newest) } else { json!([{"id": "al-old", "name": "Pinkerton", "artist": "Weezer"}]) };
            Reply::json(&json!({"subsonic-response": {"status": "ok", "version": "1.16.1", "albumList2": {"album": albums}}}).to_string())
        }
        _ => Reply::page(404, "application/json", b"{}"),
    });
    let server = Server::new(&is.base, "joey-test", "zebra-7").unwrap();
    assert_eq!(told(&server)["came"][0]["album"], "al-old");
}

#[test]
fn one_of_the_two_may_be_out_of_reach() {
    let (_is, server) = nas(&["/atlas/"]);
    let page = told(&server);
    assert_eq!(page["waiting"].as_array().unwrap().len(), 10);
    assert_eq!([&page["moving"], &page["searches"], &page["soulseek"]], [&json!([]), &Value::Null, &json!({"on": false, "words": "Atlas says: slskd didn't answer.", "gone": true})]);
    let (_is, server) = nas(&["/doctor/"]);
    let page = told(&server);
    assert_eq!([&page["waiting"], &page["came"], &page["count"], &page["days"], &page["inbox_why"]], [&json!([]), &json!([]), &Value::Null, &Value::Null, &json!("Library Doctor says: It is starting.")]);
    assert_eq!(page["moving"].as_array().unwrap().len(), 6);
    let (_is, server) = nas(&["/doctor/", "/atlas/"]);
    assert_eq!(Inbox::default().ask(&server, &Fixes::default()).unwrap_err(), "Library Doctor says: It is starting.");
    assert_eq!(Inbox::default().count(&server).unwrap_err(), "Library Doctor says: It is starting.");
}

#[test]
fn what_seldom_changes_is_not_asked_for_each_time() {
    let (is, server) = nas(&[]);
    let (inbox, fixes) = (Inbox::default(), Fixes::default());
    let asked = |path: &str| is.calls().iter().filter(|call| call.path == path).count();
    for _ in 0..3 {
        inbox.ask(&server, &fixes).unwrap();
    }
    assert_eq!([asked("/doctor/api/inbox"), asked("/doctor/api/inbox/history"), asked("/doctor/api/bin")], [3, 1, 1]);
    // After something was done it is.
    inbox.tell(&server, &json!({"act": "out", "keys": ["old"]})).unwrap();
    inbox.ask(&server, &fixes).unwrap();
    assert_eq!([asked("/doctor/api/inbox/history"), asked("/doctor/api/bin")], [2, 2]);
}

#[test]
fn doctor_is_told_what_to_do_with_the_token_it_has_now() {
    let (is, server) = nas(&[]);
    let inbox = Inbox::default();
    let tell = |what: Value| inbox.tell(&server, &what);
    // It started again since: it is asked for its token once more, and told once more.
    assert_eq!(tell(json!({"act": "import", "key": "abc", "picks": {"0": id(9)}, "dup": "replace", "replace": ["460"]})).unwrap(), json!({"said": "Importing Weezer…"}));
    assert_eq!(sent(&is).last().unwrap(), &json!({"token": "token-2", "op": "inbox_import", "key": "abc", "choice": [format!("0={}", id(9))], "dup": "replace", "replace": ["460"], "set": []}));
    assert_eq!(sent(&is).len(), 2);
    tell(json!({"act": "import", "key": "abc", "picks": {"0": "asis", "1": "skip"}, "dup": "merge", "replace": ["460"]})).unwrap();
    tell(json!({"act": "ready", "keys": ["a", "b"]})).unwrap();
    tell(json!({"act": "look", "key": "abc", "words": "Weezer - Blue"})).unwrap();
    tell(json!({"act": "out", "keys": ["abc"]})).unwrap();
    tell(json!({"act": "out-file", "key": "abc", "file": "CD/01.flac"})).unwrap();
    tell(json!({"act": "apart", "key": "abc"})).unwrap();
    tell(json!({"act": "undo", "id": "h-1"})).unwrap();
    tell(json!({"act": "restore", "id": "i:1"})).unwrap();
    let token = "token-2";
    assert_eq!(sent(&is)[2..], [
        json!({"token": token, "op": "inbox_import", "key": "abc", "choice": ["0=asis", "1=skip"], "dup": "merge", "set": []}),
        json!({"token": token, "op": "inbox_import_best", "keys": ["a", "b"]}),
        json!({"token": token, "op": "inbox_lookup", "key": "abc", "artist": "Weezer", "album": "Blue"}),
        json!({"token": token, "op": "inbox_trash", "keys": ["abc"]}),
        json!({"token": token, "op": "inbox_trash_file", "key": "abc", "rel": "CD/01.flac"}),
        json!({"token": token, "op": "inbox_split", "key": "abc"}),
        json!({"token": token, "op": "inbox_undo", "id": "h-1"}),
        json!({"token": token, "op": "bin_restore", "id": "i:1"}),
    ]);
    // What it would not do, it says itself.
    assert_eq!(tell(json!({"act": "import", "key": "abc", "picks": {"0": id(9)}, "dup": "replace"})).unwrap_err(), "Nothing was replaced.");
    assert_eq!(tell(json!({"act": "undo", "id": "spotify"})).unwrap_err(), "That Spotify link isn't to an album.");
    let before = sent(&is).len();
    assert_eq!(tell(json!({"act": "undo", "id": "never"})).unwrap_err(), "Doctor restarted since this page loaded.");
    assert_eq!(sent(&is).len(), before + 2);
    assert!(tell(json!({"act": "import", "key": "abc", "picks": {}})).is_err() && tell(json!({"act": "everything"})).is_err());
    assert_eq!(sent(&is).len(), before + 2);
}

#[test]
fn a_search_says_which_copy_is_lossless() {
    let (is, server) = nas(&[]);
    let found = inbox::found(&server, &id(70)).unwrap();
    assert_eq!([&found["words"], &found["line"], &found["running"]], [&json!("weezer"), &json!("3 people answered so far"), &json!(true)]);
    assert_eq!([each(&found["lossless"], "quality"), each(&found["lossy"], "quality")], [vec!["FLAC 16/44.1", "FLAC 24/96", "FLAC 16/44.1"], vec!["MP3 320"]]);
    assert_eq!(each(&found["lossless"], "fine"), [false, true, false]);
    assert_eq!(each(&found["lossless"], "line"), ["Free now · 1.5 MB/s", "1 person in line", "12 people in line · 40 KB/s"]);
    assert_eq!([&found["lossless"][0]["facts"], &found["lossless"][2]["facts"]], ["10 songs · 41:40 · 300 MB", "1 song · 300 MB"]);
    // Where each stands in another order. Of two that are alike, the better one is first.
    assert_eq!(each(&found["lossless"], "order"), [&json!({"quality": 2, "size": 1, "speed": 1}), &json!({"quality": 0, "size": 0, "speed": 3}), &json!({"quality": 1, "size": 2, "speed": 2})]);
    assert_eq!(found["lossy"][0]["order"], json!({"quality": 3, "size": 3, "speed": 0}));
    // The one that is on its way already says so.
    assert_eq!(each(&found["lossless"], "state"), [&json!("active"), &Value::Null, &Value::Null]);
    assert_eq!(found["lossless"][0]["list"], json!([{"name": "01.flac", "size": "30 MB", "time": "3:25"}]));
    assert_eq!(inbox::found(&server, &id(99)).unwrap_err(), "Soulseek's answers to this search are gone. Search again.");
    // Only a search's own id is ever put in an address.
    let before = is.calls().len();
    assert!(inbox::found(&server, "../lib").is_err() && inbox::clear(&server, "everything").is_err());
    assert_eq!(is.calls().len(), before);
}

#[test]
fn soulseek_is_asked_only_what_was_pressed() {
    let (is, server) = nas(&[]);
    assert_eq!(inbox::search(&server, &json!({"words": "  weezer   -live "})).unwrap(), json!({"id": id(72), "words": "weezer -live"}));
    assert_eq!(inbox::search(&server, &json!({"artist": "AC/DC", "title": "Live - At Donington"})).unwrap()["words"], "AC DC Live At Donington");
    assert_eq!(inbox::search(&server, &json!({"words": "x"})).unwrap_err(), "Type at least three letters to search.");
    let whole = inbox::folder(&server, "somebody", "music\\Weezer").unwrap();
    assert_eq!([&whole["songs"], &whole["files"], &whole["facts"], &whole["others"]], [&json!(2), &json!(3), &json!("2 songs · 61 MB"), &json!([{"name": "cover.jpg", "size": "1 MB", "time": ""}])]);
    assert_eq!(inbox::take(&server, "somebody", "music\\Weezer", &id(72), true).unwrap(), json!({"said": "Did get."}));
    for act in ["stop", "again", "off"] {
        inbox::change(&server, act, "somebody", "music\\Weezer").unwrap();
    }
    assert!(inbox::change(&server, "get", "somebody", "music\\Weezer").is_err());
    for what in ["done", "searches", &id(72)] {
        inbox::clear(&server, what).unwrap();
    }
    let (user, dir) = ("somebody", "music\\Weezer");
    assert_eq!(sent(&is)[3..], [
        json!({"action": "browse", "user": user, "dir": dir}), json!({"action": "get", "user": user, "dir": dir, "search": id(72), "whole": true}),
        json!({"action": "cancel", "user": user, "dir": dir}), json!({"action": "retry", "user": user, "dir": dir}), json!({"action": "forget", "user": user, "dir": dir}),
        // Not all that is over: what failed can still be asked for again.
        json!({"action": "forget", "user": user, "dir": "music\\Done Just Now"}), json!({"action": "forget", "user": user, "dir": "music\\Done Long Ago"}),
        json!({"action": "clear-searches"}), json!({"action": "forget-search", "id": id(72)}),
    ]);
}

#[test]
fn a_folder_is_looked_at_track_by_track() {
    let (is, server) = nas(&[]);
    // What Navidrome has. It is only asked for when something of the folder is here already.
    let library = || json!([{"id": "al-other", "name": "Weezer", "artist": "Somebody Else", "year": 1994, "songs": 10}, {"id": "al-1", "name": "Weezer", "artist": "Weezer", "year": 1994, "songs": 10}]);
    let not_asked = || -> Value { panic!("nothing of it is here") };
    let page = inbox::review(&server, "abc123", library).unwrap();
    assert_eq!([&page["folder"], &page["facts"], &page["searched"], &page["waits"], &page["doing"]], [&json!("Weezer - Blue"), &json!("4 songs · FLAC 16/44.1 · 120 MB"), &json!("Weezer - Blue"), &json!(false), &json!("")]);
    assert_eq!(page["files"], json!([{"name": "CD/01.flac", "size": "30 MB", "song": true}, {"name": "cover.jpg", "size": "400 KB", "song": false}]));
    let album = &page["albums"][0];
    assert_eq!([&album["n"], &album["name"], &album["first"], &album["songs"]], [&json!(0), &json!("Blue Album"), &json!(id(9)), &json!(2)]);
    assert_eq!(each(&album["options"], "id"), [&json!(id(9)), &json!("2noRn2Aes5aoNVsU6iWThc"), &json!("asis")]);
    let first = &album["options"][0];
    assert_eq!([&first["facts"], &first["notes"], &first["sleeve"], &first["percent"]], [&json!("1994 · Geffen · US · CD"), &json!(["1 song missing", "1 file not on it", "1 on the wrong track", "album differs", "track title differs"]), &json!(id(60)), &json!(88)]);
    assert_eq!(first["tracks"], json!([
        {"at": "1", "title": "My Name Is Jonas", "time": "3:20", "file": "01.flac", "id": "CD/01.flac", "off": "", "astray": "", "gone": false},
        {"at": "2", "title": "No One Else", "time": "3:20", "file": "01 (1).flac", "id": "CD/01 (1).flac", "off": "11 s off", "astray": "A second copy of 1", "gone": false},
        {"at": "3", "title": "Buddy Holly", "time": "3:20", "file": null, "id": null, "off": "", "astray": "", "gone": false},
    ]));
    assert_eq!(first["others"], json!([{"file": "99 Bonus.flac", "id": "CD/99 Bonus.flac", "time": "3:21", "gone": false}]));
    // The one that is here has more songs than the folder, which is a part of it.
    assert_eq!([&first["have"], &first["dup"]], [&json!([{"id": 460, "title": "Weezer", "artist": "Weezer", "facts": "1994 · 10 songs · MP3 320", "more": true, "has": "", "whole": false, "album": "al-1"}]), &json!("merge")]);
    assert_eq!(page["ask"], json!([]));
    assert_eq!(album["options"][1]["dup"], "skip");
    let second = &album["options"][1];
    assert_eq!([&second["spotify"], &second["sleeve"], &second["facts"], &second["tracks"][0]["at"]], [&json!(true), &Value::Null, &json!("1994 · Geffen · US · CD · Deluxe"), &json!("2-1")]);
    assert_eq!(each(&album["options"][2]["tracks"], "title"), ["My Name Is Jonas", "No One Else"]);
    assert_eq!([&page["key"], &page["together"]], [&json!("abc123"), &json!(0)]);
    // While Navidrome does not have it, there is nothing to open.
    assert_eq!(inbox::review(&server, "abc123", || Value::Null).unwrap()["albums"][0]["options"][0]["have"][0]["album"], Value::Null);
    let whole = inbox::review(&server, "went1n", library).unwrap();
    assert_eq!([&whole["key"], &whole["together"]], [&json!("abc123"), &json!(4)], "a folder that went into another is answered for by that one");
    assert_eq!(inbox::review(&server, "gone", not_asked).unwrap(), json!({"gone": true}));
    let before = is.calls().len();
    assert_eq!([inbox::review(&server, "../state", not_asked).unwrap(), inbox::review(&server, "", not_asked).unwrap()], [json!({"gone": true}), json!({"gone": true})]);
    assert_eq!(is.calls().len(), before);
}

#[test]
fn what_doctor_cannot_tell_is_asked() {
    let is = FakeNavidrome::start(|call: &Call| match call.path.as_str() {
        "/doctor/api/state" => Reply::json(r#"{"token":"t"}"#),
        "/doctor/api/action" => Reply::json(r#"{"ok":true,"msg":"Importing…"}"#),
        _ => {
            let mut one = item();
            one["ask"] = json!([
                {"id": "t3", "rel": "03.flac", "title": "The Water Bearer", "length": 180.4, "is": {"title": "Aquarius", "index": 3, "medium": 1, "medium_index": 3, "length": 181.0}, "here": false},
                {"id": "t9", "rel": "09.flac", "title": "The Globe", "length": 114.0, "is": {"title": "W0RLD VISI0N", "index": 9, "medium": null, "medium_index": null, "length": 114.0}, "here": true},
            ]);
            Reply::json(&one.to_string())
        }
    });
    let server = Server::new(&is.base, "joey-test", "zebra-7").unwrap();
    assert_eq!(
        inbox::review(&server, "abc123", || Value::Null).unwrap()["ask"],
        json!([
            {"id": "03.flac", "says": "“The Water Bearer” (3:00) is as long as track 3, “Aquarius” (3:01)."},
            {"id": "09.flac", "says": "“The Globe” (1:54) is as long as track 9, “W0RLD VISI0N” (1:54). Your album has that one, so this file would go to the trash."},
        ])
    );
    let inbox = Inbox::default();
    let import = |dup: &str, same: Value| inbox.tell(&server, &json!({"act": "import", "key": "abc123", "picks": {"0": "asis"}, "dup": dup, "same": same})).unwrap();
    import("merge", json!(["03.flac"]));
    import("merge", json!([]));
    import("keep", json!(["03.flac"]));
    assert_eq!(sent(&is).iter().map(|one| one["same"].clone()).collect::<Vec<_>>(), [json!(["03.flac"]), Value::Null, Value::Null]);
}

#[test]
fn a_folder_that_is_looked_up_again_can_still_lose_a_file() {
    // Doctor looks a folder up anew after each file that is taken out of it, and that can be minutes.
    let review = |more: Value| {
        let is = FakeNavidrome::start(move |_: &Call| {
            let mut one = item();
            one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            Reply::json(&one.to_string())
        });
        let page = inbox::review(&Server::new(&is.base, "joey-test", "zebra-7").unwrap(), "abc123", || json!([])).unwrap();
        (page["waits"] == true, page["busy"] == true)
    };
    assert_eq!(review(json!({})), (false, false));
    assert_eq!(review(json!({"stale": true})), (true, false));
    assert_eq!(review(json!({"looking": true})), (true, false));
    assert_eq!(review(json!({"job": {"op": "import", "state": "queued"}})), (true, true));
    assert_eq!(review(json!({"job": {"op": "trash", "state": "running"}})), (true, true));
    assert_eq!(review(json!({"job": {"op": "import", "state": "failed", "msg": "Error: no."}})), (false, false));
}

#[test]
fn one_thing_that_takes_long_does_not_hold_up_the_next() {
    let is = FakeNavidrome::start_with_open_lines(|call: &Call| {
        if call.path == "/doctor/api/state" {
            return Reply::json(r#"{"token":"t"}"#);
        }
        if String::from_utf8_lossy(&call.body).contains("slow") {
            std::thread::sleep(Duration::from_secs(2));
        }
        Reply::json(r#"{"ok":true,"msg":"Moving 1 to the trash…"}"#)
    });
    let (server, inbox) = (Server::new(&is.base, "joey-test", "zebra-7").unwrap(), Inbox::default());
    let out = |key: &str| inbox.tell(&server, &json!({"act": "out", "keys": [key]})).unwrap();
    std::thread::scope(|scope| {
        let slow = scope.spawn(|| out("slow"));
        while !is.calls().iter().any(|call| call.path == "/doctor/api/action") {
            std::thread::sleep(Duration::from_millis(10));
        }
        out("next");
        assert!(!slow.is_finished(), "the second waited for the first");
        slow.join().unwrap();
    });
}

#[test]
fn two_presses_that_meet_an_old_token_both_end_well() {
    // Doctor started again since it gave its token: `old` is what it gave before.
    let started = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let again = started.clone();
    let is = FakeNavidrome::start_with_open_lines(move |call: &Call| {
        let now = if again.load(Ordering::SeqCst) { "new" } else { "old" };
        if call.path == "/doctor/api/state" {
            std::thread::sleep(Duration::from_millis(100));
            return Reply::json(&json!({"token": now}).to_string());
        }
        let said: Value = serde_json::from_slice(&call.body).unwrap();
        if said["token"] == now { Reply::json(r#"{"ok":true,"msg":"Moving 1 to the trash…"}"#) } else { Reply::page(409, "application/json", br#"{"ok":false,"stale":true,"msg":"Doctor restarted."}"#) }
    });
    let (server, inbox) = (Server::new(&is.base, "joey-test", "zebra-7").unwrap(), Inbox::default());
    let out = |key: &str| inbox.tell(&server, &json!({"act": "out", "keys": [key]}));
    out("first").unwrap();
    started.store(true, Ordering::SeqCst);
    std::thread::scope(|scope| {
        let all: Vec<_> = ["a", "b", "c"].into_iter().map(|key| scope.spawn(move || out(key))).collect();
        assert!(all.into_iter().all(|one| one.join().unwrap().is_ok()));
    });
    // Each was done once, none twice.
    let done: Vec<Value> = sent(&is).into_iter().filter(|one| one["token"] == "new").map(|one| one["keys"][0].clone()).collect();
    assert_eq!((done.len(), ["a", "b", "c"].iter().all(|key| done.contains(&json!(key)))), (3, true));
}

#[test]
fn one_two_three_while_the_page_is_asking_what_is_in_the_trash() {
    // Joey, Dec 29, 2026: "I can only delete one item and it blocks me out of downloading other ones." After each press the
    // page asks what is there now, and what is in the trash can take Doctor long. Nothing that is pressed waits for that.
    let is = FakeNavidrome::start_with_open_lines(|call: &Call| match call.path.as_str() {
        "/doctor/api/state" => Reply::json(r#"{"token":"t"}"#),
        "/doctor/api/action" => Reply::json(r#"{"ok":true,"msg":"Moving 1 to the trash…"}"#),
        "/doctor/api/bin" => {
            std::thread::sleep(Duration::from_secs(2));
            Reply::json(r#"{"batches":[]}"#)
        }
        _ => Reply::json("{}"),
    });
    let (server, inbox, fixes) = (Server::new(&is.base, "joey-test", "zebra-7").unwrap(), Inbox::default(), Fixes::default());
    let asked = || is.calls().iter().filter(|call| call.path == "/doctor/api/bin").count();
    std::thread::scope(|scope| {
        let page = scope.spawn(|| inbox.ask(&server, &fixes).unwrap());
        while asked() == 0 {
            std::thread::sleep(Duration::from_millis(10));
        }
        for what in [json!({"act": "out", "keys": ["one"]}), json!({"act": "out", "keys": ["two"]}), json!({"act": "import", "key": "three", "picks": {"0": "rel-1"}})] {
            inbox.tell(&server, &what).unwrap();
        }
        assert!(!page.is_finished(), "what was pressed waited for the page");
        page.join().unwrap();
    });
    // What was asked for before the presses is old by then: it is not used again.
    inbox.ask(&server, &fixes).unwrap();
    assert_eq!(asked(), 2);
    inbox.ask(&server, &fixes).unwrap();
    assert_eq!(asked(), 2);
}

/// Two playlists that asked for songs, on a pretend Atlas and Doctor of their own. `more` changes the bundles and Doctor's items.
fn asked_for(more: impl Fn(&mut Value, &mut Value) + Send + Sync + 'static) -> (FakeNavidrome, Server) {
    let song = |key: &str, state: &str, changed: i64, single: Value, more: Value| {
        let mut one = folder(key, state, NOW.time - changed, more);
        (one["files"], one["best"], one["single"]) = (1.into(), json!([best(1, 32, json!({"missing": 11}))]), single);
        one
    };
    let mut items = json!([
        song("b-ready", "look", 100, json!("ready"), json!({})), song("b-merge", "dupe", 200, json!("merge"), json!({})), song("b-look", "look", 300, json!("look"), json!({"song": "Rolling Stone", "job": {"op": "import", "state": "done", "msg": "Couldn't import it: it needs a look."}})), song("b-here", "dupe", 400, json!("here"), json!({})),
        song("b-new", "waiting", 500, json!(null), json!({})), song("both", "ready", 600, json!("ready"), json!({})), song("second", "ready", 700, json!("ready"), json!({"job": {"op": "import", "state": "queued"}})),
        song("alone", "ready", 800, json!("ready"), json!({"song": "By itself"})), song("alone-look", "look", 900, json!("look"), json!({})),
    ]);
    let mut bundles = json!([
        {"id": "pl-1", "name": "Night drive", "nd": "p-1", "of": 12, "came": 1, "coming": 4, "failed": 1, "keys": ["b-ready", "b-merge", "b-look", "b-here", "b-new", "both", "gone-since"]},
        {"id": "pl-2", "name": "Gone since", "nd": null, "of": 2, "came": 0, "coming": 0, "failed": 0, "keys": ["both", "second"]},
        {"id": "pl-3", "name": "Only on its way", "nd": "p-3", "of": 1, "came": 0, "coming": 1, "failed": 0, "keys": []},
        {"id": "pl-4", "name": "All in the first", "nd": "p-4", "of": 1, "came": 0, "coming": 0, "failed": 0, "keys": ["both"]},
    ]);
    more(&mut bundles, &mut items);
    let is = FakeNavidrome::start(move |call: &Call| match (call.request_line.split(' ').next().unwrap(), call.path.as_str()) {
        ("GET", "/doctor/api/inbox") if items.is_null() => Reply::page(502, "application/json", br#"{"msg":"It is starting."}"#),
        ("GET", "/doctor/api/inbox") => Reply::json(&json!({"trashDays": 14, "items": items}).to_string()),
        ("GET", "/doctor/api/state") => Reply::json(r#"{"token":"t"}"#),
        ("GET", "/atlas/api/wants") if bundles == "gone" => Reply::page(502, "application/json", b"{}"),
        ("GET", "/atlas/api/wants") => Reply::json(&json!({"items": [], "bundles": bundles}).to_string()),
        ("GET", "/atlas/api/slskd") => Reply::json(&soulseek().to_string()),
        ("POST", "/doctor/api/action") => Reply::json(r#"{"ok":true,"msg":"Importing 2 songs.","started":["b-ready","b-merge"],"left":[{"key":"a","why":"look"},{"key":"b","why":"here"},{"key":"c","why":"here"},{"key":"d","why":"waits"},{"key":"e","why":"gone"}]}"#),
        _ => Reply::page(404, "application/json", b"{}"),
    });
    let server = Server::new(&is.base, "joey-test", "zebra-7").unwrap();
    (is, server)
}

/// Joey, Dec 29, 2026: "the songs/searches will hold a trigger that will bundle them all under one import button."
#[test]
fn what_a_playlist_asked_for_is_one_bundle() {
    let (_is, server) = asked_for(|_, _| ());
    let page = told(&server);
    assert_eq!(page["bundles"], json!([
        {"id": "pl-1", "name": "Night drive", "list": "p-1", "words": "7 of 12 here · 4 on their way · 2 need a look · 1 not found", "keys": ["b-ready", "b-merge", "both"], "folders": ["b-ready", "b-merge", "b-look", "b-here", "b-new", "both"], "doing": "", "failed": "1 song didn't go in"},
        {"id": "pl-2", "name": "Gone since", "list": null, "words": "2 of 2 here", "keys": [], "folders": ["second"], "doing": "Importing 1", "failed": ""},
        {"id": "pl-3", "name": "Only on its way", "list": "p-3", "words": "0 of 1 here · 1 on its way", "keys": [], "folders": [], "doing": "", "failed": ""},
    ]));
    // A song alone is no album with eleven missing, and how alike it is to that album says nothing.
    let waiting = &page["waiting"];
    assert_eq!(each(waiting, "words"), ["Ready", "Joins the album you have", "Needs a look", "In your library already", "Being looked up", "Ready", "Ready", "Ready", "11 songs missing"]);
    assert_eq!(each(waiting, "bundle"), [&json!("pl-1"), &json!("pl-1"), &json!("pl-1"), &json!("pl-1"), &json!("pl-1"), &json!("pl-1"), &json!("pl-2"), &json!(null), &json!(null)]);
    assert_eq!([&waiting[0]["percent"], &waiting[4]["percent"], &waiting[7]["percent"]], [&json!(null), &json!(null), &json!(32)]);
    // In a bundle a folder goes by its song. By itself it goes by its album, as ever.
    let album = &waiting[0]["title"];
    assert_eq!([&waiting[2]["title"], &waiting[7]["title"]], [&json!("Rolling Stone"), album]);
    // This Doctor doesn't say yet which album a song goes into: then it is the one beets likes best, and called that.
    let (best, facts) = (json!(format!("Best match: {} · 2019", album.as_str().unwrap())), each(waiting, "facts"));
    assert_eq!(each(waiting, "into"), [&best, &best, &best, &best, &best, &best, &best, &Value::Null, &Value::Null]);
    assert!(!facts[2].as_str().unwrap().contains("2019") && !facts[2].as_str().unwrap().contains("1 song") && facts[7].as_str().unwrap().starts_with("2019 · 1 song"), "{facts:?}");
    // What stands by itself, and the bundle that waits, as one. The second one is being imported, and the third only on its way.
    assert_eq!([&page["ready"], &page["about"], &page["count"]], [&json!(["alone"]), &json!(["1 ready", "1 needs a look"]), &json!({"waiting": 3, "ready": 2})]);
    assert_eq!(Inbox::default().count(&server).unwrap(), page["count"]);
}

/// Joey, Dec 30, 2026, asked whether each song shows the album it will be imported into: "Yes, show it".
#[test]
fn a_song_of_a_bundle_says_which_album_it_goes_into() {
    let (_is, server) = asked_for(|_, items| {
        let goes = |album: &str, year: Value| json!({"album": album, "artist": "Can", "year": year, "rg": id(9)});
        for (at, into) in [(0, goes("Ege Bamyasi", json!(1972))), (1, goes("Tago Mago", json!(0))), (2, Value::Null), (3, goes("Cannibalism", json!(1978))), (7, goes("By itself", json!(1980)))] {
            items[at]["into"] = into;
        }
    });
    let waiting = &told(&server)["waiting"];
    let into = each(waiting, "into");
    // Where it needs a look nothing is settled. By itself a folder is an album, and says so.
    assert_eq!(into[..4], [&json!("Into Ege Bamyasi · 1972"), &json!("Into Tago Mago"), &json!(format!("Best match: {} · 2019", waiting[7]["title"].as_str().unwrap())), &json!("On Cannibalism · 1978")]);
    assert_eq!((into[7], &waiting[0]["artist"], &waiting[0]["sleeve"]), (&Value::Null, &json!("Can"), &json!(id(9))));
}

#[test]
fn a_bundle_goes_in_with_one_press_and_says_what_it_left() {
    let (is, server) = asked_for(|_, _| ());
    let said = Inbox::default().tell(&server, &json!({"act": "bundle", "keys": ["b-ready", "b-merge"]})).unwrap();
    assert_eq!(said, json!({"said": "Importing 2 songs. · Left: 1 needs a look, 2 are in your library already, 1 is not checked yet, 1 is not in the Inbox any more"}));
    assert_eq!(sent(&is), [json!({"token": "t", "op": "inbox_import_bundle", "keys": ["b-ready", "b-merge"]})]);
}

#[test]
fn without_one_of_the_two_there_is_no_bundle_to_import() {
    let as_ever = |server: &Server, bundles: Value| {
        let page = told(server);
        assert_eq!([&page["bundles"], &page["ready"], &page["count"]["waiting"]], [&bundles, &json!(["both", "alone"]), &json!(7)]);
        assert!(each(&page["waiting"], "bundle").iter().all(|one| one.is_null()) && page["waiting"][0]["words"] == "11 songs missing");
        assert_eq!(Inbox::default().count(server).unwrap(), page["count"]);
    };
    // An Atlas that knows of none, that does not know yet, or that does not answer.
    as_ever(&asked_for(|bundles, _| *bundles = json!([])).1, json!([]));
    as_ever(&asked_for(|bundles, _| *bundles = Value::Null).1, Value::Null);
    as_ever(&asked_for(|bundles, _| *bundles = "gone".into()).1, Value::Null);
    // A Doctor that can't say which of them can go in.
    as_ever(&asked_for(|_, items| items.as_array_mut().unwrap().iter_mut().for_each(|one| drop(one.as_object_mut().unwrap().remove("single")))).1, json!([]));
    // No Doctor at all: only what is on its way is known.
    let page = told(&asked_for(|_, items| *items = Value::Null).1);
    assert_eq!(each(&page["bundles"], "id"), ["pl-1", "pl-3"]);
    assert_eq!([&page["bundles"][0]["keys"], &page["bundles"][0]["folders"], &page["count"], &page["waiting"]], [&json!([]), &json!([]), &Value::Null, &json!([])]);
}

/// Atlas starts anew now and then. The badge is not to jump from 1 to 12 meanwhile.
#[test]
fn while_atlas_does_not_answer_the_bundles_are_as_it_told_them_last() {
    let (_is, there) = asked_for(|_, _| ());
    // Away, or just started: then it says null for as long as it does not know yet which folder is whose.
    for (_is, away) in [asked_for(|bundles, _| *bundles = "gone".into()), asked_for(|bundles, _| *bundles = Value::Null)] {
        let inbox = Inbox::default();
        let page = |server: &Server| inbox::told(&inbox.ask(server, &Fixes::default()).unwrap(), NOW);
        let (before, after) = (page(&there), page(&away));
        for part in ["bundles", "count", "ready", "about", "waiting"] {
            assert_eq!(after[part], before[part], "{part}");
        }
        assert_eq!(inbox.count(&away).unwrap(), before["count"]);
    }
}
