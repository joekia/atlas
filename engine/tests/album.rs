//! An album's own settings, in words, against a pretend Doctor that answers as the real one does.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]
#![recursion_limit = "256"]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use audio_probe::album::{self, Albums, Done, Moved};
use audio_probe::browse;
use audio_probe::notices::{Asked, Heard, List};
use audio_probe::queue::Queue;
use audio_probe::subsonic::{Marks, Server};
use audio_probe::wishes::Now;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

/// December 24, 2026, 12:30 in New York.
const NOW: Now = Now { time: 1_798_133_400, ahead: -300 };
const ID: &str = "3f2a";

fn no(status: u16, answer: &Value) -> Reply {
    Reply::page(status, "application/json", answer.to_string().as_bytes())
}

fn weezer() -> Value {
    json!({
        "ok": true, "id": ID, "aid": 412, "title": "Weezer", "disambig": "", "artist": "Weezer", "year": 1994, "songs": 10, "size": 980_418_560_u64, "format": "FLAC", "folder": "Weezer/(1994) Weezer",
        "cover": {"shown": "moving", "moving": {"seconds": 15.0, "bytes": 7_759_462, "side": 1080, "picture": "api/album/picture/own-5e0c.jpg"}, "still": {"side": 1425, "bytes": 412_038, "picture": "api/album/picture/own-91b2.jpg", "inside": false}},
        "release": null, "imported": NOW.time - 86_400, "how": "files", "job": null,
    })
}

fn job(job: &str, kind: &str, state: &str, words: &str, more: &Value) -> Value {
    let mut one = json!({"job": job, "kind": kind, "title": "Weezer", "artist": "Weezer", "state": state, "words": words, "album_id": ID, "before": ID, "when": NOW.time - 30, "undo": state == "done", "until": NOW.time + 86_400 * 14, "undoes": null, "moving": false});
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

fn find(key: &str, more: &Value) -> Value {
    let mut one = json!({"key": key, "name": "Weezer (Deluxe Edition)", "source": "Apple Music", "artist": "Weezer", "year": "2004", "songs": 24, "moves": true, "side": 3000, "still": format!("api/album/picture/412-{key}-still.jpg"), "film": format!("api/album/picture/412-{key}-film.jpg"), "now": false});
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

/// Doctor with the album above, and with the jobs in the list.
fn doctor(jobs: Arc<Mutex<Value>>) -> FakeNavidrome {
    let looks = AtomicUsize::new(0);
    FakeNavidrome::start(move |call: &Call| {
        let about = format!("/doctor/api/album/{ID}");
        let said: Value = serde_json::from_slice(&call.body).unwrap_or_default();
        match call.path.as_str() {
            "/doctor/api/state" => Reply::json(r#"{"token":"token-0"}"#),
            "/doctor/api/album/jobs" => Reply::json(&jobs.lock().unwrap().to_string()),
            path if path == about => Reply::json(&weezer().to_string()),
            path if path == format!("{about}/folder") && call.param("title") == Some("") => no(404, &json!({"ok": false, "why": "title", "msg": "The album needs a title."})),
            path if path == format!("{about}/folder") => Reply::json(&json!({"ok": true, "folder": format!("Weezer/(1994) Weezer [{}]", call.param("disambig").unwrap()), "moves": true}).to_string()),
            path if path == format!("{about}/covers") => Reply::json(&match looks.load(Ordering::SeqCst) {
                0 => json!({"ok": true, "looking": false, "looked": null, "until": null, "why": null, "finds": []}),
                _ => json!({"ok": true, "looking": false, "looked": NOW.time + 720, "until": NOW.time + 720 + 86_400 * 30, "why": "MusicBrainz did not answer.", "finds": [find("us-1", &json!({})), find("mb-2", &json!({"source": "MusicBrainz", "year": null, "songs": null, "moves": false, "side": 1200, "film": null}))]}),
            }.to_string()),
            path if path == format!("{about}/releases") => Reply::json(&json!({"ok": true, "looking": true, "looked": NOW.time, "words": null, "why": null, "finds": [
                {"key": "r-1", "percent": 96, "artist": "Weezer", "title": "Weezer", "facts": "1994 · DGC · US · CD · 10 songs", "songs": 10, "source": "MusicBrainz", "more": 0, "fewer": false, "now": true, "no": null},
                {"key": "r-2", "percent": 71, "artist": "Weezer", "title": "Weezer", "facts": "2004 · 24 songs", "songs": 24, "source": "MusicBrainz", "more": 14, "fewer": false, "now": false, "no": null},
                {"key": "r-3", "percent": 40, "artist": "Weezer", "title": "Weezer", "facts": "8 songs", "songs": 8, "source": "MusicBrainz", "more": 0, "fewer": true, "now": false, "no": "It has fewer songs than there are here."},
                {"key": "r-4", "percent": 40, "artist": "Weezer", "title": "Weezer", "facts": "10 songs", "songs": 10, "source": "MusicBrainz", "more": 0, "fewer": false, "now": false, "no": "“Jamie” is on no track of it."},
            ]}).to_string()),
            path if path == format!("{about}/changes") && call.param("key") == Some("old") => no(404, &json!({"ok": false, "why": "key", "msg": "That release isn't in the list any more. Look again."})),
            path if path == format!("{about}/changes") => {
                let folder = if call.param("key") == Some("moves") { "Weezer/(1994) Weezer [Blue Album]" } else { "Weezer/(1994) Weezer" };
                Reply::json(&json!({"ok": true, "changes": [{"what": "Release", "song": null, "old": null, "new": "MusicBrainz · 1994 · DGC · US"}, {"what": "Song 5", "song": 5, "old": "Undone", "new": "Undone – The Sweater Song"}], "more": 12, "folder": {"old": "Weezer/(1994) Weezer", "new": folder}, "stays": ["Hearts, ratings, plays, playlists, the date added", "Your cover", "Lyrics"]}).to_string())
            }
            "/doctor/api/album/gone" => no(404, &json!({"ok": false, "why": "gone", "msg": "Navidrome doesn't have this album any more."})),
            path if path.starts_with("/doctor/api/album/picture/") => if path.ends_with("own-5e0c.jpg") { Reply::page(200, "image/jpeg", b"\xff\xd8\xff\xe0picture") } else { no(404, &json!({"ok": false})) },
            "/doctor/api/action" => match said["op"].as_str().unwrap() {
                "album_set_covers" => {
                    looks.fetch_add(1, Ordering::SeqCst);
                    Reply::json(r#"{"ok":true,"msg":"Looking for covers.","looking":true}"#)
                }
                "album_set_releases" => Reply::json(r#"{"ok":true,"msg":"Looking.","looking":true}"#),
                "album_set_cover" => no(400, &json!({"ok": false, "why": "two", "msg": "Navidrome shows two albums as this one."})),
                // The title is what it is called from then on, and looks like a refusal.
                "album_set_name" => Reply::json(&json!({"ok": true, "msg": "Nothing Was the Same is being renamed.", "job": job("j-9", "name", "waits", "Starts in a moment", &json!({}))}).to_string()),
                other => panic!("nobody asks for {other}"),
            },
            path => no(404, &json!({"error": format!("nothing at {path}")})),
        }
    })
}

fn nothing_done() -> Arc<Mutex<Value>> {
    Arc::new(Mutex::new(json!({"ok": true, "now": null, "next": [], "done": []})))
}

fn sign_in(is: &FakeNavidrome) -> Server {
    Server::new(&is.base, "joey-test", "zebra-7").unwrap()
}

#[test]
fn what_an_album_has_now_is_told_in_words() {
    let jobs = nothing_done();
    jobs.lock().unwrap()["done"] = json!([
        job("j-3", "cover", "failed", "Apple did not answer.", &json!({})), job("j-2", "cover", "done", "Weezer has a new cover", &json!({})), job("j-1", "name", "done", "Weezer is now Weezer", &json!({"album_id": "another"})),
    ]);
    let is = doctor(jobs);
    let (server, albums) = (sign_in(&is), Albums::default());
    let told = albums.told(&server, ID, NOW).unwrap();
    assert_eq!(told["disambig"], Value::Null);
    assert_eq!(told["facts"], "10 songs · FLAC · 980 MB");
    assert_eq!(
        told["cover"],
        json!({"shown": "moving", "where": "In the folder", "facts": "Moves · 15 s · 7.8 MB",
               "moving": {"seconds": 15.0, "bytes": 7_759_462, "side": 1080, "picture": "/album-cover/picture/own-5e0c.jpg", "facts": "Shown · 15 s · 7.8 MB"},
               "still": {"side": 1425, "bytes": 412_038, "inside": false, "picture": "/album-cover/picture/own-91b2.jpg", "facts": "Under it · 1425 px"}})
    );
    assert_eq!(told["found"], json!({"name": "Weezer · Weezer", "from": "As the files said · no release picked", "when": "Imported Dec 23, 2026 · 10 songs", "state": "Imported Dec 23, 2026 · as the files said"}));
    // Of the jobs that can be taken back, this album's.
    assert_eq!((told["undo"]["cover"]["job"].as_str(), &told["undo"]["name"], &told["undo"]["release"]), (Some("j-2"), &Value::Null, &Value::Null));
    assert_eq!(albums.told(&server, "gone", NOW).unwrap_err(), "Navidrome doesn't have this album any more.");
    assert!(is.calls().iter().all(|call| call.request_line.starts_with("GET ")), "asking never changes anything");
}

#[test]
fn a_cover_in_the_song_files_and_a_picked_release_are_told_too() {
    let is = FakeNavidrome::start(|call: &Call| {
        let mut one = weezer();
        one["cover"] = json!({"shown": "still", "moving": null, "still": {"side": 600, "bytes": 90_000, "picture": "https://elsewhere.test/a.jpg", "inside": true}});
        one["release"] = json!({"id": "r-1", "source": "MusicBrainz", "words": "1994 · DGC · US · CD"});
        one["disambig"] = "Blue Album".into();
        Reply::json(&if call.path.ends_with("/jobs") { json!({"ok": true, "now": null, "next": [], "done": []}) } else { one }.to_string())
    });
    let told = Albums::default().told(&sign_in(&is), ID, NOW).unwrap();
    assert_eq!(told["disambig"], "Blue Album");
    assert_eq!(told["cover"]["still"], json!({"side": 600, "bytes": 90_000, "inside": true, "picture": null, "facts": "In the song files · 600 px"}), "no address of somebody else's goes to a page");
    assert_eq!((&told["cover"]["where"], &told["cover"]["facts"]), (&json!("In the song files"), &json!("Still · 600 px")));
    assert_eq!((&told["found"]["from"], &told["found"]["state"]), (&json!("MusicBrainz · 1994 · DGC · US · CD"), &json!("Imported Dec 23, 2026 · MusicBrainz · 1994 · DGC · US · CD")));
}

#[test]
fn a_doctor_from_before_says_so() {
    let is = FakeNavidrome::start(|_| Reply::page(404, "text/plain", b"Not found"));
    let why = "The Library Doctor on the NAS does not know albums' settings yet.";
    let (server, albums) = (sign_in(&is), Albums::default());
    assert_eq!(albums.told(&server, ID, NOW).unwrap_err(), why);
    assert_eq!(albums.jobs(&server).unwrap_err(), why);
}

#[test]
fn the_folder_is_told_by_its_last_part() {
    let is = doctor(nothing_done());
    let (server, albums) = (sign_in(&is), Albums::default());
    assert_eq!(albums.folder(&server, ID, "Weezer", "Blue & Green").unwrap(), json!({"ok": true, "folder": "Weezer/(1994) Weezer [Blue & Green]", "moves": true, "name": "(1994) Weezer [Blue & Green]"}));
    assert_eq!(albums.folder(&server, ID, "", "").unwrap_err(), "The album needs a title.");
}

#[test]
fn covers_are_looked_for_only_when_asked_to() {
    let is = doctor(nothing_done());
    let (server, albums) = (sign_in(&is), Albums::default());
    let none = albums.covers(&server, ID, false, NOW).unwrap();
    assert_eq!((&none["looked"], &none["says"], &none["found"], &none["finds"]), (&Value::Null, &json!(""), &json!(""), &json!([])));
    let told = albums.covers(&server, ID, true, NOW).unwrap();
    assert_eq!((&told["says"], &told["found"], &told["why"]), (&json!("Looked today, 12:42 PM · kept 30 days"), &json!("2 found"), &json!("MusicBrainz did not answer.")));
    let finds = told["finds"].as_array().unwrap();
    assert_eq!((&finds[0]["from"], &finds[0]["facts"], &finds[0]["still"], &finds[0]["film"]), (&json!("Apple Music · 2004 · 24 songs"), &json!("Moves · still one 3000 px"), &json!("/album-cover/picture/412-us-1-still.jpg"), &json!("/album-cover/picture/412-us-1-film.jpg")));
    assert_eq!((&finds[1]["from"], &finds[1]["facts"], &finds[1]["film"]), (&json!("MusicBrainz"), &json!("Still · 1200 px"), &Value::Null));
    let sent: Vec<Value> = is.calls().iter().filter(|call| !call.body.is_empty()).map(|call| serde_json::from_slice(&call.body).unwrap()).collect();
    assert_eq!(sent, [json!({"op": "album_set_covers", "id": ID, "token": "token-0"})]);
}

#[test]
fn releases_say_what_is_in_the_way_of_them() {
    let is = doctor(nothing_done());
    let (server, albums) = (sign_in(&is), Albums::default());
    let told = albums.releases(&server, ID, Some(" Weezer - Weezer "), true).unwrap();
    assert_eq!(told["found"], "4 so far");
    let says: Vec<&Value> = told["finds"].as_array().unwrap().iter().map(|find| &find["says"]).collect();
    assert_eq!(says, [&Value::Null, &json!("14 songs not here"), &json!("Fewer songs than here · cannot be used"), &json!("“Jamie” is on no track of it · cannot be used")]);
    assert_eq!(told["finds"][0]["name"], "Weezer · Weezer");
    let sent = is.calls().iter().rfind(|call| !call.body.is_empty()).map(|call| serde_json::from_slice::<Value>(&call.body).unwrap()).unwrap();
    assert_eq!((&sent["op"], &sent["words"]), (&json!("album_set_releases"), &json!("Weezer - Weezer")));
}

#[test]
fn what_a_release_would_change_is_told_with_what_stays() {
    let is = doctor(nothing_done());
    let (server, albums) = (sign_in(&is), Albums::default());
    let told = albums.changes(&server, ID, "stays").unwrap();
    assert_eq!((&told["found"], &told["small"]), (&json!("2 things"), &json!("12 smaller changes are not listed.")));
    assert_eq!(told["stays"], json!(["Hearts, ratings, plays, playlists, the date added", "Your cover", "The folder's name", "Lyrics"]));
    assert!(told.get("folder").is_none());
    let told = albums.changes(&server, ID, "moves").unwrap();
    assert_eq!((&told["found"], &told["changes"][2]), (&json!("3 things"), &json!({"what": "Folder", "song": null, "old": "Weezer/(1994) Weezer", "new": "Weezer/(1994) Weezer [Blue Album]"})));
    assert_eq!(told["stays"].as_array().unwrap().len(), 3);
    assert_eq!(albums.changes(&server, ID, "old").unwrap_err(), "That release isn't in the list any more. Look again.");
}

#[test]
fn a_press_comes_back_with_its_job_or_with_why_not() {
    let jobs = nothing_done();
    let is = doctor(jobs.clone());
    let (server, albums) = (sign_in(&is), Albums::default());
    let begun = albums.press(&server, "name", json!({"id": ID, "title": "Nothing Was the Same", "disambig": ""})).unwrap();
    assert_eq!((&begun["job"], &begun["state"], &begun["mine"], &begun["cover"]), (&json!("j-9"), &json!("waits"), &json!(true), &json!("al-3f2a")));
    assert_eq!(albums.press(&server, "cover", json!({"id": ID, "key": "us-1", "moving": false})).unwrap_err(), "Navidrome shows two albums as this one.");
    *jobs.lock().unwrap() = json!({"ok": true, "now": job("j-9", "name", "works", "Renaming", &json!({})), "next": [job("j-10", "cover", "waits", "Waits for the new name of Weezer", &json!({}))], "done": []});
    let told = albums.jobs(&server).unwrap();
    assert_eq!((&told["now"]["mine"], &told["next"][0]["mine"]), (&json!(true), &json!(false)), "the other was pressed somewhere else");
}

#[test]
fn pictures_come_through_the_apps_own_address() {
    let is = doctor(nothing_done());
    let server = sign_in(&is);
    let there = album::answer(&server, "/album-cover/picture/own-5e0c.jpg");
    assert_eq!((there.status, there.body.as_slice()), (200, b"\xff\xd8\xff\xe0picture".as_slice()));
    assert_eq!(album::answer(&server, "/album-cover/picture/own-gone.jpg").status, 404);
    let before = is.calls().len();
    for path in ["/album-cover/", "/album-cover/../state", "/album-cover/picture/..%2Fstate", "/album-cover/picture/a b.jpg", "/album-cover/picture/.hidden", "/album-cover/a/b/c/d/e", "/album-cover/picture/a.jpg/v=", "/cover/al-1/400"] {
        assert_eq!(album::answer(&server, path).status, 404, "{path}");
    }
    assert_eq!(is.calls().len(), before, "nothing else is ever asked for");
}

fn done(one: &str, before: &str, id: &str, more: &Value) -> Value {
    let mut one = job(one, "release", "done", "Weezer is imported again", &json!({"before": before, "album_id": id}));
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

#[test]
fn the_number_an_album_has_now_is_found_by_every_one_it_had() {
    let dir = std::env::temp_dir().join(format!("atlas-albums-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let open = || {
        let albums = Albums::default();
        albums.open(dir.join("albums.json"));
        albums
    };
    let albums = open();
    let jobs = |done: Value| json!({"now": null, "next": [], "done": done});
    let (first, second) = (done("j-1", "a", "b", &json!({})), done("j-2", "b", "c", &json!({"kind": "cover"})));
    // (the newest is first in the list)
    let new = albums.hear(&jobs(json!([second, job("j-x", "cover", "failed", "No.", &json!({})), first])));
    assert_eq!(new.iter().map(|one| (one.job.as_str(), one.before.as_str(), one.id.as_str(), one.cover)).collect::<Vec<_>>(), [("j-1", "a", "b", false), ("j-2", "b", "c", true)]);
    assert_eq!(["a", "b", "c", "d"].map(|id| albums.now_at(id)), [Some("c".into()), Some("c".into()), None, None]);
    albums.took(&new[0]);
    assert_eq!(open().hear(&jobs(json!([second, first]))).iter().map(|one| one.job.clone()).collect::<Vec<_>>(), ["j-2"], "what was taken in stays taken in");
    // Undone: it has the number it had.
    let back = done("j-3", "c", "a", &json!({"undoes": "j-2"}));
    albums.hear(&jobs(json!([back, second, first])));
    assert_eq!(["a", "b", "c"].map(|id| albums.now_at(id)), [None, Some("a".into()), Some("a".into())]);
    albums.is_there("b");
    assert_eq!(albums.now_at("b"), None, "an album is there by that number again");
    std::fs::remove_dir_all(dir).unwrap();
}

/// A server that saw the album's cover change from one picture to another.
fn navidrome() -> FakeNavidrome {
    let asked = AtomicUsize::new(1);
    FakeNavidrome::start(move |_| Reply::ok(&format!(r#""album":{{"id":"new","name":"Weezer (Blue Album)","version":"Blue Album","artist":"Weezer","coverArt":"al-new_{}","song":[{{"id":"s-1","title":"My Name Is Jonas","album":"Weezer (Blue Album)","albumId":"new","coverArt":"dc-new:1"}}]}}"#, asked.fetch_add(1, Ordering::SeqCst))))
}

#[test]
fn everything_of_the_old_number_becomes_the_new_one() {
    let is = navidrome();
    let server = sign_in(&is).with_marks(Arc::new(Marks::default()));
    for _ in 0..2 {
        browse::album(&server, "new").unwrap();
    }
    let moved = Moved { server: &server, before: "old", id: "new", cover: Some("al-new_2") };
    let mut value = json!({"id": "old", "cover": "al-old_9", "tracks": [{"album_id": "old", "cover": "dc-old:2"}, {"album_id": "older", "cover": "al-older_1"}], "by": {"old": 1}, "words": "an old one"});
    assert!(moved.follow(&mut value));
    assert_eq!(value, json!({"id": "new", "cover": "al-new_2", "tracks": [{"album_id": "new", "cover": "dc-new:2_2"}, {"album_id": "older", "cover": "al-older_1"}], "by": {"new": 1}, "words": "an old one"}));
    assert!(!moved.follow(&mut value), "there is nothing left to do");
    // Only the picture is another one.
    let moved = Moved { server: &server, before: "new", id: "new", cover: Some("al-new_2") };
    let mut value = json!(["new", "al-new_1", "al-new", "dc-new:1"]);
    assert!(moved.follow(&mut value));
    assert_eq!(value, json!(["new", "al-new_2", "al-new_2", "dc-new:1_2"]));
}

#[test]
fn what_is_lined_up_follows_and_stays_where_it_is() {
    let is = navidrome();
    let server = sign_in(&is);
    let album = browse::album(&server, "new").unwrap();
    let mut queue = Queue::new();
    let song = |id: &str, album: &str| json!({"id": id, "title": "Jonas", "artist": "Weezer", "album": "Weezer", "album_id": album, "cover": format!("dc-{album}:1"), "seconds": 200});
    queue.play(&json!([song("s-1", "old"), song("s-2", "other")]), 1).unwrap();
    queue.come_from(&json!({"kind": "album", "id": "old", "name": "Weezer", "cover": "al-old_9"}));
    let (stood, songs) = (queue.standing(), |queue: &Queue| queue.songs().iter().map(|song| song["album_id"].clone()).collect::<Vec<_>>());
    let moved = Moved { server: &server, before: "old", id: "new", cover: album["cover"].as_str() };
    assert!(queue.follow(&moved, &album));
    assert_eq!(songs(&queue), [json!("new"), json!("other")]);
    assert_eq!((&queue.songs()[0]["title"], &queue.songs()[0]["album"]), (&json!("My Name Is Jonas"), &json!("Weezer (Blue Album)")));
    assert_eq!(queue.from(), &json!({"kind": "album", "id": "new", "name": "Weezer (Blue Album)", "cover": album["cover"]}));
    assert_ne!(queue.standing(), stood, "it is written down and told");
    assert!(!queue.follow(&moved, &album));
}

#[test]
fn a_change_is_told_in_a_note_where_it_was_pressed() {
    let heard = |done: Value| Heard { jobs: Some(json!({"now": null, "next": [], "done": done})), ..Heard::default() };
    let with = |one: &str, kind: &str, state: &str, words: &str, more: Value| {
        let mut one = job(one, kind, state, words, &json!({"cover": "al-3f2a_7", "mine": true}));
        one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        one
    };
    let mut list = List::default();
    let told = |list: &mut List| list.told(&Asked::default(), NOW);
    list.hear(&heard(json!([with("j-1", "cover", "done", "Weezer has a new cover", json!({}))])), NOW);
    let all = told(&mut list);
    assert_eq!(
        all["notes"],
        json!([{"ids": ["album/j-1"], "kind": "album", "label": "Album", "title": "Weezer has a new cover", "more": "", "covers": [], "album": ID, "cover": "al-3f2a_7", "sleeve": null, "wants": null, "undo": "j-1",
                "says": {"sign": "picture", "before": "", "name": "Weezer", "after": "has a new cover"}}])
    );
    assert_eq!(all["days"][0]["rows"], json!([{"ids": ["album/j-1"], "kind": "album", "title": "Weezer has a new cover", "more": "Weezer", "when": "now", "new": true, "album": ID, "cover": "al-3f2a_7", "sleeve": null}]));
    assert_eq!(told(&mut list)["notes"], json!([]), "once");

    let says = |words: &str, kind: &str, state: &str, more: Value| {
        let mut list = List::default();
        list.hear(&heard(json!([with("j-5", kind, state, words, more)])), NOW);
        let note = told(&mut list)["notes"][0].clone();
        let part = |name: &str| note["says"][name].as_str().unwrap().to_string();
        (format!("{} | {} | {} | {}", part("sign"), part("before"), part("name"), part("after")), note["more"].as_str().unwrap().to_string(), note["undo"].clone())
    };
    assert_eq!(says("Moving cover ready: Weezer", "cover", "done", json!({"moving": true})), ("video | Moving cover ready: | Weezer | ".into(), String::new(), Value::Null));
    assert_eq!(says("The old cover of Weezer is back", "cover", "done", json!({"moving": true, "undoes": "j-1", "undo": false})), ("picture | The old cover of | Weezer | is back".into(), String::new(), Value::Null));
    assert_eq!(says("Weezer is now Weezer (Blue Album). The folder moved too.", "name", "done", json!({"title": "Weezer (Blue Album)"})), ("rename |  | Weezer | is now Weezer (Blue Album)".into(), "The folder moved too.".into(), json!("j-5")));
    assert_eq!(says("M. Hulot is imported again. 2 songs have other names.", "release", "done", json!({"title": "M. Hulot"})), ("albums |  | M. Hulot | is imported again".into(), "2 songs have other names.".into(), json!("j-5")));
    assert_eq!(says("Apple Music did not answer.", "cover", "failed", json!({})), ("warning |  | Weezer | did not get another cover".into(), "Apple Music did not answer.".into(), Value::Null));

    // Pressed on another device: it is in the list, and nothing pops up. Taken back: the row goes.
    let mut list = List::default();
    list.hear(&heard(json!([with("j-1", "cover", "done", "Weezer has a new cover", json!({"mine": false}))])), NOW);
    let all = told(&mut list);
    assert_eq!((&all["notes"], &all["new"], all["days"][0]["rows"].as_array().map(Vec::len)), (&json!([]), &json!(0), Some(1)));
    list.hear(&heard(json!([with("j-1", "cover", "undone", "Taken back", json!({"mine": false}))])), NOW);
    assert_eq!(told(&mut list)["days"], json!([]));
}

#[test]
fn a_job_says_when_it_was_done() {
    let albums = Albums::default();
    let (undone, back) = (done("j-1", "a", "a", &json!({"kind": "cover", "when": 7, "state": "undone"})), done("j-2", "a", "a", &json!({"kind": "cover", "when": 9, "undoes": "j-1"})));
    let new = albums.hear(&json!({"now": null, "next": [], "done": [back, undone]}));
    assert_eq!(new, [Done { job: "j-2".into(), before: "a".into(), id: "a".into(), cover: true, when: 9, back: Some(7) }]);
    assert_eq!(albums.now_at("a"), None);
}
