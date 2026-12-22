//! What artists' pages are dressed in: Atlas's list of looks, whose each is, and the files, fetched once in
//! parts and kept. Against a pretend Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use audio_probe::looks::{self, Looks};
use audio_probe::media::Desk;
use audio_probe::subsonic::Server;
use common::{noise, Call, FakeNavidrome, Reply};
use serde_json::json;

const USER: &str = "joey-test";
const PASSWORD: &str = "zebra-7";
const FILM: &str = "00112233445566778899.mp4";
const STILL: &str = "aabbccddeeff00112233.webp";
const LOGO: &str = "aabbccddeeff44556677.webp";

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("atlas-looks-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }

    fn holds(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn film() -> Vec<u8> {
    noise(1_300_000, 7)
}

fn a_list() -> String {
    json!({"artists": [
        {"id": "x", "name": "Tall Houses", "albums": ["al-1", "al-2"], "video": {"f": FILM, "w": 1920, "h": 1080, "s": 11.1}, "still": {"f": STILL, "w": 1920, "h": 1080, "kind": "wide"},
         "logo": {"f": LOGO, "w": 700, "h": 200}},
        {"id": "y", "name": "alt‐J", "albums": ["al-3"], "still": {"f": STILL, "w": 1000, "h": 1000, "kind": "photo"}, "logo": {"f": "../../lib.json", "w": 1, "h": 1}},
        {"id": "z", "name": "Someone Else", "albums": ["al-8", "al-9"], "logo": {"f": LOGO, "w": 700, "h": 200}},
    ]})
    .to_string()
}

fn atlas(list: Arc<Mutex<String>>, up: Arc<AtomicBool>) -> FakeNavidrome {
    FakeNavidrome::start(move |call: &Call| {
        if !up.load(Ordering::SeqCst) {
            return Reply::page(502, "text/html", b"Bad Gateway");
        }
        match call.path.as_str() {
            "/atlas/api/looks" => Reply::json(&list.lock().unwrap()),
            path if path.ends_with(FILM) => Reply::file(call, "video/mp4", &film()),
            path if path.ends_with(".webp") => Reply::file(call, "image/webp", b"RIFF....WEBPpicture"),
            _ => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
        }
    })
}

fn sign_in(atlas: &FakeNavidrome) -> Server {
    Server::new(&atlas.base, USER, PASSWORD).unwrap()
}

fn ids(all: &[&str]) -> Vec<String> {
    all.iter().map(|one| one.to_string()).collect()
}

#[test]
fn a_look_belongs_to_the_artist_of_that_name_and_those_albums() {
    let atlas = atlas(Arc::new(Mutex::new(a_list())), Arc::new(AtomicBool::new(true)));
    let (server, folder, looks) = (sign_in(&atlas), Folder::new(), Looks::default());
    looks.open(folder.0.clone());
    let tall = looks.of(&server, "Tall Houses", &ids(&["al-2", "al-1", "al-7"])).unwrap();
    assert_eq!((&tall["video"]["f"], &tall["still"]["kind"], &tall["logo"]["w"]), (&json!(FILM), &json!("wide"), &json!(700)));
    // Another dash is the same name, and a file of a name Atlas never gives is not passed on.
    let alt = looks.of(&server, "alt-J", &ids(&["al-3"])).unwrap();
    assert_eq!((&alt["still"]["f"], &alt["logo"], &alt["video"]), (&json!(STILL), &json!(null), &json!(null)));
    // A guest on one of the albums, a namesake with others, and an artist Atlas has nothing for.
    assert!(looks.of(&server, "Jamie Guest", &ids(&["al-1"])).unwrap().is_null());
    assert!(looks.of(&server, "Tall Houses", &ids(&["al-77"])).unwrap().is_null());
    assert!(looks.of(&server, "Nobody", &[]).unwrap().is_null());
    // All of two albums under another spelling is the same artist.
    assert_eq!(looks.of(&server, "Somebody Else", &ids(&["al-9", "al-8"])).unwrap()["logo"]["f"], LOGO);
    // Atlas was asked once for all of these, and sent no sign-in.
    let calls = atlas.calls();
    assert_eq!(calls.len(), 1);
    assert!(!format!("{calls:?}").contains(USER) && !format!("{calls:?}").contains(PASSWORD));
}

#[test]
fn a_video_is_fetched_whole_in_parts_and_then_answered_from_the_disk() {
    let up = Arc::new(AtomicBool::new(true));
    let atlas = atlas(Arc::new(Mutex::new(a_list())), up.clone());
    let (server, folder, looks, desk) = (sign_in(&atlas), Folder::new(), Looks::default(), Desk::new(3));
    looks.open(folder.0.clone());
    let path = format!("/look/{FILM}");
    // Not here yet: the player is told so at once, and nothing is fetched for it.
    assert_eq!((looks.answer(&server, &desk, &path, Some("bytes=0-1")).status, atlas.calls().len()), (404, 0));
    looks.bring(&server, &desk, FILM).unwrap();
    let ranges: Vec<String> = atlas.calls().iter().map(|call| call.header("range").unwrap().to_string()).collect();
    assert_eq!(ranges, ["bytes=0-524287", "bytes=524288-1048575", "bytes=1048576-1572863"]);
    assert_eq!((folder.holds(), std::fs::read(folder.0.join(FILM)).unwrap() == film()), (vec![FILM.to_string()], true));
    // What a player asks, with the line gone.
    up.store(false, Ordering::SeqCst);
    looks.bring(&server, &desk, FILM).unwrap();
    let two = looks.answer(&server, &desk, &path, Some("bytes=0-1"));
    assert_eq!((two.status, two.header("Content-Range"), two.header("Content-Type"), &two.body[..]), (206, Some("bytes 0-1/1300000"), Some("video/mp4"), &film()[..2]));
    let rest = looks.answer(&server, &desk, &path, Some("bytes=100-"));
    assert_eq!((rest.header("Content-Range"), rest.body == film()[100..100 + 1024 * 1024]), (Some("bytes 100-1048675/1300000"), true));
    let end = looks.answer(&server, &desk, &path, Some("bytes=1299990-1399999"));
    assert_eq!((end.header("Content-Range"), end.body.len()), (Some("bytes 1299990-1299999/1300000"), 10));
    let last = looks.answer(&server, &desk, &path, Some("bytes=-7"));
    assert_eq!((last.header("Content-Range"), last.body == film()[1_299_993..]), (Some("bytes 1299993-1299999/1300000"), true));
    let past = looks.answer(&server, &desk, &path, Some("bytes=1300000-"));
    assert_eq!((past.status, past.header("Content-Range")), (416, Some("bytes */1300000")));
    assert_eq!(atlas.calls().len(), 3);
}

#[test]
fn a_picture_is_fetched_when_the_page_asks_for_it_and_only_once() {
    let atlas = atlas(Arc::new(Mutex::new(a_list())), Arc::new(AtomicBool::new(true)));
    let (server, folder, looks, desk) = (Arc::new(sign_in(&atlas)), Folder::new(), Arc::new(Looks::default()), Arc::new(Desk::new(3)));
    looks.open(folder.0.clone());
    let asking: Vec<_> = (0..4).map(|_| {
        let (server, looks, desk) = (server.clone(), looks.clone(), desk.clone());
        std::thread::spawn(move || looks.answer(&server, &desk, &format!("/look/{STILL}"), None))
    }).collect();
    for one in asking {
        let one = one.join().unwrap();
        assert_eq!((one.status, one.header("Content-Type"), &one.body[..]), (200, Some("image/webp"), &b"RIFF....WEBPpicture"[..]));
    }
    assert_eq!(atlas.calls().len(), 1, "four at the same moment");
}

#[test]
fn without_atlas_the_list_and_the_files_that_were_kept_still_answer() {
    let (list, up) = (Arc::new(Mutex::new(a_list())), Arc::new(AtomicBool::new(true)));
    let atlas = atlas(list.clone(), up.clone());
    let (server, folder, desk) = (sign_in(&atlas), Folder::new(), Desk::new(3));
    let looks = Looks::default();
    looks.open(folder.0.clone());
    looks.of(&server, "Tall Houses", &ids(&["al-1"])).unwrap();
    looks.bring(&server, &desk, STILL).unwrap();
    std::fs::write(folder.0.join("half.part"), b"half").unwrap();
    std::fs::write(folder.0.join("notes.txt"), b"mine").unwrap();
    // The app is opened again, with Atlas away.
    up.store(false, Ordering::SeqCst);
    let looks = Looks::default();
    looks.open(folder.0.clone());
    assert_eq!(looks.of(&server, "Tall Houses", &ids(&["al-1"])).unwrap()["still"]["f"], STILL);
    assert_eq!(looks.answer(&server, &desk, &format!("/look/{STILL}"), None).status, 200);
    let gone = looks.answer(&server, &desk, &format!("/look/{LOGO}"), None);
    assert_eq!((gone.status, String::from_utf8(gone.body).unwrap()), (502, "Atlas answered with HTTP 502.".to_string()));
    assert_eq!(folder.holds(), [STILL, "looks.json", "notes.txt"], "nothing half done is left");
    // Another server's list is not this one's.
    let other = Server::new("http://127.0.0.1:9", USER, PASSWORD).unwrap();
    let fresh = Looks::default();
    fresh.open(folder.0.clone());
    assert_eq!(fresh.of(&other, "Tall Houses", &ids(&["al-1"])).unwrap_err(), "Atlas can't be reached: connection refused.");
    // Back again, with another photo: the old one goes, and what the app did not write stays.
    up.store(true, Ordering::SeqCst);
    *list.lock().unwrap() = a_list().replace(STILL, "99999999999999999999.webp");
    let looks = Looks::default();
    looks.open(folder.0.clone());
    assert_eq!(looks.of(&server, "Tall Houses", &ids(&["al-1"])).unwrap()["still"]["f"], "99999999999999999999.webp");
    assert_eq!(folder.holds(), ["looks.json", "notes.txt"]);
    // A list with nobody on it deletes nothing.
    std::fs::write(folder.0.join(LOGO), b"logo").unwrap();
    *list.lock().unwrap() = r#"{"artists":[]}"#.to_string();
    let looks = Looks::default();
    looks.open(folder.0.clone());
    assert!(looks.of(&server, "Tall Houses", &ids(&["al-1"])).unwrap().is_null());
    assert!(folder.holds().contains(&LOGO.to_string()));
}

#[test]
fn only_atlas_s_own_names_are_asked_for_or_read() {
    let atlas = atlas(Arc::new(Mutex::new(a_list())), Arc::new(AtomicBool::new(true)));
    let (server, folder, looks, desk) = (sign_in(&atlas), Folder::new(), Looks::default(), Desk::new(3));
    looks.open(folder.0.clone());
    std::fs::write(folder.0.join("looks.json"), b"{}").unwrap();
    for name in ["looks.json", "../looks.json", "%2e%2e%2flooks.json", "", "0.mp4", "AABBCCDDEEFF00112233.webp", "aabbccddeeff00112233.webp/..", "aabbccddeeff00112233.html"] {
        assert_eq!(looks.answer(&server, &desk, &format!("/look/{name}"), None).status, 404, "{name}");
        assert!(looks.bring(&server, &desk, name).is_err(), "{name}");
    }
    assert!(looks::is_look("/look/x") && !looks::is_look("/cover/x") && !looks::is_look("/looks"));
    assert!(atlas.calls().is_empty());
}

#[test]
fn a_file_that_does_not_come_whole_is_not_kept() {
    let cut = FakeNavidrome::start(|call| match call.range() {
        Some((0, _)) => Reply::file(call, "video/mp4", &film()),
        _ => Reply::page(500, "text/plain", b""),
    });
    let (server, folder, looks, desk) = (sign_in(&cut), Folder::new(), Looks::default(), Desk::new(3));
    looks.open(folder.0.clone());
    assert_eq!(looks.bring(&server, &desk, FILM).unwrap_err(), "Atlas answered with HTTP 500.");
    assert!(folder.holds().is_empty());
    let whole = FakeNavidrome::start(|_| Reply::audio("video/mp4", film()));
    assert_eq!(looks.bring(&sign_in(&whole), &desk, FILM).unwrap_err(), "Atlas answered with HTTP 200.");
    assert!(folder.holds().is_empty());
}
