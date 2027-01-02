//! ATLAS without a window, against a pretend Navidrome, a pretend sound device and a pretend keychain.

#[path = "../../engine/tests/common/mod.rs"]
mod common;
#[path = "../../engine/tests/common/atlas.rs"]
mod atlas;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use atlas_shared::{Home, Locker, NAMES, Places, WRITES};
use audio_probe::play::{Feed, Offer, Output, Plan, Wire};
use common::*;
use serde_json::{Value as Json, json};

/// A device that plays about ten times as fast as a real one.
struct Speaker(Option<(Arc<AtomicBool>, thread::JoinHandle<()>)>);

impl Output for Speaker {
    fn name(&self) -> String {
        "Pretend Solo".to_string()
    }
    fn offers(&self) -> Result<Vec<Offer>, String> {
        Ok(vec![Offer { channels: 2, min_rate: 44_100, max_rate: 44_100, wire: Wire::F32 }])
    }
    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.stop();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let device = thread::spawn(move || {
            let mut out = vec![0.0f32; 512];
            while !stopped.load(Ordering::SeqCst) && !feed.is_played_out() {
                if feed.waiting() < out.len() && !feed.is_ending() {
                    thread::sleep(Duration::from_micros(200));
                } else {
                    feed.pull_f32(&mut out, Instant::now());
                    thread::sleep(Duration::from_micros(500));
                }
            }
        });
        self.0 = Some((stop, device));
        Ok(Some(plan.rate))
    }
    fn stop(&mut self) {
        if let Some((stop, device)) = self.0.take() {
            stop.store(true, Ordering::SeqCst);
            device.join().unwrap();
        }
    }
}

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

/// A folder of its own for one test, gone afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!("atlas-shared-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type News = Arc<Mutex<Vec<(String, Json)>>>;

fn home(folder: &Path, chain: &Chain) -> (Arc<Home>, News) {
    let news = News::default();
    let told = news.clone();
    let places = Places { settings: folder.join("settings"), cache: folder.join("cache"), client: "Atlas Swift".to_string(), version: "0.1".to_string() };
    let home = Home::with_devices(
        places,
        Box::new(chain.clone()),
        Box::new(move |name, news| told.lock().unwrap().push((name.to_string(), news.clone()))),
        |_| Box::new(|| Ok((Box::new(Speaker(None)) as Box<dyn Output>, None))),
    );
    (home, news)
}

/// A Navidrome with songs of six seconds, and a cover.
fn navidrome() -> FakeNavidrome {
    let connect = atlas::Atlas::new();
    let file = plain_flac(&signal(16, 2, 6 * 44_100), 2, 4096).0;
    FakeNavidrome::start_with_open_lines(move |call| connect.answer(call).unwrap_or_else(|| match call.path.as_str() {
        "/rest/ping" if call.param("u") == Some("joey") => Reply::ok(""),
        "/rest/ping" => Reply::refused(40, "Wrong username or password"),
        "/rest/stream" => Reply::file(call, "audio/flac", &file),
        "/rest/getSong" => Reply::ok(&format!(r#""song":{{"id":"{0}","title":"{0}"}}"#, call.param("id").unwrap_or(""))),
        "/rest/getCoverArt" => Reply::page(200, "image/jpeg", &noise(3_000, 7)),
        "/rest/star" | "/rest/unstar" | "/rest/scrobble" => Reply::ok(""),
        // Navidrome's own API, with 1,300 songs.
        "/auth/login" => Reply::json(r#"{"id":"u","token":"token-1"}"#),
        "/api/song" => {
            let (from, to): (usize, usize) = (call.param("_start").unwrap().parse().unwrap(), call.param("_end").unwrap().parse().unwrap());
            Reply::json(&json!((from..to.min(1_300)).map(|n| json!({"id": format!("s-{n}"), "title": format!("Song {n}"), "duration": 6.0})).collect::<Vec<_>>()).to_string())
        }
        _ => Reply::refused(70, "not found"),
    }))
}

fn songs(ids: &[&str]) -> Json {
    ids.iter().map(|id| json!({"id": id, "title": id.to_uppercase(), "artist": "Slowdive", "seconds": 6, "loved": false})).collect()
}

fn signs_in(home: &Arc<Home>, navidrome: &FakeNavidrome) -> Json {
    home.ask("sign_in", json!({"address": navidrome.base, "user": "joey", "password": "sesame-7"})).unwrap()
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(15), "waited fifteen seconds for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn shown(home: &Arc<Home>) -> Json {
    home.ask("queue", json!({})).unwrap()["player"].clone()
}

fn told_navidrome(navidrome: &FakeNavidrome) -> Vec<String> {
    navidrome.calls().into_iter().filter(|call| ["/rest/scrobble", "/rest/star", "/rest/unstar"].contains(&call.path.as_str())).map(|call| format!("{} {}", call.path, call.param("submission").unwrap_or(""))).collect()
}

#[test]
fn a_song_plays_the_next_one_follows_and_the_news_says_so() {
    let (folder, navidrome) = (Folder::new(), navidrome());
    let (home, news) = home(&folder.0, &Chain::default());
    assert_eq!(home.ask("session", json!({})).unwrap()["signed_in"], false);
    assert_eq!(home.ask("album", json!({"id": "al-1"})), Err("Nobody is signed in.".to_string()));
    let who = signs_in(&home, &navidrome);
    assert_eq!((&who["signed_in"], &who["user"], &who["offline"]), (&json!(true), &json!("joey"), &json!(false)));
    let answer = home.ask("queue_play", json!({"songs": songs(&["s-1", "s-2"]), "at": 0, "from": {"kind": "album", "id": "al-1", "name": "Souvlaki"}})).unwrap();
    assert_eq!((&answer["player"]["song"]["id"], &answer["player"]["goes"]), (&json!("s-1"), &json!(true)));
    until("the first song to sound", || shown(&home)["moves"] == true);
    assert_eq!(shown(&home)["by"], "engine");
    until("the second song", || shown(&home)["song"]["id"] == "s-2");
    // What changed by itself was told, each with a higher number than the one before.
    let turns: Vec<u64> = news.lock().unwrap().iter().filter(|(name, _)| name == "player").map(|(_, news)| news["player"]["turn"].as_u64().unwrap()).collect();
    assert!(turns.len() > 3 && turns.is_sorted(), "{turns:?}");
    assert_eq!(home.ask("player_press", json!({"what": "stand"})).unwrap()["player"]["goes"], false);
}

#[test]
fn a_song_of_all_songs_plays_at_once_and_all_that_follow_are_lined_up_behind_it() {
    let (folder, navidrome) = (Folder::new(), navidrome());
    let (home, news) = home(&folder.0, &Chain::default());
    signs_in(&home, &navidrome);
    let list = home.ask("songs", json!({"order": "title", "from": 0})).unwrap();
    let answer = home.ask("queue_play", json!({"songs": list["page"]["songs"], "at": 4, "from": {"kind": "songs", "id": "title", "name": "Songs"}, "rest": {"order": "title", "from": list["page"]["next"]}})).unwrap();
    assert_eq!((answer["songs"].as_array().unwrap().len(), &answer["player"]["song"]["id"]), (100, &json!("s-4")), "it waits for nothing");
    until("the others", || home.ask("queue", json!({})).unwrap()["songs"].as_array().unwrap().len() == 1_300);
    let queue = home.ask("queue", json!({})).unwrap();
    assert_eq!((&queue["songs"][1_299]["id"], &queue["at"], &queue["from"]["id"]), (&json!("s-1299"), &json!(4), &json!("title")));
    assert!(news.lock().unwrap().iter().any(|(name, news)| name == "player" && news["songs"].as_array().is_some_and(|songs| songs.len() == 1_300)), "the page is told");

    // The same list asked for again, by its marks.
    let again = |list: &str, have: Json| home.ask("list_again", json!({"list": list, "order": "title", "have": have}));
    assert_eq!(again("songs", json!([list["mark"]])).unwrap(), json!({"same": true}));
    assert_eq!(again("songs", json!([list["mark"], ""])).unwrap()["parts"][1]["page"]["songs"][0]["id"], "s-100");
    assert_eq!(again("artists", json!([])).unwrap_err(), "That is not a whole list.");
}

/// The Tauri app loads its pages again to show an update.
#[test]
fn a_page_that_is_loaded_again_hears_who_is_signed_in_and_navidrome_is_not_asked() {
    let (folder, navidrome) = (Folder::new(), navidrome());
    let places = Places { settings: folder.0.join("settings"), cache: folder.0.join("cache"), client: "Atlas".to_string(), version: "0.4".to_string() };
    let home = Home::with_pages(places, Box::new(Chain::default()), true, Box::new(|_, _| {}));
    let who = signs_in(&home, &navidrome);
    let pings = || navidrome.calls().iter().filter(|call| call.path == "/rest/ping").count();
    let before = pings();
    home.saved_first(Duration::from_secs(60));
    assert_eq!((home.ask("session", json!({})).unwrap(), pings()), (who.clone(), before));
    home.saved_first(Duration::ZERO);
    assert_eq!(home.ask("session", json!({})).unwrap()["user"], who["user"]);
    assert!(pings() > before, "once that time is over Navidrome is asked as ever");
}

#[test]
fn nothing_is_reported_and_nothing_changed_until_that_is_switched_on() {
    let (folder, navidrome) = (Folder::new(), navidrome());
    let (home, _news) = home(&folder.0, &Chain::default());
    signs_in(&home, &navidrome);
    home.ask("queue_play", json!({"songs": songs(&["s-1", "s-2"]), "at": 0})).unwrap();
    until("the second song", || shown(&home)["song"]["id"] == "s-2");
    for name in WRITES {
        assert!(home.ask(name, json!({"id": "s-1", "on": true})).unwrap_err().starts_with("This version is being tried"), "{name}");
    }
    assert_eq!(told_navidrome(&navidrome), Vec::<String>::new());

    // The same with it on: the test above would see it.
    home.report(true);
    home.ask("queue_play", json!({"songs": songs(&["s-3", "s-4"]), "at": 0})).unwrap();
    until("the count", || told_navidrome(&navidrome).contains(&"/rest/scrobble true".to_string()));
    home.ask("love_song", json!({"id": "s-3", "on": true})).unwrap();
    assert!(told_navidrome(&navidrome).contains(&"/rest/star ".to_string()));
}

#[test]
fn a_song_is_counted_once_and_by_one_call_only() {
    let (folder, navidrome) = (Folder::new(), navidrome());
    let (home, _news) = home(&folder.0, &Chain::default());
    home.report(true);
    signs_in(&home, &navidrome);
    home.ask("queue_play", json!({"songs": songs(&["s-1", "s-2"]), "at": 0})).unwrap();
    let counted = || told_navidrome(&navidrome).iter().filter(|told| *told == "/rest/scrobble true").count();
    until("both to be counted", || counted() == 2);
    // Long enough for a second one to come.
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(counted(), 2);
    // Navidrome counts a play by that call too.
    assert!(!navidrome.calls().iter().any(|call| call.path.contains("reportPlayback")));
}

#[test]
fn a_play_that_was_kept_is_told_once_and_only_when_plays_are_reported() {
    let (folder, navidrome) = (Folder::new(), navidrome());
    let settings = folder.0.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(settings.join("listens-kept.json"), json!([{"whose": format!("{} joey", navidrome.base), "id": "s-9", "since_ms": 1000}]).to_string()).unwrap();
    let (home, _news) = home(&folder.0, &Chain::default());
    signs_in(&home, &navidrome);
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(told_navidrome(&navidrome), Vec::<String>::new(), "a version that is being tried tells nothing");
    home.report(true);
    until("the kept play", || !told_navidrome(&navidrome).is_empty());
    thread::sleep(Duration::from_millis(2500));
    let told: Vec<_> = navidrome.calls().into_iter().filter(|call| call.path == "/rest/scrobble").map(|call| (call.param("id").map(str::to_string), call.param("time").map(str::to_string))).collect();
    assert_eq!(told, [(Some("s-9".to_string()), Some("1000".to_string()))]);
}

/// Navidrome answers with an error once, while the last song of the queue plays.
#[test]
fn autoplay_asks_again_a_while_after_an_error() {
    let (folder, asked, file) = (Folder::new(), AtomicUsize::new(0), plain_flac(&signal(16, 2, 60 * 44_100), 2, 4096).0);
    let navidrome = FakeNavidrome::start_with_open_lines(move |call| match call.path.as_str() {
        "/rest/ping" => Reply::ok(""),
        "/rest/stream" => Reply::file(call, "audio/flac", &file),
        "/rest/getRandomSongs" if asked.fetch_add(1, Ordering::SeqCst) > 0 => {
            let songs: Vec<Json> = (0..50).map(|n| json!({"id": format!("r-{n}"), "title": format!("Random {n}"), "artist": format!("Artist {n}"), "duration": 200})).collect();
            Reply::ok(&format!(r#""randomSongs":{{"song":{}}}"#, json!(songs)))
        }
        _ => Reply::refused(0, "database is locked"),
    });
    let (home, news) = home(&folder.0, &Chain::default());
    home.picks_after(Duration::from_millis(50));
    signs_in(&home, &navidrome);
    home.ask("queue_play", json!({"songs": songs(&["s-1"]), "at": 0})).unwrap();
    until("more songs in the queue", || home.ask("queue", json!({})).unwrap()["songs"].as_array().unwrap().len() > 1);
    assert_eq!(news.lock().unwrap().iter().filter(|(name, _)| name == "autoplay-failed").count(), 1);
    let shown = shown(&home);
    assert_eq!((&shown["song"]["id"], &shown["goes"]), (&json!("s-1"), &json!(true)), "they come before it is over");
}

#[test]
fn the_sign_in_the_queue_and_the_settings_are_there_the_next_time() {
    let (folder, navidrome, chain) = (Folder::new(), navidrome(), Chain::default());
    let output;
    {
        let (home, _news) = home(&folder.0, &chain);
        signs_in(&home, &navidrome);
        home.ask("queue_add", json!({"songs": songs(&["s-1", "s-2", "s-3"]), "next": false})).unwrap();
        home.ask("queue_mix", json!({"on": true})).unwrap();
        home.ask("autoplay_set", json!({"on": false, "strength": 40})).unwrap();
        home.ask("room_set", json!({"on": true, "minutes": 5, "shows": "cover"})).unwrap();
        // A Mac plays to an output of its own, and the NAS has none.
        let plays_to = home.ask("headphones", json!({})).unwrap()["output"].as_str().map(str::to_string);
        output = plays_to.clone().unwrap_or("Scarlett Solo".to_string());
        home.ask("headphones_pick", json!({"output": output, "to": "dt-770-pro-x"})).unwrap();
        assert!(home.ask("headphones_pick", json!({"output": output, "to": "nobody"})).is_err());
        assert_eq!(home.ask("headphones_pick", json!({"output": "Put away", "to": null})).is_err(), plays_to.is_some());
        home.save().unwrap();
    }
    let (home, _news) = home(&folder.0, &chain);
    let who = home.ask("session", json!({})).unwrap();
    assert_eq!((&who["signed_in"], &who["user"]), (&json!(true), &json!("joey")));
    let back = home.ask("queue", json!({})).unwrap();
    assert_eq!((back["songs"].as_array().unwrap().len(), &back["player"]["goes"]), (3, &json!(false)));
    assert_eq!(home.ask("autoplay", json!({})).unwrap(), json!({"on": false, "strength": 40}));
    assert_eq!(home.ask("room", json!({})).unwrap()["minutes"], 5);
    assert_eq!(home.ask("headphones", json!({})).unwrap()["can"].as_array().unwrap().len(), 2);
    let kept = std::fs::read_to_string(folder.0.join("settings/headphones.json")).unwrap();
    assert_eq!(serde_json::from_str::<Json>(&kept).unwrap(), json!({"outputs": {output: "dt-770-pro-x"}}));
    // The password is in the keychain and in no file.
    assert_eq!(chain.0.lock().unwrap().values().collect::<Vec<_>>(), ["sesame-7"]);
    let mut folders = vec![folder.0.clone()];
    let mut files = 0;
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(next).unwrap().flatten() {
            if entry.path().is_dir() {
                folders.push(entry.path());
            } else {
                files += 1;
                assert!(!String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap()).contains("sesame-7"), "{:?}", entry.path());
            }
        }
    }
    assert!(files >= 4, "{files}");
}

/// A setting is written beside the old one, which it then takes the place of. So a computer that stops in between has one of
/// the two, and never half of one: whoever has the old file open still reads all of it.
#[test]
fn a_setting_is_never_half_written() {
    use std::io::Read;
    let (folder, chain) = (Folder::new(), Chain::default());
    let (home, _news) = home(&folder.0, &chain);
    let file = folder.0.join("settings/room.json");
    home.ask("room_set", json!({"on": true, "minutes": 5, "shows": "cover"})).unwrap();
    let old = std::fs::read_to_string(&file).unwrap();
    let (mut open, mut still) = (std::fs::File::open(&file).unwrap(), String::new());
    home.ask("room_set", json!({"on": false, "minutes": 10, "shows": "cover"})).unwrap();
    open.read_to_string(&mut still).unwrap();
    assert!(still == old && std::fs::read_to_string(&file).unwrap() != old);
}

#[test]
fn a_wrong_sign_in_says_why_and_keeps_nothing() {
    let (folder, navidrome, chain) = (Folder::new(), navidrome(), Chain::default());
    let (home, _news) = home(&folder.0, &chain);
    let why = home.ask("sign_in", json!({"address": navidrome.base, "user": "somebody", "password": "no"})).unwrap_err();
    assert_eq!(why, "Navidrome refused that user name and password.");
    assert!(chain.0.lock().unwrap().is_empty());
    assert_eq!(home.ask("sign_in", json!({"address": "", "user": "", "password": ""})).unwrap_err(), "Type Navidrome's address.");
}

#[test]
fn covers_and_songs_come_by_their_paths() {
    let (folder, navidrome) = (Folder::new(), navidrome());
    let (home, _news) = home(&folder.0, &Chain::default());
    assert_eq!(home.media("/cover/al-1/400", None).status, 401);
    signs_in(&home, &navidrome);
    let cover = home.media("/cover/al-1/400", None);
    assert_eq!((cover.status, cover.header("Content-Type"), cover.body.len()), (200, Some("image/jpeg"), 3_000));
    let part = home.media("/song/s-1", Some("bytes=0-3"));
    assert_eq!((part.status, &part.body[..]), (206, &b"fLaC"[..]));
}

/// An album of two songs, which Navidrome makes small.
fn navidrome_with_an_album() -> FakeNavidrome {
    let small = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/fixtures/tone.opus")).unwrap();
    FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/ping" => Reply::ok(""),
        "/rest/stream" if call.param("format") == Some("opus") => Reply::audio("audio/ogg", small.clone()),
        "/rest/getAlbum" => Reply::ok(r#""album":{"id":"al-1","name":"Souvlaki","coverArt":"al-1_66f1","songCount":2,"song":[{"id":"s-1","title":"Alison","size":1000},{"id":"s-2","title":"Machine Gun","size":1000}]}"#),
        "/rest/getCoverArt" => Reply::page(200, "image/jpeg", &noise(3_000, 7)),
        _ => Reply::refused(70, "not found"),
    })
}

/// Opens ATLAS anew with no connection and with its cache folder gone, as iOS may empty it. All of the album is there.
fn finds_the_download(folder: &Folder, chain: &Chain) {
    let _ = std::fs::remove_dir_all(folder.0.join("cache"));
    let (home, _news) = home(&folder.0, chain);
    let who = home.ask("session", json!({})).unwrap();
    assert_eq!((&who["signed_in"], &who["offline"]), (&json!(true), &json!(true)));
    let album = home.ask("album", json!({"id": "al-1"})).unwrap();
    assert_eq!(album["page"]["tracks"][1]["title"], "Machine Gun", "{album}");
    for size in ["400", "whole"] {
        let cover = home.media(&format!("/cover/al-1_66f1/{size}"), None);
        assert_eq!((cover.status, cover.body.len()), (200, 3_000), "{size}");
    }
    // How songs come is the device's own setting: the app says it at each start.
    home.ask("download_way", json!({"way": "small", "fetches": true})).unwrap();
    assert_eq!(home.ask("available", json!({"ids": ["s-1", "s-2", "s-3"]})).unwrap(), json!(["s-1", "s-2"]));
    let told = home.ask("downloads", json!({})).unwrap();
    assert_eq!((&told["albums"], &told["waits"]), (&json!(["al-1"]), &json!(0)));
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().map(|file| file.unwrap().path()).filter(|file| file.extension().is_some_and(|kind| kind == "song")).collect()
}

/// Where the list of what was downloaded is written down.
fn list_in(folder: &Folder) -> PathBuf {
    let mut files = std::fs::read_dir(folder.0.join("settings/downloads")).unwrap().map(|file| file.unwrap().path());
    files.find(|file| file.extension().is_some_and(|kind| kind == "json")).unwrap()
}

/// Downloads the album, and gives the folder its songs lie in.
fn downloads_the_album(folder: &Folder, chain: &Chain, navidrome: &FakeNavidrome) -> PathBuf {
    let (home, _news) = home(&folder.0, chain);
    signs_in(&home, navidrome);
    home.ask("download_way", json!({"way": "small", "fetches": true})).unwrap();
    home.ask("download_add", json!({"kind": "album", "id": "al-1", "name": "Souvlaki"})).unwrap();
    until("the album", || home.ask("downloads", json!({})).unwrap()["albums"] == json!(["al-1"]));
    until("the list", || ["s-1", "s-2"].iter().all(|id| std::fs::read_to_string(list_in(folder)).unwrap().contains(&format!("\"{id}\":1000"))));
    folder.0.join("settings/downloads/songs")
}

#[test]
fn a_download_is_whole_without_a_connection_and_with_the_cache_folder_gone() {
    let (folder, chain, navidrome) = (Folder::new(), Chain::default(), navidrome_with_an_album());
    downloads_the_album(&folder, &chain, &navidrome);
    navidrome.goes_away();
    finds_the_download(&folder, &chain);
}

/// The version before this kept the pages and covers of a download in the cache folder, and wrote no lengths down.
#[test]
fn a_download_of_the_version_before_gets_its_page_and_covers_too() {
    let (folder, chain, navidrome) = (Folder::new(), Chain::default(), navidrome_with_an_album());
    let songs = downloads_the_album(&folder, &chain, &navidrome);
    let (pages, covers) = (songs.join("pages"), songs.join("covers"));
    assert_eq!((files_in(&songs).len(), files_in(&pages).len(), files_in(&covers).len()), (2, 1, 2));
    let list = list_in(&folder);
    let old = || {
        let mut told: Json = serde_json::from_slice(&std::fs::read(&list).unwrap()).unwrap();
        // (not there yet when ATLAS was open for a moment only: it is written once Navidrome was asked again)
        told.as_object_mut().unwrap().remove("made");
        std::fs::write(&list, told.to_string()).unwrap();
    };

    // The cache folder was emptied already: they are fetched again, and no song is.
    old();
    for folder in [&pages, &covers, &folder.0.join("cache")] {
        std::fs::remove_dir_all(folder).unwrap();
    }
    let streams = || navidrome.calls().iter().filter(|call| call.path == "/rest/stream").count();
    let before = streams();
    {
        let (home, _news) = home(&folder.0, &chain);
        home.ask("session", json!({})).unwrap();
        home.ask("download_way", json!({"way": "small", "fetches": true})).unwrap();
        until("its page and covers", || (files_in(&pages).len(), files_in(&covers).len()) == (1, 2));
    }
    assert_eq!(streams(), before);

    // They are in the cache folder still: they are taken over, without a connection too.
    old();
    for (from, to) in [(&pages, "cache/pages-v1"), (&covers, "cache/covers")] {
        let to = folder.0.join(to);
        std::fs::create_dir_all(&to).unwrap();
        for file in files_in(from) {
            std::fs::rename(&file, to.join(file.file_name().unwrap())).unwrap();
        }
    }
    navidrome.goes_away();
    {
        let (home, _news) = home(&folder.0, &chain);
        home.ask("session", json!({})).unwrap();
        assert_eq!((files_in(&pages).len(), files_in(&covers).len()), (1, 2));
    }
    finds_the_download(&folder, &chain);
}

#[test]
fn fonts_and_pictures_that_were_added_come_by_their_paths_too() {
    let folder = Folder::new();
    let (home, _news) = home(&folder.0, &Chain::default());
    for (font, name, bytes) in [(true, "Tall%20Houses.otf", &b"OTTOthe rest"[..]), (false, "photo.jpg", b"\xff\xd8\xff\xe0the rest")] {
        let kept = home.keep_pick(font, name, bytes).unwrap();
        let answer = home.media(&format!("/pick/{}", kept["f"].as_str().unwrap()), None);
        assert_eq!((answer.status, answer.body.as_slice()), (200, bytes), "{name}");
    }
    for path in ["/pick/picks.json", "/pick/../picks.json", "/pick/00112233445566778899.otf"] {
        assert_eq!(home.media(path, None).status, 404, "{path}");
    }
}

#[test]
fn a_question_nobody_knows_or_without_its_words_is_answered_in_words() {
    let folder = Folder::new();
    let (home, _news) = home(&folder.0, &Chain::default());
    assert_eq!(home.ask("dance", json!({})).unwrap_err(), "Nothing here is called \"dance\".");
    assert!(home.ask("queue_jump", json!({})).unwrap_err().starts_with("\"at\" is not what was expected"));
    // Every name leads somewhere: none falls through to the end.
    let navidrome = navidrome();
    signs_in(&home, &navidrome);
    home.report(true);
    let quiet: Vec<&&str> = NAMES.iter().filter(|name| !["session", "sign_in"].contains(name)).filter(|name| home.ask(name, json!({})).is_err_and(|why| why.starts_with("Nothing here"))).collect();
    assert_eq!(quiet, Vec::<&&str>::new());
}

/// On this day asks for the songs that are not in the library too. Who does not ask is told nothing of them.
#[test]
fn a_days_missing_songs_are_told_to_who_asks_for_them() {
    let folder = Folder::new();
    let (home, _news) = home(&folder.0, &Chain::default());
    // One listen on the second day there ever was, at noon.
    let listens = json!({"v": 1, "dt": [129_600], "s": [-1], "songs": [], "albums": [], "artists": [], "outside": [["Blue Nines", "Tall Houses", "Attic"]], "families": [], "own": []}).to_string();
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/ping" => Reply::ok(""),
        "/atlas/api/listens" if call.param("by").is_some() => Reply::json(&listens),
        _ => Reply::refused(70, "not found"),
    });
    signs_in(&home, &navidrome);
    let ask = |more: Json| {
        let mut with = json!({"day": 1, "zone": [[0, 0]], "once": true});
        with.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        home.ask("this_day_songs", with).unwrap()
    };
    assert_eq!((ask(json!({})), ask(json!({"missing": false}))), (json!([]), json!([])));
    assert_eq!(ask(json!({"missing": true})), json!([{"id": null, "title": "Blue Nines", "artist": "Tall Houses", "album": "Attic", "nth": 0}]));
}

/// One time the device was opened: at which rate, whether as the song is, and every sample it was handed.
#[derive(Default)]
struct Heard {
    rate: u32,
    samples: Vec<f32>,
}

/// A device that keeps what it is handed. It has the rates of a real one.
struct Keeps(Speaker, Arc<Mutex<Vec<Heard>>>);

impl Output for Keeps {
    fn name(&self) -> String {
        "Pretend Solo".to_string()
    }
    fn offers(&self) -> Result<Vec<Offer>, String> {
        Ok([44_100, 48_000, 96_000].map(|rate| Offer { channels: 2, min_rate: rate, max_rate: rate, wire: Wire::F32 }).to_vec())
    }
    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.0.stop();
        let (stop, heard) = (Arc::new(AtomicBool::new(false)), self.1.clone());
        let stopped = stop.clone();
        let nth = {
            let mut heard = heard.lock().unwrap();
            heard.push(Heard { rate: plan.rate, samples: Vec::new() });
            heard.len() - 1
        };
        let device = thread::spawn(move || {
            let mut out = vec![0.0f32; 512];
            while !stopped.load(Ordering::SeqCst) && !feed.is_played_out() {
                if feed.waiting() < out.len() && !feed.is_ending() {
                    thread::sleep(Duration::from_micros(200));
                    continue;
                }
                let real = feed.pull_f32(&mut out, Instant::now());
                heard.lock().unwrap()[nth].samples.extend(&out[..real]);
                thread::sleep(Duration::from_micros(200));
            }
        });
        self.0.0 = Some((stop, device));
        Ok(Some(plan.rate))
    }
    fn stop(&mut self) {
        self.0.stop();
    }
}

/// The whole way a version of ATLAS goes, from the press to the device: what comes out is the files, sample for sample. Two
/// songs of one rate follow each other with nothing between them, and one of another rate has the device opened anew at its own.
#[test]
fn what_reaches_the_device_is_the_files_sample_for_sample() {
    let one = signal(16, 2, 2 * 44_100);
    let two: Vec<i32> = signal(16, 2, 2 * 44_100 + 777).iter().map(|sample| -sample / 2).collect();
    let three: Vec<i32> = signal(16, 2, 96_000 + 333).iter().map(|sample| sample / 3).collect();
    let files = [plain_flac(&one, 2, 4096).0, plain_flac(&two, 2, 4096).0, {
        // The same at 96,000: the rate is the first 20 bits of these eight bytes, and four bits at the head of each block.
        let (mut file, starts) = plain_flac(&three, 2, 4096);
        for (nth, start) in starts.iter().enumerate() {
            let end = starts.get(nth + 1).copied().unwrap_or(file.len());
            file[start + 2] = 0x7b;
            file[start + 7] = flac_header_check(&file[*start..start + 7]);
            recheck_flac_block(&mut file[*start..end]);
        }
        let facts = u64::from_be_bytes(file[18..26].try_into().unwrap());
        file[18..26].copy_from_slice(&(facts & (u64::MAX >> 20) | 96_000 << 44).to_be_bytes());
        file
    }];
    let navidrome = FakeNavidrome::start_with_open_lines(move |call| match (call.path.as_str(), call.param("id").unwrap_or("")) {
        ("/rest/ping", _) => Reply::ok(""),
        ("/rest/stream", id) => Reply::file(call, "audio/flac", &files[id[2..].parse::<usize>().unwrap() - 1]),
        ("/rest/getSong", id) => Reply::ok(&format!(r#""song":{{"id":"{id}","title":"{id}"}}"#)),
        _ => Reply::refused(70, "not found"),
    });
    let (folder, heard) = (Folder::new(), Arc::new(Mutex::new(Vec::<Heard>::new())));
    let places = Places { settings: folder.0.join("settings"), cache: folder.0.join("cache"), client: "Atlas Swift".to_string(), version: "0.1".to_string() };
    let keeps = heard.clone();
    let home = Home::with_devices(places, Box::new(Chain::default()), Box::new(|_, _| {}), move |_| {
        let keeps = keeps.clone();
        Box::new(move || Ok((Box::new(Keeps(Speaker(None), keeps.clone())) as Box<dyn Output>, None)))
    });
    signs_in(&home, &navidrome);
    home.ask("queue_play", json!({"songs": songs(&["s-1", "s-2", "s-3"]), "at": 0})).unwrap();
    until("the first song", || shown(&home)["moves"] == true);
    assert_eq!(shown(&home)["signal"]["mode"], "Bit-perfect");
    until("the last song", || shown(&home)["song"]["id"] == "s-3");
    until("the end", || heard.lock().unwrap().last().is_some_and(|one| one.rate == 96_000 && one.samples.len() >= three.len()));
    let whole = |songs: &[&[i32]]| -> Vec<f32> { songs.concat().iter().map(|sample| *sample as f32 / 32_768.0).collect() };
    let heard = heard.lock().unwrap();
    assert_eq!(heard.iter().map(|one| one.rate).collect::<Vec<_>>(), [44_100, 96_000]);
    assert!(heard[0].samples == whole(&[&one, &two]), "the first two are not the files, or not without a gap: {} of {}", heard[0].samples.len(), one.len() + two.len());
    assert!(heard[1].samples == whole(&[&three]), "the third is not the file: {} of {}", heard[1].samples.len(), three.len());
}

#[test]
fn the_silent_device_keeps_real_time() {
    let (folder, navidrome) = (Folder::new(), navidrome());
    let places = Places { settings: folder.0.join("settings"), cache: folder.0.join("cache"), client: "Atlas Swift".to_string(), version: "0.1".to_string() };
    let home = Home::silent(places, Box::new(Chain::default()), Box::new(|_, _| {}));
    signs_in(&home, &navidrome);
    home.ask("queue_play", json!({"songs": songs(&["s-1"]), "at": 0})).unwrap();
    until("the song to sound", || shown(&home)["moves"] == true);
    // The place in the song is looked at four times a second, so it is compared from one look to another.
    let look = || {
        let before = shown(&home)["at"].as_f64().unwrap();
        until("the next look", || shown(&home)["at"].as_f64().unwrap() != before);
        (Instant::now(), shown(&home)["at"].as_f64().unwrap())
    };
    let (began, from) = look();
    thread::sleep(Duration::from_secs(3));
    let (ended, to) = look();
    let (music, time) = (to - from, (ended - began).as_secs_f64());
    println!("{music:.3} s of music in {time:.3} s");
    assert!((music - time).abs() < 0.06, "{music} s of music in {time} s");
    assert_eq!(shown(&home)["signal"]["mode"], "Bit-perfect");
}

#[test]
fn the_volume_is_there_the_next_time() {
    let (folder, chain) = (Folder::new(), Chain::default());
    let file = folder.0.join("settings/volume.json");
    let percent = |home: &Arc<Home>| shown(home)["volume"]["percent"].clone();
    {
        let (home, _news) = home(&folder.0, &chain);
        assert_eq!((percent(&home), file.exists()), (json!(100), false));
        for to in [90.0, 71.0, 61.6] {
            home.ask("player_press", json!({"what": "volume", "to": to})).unwrap();
        }
        // By itself, for an app that is cut off: nobody closes it here, and nobody is signed in.
        until("the file", || std::fs::read_to_string(&file).is_ok_and(|text| text == "{\"percent\":62}"));
        // Closing the app while the volume is being written down waits for it: what is kept is the last one.
        let (other, done) = (home.clone(), Arc::new(AtomicBool::new(false)));
        let beside = std::thread::spawn({
            let done = done.clone();
            move || {
                while !done.load(Ordering::SeqCst) {
                    other.save().unwrap();
                }
            }
        });
        let missed = (0..400).filter(|turn| {
            let to = turn % 100;
            home.ask("player_press", json!({"what": "volume", "to": to})).unwrap();
            home.save().unwrap();
            std::fs::read_to_string(&file).unwrap() != format!("{{\"percent\":{to}}}")
        });
        let missed = missed.count();
        done.store(true, Ordering::SeqCst);
        beside.join().unwrap();
        assert_eq!(missed, 0);
        // And at once when the app closes.
        home.ask("player_press", json!({"what": "volume", "to": 40})).unwrap();
        home.save().unwrap();
    }
    {
        let (home, _news) = home(&folder.0, &chain);
        assert_eq!((percent(&home), &shown(&home)["volume"]["words"]), (json!(40), &json!("-23.9 dB")));
        home.ask("player_press", json!({"what": "volume", "to": 0})).unwrap();
        home.save().unwrap();
    }
    assert_eq!(percent(&home(&folder.0, &chain).0), 0);
    // A file that says nothing of use is no reason for silence, or for more than full.
    for text in ["", "{}", "{\"percent\":140}", "{\"percent\":\"40\"}", "[4"] {
        std::fs::write(&file, text).unwrap();
        assert_eq!(percent(&home(&folder.0, &chain).0), 100, "{text}");
    }
}

/// Two devices on one Atlas, asked by name as the app asks: each sees the other, a press here is done there, and a video that is on
/// show takes it. One gives the other its name, and has it play something.
#[test]
fn two_devices_know_each_other_once_they_are_asked_to() {
    let (navidrome, folders) = (navidrome(), [Folder::new(), Folder::new()]);
    let [(mac, _), (phone, phone_news)] = [home(&folders[0].0, &Chain::default()), home(&folders[1].0, &Chain::default())];
    assert_eq!(mac.ask("connect", json!({})).unwrap_err(), "Connect is not switched on.");
    assert!(mac.connect("toaster", "x").is_err());
    for (one, kind, name) in [(&mac, "mac", "The Mac"), (&phone, "iphone", "The iPhone")] {
        signs_in(one, &navidrome);
        one.connect(kind, name).unwrap();
    }
    phone.ask("queue_play", json!({"songs": songs(&["s-1", "s-2"]), "at": 0, "from": null})).unwrap();
    let other = || mac.ask("connect", json!({})).unwrap()["devices"][1].clone();
    until("the iPhone and its song", || other()["song"]["id"].is_string());
    let (told, id) = (other(), other()["device"].as_str().unwrap().to_string());
    assert_eq!((&told["name"], &told["kind"], &told["here"], &told["queue"]["of"]), (&json!("The iPhone"), &json!("iphone"), &json!(true), &json!(2)));
    assert!(phone_news.lock().unwrap().iter().any(|(name, _)| name == "connect"));

    phone.video_on(true);
    mac.ask("connect_send", json!({"what": {"to": id, "do": "pause"}})).unwrap();
    assert!(phone_news.lock().unwrap().iter().any(|(name, words)| name == "video-press" && words["press"].is_string()));
    phone.video_on(false);
    mac.ask("connect_send", json!({"what": {"to": id, "do": "pause"}})).unwrap();
    assert_eq!((other()["playing"].clone(), shown(&phone)["goes"].clone()), (json!(false), json!(false)));
    assert!(mac.ask("connect_send", json!({"what": {"to": "nobody", "do": "play"}})).is_err());

    mac.ask("connect_name", json!({"name": "Desk"})).unwrap();
    until("the new name", || phone.ask("connect", json!({})).unwrap()["devices"][1]["name"] == "Desk");
    // Another one is given its name from here, and keeps it.
    let list = mac.ask("connect_name", json!({"device": id, "name": "Pocket"})).unwrap();
    assert_eq!(list["name"], "Desk");
    assert_eq!(phone.ask("connect", json!({})).unwrap()["name"], "Pocket");
    until("the iPhone's new name", || other()["name"] == "Pocket");
    assert!(mac.ask("connect_name", json!({"device": "nobody", "name": "x"})).is_err());

    // "Play there": over there it plays, and here nothing has changed.
    let from = json!({"kind": "album", "id": "al-1", "name": "Souvlaki", "cover": null});
    mac.ask("connect_play", json!({"device": id, "songs": songs(&["s-3", "s-4"]), "at": 1, "from": from})).unwrap();
    let there = phone.ask("queue", json!({})).unwrap();
    assert_eq!((&there["player"]["song"]["id"], &there["player"]["goes"], &there["from"]["name"]), (&json!("s-4"), &json!(true), &json!("Souvlaki")));
    assert_eq!(mac.ask("queue", json!({})).unwrap()["songs"], json!([]));
    assert_eq!(mac.ask("connect_play", json!({"device": id, "songs": [], "at": 0})).unwrap_err(), "There is nothing to play.");

    // The Daily mix may be another one: said once Atlas is there.
    assert!(phone_news.lock().unwrap().iter().any(|(name, news)| name == "mix" && *news == json!({})));
    phone.connect_bye();
    until("the iPhone to be away", || other()["here"] == false);
}
