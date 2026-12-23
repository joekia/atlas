//! Covers that move: which album has one, the video fetched from Atlas once, in parts, and kept, and what a page's
//! player is answered. Against a pretend Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use audio_probe::media::Desk;
use audio_probe::moving::{self, Moving};
use audio_probe::subsonic::Server;
use common::{noise, Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("atlas-moving-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }

    fn holds(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    /// The app, opened anew on this folder.
    fn opened(&self) -> Moving {
        let moving = Moving::default();
        moving.open(self.0.clone());
        moving
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A video of so many bytes.
fn video(of: usize) -> Vec<u8> {
    [&[0, 0, 0, 24][..], b"ftyp", &noise(of - 8, 7)].concat()
}

fn row(key: &str, navidrome: &str, moves: u8) -> Value {
    json!([key, "Title", "Artist", "ar", 2016, 3, 20000, "FLAC 16/44", "x.jpg", "", [], "#aabbcc", "album", navidrome, 0, "", "", moves])
}

/// What the pretend Atlas has: its albums, the video it serves with its mark, and the status it answers with when
/// that is not a success.
struct Has {
    albums: Vec<Value>,
    copy: Option<(Vec<u8>, &'static str)>,
    down: Option<u16>,
}

fn atlas(has: &Arc<Mutex<Has>>) -> FakeNavidrome {
    let has = has.clone();
    FakeNavidrome::start(move |call: &Call| {
        let has = has.lock().unwrap();
        if let Some(status) = has.down {
            return Reply::page(status, "text/html", b"Bad Gateway");
        }
        match (call.path.as_str(), &has.copy) {
            ("/atlas/api/lib", _) => Reply::json(&json!({"v": 2, "albums": has.albums, "tracks": []}).to_string()),
            ("/atlas/live/a437.mp4", Some((bytes, mark))) => {
                let mark = format!("\"{mark}\"");
                let mut reply = if call.header("if-none-match") == Some(&mark) { Reply::page(304, "video/mp4", b"") } else { Reply::file(call, "video/mp4", bytes) };
                reply.more.push(("ETag", mark));
                reply
            }
            _ => Reply::page(404, "application/json", br#"{"error":"no small copy yet"}"#),
        }
    })
}

fn has() -> Arc<Mutex<Has>> {
    Arc::new(Mutex::new(Has { albums: vec![row("a437", "al-1", 1), row("a2", "al-2", 0), row("../lib", "al-3", 1), row("a9", "", 1)], copy: Some((video(1_300_000), "67a1-1f")), down: None }))
}

fn sign_in(atlas: &FakeNavidrome) -> Server {
    Server::new(&atlas.base, "joey-test", "zebra-7").unwrap()
}

fn asked(atlas: &FakeNavidrome) -> Vec<String> {
    atlas.calls().iter().map(|call| call.path.clone()).collect()
}

#[test]
fn an_album_s_moving_cover_is_fetched_once_and_answered_from_the_disk() {
    let has = has();
    let atlas = atlas(&has);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let moving = folder.opened();
    let name = moving.of(&server, &desk, "al-1").unwrap().unwrap();
    assert_eq!(name, "a437.67a1-1f.mp4");
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), name);
    // One that stands still, one with no key of Atlas's, and one nobody has.
    for album in ["al-2", "al-3", "al-77", ""] {
        assert_eq!(moving.of(&server, &desk, album).unwrap(), None, "{album}");
    }
    assert_eq!(asked(&atlas), ["/atlas/api/lib", "/atlas/live/a437.mp4", "/atlas/live/a437.mp4", "/atlas/live/a437.mp4"]);
    assert_eq!(atlas.calls()[1].header("range"), Some("bytes=0-524287"), "a part at a time, so a song goes first");
    let calls = format!("{:?}", atlas.calls());
    assert!(!calls.contains("joey-test") && !calls.contains("zebra-7"), "Atlas is sent no sign-in");
    let answer = moving.answer(&format!("/moving/{name}"), None);
    assert_eq!((answer.status, answer.header("Content-Type"), answer.body == video(1_300_000)), (200, Some("video/mp4"), true));
    let answer = moving.answer(&format!("/moving/{name}"), Some("bytes=0-1"));
    assert_eq!((answer.status, answer.header("Content-Range"), &answer.body[..]), (206, Some("bytes 0-1/1300000"), &[0, 0][..]));
    assert_eq!(folder.holds(), ["a437.67a1-1f.mp4", "albums.json", "small"]);
}

#[test]
fn a_kept_one_is_compared_once_and_a_new_one_takes_its_place() {
    let has = has();
    let atlas = atlas(&has);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    folder.opened().of(&server, &desk, "al-1").unwrap();
    // Opened again: Atlas says it is still the one.
    let moving = folder.opened();
    moving.of(&server, &desk, "al-1").unwrap();
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), "a437.67a1-1f.mp4");
    assert_eq!(atlas.calls().len(), 6, "the list and the comparing, each once more");
    assert_eq!(atlas.calls()[5].header("if-none-match"), Some("\"67a1-1f\""));
    has.lock().unwrap().copy = Some((video(9000), "70b2-2c"));
    assert_eq!(folder.opened().of(&server, &desk, "al-1").unwrap().unwrap(), "a437.70b2-2c.mp4");
    assert_eq!(folder.holds(), ["a437.70b2-2c.mp4", "albums.json", "small"]);
}

#[test]
fn the_same_cover_comes_small_for_where_it_is_not_drawn_large() {
    let atlas = FakeNavidrome::start(|call: &Call| match call.path.as_str() {
        "/atlas/api/lib" => Reply::json(&json!({"albums": [row("a437", "al-1", 1), row("a2", "al-2", 0), row("a5", "al-5", 1)]}).to_string()),
        "/atlas/live/a437.mp4" => {
            let small = call.param("s") == Some("1");
            let mut reply = Reply::file(call, "video/mp4", &video(if small { 700 } else { 9000 }));
            reply.more.push(("ETag", (if small { "\"1-s\"" } else { "\"1-l\"" }).to_string()));
            reply
        }
        _ => Reply::page(404, "application/json", br#"{"error":"no small copy yet"}"#),
    });
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let moving = folder.opened();
    assert_eq!(moving.albums(&server).unwrap(), json!(["al-1", "al-5"]));
    assert_eq!(moving.small(&server, &desk, "al-1").unwrap().unwrap(), "small/a437.1-s.mp4");
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), "a437.1-l.mp4", "the large one is another file");
    assert_eq!((moving.small(&server, &desk, "al-2").unwrap(), moving.small(&server, &desk, "al-5").unwrap()), (None, None), "it stands still, or isn't made yet");
    let asked = atlas.calls().len();
    moving.small(&server, &desk, "al-1").unwrap();
    assert_eq!(atlas.calls().len(), asked, "it is kept");
    let answer = moving.answer("/moving/small/a437.1-s.mp4", Some("bytes=0-1"));
    assert_eq!((answer.status, answer.header("Content-Range")), (206, Some("bytes 0-1/700")));
    assert_eq!(moving.answer("/moving/a437.1-l.mp4", None).body.len(), 9000);
    for path in ["/moving/a437.1-s.mp4", "/moving/small/a437.1-l.mp4", "/moving/small/", "/moving/small/../albums.json", "/moving/small"] {
        assert_eq!(moving.answer(path, None).status, 404, "{path}");
    }
}

#[test]
fn without_atlas_what_was_kept_still_moves() {
    let has = has();
    let atlas = atlas(&has);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    folder.opened().of(&server, &desk, "al-1").unwrap();
    has.lock().unwrap().down = Some(502);
    let moving = folder.opened();
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), "a437.67a1-1f.mp4");
    assert_eq!(moving.of(&server, &desk, "al-2").unwrap(), None);
    assert_eq!(Folder::new().opened().of(&server, &desk, "al-1").unwrap_err(), "Atlas answered with HTTP 502.");
    // Another server's list is not this one's.
    let other = Server::new("http://127.0.0.1:9", "joey-test", "zebra-7").unwrap();
    assert!(folder.opened().of(&other, &desk, "al-1").is_err());
    // An album that is gone takes its picture with it. What the app did not write stays.
    std::fs::write(folder.0.join("notes.txt"), b"mine").unwrap();
    *has.lock().unwrap() = Has { albums: vec![row("a5", "al-5", 1)], copy: None, down: None };
    assert_eq!(folder.opened().of(&server, &desk, "al-1").unwrap(), None);
    assert_eq!(folder.holds(), ["albums.json", "notes.txt", "small"]);
}

#[test]
fn a_video_that_is_not_made_yet_is_asked_for_again_and_what_is_no_video_is_not_kept() {
    let has = has();
    let atlas = atlas(&has);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let moving = folder.opened();
    has.lock().unwrap().copy = None;
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap(), None);
    for (bytes, mark) in [(b"RIFF....WEBPVP8 still".to_vec(), "1-1"), (b"<html>".to_vec(), "1-1"), (video(90), "../1"), (video(90), "")] {
        has.lock().unwrap().copy = Some((bytes, mark));
        assert_eq!(moving.of(&server, &desk, "al-1").unwrap_err(), "Atlas sent something else than a moving cover.", "{mark}");
    }
    assert_eq!(folder.holds(), ["albums.json", "small"]);
    has.lock().unwrap().copy = Some((video(90), "2-2"));
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), "a437.2-2.mp4");
}

#[test]
fn one_nobody_waits_for_any_more_is_let_go_and_the_next_one_comes() {
    // The first part of a437 is answered only once another album was asked for.
    let (started, go) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let (says, waits) = (started.clone(), go.clone());
    let atlas = FakeNavidrome::start(move |call: &Call| match call.path.as_str() {
        "/atlas/api/lib" => Reply::json(&json!({"albums": [row("a437", "al-1", 1), row("a5", "al-5", 1)]}).to_string()),
        path => {
            if path.ends_with("a437.mp4") {
                says.fetch_add(1, Ordering::SeqCst);
                while waits.load(Ordering::SeqCst) == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
            let mut reply = Reply::file(call, "video/mp4", &video(1_300_000));
            reply.more.push(("ETag", "\"1-1\"".to_string()));
            reply
        }
    });
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let moving = folder.opened();
    std::thread::scope(|all| {
        let first = all.spawn(|| moving.of(&server, &desk, "al-1"));
        while started.load(Ordering::SeqCst) == 0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let second = all.spawn(|| moving.of(&server, &desk, "al-5"));
        std::thread::sleep(std::time::Duration::from_millis(80));
        go.store(1, Ordering::SeqCst);
        assert_eq!(first.join().unwrap().unwrap_err(), "Another one was asked for before all of it was here.");
        assert_eq!(second.join().unwrap().unwrap().unwrap(), "a5.1-1.mp4");
    });
    assert_eq!(started.load(Ordering::SeqCst), 1, "no more of it was asked for");
    assert_eq!(folder.holds(), ["a5.1-1.mp4", "albums.json", "small"]);
    // It is there for the asking later.
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), "a437.1-1.mp4");
}

#[test]
fn when_the_room_is_full_the_one_shown_the_longest_ago_goes() {
    let atlas = FakeNavidrome::start(|call: &Call| match call.path.as_str() {
        "/atlas/api/lib" => Reply::json(&json!({"albums": (1..=4).map(|n| row(&format!("a{n}"), &format!("al-{n}"), 1)).collect::<Vec<_>>()}).to_string()),
        _ => {
            let mut reply = Reply::file(call, "video/mp4", &video(1000));
            reply.more.push(("ETag", "\"1-1\"".to_string()));
            reply
        }
    });
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let moving = Moving::default();
    moving.with_room(folder.0.clone(), 2500);
    // The first is shown again after the second, so the second makes room for the third.
    for album in ["al-1", "al-2", "al-1", "al-3"] {
        moving.of(&server, &desk, album).unwrap().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    assert_eq!(folder.holds(), ["a1.1-1.mp4", "a3.1-1.mp4", "albums.json", "small"]);
    let tight = Moving::default();
    tight.with_room(folder.0.clone(), 10);
    tight.of(&server, &desk, "al-4").unwrap().unwrap();
    assert_eq!(folder.holds(), ["a4.1-1.mp4", "albums.json", "small"], "the one that is on show stays, whatever it weighs");
}

#[test]
fn a_page_reads_nothing_but_moving_covers() {
    let folder = Folder::new();
    let moving = folder.opened();
    std::fs::write(folder.0.join("albums.json"), b"{}").unwrap();
    std::fs::write(folder.0.join("a1.mp4"), b"x").unwrap();
    assert!(moving::is_moving("/moving/a.b.mp4") && !moving::is_moving("/look/a.webp"));
    for name in ["albums.json", "a1.mp4", "a.b.webp", "coming.part", "", "../a.b.mp4", "a.b.mp4/..", "%2e%2e.b.mp4", "a.b.c.mp4", "a.b.mp4"] {
        assert_eq!(moving.answer(&format!("/moving/{name}"), None).status, 404, "{name}");
    }
}
