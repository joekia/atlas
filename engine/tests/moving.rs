//! Covers that move: which album has one, the small copy fetched from Atlas once and kept, and what a page is
//! answered. Against a pretend Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use audio_probe::media::Desk;
use audio_probe::moving::{self, Moving};
use audio_probe::subsonic::Server;
use common::{Call, FakeNavidrome, Reply};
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

/// A moving WebP with one picture in it, of these bytes.
fn picture(of: &[u8]) -> Vec<u8> {
    let chunk = |name: &[u8], body: &[u8]| {
        let mut made = [name, &(body.len() as u32).to_le_bytes(), body].concat();
        made.resize(made.len() + body.len() % 2, 0);
        made
    };
    let frame = [&[0; 6][..], &[99, 0, 0, 99, 0, 0], &[80, 0, 0, 0], &chunk(b"VP8 ", of)].concat();
    let body = [b"WEBP".to_vec(), chunk(b"VP8X", &[2, 0, 0, 0, 99, 0, 0, 99, 0, 0]), chunk(b"ANIM", &[0; 6]), chunk(b"ANMF", &frame)].concat();
    [b"RIFF", &(body.len() as u32).to_le_bytes()[..], &body].concat()
}

fn row(key: &str, navidrome: &str, moves: u8) -> Value {
    json!([key, "Title", "Artist", "ar", 2016, 3, 20000, "FLAC 16/44", "x.jpg", "", [], "#aabbcc", "album", navidrome, 0, "", "", moves])
}

/// What the pretend Atlas has: its albums, the copy it serves with its mark, and the status it answers with when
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
            ("/atlas/live/a437.webp", Some((bytes, mark))) => {
                let mark = format!("\"{mark}\"");
                let mut reply = if call.header("if-none-match") == Some(&mark) { Reply::page(304, "image/webp", b"") } else { Reply::page(200, "image/webp", bytes) };
                reply.more.push(("ETag", mark));
                reply
            }
            _ => Reply::page(404, "application/json", br#"{"error":"no small copy yet"}"#),
        }
    })
}

fn has() -> Arc<Mutex<Has>> {
    Arc::new(Mutex::new(Has { albums: vec![row("a437", "al-1", 1), row("a2", "al-2", 0), row("../lib", "al-3", 1), row("a9", "", 1)], copy: Some((picture(b"one"), "67a1-1f")), down: None }))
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
    assert_eq!(name, "a437.67a1-1f.webp");
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), name);
    // One that stands still, one with no key of Atlas's, and one nobody has.
    for album in ["al-2", "al-3", "al-77", ""] {
        assert_eq!(moving.of(&server, &desk, album).unwrap(), None, "{album}");
    }
    assert_eq!(asked(&atlas), ["/atlas/api/lib", "/atlas/live/a437.webp"]);
    let calls = format!("{:?}", atlas.calls());
    assert!(!calls.contains("joey-test") && !calls.contains("zebra-7"), "Atlas is sent no sign-in");
    let answer = moving.answer(&format!("/moving/{name}"));
    assert_eq!((answer.status, answer.header("Content-Type"), answer.body == picture(b"one")), (200, Some("image/webp"), true));
    assert_eq!(folder.holds(), ["a437.67a1-1f.webp", "albums.json"]);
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
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), "a437.67a1-1f.webp");
    assert_eq!(atlas.calls().len(), 4, "the list and the comparing, each once");
    assert_eq!(atlas.calls()[3].header("if-none-match"), Some("\"67a1-1f\""));
    has.lock().unwrap().copy = Some((picture(b"another"), "70b2-2c"));
    assert_eq!(folder.opened().of(&server, &desk, "al-1").unwrap().unwrap(), "a437.70b2-2c.webp");
    assert_eq!(folder.holds(), ["a437.70b2-2c.webp", "albums.json"]);
}

#[test]
fn without_atlas_what_was_kept_still_moves() {
    let has = has();
    let atlas = atlas(&has);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    folder.opened().of(&server, &desk, "al-1").unwrap();
    has.lock().unwrap().down = Some(502);
    let moving = folder.opened();
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), "a437.67a1-1f.webp");
    assert_eq!(moving.of(&server, &desk, "al-2").unwrap(), None);
    assert_eq!(Folder::new().opened().of(&server, &desk, "al-1").unwrap_err(), "Atlas answered with HTTP 502.");
    // Another server's list is not this one's.
    let other = Server::new("http://127.0.0.1:9", "joey-test", "zebra-7").unwrap();
    assert!(folder.opened().of(&other, &desk, "al-1").is_err());
    // An album that is gone takes its picture with it. What the app did not write stays.
    std::fs::write(folder.0.join("notes.txt"), b"mine").unwrap();
    *has.lock().unwrap() = Has { albums: vec![row("a5", "al-5", 1)], copy: None, down: None };
    assert_eq!(folder.opened().of(&server, &desk, "al-1").unwrap(), None);
    assert_eq!(folder.holds(), ["albums.json", "notes.txt"]);
}

#[test]
fn a_copy_that_is_not_made_yet_is_asked_for_again_and_what_does_not_move_is_not_kept() {
    let has = has();
    let atlas = atlas(&has);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let moving = folder.opened();
    has.lock().unwrap().copy = None;
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap(), None);
    for (bytes, mark) in [(b"RIFF....WEBPVP8 still".to_vec(), "1-1"), (b"<html>".to_vec(), "1-1"), (picture(b"one"), "../1"), (picture(b"one"), "")] {
        has.lock().unwrap().copy = Some((bytes, mark));
        assert_eq!(moving.of(&server, &desk, "al-1").unwrap_err(), "Atlas sent something else than a moving cover.", "{mark}");
    }
    assert_eq!(folder.holds(), ["albums.json"]);
    has.lock().unwrap().copy = Some((picture(b"one"), "2-2"));
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), "a437.2-2.webp");
}

#[test]
fn a_page_reads_nothing_but_moving_covers() {
    let folder = Folder::new();
    let moving = folder.opened();
    std::fs::write(folder.0.join("albums.json"), b"{}").unwrap();
    std::fs::write(folder.0.join("a1.webp"), b"x").unwrap();
    assert!(moving::is_moving("/moving/a.b.webp") && !moving::is_moving("/look/a.webp"));
    for name in ["albums.json", "a1.webp", "", "../a.b.webp", "a.b.webp/..", "%2e%2e.b.webp", "a.b.c.webp", "a.b.webp"] {
        assert_eq!(moving.answer(&format!("/moving/{name}")).status, 404, "{name}");
    }
}
