//! Covers that move: which album has one, the video fetched from Atlas once, in parts, and kept, and what a page's
//! player is answered. Against a pretend Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use audio_probe::album::{Done, Moved};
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

/// A video of so many bytes: the three boxes that every one has.
fn video(of: usize) -> Vec<u8> {
    let a_box = |name: &[u8], of: usize| [&(of as u32).to_be_bytes()[..], name, &noise(of - 8, 7)].concat();
    [a_box(b"ftyp", 24), a_box(b"moov", 40), a_box(b"mdat", of - 64)].concat()
}

fn row(key: &str, navidrome: &str, moves: u8) -> Value {
    json!([key, "Title", "Artist", "ar", 2016, 3, 20000, "FLAC 16/44", "x.jpg", "", [], "#aabbcc", "album", navidrome, 0, "", "", moves])
}

/// What the pretend Atlas has: its albums, the video it serves with its mark, and the status it answers with when
/// that is not a success.
struct Has {
    albums: Vec<Value>,
    copy: Option<(Vec<u8>, String)>,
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
    Arc::new(Mutex::new(Has { albums: vec![row("a437", "al-1", 1), row("a2", "al-2", 0), row("../lib", "al-3", 1), row("a9", "", 1)], copy: Some((video(1_300_000), "67a1-1f".into())), down: None }))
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
    let parts = asked(&atlas);
    assert!(parts[0] == "/atlas/api/lib" && (2..=3).contains(&parts[1..].len()) && parts[1..].iter().all(|path| path == "/atlas/live/a437.mp4"), "{parts:?}");
    assert_eq!(atlas.calls()[1].header("range"), Some("bytes=0-524287"), "a part at a time, so a song goes first");
    assert!(atlas.calls()[2].header("range").unwrap().starts_with("bytes=524288-"), "and the next one goes on from there");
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
    let before = atlas.calls().len();
    // Opened again: Atlas says it is still the one.
    let moving = folder.opened();
    moving.of(&server, &desk, "al-1").unwrap();
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), "a437.67a1-1f.mp4");
    assert_eq!(atlas.calls().len(), before + 2, "the list and the comparing, each once more");
    assert_eq!(atlas.calls()[before + 1].header("if-none-match"), Some("\"67a1-1f\""));
    has.lock().unwrap().copy = Some((video(9000), "70b2-2c".into()));
    assert_eq!(folder.opened().of(&server, &desk, "al-1").unwrap().unwrap(), "a437.70b2-2c.mp4");
    assert_eq!(folder.holds(), ["a437.70b2-2c.mp4", "albums.json", "small"]);
}

#[test]
fn a_kept_one_that_was_damaged_is_fetched_again_once() {
    let has = has();
    let atlas = atlas(&has);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let name = folder.opened().of(&server, &desk, "al-1").unwrap().unwrap();
    let (file, whole) = (folder.0.join(&name), video(1_300_000));
    // Something was added at its end, or its end is missing: that is seen when the app is opened the next time.
    for damaged in [[&whole[..], &whole[..700_000]].concat(), whole[..900_000].to_vec(), b"not a video".to_vec()] {
        std::fs::write(&file, damaged).unwrap();
        let moving = folder.opened();
        assert_eq!(moving.of(&server, &desk, "al-1").unwrap().as_ref(), Some(&name));
        assert!(std::fs::read(&file).unwrap() == whole);
    }
    // It is as long as it should be, and only the page finds out.
    let mut damaged = whole.clone();
    damaged[600_000..700_000].fill(0);
    std::fs::write(&file, damaged).unwrap();
    let moving = folder.opened();
    let before = asked(&atlas).len();
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().as_ref(), Some(&name));
    assert_eq!(asked(&atlas).len(), before + 2, "the list, and whether it is still the same");
    assert_eq!(moving.anew(&server, &desk, &name).unwrap().as_ref(), Some(&name));
    assert!(std::fs::read(&file).unwrap() == whole);
    // Once: what comes a second time is no better. And only what is a moving cover.
    let before = asked(&atlas).len();
    for file in [name.as_str(), "albums.json", "../a437.1-1.mp4", ""] {
        assert_eq!(moving.anew(&server, &desk, file).unwrap(), None, "{file}");
    }
    assert_eq!((asked(&atlas).len(), folder.holds()), (before, vec![name, "albums.json".to_string(), "small".to_string()]));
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
        has.lock().unwrap().copy = Some((bytes, mark.into()));
        assert_eq!(moving.of(&server, &desk, "al-1").unwrap_err(), "Atlas sent something else than a moving cover.", "{mark}");
    }
    assert_eq!(folder.holds(), ["albums.json", "small"]);
    has.lock().unwrap().copy = Some((video(90), "2-2".into()));
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap().unwrap(), "a437.2-2.mp4");
}

/// An Atlas with open lines and two albums, al-1 (a437) and al-5 (a5). The part of a437 from byte `at` on is answered only
/// once `go` is 1. It says in `started` that it was asked for it.
fn with_a_wait(at: u64, bytes: usize) -> (FakeNavidrome, Arc<AtomicU64>, Arc<AtomicU64>) {
    let (started, go) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let (says, waits, video) = (started.clone(), go.clone(), video(bytes));
    let atlas = FakeNavidrome::start_with_open_lines(move |call: &Call| match call.path.as_str() {
        "/atlas/api/lib" => Reply::json(&json!({"albums": [row("a437", "al-1", 1), row("a5", "al-5", 1)]}).to_string()),
        path => {
            if path.ends_with("a437.mp4") && call.range().is_some_and(|(from, _)| from == at) {
                says.fetch_add(1, Ordering::SeqCst);
                until(|| waits.load(Ordering::SeqCst) == 1);
            }
            let mut reply = Reply::file(call, "video/mp4", &video);
            reply.more.push(("ETag", "\"1-1\"".to_string()));
            reply
        }
    });
    (atlas, started, go)
}

fn until(is: impl Fn() -> bool) {
    for _ in 0..4000 {
        if is() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("still waiting after 20 seconds");
}

fn ranges(atlas: &FakeNavidrome, path: &str) -> Vec<(u64, Option<u64>)> {
    atlas.calls().iter().filter(|call| call.path == path).filter_map(Call::range).collect()
}

#[test]
fn a_large_one_comes_over_one_line_in_parts_that_grow_with_it() {
    let (atlas, _, go) = with_a_wait(0, 20_000_000);
    go.store(1, Ordering::SeqCst);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    folder.opened().of(&server, &desk, "al-1").unwrap().unwrap();
    let parts = ranges(&atlas, "/atlas/live/a437.mp4");
    let long: Vec<u64> = parts.iter().map(|(from, to)| to.unwrap() + 1 - from).collect();
    assert_eq!(long[0], 512 * 1024);
    assert!(parts.windows(2).all(|two| two[1].0 == two[0].1.unwrap() + 1), "each goes on where the one before ended: {parts:?}");
    assert!(long.iter().all(|long| (512 * 1024..=8 * 1024 * 1024).contains(long)) && parts.len() < 20, "{long:?}");
    assert_eq!(atlas.lines(), 2, "one line for the list, one for all of the video");
    assert_eq!(std::fs::read(folder.0.join("a437.1-1.mp4")).unwrap(), video(20_000_000));
}

#[test]
fn one_nobody_waits_for_any_more_stops_and_goes_on_from_there_later() {
    let (atlas, started, go) = with_a_wait(512 * 1024, 6_000_000);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let moving = folder.opened();
    assert_eq!(moving.far(), None);
    std::thread::scope(|all| {
        let first = all.spawn(|| moving.of(&server, &desk, "al-1"));
        until(|| started.load(Ordering::SeqCst) == 1);
        assert_eq!(moving.far(), Some((512 * 1024, 6_000_000)), "so far it is");
        // The next one does not wait for it, though it hangs.
        assert_eq!(moving.of(&server, &desk, "al-5").unwrap().unwrap(), "a5.1-1.mp4");
        assert_eq!(moving.far(), None, "the last one is here");
        go.store(1, Ordering::SeqCst);
        assert_eq!(first.join().unwrap().unwrap_err(), "Another one was asked for before all of it was here.");
    });
    let before = ranges(&atlas, "/atlas/live/a437.mp4");
    assert_eq!((before.len(), folder.holds()), (2, ["a437.1-1.part", "a5.1-1.mp4", "albums.json", "small"].map(str::to_string).to_vec()));
    // The app is opened again, and somebody wants it.
    assert_eq!(folder.opened().of(&server, &desk, "al-1").unwrap().unwrap(), "a437.1-1.mp4");
    assert!(ranges(&atlas, "/atlas/live/a437.mp4")[before.len()..].iter().all(|(from, _)| *from > 512 * 1024), "nothing of it is asked for twice");
    assert_eq!(std::fs::read(folder.0.join("a437.1-1.mp4")).unwrap(), video(6_000_000));
    assert_eq!(folder.holds(), ["a437.1-1.mp4", "a5.1-1.mp4", "albums.json", "small"]);
}

#[test]
fn what_has_begun_is_gone_on_with_only_while_it_is_the_same_video() {
    let has = has();
    let atlas = atlas(&has);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let begun = folder.0.join("a437.67a1-1f.part");
    let moving = folder.opened();
    let get = |moving: &Moving| {
        let before = ranges(&atlas, "/atlas/live/a437.mp4").len();
        let name = moving.of(&server, &desk, "al-1").unwrap().unwrap();
        assert_eq!(std::fs::read(folder.0.join(&name)).unwrap(), has.lock().unwrap().copy.clone().unwrap().0, "{name}");
        assert_eq!(folder.holds(), [name.as_str(), "albums.json", "small"]);
        std::fs::remove_file(folder.0.join(&name)).unwrap();
        ranges(&atlas, "/atlas/live/a437.mp4")[before..].iter().map(|(from, _)| *from).collect::<Vec<_>>()
    };
    // The beginning of it, from the day before.
    std::fs::write(&begun, &video(1_300_000)[..900_000]).unwrap();
    assert_eq!(get(&moving), [900_000]);
    // All of it was here, but it had not got its name.
    std::fs::write(&begun, video(1_300_000)).unwrap();
    assert_eq!(get(&folder.opened())[..2], [1_300_000, 0]);
    // Atlas has another one now.
    std::fs::write(&begun, &video(1_300_000)[..900_000]).unwrap();
    has.lock().unwrap().copy = Some((video(1_000_000), "70b2-2c".into()));
    assert_eq!(get(&folder.opened())[..2], [900_000, 0]);
    // The line breaks: what came stays.
    std::fs::write(folder.0.join("a437.70b2-2c.part"), &video(1_000_000)[..900_000]).unwrap();
    let moving = folder.opened();
    moving.albums(&server).unwrap();
    has.lock().unwrap().down = Some(502);
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap_err(), "Atlas answered with HTTP 502.");
    assert_eq!(folder.holds(), ["a437.70b2-2c.part", "albums.json", "small"]);
    // Its album is gone, and so is what has begun of it.
    *has.lock().unwrap() = Has { albums: vec![row("a5", "al-5", 1)], copy: None, down: None };
    folder.opened().albums(&server).unwrap();
    assert_eq!(folder.holds(), ["albums.json", "small"]);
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
    std::fs::write(folder.0.join("a3.1-1.part"), b"what has begun of another").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(30));
    tight.of(&server, &desk, "al-1").unwrap().unwrap();
    assert_eq!(folder.holds(), ["a1.1-1.mp4", "albums.json", "small"], "what has begun takes room as well");
}

#[test]
fn a_page_reads_nothing_but_moving_covers() {
    let folder = Folder::new();
    let moving = folder.opened();
    std::fs::write(folder.0.join("albums.json"), b"{}").unwrap();
    std::fs::write(folder.0.join("a1.mp4"), b"x").unwrap();
    assert!(moving::is_moving("/moving/a.b.mp4") && !moving::is_moving("/look/a.webp"));
    for name in ["albums.json", "a1.mp4", "a.b.webp", "coming.part", "a.b.part", "", "../a.b.mp4", "a.b.mp4/..", "%2e%2e.b.mp4", "a.b.c.mp4", "a.b.mp4"] {
        assert_eq!(moving.answer(&format!("/moving/{name}"), None).status, 404, "{name}");
    }
}

/// A mark of Atlas's for a cover that was made so many seconds ago.
fn made(ago: i64) -> String {
    format!("{:x}-1f", now() - ago)
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

fn done(before: &str, id: &str, back: Option<i64>) -> Done {
    Done { job: "j".into(), before: before.into(), id: id.into(), cover: true, when: now() - 30, back }
}

#[test]
fn the_video_of_the_old_cover_is_never_shown_for_the_new_one() {
    let has = has();
    let (day, short) = (86_400, |tag: &str| format!("a437.{tag}.mp4"));
    let first = made(9 * day);
    has.lock().unwrap().copy = Some((video(9000), first.clone()));
    let atlas = atlas(&has);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let moving = folder.opened();
    assert_eq!(moving.of(&server, &desk, "al-1").unwrap(), Some(short(&first)));

    // Another cover that moves, and the album has another number. Atlas knows neither yet.
    moving.changed(&server, &Moved { server: &server, before: "al-1", id: "al-9", cover: None }, Some(true), &done("al-1", "al-9", None));
    assert_eq!(folder.holds(), ["albums.json", "small"], "the old one is gone");
    assert!(!std::fs::read_to_string(folder.0.join("albums.json")).unwrap().contains("al-1"));
    assert_eq!(moving.albums(&server).unwrap(), json!(["al-9"]));
    assert_eq!((moving.of(&server, &desk, "al-9").unwrap(), moving.has_come(&server, "al-9"), moving.is_to_come("al-9")), (None, false, true));
    assert_eq!(folder.holds(), ["albums.json", "small"], "nothing of it is fetched");
    // Atlas made the new one.
    let second = made(90);
    has.lock().unwrap().copy = Some((video(8000), second.clone()));
    assert!(moving.has_come(&server, "al-9"));
    assert_eq!(moving.of(&server, &desk, "al-9").unwrap(), Some(short(&second)));

    // Undo: the one from before is made anew, with the time it always had.
    moving.changed(&server, &Moved { server: &server, before: "al-9", id: "al-9", cover: None }, Some(true), &done("al-9", "al-9", Some(now() - 60)));
    assert_eq!(moving.of(&server, &desk, "al-9").unwrap(), None);
    has.lock().unwrap().copy = Some((video(9000), first.clone()));
    assert_eq!(moving.of(&server, &desk, "al-9").unwrap(), Some(short(&first)));
}

#[test]
fn a_cover_that_stands_still_now_stands_still_before_atlas_knows_it() {
    let has = has();
    let atlas = atlas(&has);
    let (server, desk, folder) = (sign_in(&atlas), Desk::new(3), Folder::new());
    let moving = folder.opened();
    moving.of(&server, &desk, "al-1").unwrap();
    let moved = |before, id| Moved { server: &server, before, id, cover: None };
    moving.changed(&server, &moved("al-1", "al-1"), Some(false), &done("al-1", "al-1", None));
    assert_eq!((moving.albums(&server).unwrap(), moving.of(&server, &desk, "al-1").unwrap()), (json!([]), None));
    // It is named again right after that: it has another number, and stands still by that one too.
    moving.changed(&server, &moved("al-1", "al-5"), None, &Done { cover: false, ..done("al-1", "al-5", None) });
    assert_eq!(moving.albums(&server).unwrap(), json!([]));
    assert!(!moving.is_to_come("al-5"));
}

/// Every cover in sight asks whether it moves. While Atlas hangs they wait for one asking, and not one after the other.
#[test]
fn while_atlas_hangs_it_is_asked_once() {
    let hangs = FakeNavidrome::start_with_open_lines(|_: &Call| {
        std::thread::sleep(std::time::Duration::from_millis(400));
        Reply::page(504, "text/html", b"Gateway Timeout")
    });
    let (server, moving) = (sign_in(&hangs), Folder::new().opened());
    std::thread::scope(|all| {
        let asks: Vec<_> = (0..4).map(|_| all.spawn(|| moving.albums(&server))).collect();
        assert!(asks.into_iter().all(|ask| ask.join().unwrap() == Err("Atlas answered with HTTP 504.".to_string())));
    });
    assert_eq!(hangs.calls().len(), 1);
}
