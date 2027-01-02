//! What a screen is told when the connection is gone: a search, and pages nobody had opened, out of the list of the library that
//! ATLAS keeps on the device. Against a pretend Navidrome.

#[path = "../../engine/tests/common/mod.rs"]
mod common;
#[path = "../../engine/tests/common/library.rs"]
mod library;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use atlas_shared::{Home, Locker, Places};
use common::{FakeNavidrome, Reply};
use library::Library;
use serde_json::{Value as Json, json};

#[derive(Clone, Default)]
struct Chain(Arc<Mutex<BTreeMap<String, String>>>);

impl Locker for Chain {
    fn peek(&self, account: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(account).cloned())
    }
    fn read(&self, account: &str) -> Result<Option<String>, String> {
        self.peek(account)
    }
    fn write(&self, account: &str, secret: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(account.to_string(), secret.to_string());
        Ok(())
    }
    fn remove(&self, account: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(account);
        Ok(())
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        Folder(std::env::temp_dir().join(format!("atlas-offline-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn home(folder: &Path, chain: &Chain) -> Arc<Home> {
    let places = Places { settings: folder.join("settings"), cache: folder.join("cache"), client: "Atlas Swift".to_string(), version: "0.1".to_string() };
    Home::silent(places, Box::new(chain.clone()), Box::new(|_, _| {}))
}

fn signs_in(home: &Arc<Home>, navidrome: &FakeNavidrome) {
    home.ask("sign_in", json!({"address": navidrome.base, "user": "joey", "password": "sesame-7"})).unwrap();
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(30), "waited thirty seconds for {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

fn ids(all: &Json) -> Vec<&str> {
    all.as_array().unwrap().iter().map(|one| one["id"].as_str().unwrap()).collect()
}

#[test]
fn without_a_connection_the_whole_library_is_found_and_opens() {
    let (folder, chain) = (Folder::new(), Chain::default());
    let mut all = Library::small();
    all.lyrics.insert("s-stop".into(), json!({"structuredLyrics": [{"lang": "en", "synced": true, "line": [{"start": 9000, "value": "The rain won't stop"}]}]}));
    let (navidrome, library) = all.starts();
    {
        let home = home(&folder.0, &chain);
        let ask = |what: &str, with: Json| home.ask(what, with).unwrap_or_else(|why| panic!("{what}: {why}"));
        signs_in(&home, &navidrome);
        // With a connection nothing is different.
        let found = ask("search", json!({"words": "don't"}));
        assert!(found["page"].get("offline").is_none(), "{found}");
        ask("album", json!({"id": "al-love"}));
        ask("lyrics", json!({"id": "s-stop"}));
        let list = folder.0.join("settings/library");
        until("the library to be read", || std::fs::read_dir(&list).is_ok_and(|files| files.count() == 2));
    }

    // ATLAS is opened without a connection: nothing answers.
    let mut gone = library.lock().unwrap();
    let home = home(&folder.0, &chain);
    let ask = |what: &str, with: Json| home.ask(what, with).unwrap_or_else(|why| panic!("{what}: {why}"));
    assert_eq!(ask("session", json!({}))["offline"], true);
    gone.down = true;
    drop(gone);
    let asked = navidrome.calls().len();
    let found = ask("search", json!({"words": "dont stop"}));
    let page = &found["page"];
    assert_eq!((ids(&page["songs"]), &page["offline"], &page["songs"][0]["here"], &page["songs"][0]["title"]), (vec!["s-stop"], &json!(true), &json!(false), &json!("Don't Stop")));
    assert_eq!(ask("search", json!({"words": "dont stop", "have": found["mark"]})), json!({"same": true}));
    assert_eq!(ids(&ask("search", json!({"words": "hikaru"}))["page"]["artists"]), ["p-utada"]);
    // All of an answer. Swift is built by this form.
    let song = |id: &str, title: &str, track: u32| json!({"id": id, "title": title, "artist": "The Cure", "album": "Disintegration", "album_id": "al-dis", "artist_id": "p-cure", "cover": "al-al-dis_66f1", "seconds": 200, "readout": "FLAC 24/96", "bytes": 25_000_000,
        "track": track, "disc": 1, "loved": false, "bpm": 120, "genres": ["Pop", "J-Pop"], "facts": {"genres": "Pop, J-Pop", "tempo": "120 BPM", "bitrate": "981 kbps", "plays": "0 plays", "size": "25.0 MB", "year": "1989"}, "here": false});
    assert_eq!(ask("search", json!({"words": "cure"}))["page"], json!({
        "words": "cure",
        "offline": true,
        "artists": [{"id": "p-cure", "name": "The Cure", "albums": 1, "here": false}],
        "albums": [{"id": "al-dis", "name": "Disintegration", "title": "Disintegration", "disambig": null, "artist": "The Cure", "artist_id": "p-cure", "year": 1989, "songs": 2, "seconds": 400, "cover": "al-al-dis_66f1", "loved": false, "facts": {"genres": "Pop", "plays": "2 plays", "songs": "2 songs"}, "here": false}],
        "songs": [song("s-lovesong", "Lovesong", 1), song("s-lullaby", "Lullaby", 2)],
        "more": {"artists": false, "albums": false, "songs": false},
    }));
    let lines = ask("search_lines", json!({"words": "the rain", "all": null}));
    assert_eq!((&lines["offline"], &lines["sung"]["songs"][0]["song"]["id"], &lines["sung"]["songs"][0]["from"]), (&json!(true), &json!("s-stop"), &json!(7.0)));

    // What was opened is there as it was kept, and the rest out of the list.
    assert_eq!(ask("album", json!({"id": "al-love"}))["page"]["tracks"][0]["cover"], "mf-s-love_66f1");
    let high = ask("album", json!({"id": "al-high"}));
    assert_eq!((ids(&high["page"]["tracks"]), &high["page"]["cover"]), (vec!["s-stop", "s-take"], &json!("al-al-high_66f1")));
    assert_eq!(ids(&ask("artist", json!({"id": "p-aha"}))["page"]["albums"]), ["al-high"]);
    assert_eq!(ask("artists", json!({}))["page"].as_array().unwrap().len(), 4);
    let albums = ask("albums", json!({"order": "name", "from": 0}));
    assert_eq!(ids(&albums["page"]["albums"]), ["al-cafe", "al-dis", "al-high", "al-live", "al-love"]);
    assert_eq!(ask("albums_again", json!({"order": "name", "have": [albums["mark"]]})), json!({"same": true}));
    let songs = ask("songs", json!({"order": "plays", "from": 0}));
    assert_eq!(songs["page"]["songs"][0]["id"], "s-take");
    assert_eq!(ask("list_again", json!({"list": "songs", "order": "plays", "have": [songs["mark"]]})), json!({"same": true}));
    assert_eq!(ask("song", json!({"id": "s-tnt"}))["title"], "T.N.T.");
    assert!(home.ask("album", json!({"id": "gone"})).unwrap_err().starts_with("No saved copy"));
    assert_eq!(navidrome.calls().len(), asked, "nobody was asked");

    // The line is back, and Navidrome answers again.
    library.lock().unwrap().down = false;
    until("the line", || ask("line", json!({}))["up"] == true);
    assert!(ask("search", json!({"words": "don't"}))["page"].get("offline").is_none());
}

#[test]
fn a_library_that_was_never_read_says_so_at_once() {
    let (folder, chain) = (Folder::new(), Chain::default());
    let (navidrome, library) = Library::small().starts();
    let home = home(&folder.0, &chain);
    signs_in(&home, &navidrome);
    library.lock().unwrap().down = true;
    // The first one finds out that there is no connection.
    for _ in 0..2 {
        assert!(home.ask("search", json!({"words": "stop"})).unwrap_err().starts_with("What is in your library is not known on this device yet."));
    }
    assert_eq!(navidrome.calls().iter().filter(|call| call.path == "/rest/search3").count(), 1);
}

/// Songs are changed in a playlist by their places, so its page has to know when it is an old copy: an answer was lost, and the
/// songs may be other ones by now.
#[test]
fn a_playlist_that_was_kept_says_that_it_is() {
    let (folder, chain, down) = (Folder::new(), Chain::default(), Arc::new(AtomicBool::new(false)));
    let (library, is_down) = (Library::small(), down.clone());
    let navidrome = FakeNavidrome::start_with_open_lines(move |call| match call.path.as_str() {
        _ if is_down.load(Ordering::SeqCst) => Reply::page(502, "text/plain", b"down"),
        "/rest/getPlaylists" => Reply::ok(r#""playlists":{"playlist":[{"id":"pl-1","name":"Mine","songCount":1,"duration":200}]}"#),
        "/api/playlist/pl-1/tracks" => Reply::json(r#"[{"id":"1","mediaFileId":"s-stop","title":"Don't Stop"}]"#),
        _ => library.answer(call),
    });
    let home = home(&folder.0, &chain);
    let ask = |with: Json| home.ask("playlist", with).unwrap();
    signs_in(&home, &navidrome);
    let fresh = ask(json!({"id": "pl-1"}));
    assert!(fresh["page"].get("offline").is_none(), "{fresh}");

    down.store(true, Ordering::SeqCst);
    // The page has that mark already. It is told all the same what it has now: a copy.
    let kept = ask(json!({"id": "pl-1", "have": fresh["mark"]}));
    assert_eq!((&kept["page"]["offline"], ids(&kept["page"]["tracks"])), (&json!(true), vec!["s-stop"]), "{kept}");
    assert_eq!(ask(json!({"id": "pl-1", "have": kept["mark"]})), json!({"same": true}));

    down.store(false, Ordering::SeqCst);
    until("the line", || home.ask("line", json!({})).unwrap()["up"] == true);
    assert_eq!(ask(json!({"id": "pl-1", "have": kept["mark"]})), fresh, "and it is told when it is fresh again");
}

/// "24/96" and the like, out of the list of the library. What is understood and found is tested in the engine (`tests/catalogue.rs`).
#[test]
fn a_search_for_how_songs_are_stored_says_the_same_with_and_without_a_connection() {
    let (folder, chain) = (Folder::new(), Chain::default());
    let mut all = Library::small();
    all.file("s-lullaby", "flac 16 44100 900").file("s-tnt", "mp3 0 44100 320");
    let (navidrome, library) = all.starts();
    let home = home(&folder.0, &chain);
    let ask = |what: &str, with: Json| home.ask(what, with).unwrap_or_else(|why| panic!("{what}: {why}"));
    signs_in(&home, &navidrome);

    // The list is not there yet: it says so, and what has the name is found.
    let none = |list: &str| json!({list: [], "next": null, "total": 0});
    assert_eq!(ask("search", json!({"words": "24/96"}))["page"], json!({"words": "24/96", "artists": [], "albums": [], "songs": [], "more": {"artists": false, "albums": false, "songs": false},
        "form": {"says": "24 bit, 96 kHz", "words": "", "name": "24 bit, 96 kHz", "line": "24 bit, 96 kHz: your library is still being read. Try again in a minute.", "artists": [], "albums": none("albums"), "songs": none("songs")}}));
    assert!(home.ask("search", json!({"words": "24/96", "more": {"list": "songs", "from": 50}})).unwrap_err().starts_with("What is in your library is not known"));
    let list = folder.0.join("settings/library");
    until("the library to be read", || std::fs::read_dir(&list).is_ok_and(|files| files.count() == 2));

    // All of an answer. Swift is built by this form.
    let song = |loved: bool| json!({"id": "s-lovesong", "title": "Lovesong", "artist": "The Cure", "album": "Disintegration", "album_id": "al-dis", "artist_id": "p-cure", "cover": "al-al-dis_66f1", "seconds": 200, "readout": "FLAC 24/96", "bytes": 25_000_000,
        "track": 1, "disc": 1, "loved": loved, "bpm": 120, "genres": ["Pop", "J-Pop"], "facts": {"genres": "Pop, J-Pop", "tempo": "120 BPM", "bitrate": "981 kbps", "plays": "0 plays", "size": "25.0 MB", "year": "1989"}});
    let told = |loved: bool| json!({"says": "24 bit, 96 kHz", "words": "cure", "name": "cure · 24 bit, 96 kHz", "line": "24 bit, 96 kHz: 1 song, 1 album",
        "artists": [{"id": "p-cure", "name": "The Cure", "albums": 1}],
        "albums": {"albums": [{"id": "al-dis", "name": "Disintegration", "title": "Disintegration", "disambig": null, "artist": "The Cure", "artist_id": "p-cure", "year": 1989, "songs": 2, "seconds": 400, "cover": "al-al-dis_66f1", "loved": false, "facts": {"genres": "Pop", "plays": "2 plays", "songs": "2 songs"}, "some": "1 of 2 songs"}], "next": null, "total": 1},
        "songs": {"songs": [song(loved)], "next": null, "total": 1}});
    let found = ask("search", json!({"words": "cure 24/96"}));
    assert_eq!(found["page"]["form"], told(false));
    assert_eq!(ask("search", json!({"words": "cure 24/96", "have": found["mark"]})), json!({"same": true}));
    // A heart that was given since the list was read is there.
    library.lock().unwrap().songs.iter_mut().filter(|song| song["id"] == "s-lovesong").for_each(|song| song["starred"] = "2027-01-02T10:00:00Z".into());
    assert_eq!(ask("search", json!({"words": "cure 24/96"}))["page"]["form"], told(true));
    let all = ask("search", json!({"words": "24/96", "more": {"list": "songs", "all": true}}));
    assert_eq!((all["page"]["songs"].as_array().unwrap().len(), &all["page"]["next"], &all["page"]["total"]), (7, &Json::Null, &json!(7)));
    assert!(all["page"]["songs"].as_array().unwrap().contains(&song(true)));
    assert_eq!(ids(&ask("search", json!({"words": "24/96", "more": {"list": "albums", "from": 3}}))["page"]["albums"]), ["al-love"]);
    // Any other search is as it was, and nobody is asked what is loved for it.
    let stars = || navidrome.calls().iter().filter(|call| call.path == "/rest/getStarred2").count();
    let asked = stars();
    assert!(ask("search", json!({"words": "1999"}))["page"].get("form").is_none());
    assert_eq!(stars(), asked);

    // Without a connection it is the same, and each says whether it can be played now. Nobody is asked.
    let online = ask("search", json!({"words": "24/96"}))["page"]["form"].clone();
    library.lock().unwrap().down = true;
    let _ = home.ask("search", json!({"words": "24/96"}));
    let asked = navidrome.calls().len();
    let mut offline = ask("search", json!({"words": "24/96"}))["page"].clone();
    assert_eq!((&offline["offline"], ids(&offline["form"]["songs"]["songs"])), (&json!(true), ids(&online["songs"]["songs"])));
    for list in ["songs", "albums"] {
        for one in offline["form"][list][list].as_array_mut().unwrap() {
            assert_eq!(one.as_object_mut().unwrap().remove("here"), Some(json!(false)));
            one["loved"] = online[list][list].as_array().unwrap().iter().find(|other| other["id"] == one["id"]).unwrap()["loved"].clone();
        }
    }
    assert_eq!(offline["form"], online);
    assert_eq!(ask("search", json!({"words": "24/96", "more": {"list": "songs", "from": 6}}))["page"]["songs"][0]["here"], false);
    assert_eq!(navidrome.calls().len(), asked);
}
