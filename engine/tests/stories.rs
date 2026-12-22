//! What there is to read about albums and artists: whose each story is, and that one is fetched once and then
//! read from the disk. Against a pretend Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use audio_probe::stories::Stories;
use audio_probe::subsonic::Server;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

const ALBUM: &str = "00112233445566778899.json";
const ARTIST: &str = "aabbccddeeff00112233.json";
const BROKEN: &str = "aabbccddeeff44556677.json";

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("atlas-stories-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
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

fn a_story(words: &str) -> Value {
    json!({"facts": {}, "parts": [{"by": "Apple Music", "text": [{"p": [words, {"i": "in italics"}]}]}]})
}

fn a_list() -> Value {
    json!({"albums": {"al-1": ALBUM, "al-2": BROKEN, "al-3": "../../lib.json"}, "artists": [{"id": "x", "name": "Tall Houses", "albums": ["al-1", "al-2"], "f": ARTIST}]})
}

fn atlas(list: Arc<Mutex<Value>>, up: Arc<AtomicBool>) -> FakeNavidrome {
    FakeNavidrome::start(move |call: &Call| {
        if !up.load(Ordering::SeqCst) {
            return Reply::page(502, "text/html", b"Bad Gateway");
        }
        match call.path.as_str() {
            "/atlas/api/stories" => Reply::json(&list.lock().unwrap().to_string()),
            path if path.ends_with(ALBUM) => Reply::json(&a_story("A loud album. ").to_string()),
            path if path.ends_with(ARTIST) => Reply::json(&a_story("A loud band. ").to_string()),
            path if path.ends_with(BROKEN) => Reply::json("{\"error\": \"no\"}"),
            _ => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
        }
    })
}

fn sign_in(atlas: &FakeNavidrome) -> Server {
    Server::new(&atlas.base, "joey-test", "zebra-7").unwrap()
}

fn ids(all: &[&str]) -> Vec<String> {
    all.iter().map(|one| one.to_string()).collect()
}

#[test]
fn a_story_belongs_to_its_album_or_artist_and_is_fetched_once() {
    let up = Arc::new(AtomicBool::new(true));
    let atlas = atlas(Arc::new(Mutex::new(a_list())), up.clone());
    let (server, folder, stories) = (sign_in(&atlas), Folder::new(), Stories::default());
    stories.open(folder.0.clone());
    assert_eq!(stories.album(&server, "al-1").unwrap(), a_story("A loud album. "));
    assert_eq!(stories.artist(&server, "TALL HOUSES", &ids(&["al-1", "al-2"])).unwrap(), a_story("A loud band. "));
    // An album nobody has written about, a guest, and a file of a name Atlas never gives.
    assert!(stories.album(&server, "al-9").unwrap().is_null());
    assert!(stories.artist(&server, "Jamie Guest", &ids(&["al-1"])).unwrap().is_null());
    assert!(stories.album(&server, "al-3").unwrap().is_null());
    assert_eq!((atlas.calls().len(), folder.holds()), (3, vec![ALBUM.to_string(), ARTIST.to_string(), "stories.json".to_string()]));
    // Again, with the line gone, and in an app that has just been opened.
    up.store(false, Ordering::SeqCst);
    assert_eq!(stories.album(&server, "al-1").unwrap(), a_story("A loud album. "));
    let next = Stories::default();
    next.open(folder.0.clone());
    assert_eq!(next.artist(&server, "Tall Houses", &ids(&["al-1", "al-2"])).unwrap(), a_story("A loud band. "));
    assert!(!format!("{:?}", atlas.calls()).contains("zebra-7"));
}

#[test]
fn the_label_of_apples_best_albums_does_not_run_into_the_text() {
    let atlas = atlas(Arc::new(Mutex::new(a_list())), Arc::new(AtomicBool::new(true)));
    let (server, folder, stories) = (sign_in(&atlas), Folder::new(), Stories::default());
    stories.open(folder.0.clone());
    stories.album(&server, "al-1").unwrap();
    // Kept with the label, as Atlas sends it.
    let labelled = |by: &str, words: &str| json!({"facts": {}, "parts": [{"by": by, "text": [{"p": [words, {"i": "Kid A"}]}]}]});
    for (by, kept, read) in [
        ("Apple Music", "100 Best Albums In three albums, ", "In three albums, "),
        ("Apple Music", "Among the 100 Best Albums is ", "Among the 100 Best Albums is "),
        ("Wikipedia", "100 Best Albums is a list. ", "100 Best Albums is a list. "),
    ] {
        std::fs::write(folder.0.join(ALBUM), labelled(by, kept).to_string()).unwrap();
        assert_eq!(stories.album(&server, "al-1").unwrap(), labelled(by, read));
    }
    // A text that starts in italics has no words of its own first.
    let italics = json!({"parts": [{"by": "Apple Music", "text": [{"p": [{"i": "100 Best Albums "}]}]}, {"by": "Apple Music", "text": []}]});
    std::fs::write(folder.0.join(ALBUM), italics.to_string()).unwrap();
    assert_eq!(stories.album(&server, "al-1").unwrap(), italics);
}

#[test]
fn what_is_no_story_is_refused_and_not_kept() {
    let atlas = atlas(Arc::new(Mutex::new(a_list())), Arc::new(AtomicBool::new(true)));
    let (server, folder, stories) = (sign_in(&atlas), Folder::new(), Stories::default());
    assert!(stories.album(&server, "al-1").is_err(), "there is no folder yet");
    stories.open(folder.0.clone());
    assert!(stories.album(&server, "al-2").unwrap_err().contains("something else"));
    assert_eq!(folder.holds(), ["stories.json"]);
    // One that was damaged on the disk is fetched again.
    std::fs::write(folder.0.join(ALBUM), b"{\"parts\": [").unwrap();
    assert_eq!(stories.album(&server, "al-1").unwrap(), a_story("A loud album. "));
}

#[test]
fn a_story_atlas_has_replaced_goes_from_the_disk() {
    let list = Arc::new(Mutex::new(a_list()));
    let atlas = atlas(list.clone(), Arc::new(AtomicBool::new(true)));
    let (server, folder, stories) = (sign_in(&atlas), Folder::new(), Stories::default());
    stories.open(folder.0.clone());
    stories.album(&server, "al-1").unwrap();
    stories.artist(&server, "Tall Houses", &ids(&["al-1"])).unwrap();
    // An empty list says nothing: Atlas may only just have started.
    *list.lock().unwrap() = json!({"albums": {}, "artists": []});
    let next = Stories::default();
    next.open(folder.0.clone());
    assert!(next.album(&server, "al-1").unwrap().is_null());
    assert_eq!(folder.holds().len(), 3);
    let mut without = a_list();
    without["albums"].as_object_mut().unwrap().remove("al-1");
    *list.lock().unwrap() = without;
    let next = Stories::default();
    next.open(folder.0.clone());
    assert!(next.album(&server, "al-1").unwrap().is_null());
    assert_eq!(folder.holds(), [ARTIST, "stories.json"]);
}
