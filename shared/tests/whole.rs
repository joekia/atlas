//! The whole library on the device, by the commands a screen and iOS's part of the app ask for. Against a pretend NAS.

#[path = "../../engine/tests/common/mod.rs"]
mod common;
#[path = "../../engine/tests/common/copies.rs"]
mod copies;
#[path = "../../engine/tests/common/library.rs"]
mod library;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use atlas_shared::{Home, Locker, Places};
use common::FakeNavidrome;
use copies::{Nas, held};
use serde_json::{Value as Json, json};

/// The keychain, which can be locked: on an iPhone it is until somebody has unlocked it once.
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
        Folder(std::env::temp_dir().join(format!("atlas-whole-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))))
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

fn ask(home: &Arc<Home>, what: &str, with: Json) -> Json {
    home.ask(what, with).unwrap_or_else(|why| panic!("{what}: {why}"))
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(40), "waited too long for {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// An app that is signed in, and knows what the library has.
fn signed_in(folder: &Folder, chain: &Chain, navidrome: &FakeNavidrome) -> Arc<Home> {
    let home = home(&folder.0, chain);
    ask(&home, "sign_in", json!({"address": navidrome.base, "user": "joey", "password": "sesame-7"}));
    let list = folder.0.join("settings/library");
    until("the library to be read", || std::fs::read_dir(&list).is_ok_and(|files| files.count() == 2));
    home
}

/// iOS opens the app in the background for what it has fetched. Nobody signs in there, and nothing is asked of anybody.
#[test]
fn what_the_system_fetched_is_taken_in_before_anybody_signs_in() {
    let (folder, chain, (navidrome, nas)) = (Folder::new(), Chain::default(), Nas::small().starts());
    let given = {
        let home = signed_in(&folder, &chain, &navidrome);
        ask(&home, "download_way", json!({"way": "small", "fetches": false}));
        assert_eq!(ask(&home, "library_sizes", json!({}))["songs"], 9);
        let told = ask(&home, "library_download", json!({"form": "opus"}));
        assert_eq!((&told["library"]["form"], &told["library"]["songs"], &told["library"]["here"]), (&json!("opus"), &json!(9), &json!(0)));
        assert_eq!(ask(&home, "downloads", json!({"turn": told["turn"]})), json!({"turn": told["turn"], "same": true}));
        ask(&home, "downloads_give", json!({"most": 2}))
    };
    assert_eq!(given[0]["address"], format!("{}/atlas/api/copies/s-love.opus", navidrome.base));
    let (came, file) = (held(&nas).song("s-love").opus.clone(), folder.0.join("came"));
    std::fs::write(&file, came).unwrap();
    let before = navidrome.calls().len();

    let home = home(&folder.0, &chain);
    assert_eq!(ask(&home, "downloads_given", json!({})), json!([{"id": "s-first", "mark": given[1]["mark"]}, {"id": "s-love", "mark": given[0]["mark"]}]));
    assert_eq!(ask(&home, "downloads_take", json!({"id": "s-love", "mark": given[0]["mark"], "path": file})), json!({"taken": true, "why": null}));
    assert_eq!(ask(&home, "downloads_missed", json!({"id": "s-first", "mark": given[1]["mark"], "status": null})), json!(null));
    ask(&home, "downloads_room", json!({"free": 50_000_000_000_u64}));
    assert_eq!(ask(&home, "downloads_give", json!({"most": 1}))[0]["id"], "s-first");
    ask(&home, "downloads_give_back", json!({"ids": ["s-first"]}));
    let library = ask(&home, "downloads", json!({}))["library"].clone();
    assert_eq!((&library["here"], &library["bytes_here"], &library["songs"]), (&json!(1), &json!(3000), &json!(9)));
    assert_eq!(ask(&home, "library_pause", json!({"on": true}))["library"]["state"], "paused");
    assert_eq!(navidrome.calls().len(), before);
    assert!(home.ask("library_sizes", json!({})).is_err() && home.ask("album", json!({"id": "al-love"})).is_err(), "the rest waits for a sign-in");

    // Then somebody opens it.
    assert_eq!(ask(&home, "session", json!({}))["signed_in"], true);
    ask(&home, "download_way", json!({"way": "small", "fetches": true}));
    ask(&home, "library_pause", json!({"on": false}));
    until("all of it", || ask(&home, "downloads", json!({}))["library"]["state"] == "here");
    assert!(!copies::fetched(&navidrome).contains(&"s-love.opus".to_string()), "what iOS brought is not fetched again");
}

/// The NAS answers, but Navidrome does not (502), and the cache folder was emptied: the library on the device is there, and not the
/// sign-in page. When Navidrome says no to the sign-in it is.
#[test]
fn a_device_with_the_library_on_it_opens_without_navidrome() {
    let (folder, chain, (navidrome, nas)) = (Folder::new(), Chain::default(), Nas::small().starts());
    {
        let home = signed_in(&folder, &chain, &navidrome);
        ask(&home, "download_way", json!({"way": "small", "fetches": true}));
        ask(&home, "library_download", json!({"form": "opus"}));
        until("all of it", || ask(&home, "downloads", json!({}))["library"]["state"] == "here");
        ask(&home, "download_way", json!({"way": "small", "fetches": false}));
    }
    std::fs::remove_dir_all(folder.0.join("cache")).unwrap();
    held(&nas).library.down = true;
    let opened = home(&folder.0, &chain);
    let session = ask(&opened, "session", json!({}));
    assert_eq!((&session["signed_in"], &session["offline"]), (&json!(true), &json!(true)), "{session}");
    ask(&opened, "download_way", json!({"way": "small", "fetches": true}));
    let found = ask(&opened, "search", json!({"words": "dont stop"}))["page"].clone();
    assert_eq!((&found["songs"][0]["id"], &found["songs"][0]["here"]), (&json!("s-stop"), &json!(true)));
    let lines = ask(&opened, "search_lines", json!({"words": "the rain", "all": null}));
    assert_eq!(lines["sung"]["songs"][0]["song"]["id"], "s-stop", "its words are found though nobody ever opened them");
    assert_eq!(ask(&opened, "album", json!({"id": "al-love"}))["page"]["tracks"].as_array().unwrap().len(), 2);
    assert_eq!(opened.media("/cover/mf-s-take_66f1/400", None).status, 200, "a song shows its album's cover");
    let songs: Vec<String> = held(&nas).copies.iter().map(|song| song.id.clone()).collect();
    assert_eq!(ask(&opened, "available", json!({"ids": songs})), json!(songs));

    // All of it goes, and with it the room it took.
    let told = ask(&opened, "library_stop", json!({"keep": false}));
    assert_eq!((&told["library"], &told["songs"], &told["bytes"]), (&json!(null), &json!([]), &json!(0)));
    assert_eq!(ask(&opened, "search", json!({"words": "dont stop"}))["page"]["songs"][0]["here"], false, "at once");

    (held(&nas).library.down, held(&nas).refuses) = (false, true);
    assert_eq!(ask(&home(&folder.0, &chain), "session", json!({}))["signed_in"], false);
}
