//! What Library Doctor found wrong in the library, in words and with what can be done about it, against a pretend Doctor.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]
#![recursion_limit = "256"]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::fixes::{self, Fixes};
use audio_probe::subsonic::Server;
use audio_probe::wishes::Now;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

/// December 24, 2026, 12:30 in New York.
const NOW: Now = Now { time: 1_798_133_400, ahead: -300 };

fn with(mut one: Value, more: Value) -> Value {
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

fn album(id: u64, artist: &str, title: &str, year: u64, more: Value) -> (String, Value) {
    let one = json!({"id": id, "artist": artist, "title": title, "year": year, "tracks": 10, "expected": 10, "formats": ["FLAC"], "bitdepth": 16, "samplerate": 44_100, "size": 300_000_000, "folder": format!("{artist}/({year}) {title}"), "wanted": false});
    (id.to_string(), with(one, more))
}

fn song(id: u64, album: u64, track: u64, title: &str, length: f64, detail: &str) -> Value {
    json!({"id": id, "album": album, "disc": 1, "track": track, "title": title, "artist": "Mira Vale", "format": "FLAC", "size": 30_000_000, "length": length, "exists": true, "path": format!("{title}.flac"), "check": "bad", "detail": detail})
}

fn state() -> Value {
    let albums: serde_json::Map<String, Value> = [
        album(1, "Mira Vale", "Glasswork", 2019, json!({"bitdepth": 24, "samplerate": 96_000})),
        album(2, "Weezer", "Weezer", 2001, json!({})),
        album(3, "Weezer", "Weezer", 1994, json!({"formats": ["MP3"], "size": 90_000_000, "tracks": 12})),
        album(4, "Aphex Twin", "Drukqs", 2001, json!({"formats": ["FLAC", "MP3"], "tracks": 6, "expected": 32})),
        album(5, "MF DOOM", "MM..FOOD", 2004, json!({"wanted": true, "tracks": 8})),
        album(6, "Zola", "Bare", 2011, json!({})),
        album(7, "Hana", "Twice", 1999, json!({"tracks": 9})),
        album(8, "Hana", "Twice", 1999, json!({"formats": ["MP3"]})),
    ]
    .into_iter()
    .collect();
    json!({
        "token": "token-1", "version": "2.22.0", "run": {"finished": NOW.time - 28_800, "files": 4776, "error": "", "running": false, "progress": "", "next": "04:30"}, "albums": albums,
        "findings": [
            {"album": 6, "found": [{"kind": "cover", "label": "No cover art in the folder or the files", "items": []}, {"kind": "order", "label": "Two or more tracks share number 3", "items": [song(61, 6, 3, "One", 100.0, "")]}, {"kind": "ndorder", "label": "x", "items": [song(61, 6, 3, "One", 100.0, "")]}]},
            {"album": 1, "found": [{"kind": "short", "label": "1 file is shorter than tagged", "items": [song(11, 1, 2, "Harbor", 249.0, "Plays 3:58 of 4:09")]}, {"kind": "decode", "label": "x", "items": [
                song(12, 1, 3, "Salt", 200.0, "Skips 1.2 s of audio at 2:10 and 3 more spots (invalid residual)"), song(13, 1, 4, "Rope", 3_900.0, "Cut off at 1:02:03 of 1:05:00"), song(14, 1, 5, "Lamp", 100.0, "No audio could be decoded (bad header)"),
                song(15, 1, 6, "Wick", 100.0, "Cuts out 0.6 s before the end"), song(16, 1, 7, "Tide", 100.0, "Skips 0.4 s of audio at 0:02"), song(17, 1, 8, "Hour", 100.0, "Took over 15 minutes to read"),
            ]}]},
            {"album": 2, "found": [{"kind": "short", "label": "1 file is shorter than tagged", "items": [song(21, 2, 3, "Hash Pipe", 186.5, "Plays 2:51 of 3:07")]}]},
        ],
        "incomplete": [
            {"album": 4, "missing": ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "16", "18", "19", "20", "21", "23", "24", "25", "26", "29", "30", "31"], "missingDiscs": 0, "have": 6, "of": 32, "titles": null},
            {"album": 5, "missing": [], "missingDiscs": 1, "have": 8, "of": 10, "titles": ["Kon Karne", "Kookies"]}, {"album": 1, "missing": ["9"], "missingDiscs": 0, "have": 8, "of": 9, "titles": ["Ember"]},
        ],
        "dupes": [{"key": "album:7-8", "why": ["Same artist + title"], "keep": 8, "albums": [7, 8], "fill": 2, "fills": {"7": 0, "8": 2}, "lack": {"7": [], "8": ["Low", "High"]}, "lost": []}],
        "trackDupes": [
            {"key": "track:41-42", "sameFile": false, "items": [with(song(41, 4, 22, "Nanou2", 205.0, ""), json!({"size": 11_683_054})), with(song(42, 4, 32, "Nanou2", 205.0, ""), json!({"format": "MP3", "size": 8_443_619}))]},
            {"key": "track:43-44", "sameFile": true, "items": [song(43, 4, 1, "Same", 205.0, ""), song(44, 4, 1, "Same", 205.0, "")]},
        ],
        "missing": [song(51, 6, 9, "Away", 100.0, "")], "broken": [song(52, 6, 8, "Hollow", 100.0, "")],
        "orphans": [{"path": "Nobody/Album", "files": 3, "size": 40_000_000}], "stray": [{"path": "Zola/odd.flac", "size": 20_000_000}], "leftovers": [{"path": "Zola/Old", "files": ["cover.jpg", "a.log", "b.cue", "c.txt", "d.nfo"]}, {"path": "Zola/None", "files": []}],
        "navidrome": {"missing": [{"id": "nd-1", "title": "Ghost", "artist": "Zola", "album": "Bare"}, {"id": "nd-2", "title": "Ghoul", "artist": "Zola", "album": "Bare"}]},
        "reports": [
            {"id": 8, "album": 2, "artist": "Weezer", "title": "Weezer", "kinds": ["badcover", "titles"], "note": "It is the blue one", "status": "open"}, {"id": 9, "album": 99, "artist": "Gone Now", "title": "Away", "kinds": ["other"], "note": "", "status": "open"},
            {"id": 7, "album": 3, "artist": "Weezer", "title": "Weezer", "kinds": ["short"], "note": "", "status": "fixed"},
        ],
        "intake": {
            "held": [{"id": "h1", "name": "Vale - Night", "when": NOW.time - 90_000, "total": 12, "bad": 2, "artist": "Mira Vale", "album": "Night", "files": [["01 Dusk.flac", "Cut off at 1:00 of 3:20"], ["02 Dawn.flac", "Skips 1.2 s of audio at 2:10 and 1 more spot"]]}, {"id": "h2", "name": "odd folder", "when": NOW.time - 60, "total": 1, "bad": 1, "artist": "", "album": "", "files": []}],
            "stuck": [{"name": "Weezer (Blue Album)", "songs": 0, "size": 0, "changed": NOW.time - 90_000, "settled": true}, {"name": "Half of it", "songs": 4, "size": 90_000_000, "changed": NOW.time - 60, "settled": false}, {"name": "All of it", "songs": 9, "size": 190_000_000, "changed": NOW.time - 7200, "settled": true}],
        },
        "english": {"albums": [{"album": 3}]},
    })
}

fn trash() -> Value {
    let one = |id: &str, label: &str, origin: &str, audio: u64| json!({"id": id, "label": label, "origin": origin, "created": NOW.time as f64 - 90_000.0, "daysLeft": 12.2, "audio": audio, "size": 90_000_000});
    json!({"batches": [
        one("l:1", "dupes Mira Vale - Glasswork", "library", 9), one("l:2", "merged into Palace - So Long Forever", "library", 0), one("l:3", "merged into Palace - So Long Forever", "library", 1), one("l:4", "Zola - Bare", "library", 1),
        one("l:5", "replaced Weezer - Weezer", "replace", 11), one("i:6", "Weezer", "inbox", 9), one("l:7", "download odd folder", "library", 1), one("l:8", "cover Zola - Bare", "library", 1),
    ]})
}

fn nas(told: impl Fn(usize) -> Value + Send + Sync + 'static) -> (FakeNavidrome, Server) {
    let asked = AtomicUsize::new(0);
    let is = FakeNavidrome::start(move |call: &Call| {
        let said: Value = serde_json::from_slice(&call.body).unwrap_or_default();
        let no = |status: u16, body: Value| Reply::page(status, "application/json", body.to_string().as_bytes());
        match (call.request_line.split(' ').next().unwrap(), call.path.as_str()) {
            ("GET", "/doctor/api/state") => match told(asked.fetch_add(1, Ordering::SeqCst)) {
                Value::Null => no(502, json!({"msg": "It is starting."})),
                state => Reply::json(&state.to_string()),
            },
            ("GET", "/doctor/api/inbox") => Reply::json(&json!({"running": {"op": "restore", "bid": "l:4"}, "queued": [], "recent": [{"op": "restore", "bid": "l:3", "state": "failed", "msg": "Error: its place is taken."}]}).to_string()),
            ("GET", "/doctor/api/bin") => Reply::json(&trash().to_string()),
            ("POST", "/doctor/api/action") if said["op"] == "album_fine" => Reply::json(r#"{"ok":true,"msg":"Marked as fine.","undo":{"op":"unignore","keys":["inc:4","want:4"]}}"#),
            ("POST", "/doctor/api/action") if said["op"] == "cover_add" => Reply::json(r#"{"ok":true,"msg":"Cover Art Archive has no front cover for this release.","undo":null}"#),
            ("POST", "/doctor/api/action") if said["op"] == "nd_remove" && said["id"] == "nd-1" => no(400, json!({"ok": false, "msg": "Couldn't reach Navidrome."})),
            ("POST", "/doctor/api/action") => Reply::json(r#"{"ok":true,"msg":"Done.","undo":null}"#),
            ("POST", "/atlas/api/wants") => Reply::json(r#"{"ok":true,"removed":1}"#),
            ("GET", path) if path.contains("getAlbumList2") => Reply::json(
                &json!({"subsonic-response": {"status": "ok", "version": "1.16.1", "albumList2": {"album": [
                    {"id": "al-1", "name": "Glasswork", "artist": "Mira Vale", "year": 2019, "coverArt": "al-1_c"}, {"id": "al-blue", "name": "Weezer", "artist": "Weezer", "year": 1994, "coverArt": "blue"}, {"id": "al-green", "name": "Weezer", "artist": "Weezer", "year": 2001, "coverArt": "green"},
                    {"id": "al-4", "name": "Drukqs (Remastered)", "artist": "Aphex Twin", "year": 2001},
                ]}}})
                .to_string(),
            ),
            ("GET", path) if path.contains("getAlbum") => Reply::json(
                &json!({"subsonic-response": {"status": "ok", "version": "1.16.1", "album": {"id": "al-1", "name": "Glasswork", "song": [
                    {"id": "s-1", "title": "Harbor", "track": 1, "artist": "Mira Vale"}, {"id": "s-2", "title": "Harbor (English)", "track": 2, "discNumber": 1, "artist": "Mira Vale"}, {"id": "s-3", "title": "Salt", "track": 3, "discNumber": 2, "artist": "Mira Vale"},
                ]}}})
                .to_string(),
            ),
            _ => no(404, json!({"error": "not found"})),
        }
    });
    let server = Server::new(&is.base, "joey-test", "zebra-7").unwrap();
    (is, server)
}

fn page() -> Value {
    let (_is, server) = nas(|_| state());
    fixes::told(&Fixes::default().ask(&server).unwrap(), NOW)
}

fn each<'a>(all: &'a Value, name: &str) -> Vec<&'a Value> {
    all.as_array().unwrap().iter().map(|one| &one[name]).collect()
}

fn sent(is: &FakeNavidrome) -> Vec<Value> {
    is.calls().iter().filter(|call| call.request_line.starts_with("POST")).map(|call| serde_json::from_slice(&call.body).unwrap()).collect()
}

/// What the keys of something say.
fn keys(one: &Value) -> Vec<&str> {
    one["keys"].as_array().unwrap().iter().map(|key| key["words"].as_str().unwrap()).collect()
}

#[test]
fn each_album_is_told_of_once_and_the_worst_comes_first() {
    let page = page();
    let albums = &page["albums"];
    // What waits for its clean copy is last, and is not counted. The copies are.
    assert_eq!(each(albums, "key"), ["a1", "a2", "a99", "a4", "a6", "a5"]);
    assert_eq!(page["count"], 6);
    assert_eq!(each(albums, "wanted"), [false, false, false, false, false, true]);
    // Two albums have the same name here: the year says which one it is. Where only one has it, another year does no harm.
    assert_eq!(each(albums, "album"), [&json!("al-1"), &json!("al-green"), &Value::Null, &json!("al-4"), &Value::Null, &Value::Null]);
    assert_eq!(each(albums, "cover"), [&json!("al-1_c"), &json!("green"), &Value::Null, &Value::Null, &Value::Null, &Value::Null]);
    assert_eq!(each(albums, "facts"), ["2019 · FLAC 24/96 · 10 songs", "2001 · FLAC 16/44.1 · 10 songs", "", "2001 · FLAC and MP3 · 6 songs", "2011 · FLAC 16/44.1 · 10 songs", "2004 · FLAC 16/44.1 · 8 songs"]);
    assert_eq!(albums[2]["title"], "Away");
    assert_eq!(page["about"], json!(["4,776 songs played through", "Last look 8 hours ago", "The next one is at 04:30"]));
    assert_eq!([&page["checking"], &page["busy"], &page["fixes"]], [&Value::Null, &json!(true), &json!(true)]);
}

#[test]
fn what_is_wrong_is_said_and_where_to_hear_it() {
    let page = page();
    let wrongs = &page["albums"][0]["wrongs"];
    assert_eq!(each(wrongs, "words"), ["6 songs skip or cut out", "1 song ends too early", "1 of 9 songs is missing"]);
    let songs = &wrongs[0]["songs"];
    assert_eq!(each(songs, "words"), ["Skips at 2:10, and 3 more times", "Ends at 1:02:03 instead of 1:05:00", "Nothing in it can be played", "Cuts out just before its end", "Skips at 0:02", "Took over 15 minutes to read"]);
    // A little before it, and never before the song.
    assert_eq!(each(songs, "from"), [&json!(124.0), &json!(3711.0), &Value::Null, &json!(88.0), &json!(0.0), &Value::Null]);
    assert_eq!(each(songs, "ends"), [false, true, false, true, false, false]);
    assert_eq!([&songs[0]["spot"], &songs[3]["spot"], &songs[2]["spot"]], [&json!(0.65), &json!(1.0), &Value::Null]);
    assert_eq!([&wrongs[1]["songs"][0]["words"], &wrongs[1]["songs"][0]["from"], &wrongs[1]["songs"][0]["track"]], [&json!("Ends at 3:58 instead of 4:09"), &json!(226.0), &json!(2)]);
    // With more than one thing on it each has a key of its own. That a file is fine can't be taken back, so it asks.
    assert_eq!(wrongs[1]["fine"]["what"], json!({"act": "fine-songs", "ids": [11]}));
    assert!(wrongs[1]["fine"]["sure"]["question"].as_str().unwrap().contains("this song alone"));
    assert_eq!([&wrongs[2]["fine"]["what"], &wrongs[2]["fine"]["sure"]], [&json!({"act": "fine-one", "key": "inc:1"}), &Value::Null]);
    assert_eq!(keys(&page["albums"][0]), ["Get a clean copy", "It's fine"]);

    let other = &page["albums"][4]["wrongs"];
    assert_eq!(each(other, "words"), ["It has no cover", "The track numbers are off", "Navidrome plays it in another order"]);
    assert_eq!([keys(&other[0]), keys(&other[1]), keys(&other[2])], [vec!["Get one"], vec![], vec!["Have Navidrome look again"]]);
    assert_eq!([&other[1]["note"], &other[1]["songs"][0]["title"], &other[1]["songs"][0]["from"]], [&json!("Two or more tracks share number 3"), &json!("One"), &Value::Null]);
    // There is nothing wrong with the files, so another copy would not help.
    assert_eq!(keys(&page["albums"][4]), ["It's fine"]);

    let reported = &page["albums"][1]["wrongs"];
    assert_eq!(each(reported, "words"), ["1 song ends too early", "You reported it"]);
    assert_eq!([&reported[1]["note"], &reported[1]["quote"], &reported[1]["fine"]], [&json!("The wrong cover · Titles or names are wrong"), &json!("It is the blue one"), &Value::Null]);
    // The album it was about is not in the library any more: there is nothing to get in its place.
    assert_eq!([keys(&page["albums"][2]), keys(&page["albums"][2]["wrongs"][0])], [["It's fine"], ["It is fixed"]]);
}

#[test]
fn what_an_album_lacks() {
    let page = page();
    let (numbers, disc) = (&page["albums"][3]["wrongs"][0], &page["albums"][5]["wrongs"][0]);
    assert_eq!([&numbers["words"], &numbers["names"]], [&json!("26 of 32 songs are missing"), &json!(["Numbers 1 to 14, 16, 18 to 21, 23 to 26, 29 to 31"])]);
    let squares: Vec<usize> = numbers["squares"].as_array().unwrap().iter().enumerate().filter(|(_, here)| **here == true).map(|(at, _)| at + 1).collect();
    assert_eq!(squares, [15, 17, 22, 27, 28, 32]);
    assert_eq!(numbers["far"], 0.1875);
    assert_eq!(keys(&page["albums"][3]), ["Get the whole album", "It's fine"]);
    // Which ones of a disc are missing is not told by their number.
    assert_eq!([&disc["words"], &disc["note"], &disc["names"], &disc["squares"]], [&json!("2 of 10 songs are missing"), &json!("A whole disc of it is not here."), &json!(["Kon Karne", "Kookies"]), &Value::Null]);
    assert_eq!(keys(&page["albums"][5]), ["Take it off the wishlist", "It's fine"]);
}

#[test]
fn an_album_that_is_there_twice() {
    let page = page();
    let group = &page["copies"][0];
    assert_eq!([&group["title"], &group["artist"], &group["keys"][0]["what"]], [&json!("Twice"), &json!("Hana"), &json!({"act": "fine-one", "key": "album:7-8"})]);
    // Doctor's pick first, though it lacks two songs: they go into it.
    assert_eq!(each(&group["copies"], "facts"), ["1999 · MP3 · 10 songs · 300 MB", "1999 · FLAC 16/44.1 · 9 songs · 300 MB"]);
    assert_eq!(each(&group["copies"], "note"), ["Without 2 songs the other has", "It has every song"]);
    let (pick, other) = (&group["copies"][0], &group["copies"][1]);
    assert_eq!([keys(pick), keys(other)], [vec!["Keep it, with 2 more songs", "Keep only this one"], vec!["Keep only this one"]]);
    assert_eq!(pick["keys"][0]["what"], json!({"act": "keep", "key": "album:7-8", "id": 8, "merge": true}));
    assert_eq!(pick["keys"][0]["sure"]["question"], "2 songs move into this copy. The other copy goes to the trash, and can be put back from there for two weeks.");
    assert_eq!(pick["keys"][1]["sure"]["question"], "The other copy goes to the trash, and can be put back from there for two weeks. 2 songs this copy does not have go with it: Low, High.");
    // What takes something away asks first, and says so in red.
    assert!(group["copies"].as_array().unwrap().iter().flat_map(|copy| copy["keys"].as_array().unwrap()).all(|key| key["danger"] == true && key["sure"]["warning"] == "One copy goes"));
}

#[test]
fn the_other_things_are_listed_by_what_they_are() {
    let page = page();
    let parts = &page["parts"];
    assert_eq!(each(parts, "name"), ["twice", "held", "stuck", "gone", "empty", "unknown", "bare", "ghosts"]);
    assert_eq!(each(parts, "count"), [2, 2, 3, 1, 1, 2, 2, 2]);
    let twice = &parts[0]["rows"];
    assert_eq!(each(&twice[0]["lines"], "words"), ["FLAC · 12 MB · number 22 on Drukqs", "MP3 · 8 MB · number 32 on Drukqs"]);
    assert_eq!(twice[0]["lines"][1]["keys"][0]["what"], json!({"act": "out", "id": 42, "others": [41]}));
    assert_eq!([&twice[0]["lines"][1]["keys"][0]["sign"], &twice[0]["lines"][1]["keys"][0]["sure"]["question"]], [&json!("bin"), &json!("The MP3 of Nanou2 goes to the trash. It can be put back for two weeks.")]);
    // Throwing out one of two entries for one file would leave the other without it.
    assert_eq!(twice[1]["lines"][1]["keys"][0]["what"], json!({"act": "off", "id": 44}));
    let held = &parts[1]["rows"];
    assert_eq!(each(held, "words"), ["Mira Vale · 2 of 12 files are damaged · came yesterday", "1 of 1 file is damaged · came a minute ago"]);
    assert_eq!(each(&held[0]["lines"], "words"), ["01 Dusk.flac · Ends at 1:00 instead of 3:20", "02 Dawn.flac · Skips at 2:10, and once more"]);
    assert_eq!([keys(&held[0]), keys(&held[1])], [vec!["Get a clean copy", "Import it anyway", "Throw it out"], vec!["Import it anyway", "Throw it out"]]);
    let stuck = &parts[2]["rows"];
    assert_eq!(each(stuck, "words"), ["There is no music in it · since yesterday", "4 songs · 90 MB · its files may still be coming", "9 songs · 190 MB · since 2 hours ago"]);
    // Nothing is done to one that may still be on its way.
    assert_eq!([keys(&stuck[0]), keys(&stuck[1]), keys(&stuck[2])], [vec!["Throw it out"], vec![], vec!["Send it on to the Inbox", "Throw it out"]]);
    assert_eq!(each(&parts[6]["rows"], "words"), ["cover.jpg, a.log, b.cue and 2 more", "Nothing in it"]);
    // All of them means those that are on the page. Their plays go with them, so one asks too.
    let (all, one) = (&parts[7]["keys"][0], &parts[7]["rows"][0]["keys"][0]);
    assert_eq!([&all["words"], &all["what"]], [&json!("Take them all off"), &json!({"act": "ghosts", "ids": ["nd-1", "nd-2"]})]);
    assert_eq!(all["sure"]["question"], "2 songs go from Navidrome's list, and how often you played them goes too. No file is touched.");
    assert_eq!([&one["what"], &one["sure"]["question"]], [&json!({"act": "ghost", "id": "nd-1"}), &json!("Ghost goes from Navidrome's list, and how often you played it goes too. No file is touched.")]);
}

#[test]
fn what_was_taken_out_can_be_put_back() {
    let page = page();
    let out = &page["out"];
    assert_eq!(each(out, "title"), ["Mira Vale - Glasswork", "Palace - So Long Forever", "Zola - Bare"]);
    assert_eq!(out[0]["words"], "Taken out yesterday · 9 songs · 90 MB · 13 days left");
    assert_eq!(out[1]["words"], "Left over from a merge yesterday · 1 song · 90 MB · 13 days left");
    assert_eq!(each(out, "failed"), ["", "its place is taken.", ""]);
    assert_eq!(each(out, "doing"), ["", "", "Putting it back"]);
    assert_eq!(out[0]["id"], "l:1");
}

#[test]
fn doctor_is_told_what_was_pressed_and_it_can_be_taken_back() {
    let (is, server) = nas(|_| state());
    let doctor = Fixes::default();
    doctor.ask(&server).unwrap();
    let tell = |what: Value| doctor.tell(&server, &what);
    assert_eq!(tell(json!({"act": "fine", "aid": 4})).unwrap(), json!({"said": "Marked as fine.", "undo": {"act": "unfine", "keys": ["inc:4", "want:4"]}}));
    assert_eq!(tell(json!({"act": "unfine", "keys": ["inc:4", "want:4"]})).unwrap()["undo"], Value::Null);
    assert_eq!(tell(json!({"act": "fine-one", "key": "inc:1"})).unwrap()["undo"], json!({"act": "unfine", "keys": ["inc:1"]}));
    assert_eq!(tell(json!({"act": "fine-songs", "ids": [11, 12]})).unwrap()["undo"], Value::Null);
    assert_eq!(tell(json!({"act": "clean", "aid": 1})).unwrap(), json!({"said": "", "undo": null}));
    tell(json!({"act": "unclean", "aid": 1})).unwrap();
    tell(json!({"act": "keep", "key": "album:7-8", "id": 8, "merge": true})).unwrap();
    // What it could not do is an error, also when it says so as if all were well.
    assert_eq!(tell(json!({"act": "cover", "aid": 6})).unwrap_err(), "Cover Art Archive has no front cover for this release.");
    assert_eq!(tell(json!({"act": "ghost", "id": "nd-1"})).unwrap_err(), "Couldn't reach Navidrome.");
    // All that are on the page, one by one, until one can't go.
    assert_eq!(tell(json!({"act": "ghosts", "ids": ["nd-2", "nd-3"]})).unwrap(), json!({"said": "2 songs are off Navidrome's list.", "undo": null}));
    assert_eq!(tell(json!({"act": "ghosts", "ids": ["nd-2", "nd-1", "nd-3"]})).unwrap_err(), "Only 1 of 3 went: Couldn't reach Navidrome.");
    assert_eq!(tell(json!({"act": "empty_trash"})).unwrap_err(), "Doctor does not know how to do that.");
    let said = sent(&is);
    assert_eq!(each(&json!(said), "op"), [&json!("album_fine"), &json!("unignore"), &json!("ignore"), &json!("file_ok"), &json!("want_clean"), &Value::Null, &json!("keep_album"), &json!("cover_add"), &json!("nd_remove"), &json!("nd_remove"), &json!("nd_remove"), &json!("nd_remove"), &json!("nd_remove")]);
    assert_eq!(each(&json!(said[9..]), "id"), ["nd-2", "nd-3", "nd-2", "nd-1"]);
    assert!(said.iter().all(|one| one["token"] == "token-1" || one["action"] == "remove"));
    assert_eq!(said[5], json!({"action": "remove", "ref": "a1"}));
    assert_eq!([&said[6]["id"], &said[6]["merge"], &said[3]["ids"]], [&json!(8), &json!(true), &json!([11, 12])]);
}

#[test]
fn doctor_is_not_asked_for_everything_each_time() {
    let states = |is: &FakeNavidrome| is.calls().iter().filter(|call| call.path == "/doctor/api/state").count();
    let (is, server) = nas(|_| state());
    let doctor = Fixes::default();
    assert_eq!(doctor.count(&server).unwrap(), json!({"count": 6}));
    let all = doctor.ask(&server).unwrap();
    doctor.ask(&server).unwrap();
    assert_eq!(states(&is), 1);
    // What it is told with stays on this side.
    assert!(!all.to_string().contains("token-1"));
    // After it was told something, what it said before does not hold.
    doctor.tell(&server, &json!({"act": "fine", "aid": 4})).unwrap();
    doctor.ask(&server).unwrap();
    assert_eq!(states(&is), 2);
    // It was asked to look through everything: it may take a moment to begin, and says how far it is.
    assert_eq!(doctor.tell(&server, &json!({"act": "check"})).unwrap()["said"], "Doctor is looking through the library.");
    assert_eq!(fixes::told(&doctor.ask(&server).unwrap(), NOW)["checking"], "Doctor is looking through the library");
    let (_is, server) = nas(|_| with(state(), json!({"run": {"running": true, "progress": "Playing through file 3 of 10", "files": 0}})));
    let page = fixes::told(&Fixes::default().ask(&server).unwrap(), NOW);
    assert_eq!([&page["checking"], &page["busy"], &page["about"]], [&json!("Playing through file 3 of 10"), &json!(true), &json!([])]);
    // Without Doctor there is nothing to show.
    let (_is, server) = nas(|_| Value::Null);
    assert_eq!(Fixes::default().ask(&server).unwrap_err(), "Library Doctor says: It is starting.");
    assert_eq!(Fixes::default().count(&server).unwrap_err(), "Library Doctor says: It is starting.");
    // With nothing wrong there is nothing in any of the lists.
    let (_is, server) = nas(|_| json!({"token": "t", "albums": {}, "findings": [], "run": {}}));
    let page = fixes::told(&Fixes::default().ask(&server).unwrap(), NOW);
    assert_eq!([&page["count"], &page["albums"], &page["copies"], &page["parts"]], [&json!(0), &json!([]), &json!([]), &json!([])]);
}

/// A song must not lose its repair, nor the page what was taken out, because one of the three does not answer once.
#[test]
fn what_does_not_answer_once_is_as_it_was_told_last() {
    let (bins, repairs) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let is = FakeNavidrome::start(move |call: &Call| match call.path.as_str() {
        "/doctor/api/state" => Reply::json(&state().to_string()),
        "/doctor/api/bin" if bins.fetch_add(1, Ordering::SeqCst) == 0 => Reply::json(&trash().to_string()),
        "/atlas/api/repair" if repairs.fetch_add(1, Ordering::SeqCst) == 0 => Reply::json(r#"{"repairs":[{"song":11,"state":"checking"}]}"#),
        _ => Reply::page(502, "application/json", b"{}"),
    });
    let server = Server::new(&is.base, "joey-test", "zebra-7").unwrap();
    let fixes = Fixes::default();
    let page = || fixes::told(&fixes.ask(&server).unwrap(), NOW);
    let (first, then) = (page(), page());
    assert_eq!([&first, &then].map(|page| each(&page["out"], "title").len()), [3, 3]);
    let repair = |page: &Value| page["albums"][0]["wrongs"][1]["songs"][0]["repair"]["state"].clone();
    assert_eq!([repair(&first), repair(&then)], ["checking", "checking"]);
}

#[test]
fn the_albums_are_read_again_once_they_are_too_old() {
    let (is, server) = nas(|_| state());
    let fixes = Fixes::default();
    let read = || is.calls().iter().filter(|call| call.path.contains("getAlbumList2")).count();
    let all = fixes.albums(&server, Duration::from_secs(300));
    assert_eq!((all.as_array().unwrap().len(), read()), (4, 1));
    // The same ones do for the page of the fixes. The page of a download, after an import, has to have them new.
    fixes.albums(&server, Duration::from_secs(300));
    assert_eq!(read(), 1);
    assert_eq!((fixes.albums(&server, Duration::ZERO), read()), (all, 2));
}

#[test]
fn a_song_is_found_by_its_place_and_its_title() {
    let (_is, server) = nas(|_| state());
    let hear = |disc: u32, track: u32, title: &str| fixes::hear(&server, &json!({"album": "al-1", "disc": disc, "track": track, "title": title})).map(|song| song["id"].clone());
    // Navidrome adds the English name behind the title.
    assert_eq!(hear(1, 2, "Harbor").unwrap(), "s-2");
    assert_eq!(hear(1, 9, "Salt").unwrap(), "s-3");
    assert_eq!(hear(2, 3, "Another title").unwrap(), "s-3");
    assert_eq!(hear(1, 7, "Nobody").unwrap_err(), "Navidrome does not have this song.");
}

/// A Doctor that takes its time to tell what it found, and says 502 while `down`.
fn slow_doctor(down: Arc<AtomicBool>) -> (FakeNavidrome, Arc<Server>) {
    let is = FakeNavidrome::start_with_open_lines(move |call: &Call| match call.path.as_str() {
        "/doctor/api/state" => {
            thread::sleep(Duration::from_millis(600));
            if down.load(Ordering::SeqCst) { Reply::page(502, "application/json", br#"{"msg":"It is starting."}"#) } else { Reply::json(&state().to_string()) }
        }
        "/doctor/api/action" => Reply::json(r#"{"ok":true,"msg":"Done.","undo":null}"#),
        "/rest/getAlbumList2" => {
            thread::sleep(Duration::from_millis(600));
            Reply::ok(r#""albumList2":{"album":[{"id":"al-1","name":"Glasswork"}]}"#)
        }
        _ => Reply::json("{}"),
    });
    let server = Arc::new(Server::new(&is.base, "joey-test", "zebra-7").unwrap());
    (is, server)
}

#[test]
fn a_press_does_not_wait_for_what_doctor_is_still_telling() {
    let (is, server) = slow_doctor(Arc::default());
    let asked = |path: &str| is.calls().iter().filter(|call| call.path == path).count();
    let doctor = Fixes::default();
    let count = || doctor.count(&server).unwrap();
    let albums = || doctor.albums(&server, Duration::from_secs(300));
    // From here on it has its token.
    count();
    doctor.tell(&server, &json!({"act": "fine", "aid": 4})).unwrap();
    thread::scope(|all| {
        let (told, listed) = (all.spawn(count), all.spawn(albums));
        thread::sleep(Duration::from_millis(150));
        let began = Instant::now();
        doctor.tell(&server, &json!({"act": "off", "id": 4})).unwrap();
        assert!(began.elapsed() < Duration::from_millis(300), "{:?}", began.elapsed());
        assert_eq!((told.join().unwrap(), listed.join().unwrap().as_array().unwrap().len()), (json!({"count": 6}), 1));
    });
    assert_eq!((asked("/doctor/api/state"), asked("/rest/getAlbumList2")), (2, 1));
    // That was from before the press: it is asked again. And then not any more.
    (count(), count(), albums(), albums());
    assert_eq!((asked("/doctor/api/state"), asked("/rest/getAlbumList2")), (3, 2));
}

#[test]
fn whoever_asks_while_doctor_is_asked_has_the_same_answer() {
    let (is, server) = slow_doctor(Arc::new(AtomicBool::new(true)));
    let doctor = Fixes::default();
    thread::scope(|all| {
        let asks: Vec<_> = (0..4).map(|_| all.spawn(|| doctor.count(&server))).collect();
        assert!(asks.into_iter().all(|ask| ask.join().unwrap() == Err("Library Doctor says: It is starting.".to_string())));
    });
    assert_eq!(is.calls().len(), 1);
}
