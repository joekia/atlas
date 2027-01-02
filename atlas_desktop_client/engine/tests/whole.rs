//! All of the library on the device, against a pretend NAS: what comes, what stays, what is fetched again and what never is.

#![cfg(feature = "navidrome")]

mod common;
#[path = "common/copies.rs"]
mod copies;
#[path = "common/library.rs"]
mod library;

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio_probe::catalogue::Catalogue;
use audio_probe::downloads::{Downloads, Form, Kind};
use audio_probe::media::Desk;
use audio_probe::moving::Moving;
use audio_probe::offline::Snapshots;
use audio_probe::subsonic::Server;
use common::*;
use copies::{Nas, fetched, held};
use serde_json::{Value as Json, json};

const FREE: u64 = 2_000_000_000;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!("atlas-whole-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Every file below a folder.
fn files(dir: &Path) -> Vec<PathBuf> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|one| one.path());
    all.flat_map(|path| if path.is_dir() { files(&path) } else { vec![path] }).collect()
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(30), "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The app, with its folders.
struct App {
    desk: Arc<Desk>,
    pages: Arc<Snapshots>,
    moving: Arc<Moving>,
    all: Arc<Downloads>,
    server: Arc<Server>,
}

struct Rig {
    folder: Folder,
    navidrome: FakeNavidrome,
    nas: Arc<Mutex<Nas>>,
    app: App,
}

impl App {
    fn opens(folder: &Folder, server: Server) -> App {
        let (desk, pages, moving, all) = (Arc::new(Desk::new(2).keeping_on_disk(&folder.0.join("cache/songs"), 1 << 30)), Snapshots::default(), Arc::<Moving>::default(), Arc::<Downloads>::default());
        desk.keep_covers(&folder.0.join("cache/covers"));
        pages.open(&folder.0.join("cache/pages"), 16);
        let pages = Arc::new(pages);
        moving.open(folder.0.join("cache/moving"));
        let (catalogue, server) = (Arc::<Catalogue>::default(), Arc::new(server));
        catalogue.open(folder.0.join("settings/library"));
        if server.line().up {
            let _ = catalogue.look(&server, || ());
        }
        all.with(catalogue.clone(), moving.clone(), pages.clone());
        desk.covers_by(move |server, song| catalogue.cover_of(server, song));
        all.open(&folder.0.join("settings/downloads"), &desk, &pages, &server);
        all.may_fetch(true);
        App { desk, pages, moving, all, server }
    }

    fn go(&self) {
        let server = self.server.clone();
        self.all.go(self.desk.clone(), self.pages.clone(), move || Some(server.clone()));
    }

    fn told(&self) -> Json {
        self.all.told(&self.desk, &self.server)
    }

    fn library(&self) -> Json {
        self.told()["library"].clone()
    }

    fn download(&self, form: Form) {
        self.all.library_download(&self.desk, &self.server, &self.pages, form).unwrap();
        self.go();
    }

    /// Waits for what the library says of itself, and does what the app does once a second.
    fn until(&self, what: &str, is_so: impl Fn(&Json) -> bool) {
        let began = Instant::now();
        while !is_so(&self.library()) {
            assert!(began.elapsed() < Duration::from_secs(40), "waited too long for {what}: {}", self.library());
            if self.all.is_due(&self.server, &self.pages) {
                self.go();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn is_here(&self) {
        self.until("all of it", |library| library["state"] == "here");
    }

    fn plays(&self, id: &str) -> Vec<u8> {
        let mut song = Vec::new();
        self.desk.reader(&self.server, id, Arc::default()).read_to_end(&mut song).unwrap();
        song
    }

    fn page(&self, name: &str) -> Result<Json, String> {
        self.pages.page(&self.server, name, || Err("no line".to_string()))
    }
}

impl Rig {
    fn new(nas: Nas) -> Rig {
        let (folder, (navidrome, nas)) = (Folder::new(), nas.starts());
        let app = App::opens(&folder, signs_in(&navidrome));
        Rig { folder, navidrome, nas, app }
    }

    /// The app is closed and opened again, and the system has emptied the folder for what can be fetched again.
    fn opened_again(&mut self) {
        self.app.all.may_fetch(false);
        std::thread::sleep(Duration::from_millis(400));
        let _ = std::fs::remove_dir_all(self.folder.0.join("cache"));
        self.app = App::opens(&self.folder, signs_in(&self.navidrome));
    }

    fn goes_down(&self) {
        held(&self.nas).library.down = true;
        let _ = self.app.server.ping();
        assert!(!self.app.server.line().up);
    }

    /// The songs that were fetched since there were so many.
    fn fetched_since(&self, before: usize) -> BTreeSet<String> {
        fetched(&self.navidrome).into_iter().skip(before).collect()
    }
}

fn signs_in(navidrome: &FakeNavidrome) -> Server {
    Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap()
}

#[test]
fn all_of_it_comes_with_what_belongs_to_it_and_stays_when_the_cache_is_emptied() {
    let mut rig = Rig::new(Nas::small());
    let (opus, whole) = { let nas = held(&rig.nas); (nas.bytes(true), nas.bytes(false)) };
    let sizes = rig.app.all.library_sizes(&rig.app.server).unwrap();
    let covers = 5 * 1_350_000 + 1_670_000 + 9 * 5_000;
    assert_eq!(sizes, json!({"songs": 9, "albums": 5, "whole": {"bytes": whole}, "opus": {"bytes": opus, "exact": true, "ready": 9}, "covers": covers}));
    assert_eq!(rig.app.library(), json!(null));

    rig.app.download(Form::Opus);
    rig.app.is_here();
    let told = rig.app.told();
    let mut library = told["library"].clone();
    assert!(library["since"].as_u64().is_some_and(|since| since > 1_700_000_000));
    library["since"] = json!(null);
    assert_eq!(library, json!({"form": "opus", "songs": 9, "here": 9, "bytes": opus, "bytes_here": opus, "keep": true, "state": "here", "why": null, "coming": null, "lost": [], "since": null, "ready": 9, "exact": true}));
    assert_eq!((told["songs"].as_array().unwrap().len(), &told["albums"], &told["waits"], &told["wants"]), (9, &json!(["al-cafe", "al-dis", "al-high", "al-live", "al-love"]), &json!(0), &json!([])));
    assert_eq!(rig.app.told()["turn"], told["turn"], "nothing is another one");
    assert_eq!(rig.fetched_since(0).len(), 9);
    assert!(rig.navidrome.calls().iter().all(|call| call.path != "/rest/stream"), "Navidrome has to make none of them small");
    let songs = rig.folder.0.join("settings/downloads/songs");
    let sizes: u64 = files(&songs).iter().map(|path| path.metadata().unwrap().len()).sum();
    assert_eq!(told["bytes"].as_u64().unwrap(), sizes, "it says how much room it takes, with the covers and the pages");

    // The app is opened again without a connection, and what lay in the cache folder is gone.
    held(&rig.nas).library.down = true;
    let _ = std::fs::remove_dir_all(rig.folder.0.join("cache"));
    let server = signs_in(&rig.navidrome);
    let _ = server.ping();
    rig.app = App::opens(&rig.folder, server);
    let app = &rig.app;
    app.desk.come_small(Some(&app.server), false);
    assert_eq!((app.library()["here"].clone(), app.library()["state"].clone()), (json!(9), json!("here")));
    for song in &held(&rig.nas).copies {
        assert!(app.desk.song_on_disk(&app.server, &song.id) && app.plays(&song.id) == song.opus, "{}", song.id);
    }
    assert_eq!(app.page("lyrics/s-stop").unwrap()["lines"][0]["text"], "The rain won't stop");
    for page in ["album/al-love", "album/al-high", "artist/p-aha", "artist/p-utada", "playlist/pl-1", "playlists", "favorites", "library", "lyrics/s-first"] {
        assert!(app.page(page).is_ok(), "{page}");
    }
    for (path, body) in [("/cover/al-al-high_66f1/400", "a picture of al-al-high_66f1, 400"), ("/cover/al-al-high_66f1/whole", "a picture of al-al-high_66f1, whole")] {
        let answer = app.desk.answer(&app.server, path, None);
        assert_eq!((answer.status, String::from_utf8(answer.body).unwrap()), (200, body.to_string()));
    }
    // A song has a cover of its own, which Navidrome makes. Its album's stands in for it.
    let answer = app.desk.answer(&app.server, "/cover/mf-s-take_66f1/400", None);
    assert_eq!(String::from_utf8(answer.body).unwrap(), "a picture of al-al-high_66f1, 400");
    // And the one that moves does so.
    assert_eq!(app.moving.albums(&app.server).unwrap(), json!(["al-high"]));
    let file = app.moving.small(&app.server, &app.desk, "al-high").unwrap().unwrap();
    assert_eq!(app.moving.answer(&format!("/moving/{file}"), None).body, copies::video(5000));
}

#[test]
fn a_song_that_broke_off_goes_on_after_the_app_was_closed() {
    let mut rig = Rig::new(Nas::small());
    held(&rig.nas).song("s-take").cut = Some(1_500_000);
    rig.app.download(Form::Whole);
    rig.app.until("the line to break", |library| library["why"].is_string());
    let why = rig.app.library();
    assert_eq!((&why["state"], &why["lost"]), (&json!("waits"), &json!([])), "{why}");
    // It was closed in the middle of it, and the line is good again.
    rig.app.all.may_fetch(false);
    held(&rig.nas).song("s-take").cut = None;
    let before = rig.navidrome.calls().len();
    rig.opened_again();
    rig.app.is_here();
    let ranges: Vec<u64> = rig.navidrome.calls()[before..].iter().filter(|call| call.path.ends_with("/s-take")).filter_map(|call| Some(call.range()?.0)).collect();
    assert!(ranges.first().is_some_and(|from| *from >= 512 * 1024), "what was here is not fetched again: {ranges:?}");
    let song = held(&rig.nas).song("s-take").whole.clone();
    assert!(rig.app.plays("s-take") == song);
    assert_eq!(files(&rig.folder.0.join("settings/downloads/songs/coming")), Vec::<PathBuf>::new());
}

/// Half a file goes on only with the same bytes.
#[test]
fn half_of_another_file_is_of_no_use() {
    let mut rig = Rig::new(Nas::small());
    held(&rig.nas).song("s-take").cut = Some(1_500_000);
    rig.app.download(Form::Whole);
    rig.app.until("the line to break", |library| library["why"].is_string());
    rig.app.all.may_fetch(false);
    {
        let mut nas = held(&rig.nas);
        let song = nas.song("s-take");
        song.cut = None;
        song.sounds("another", 77);
    }
    rig.opened_again();
    rig.app.is_here();
    let song = held(&rig.nas).song("s-take").whole.clone();
    assert!(rig.app.plays("s-take") == song);
}

#[test]
fn two_gigabytes_stay_free() {
    let rig = Rig::new(Nas::small());
    // Room for the first two songs, which are 3000 and 3001 bytes.
    rig.app.all.room(FREE + 6001);
    rig.app.download(Form::Opus);
    rig.app.until("the device to be full", |library| library["state"] == "full");
    let library = rig.app.library();
    assert_eq!((&library["here"], &library["bytes_here"], &library["why"], &library["lost"]), (&json!(2), &json!(6001), &json!("There is no room for more: 2 GB stay free on this device."), &json!([])));
    assert_eq!(rig.fetched_since(0).len(), 2, "no other is even begun");
    assert_eq!(rig.app.all.give(&rig.app.desk, &rig.app.server, 100), json!([]), "nor given to the system");
    rig.app.all.room(FREE + 1_000_000_000);
    rig.app.is_here();
}

#[test]
fn what_sounds_the_same_is_never_fetched_again() {
    let mut rig = Rig::new(Nas::small());
    rig.app.download(Form::Whole);
    rig.app.is_here();
    let (songs, lyrics) = (fetched(&rig.navidrome).len(), |rig: &Rig| rig.navidrome.calls().iter().filter(|call| call.path == "/rest/getLyricsBySongId").count());
    let words = lyrics(&rig);
    // New tags in two songs, another sound in one, one that is gone and one that is new.
    let old = held(&rig.nas).song("s-lullaby").whole.clone();
    {
        let mut nas = held(&rig.nas);
        nas.song("s-love").tags = "other".into();
        nas.song("s-first").tags = "other".into();
        nas.song("s-lullaby").sounds("another", 99);
        nas.copies.retain(|song| song.id != "s-tnt");
        let mut new = nas.song("s-marks").clone();
        new.id = "s-new".into();
        new.sounds("new", 55);
        nas.copies.push(new);
        nas.song("s-lullaby").status = Some(503);
    }
    rig.opened_again();
    rig.app.until("the new one", |_| rig.app.desk.downloaded(&rig.app.server, "s-new"));
    assert!(rig.app.plays("s-lullaby") == old, "the old one is here until the new one is");
    held(&rig.nas).song("s-lullaby").status = None;
    rig.opened_again();
    rig.app.is_here();
    assert_eq!(rig.fetched_since(songs), BTreeSet::from(["s-lullaby".to_string(), "s-new".to_string()]));
    let new = held(&rig.nas).song("s-lullaby").whole.clone();
    assert!(rig.app.plays("s-lullaby") == new);
    assert!(!rig.app.desk.downloaded(&rig.app.server, "s-tnt"), "one that left the library leaves the device");
    assert!(lyrics(&rig) >= words + 2, "the words come again where a file is another one");

    // And once more with nothing new: then there is nothing to fetch, of the songs or of what belongs to them.
    let (songs, calls) = (fetched(&rig.navidrome).len(), rig.navidrome.calls().len());
    rig.opened_again();
    rig.app.until("Atlas to be asked", |_| rig.navidrome.calls()[calls..].iter().any(|call| call.path == "/atlas/api/copies"));
    std::thread::sleep(Duration::from_millis(500));
    rig.app.is_here();
    assert_eq!(rig.fetched_since(songs), BTreeSet::new());
    let asked: Vec<String> = rig.navidrome.calls()[calls..].iter().map(|call| call.path.clone()).filter(|path| path.contains("getLyrics") || path.contains("getCoverArt") || path.contains("getAlbum") && !path.contains("List") || path.contains("/live/")).collect();
    assert_eq!(asked, Vec::<String>::new());
}

/// A device that was set up from a backup has the list and none of the files: no backup has the folder with the songs.
#[test]
fn what_is_gone_from_the_device_comes_again() {
    let mut rig = Rig::new(Nas::small());
    rig.app.download(Form::Opus);
    rig.app.until("all of it", |library| library["since"].is_u64());
    let songs = rig.folder.0.join("settings/downloads/songs");
    let names = |dir: &Path| -> BTreeSet<String> { files(dir).iter().map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).collect() };
    let had = names(&songs);
    rig.app.all.may_fetch(false);
    std::fs::remove_dir_all(&songs).unwrap();
    rig.opened_again();
    assert_eq!(rig.app.library()["here"], 0);
    rig.app.until("all of it again", |library| library["here"] == 9 && library["state"] == "here");
    assert_eq!(names(&songs), had);
}

/// Nobody hears half of the one and half of the other.
#[test]
fn one_that_plays_is_exchanged_when_it_is_over() {
    let mut rig = Rig::new(Nas::small());
    rig.app.download(Form::Whole);
    rig.app.is_here();
    let songs = fetched(&rig.navidrome).len();
    for id in ["s-love", "s-lullaby"] {
        held(&rig.nas).song(id).sounds("another", 99);
    }
    rig.opened_again();
    rig.app.desk.then(&rig.app.server, Some("s-love"));
    rig.app.go();
    until("the other one", || rig.fetched_since(songs).contains("s-lullaby"));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(rig.fetched_since(songs), BTreeSet::from(["s-lullaby".to_string()]));
    rig.app.desk.then(&rig.app.server, None);
    rig.app.all.library_pause(false);
    rig.app.go();
    until("this one", || rig.fetched_since(songs).contains("s-love"));
    rig.app.is_here();
}

/// "Keep it whole" is off: what is here stays as it is.
#[test]
fn it_follows_the_library_only_when_it_is_to() {
    let mut rig = Rig::new(Nas::small());
    rig.app.download(Form::Opus);
    rig.app.all.library_keep(false);
    rig.app.until("all of it", |library| library["since"].is_u64());
    held(&rig.nas).song("s-lullaby").sounds("another", 99);
    rig.opened_again();
    let asks = |rig: &Rig| rig.navidrome.calls().iter().filter(|call| call.path == "/atlas/api/copies").count();
    let before = asks(&rig);
    rig.app.go();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!((asks(&rig), rig.app.library()["keep"].clone()), (before, json!(false)));
    let songs = fetched(&rig.navidrome).len();
    rig.app.all.library_keep(true);
    rig.app.go();
    until("the new one", || rig.fetched_since(songs) == BTreeSet::from(["s-lullaby.opus".to_string()]));
    rig.app.is_here();
}

#[test]
fn what_can_not_be_had_holds_up_no_other() {
    let mut nas = Nas::small();
    nas.why = "Less than 200 GB are free on the NAS.";
    nas.song("s-love").lost = Some("ffmpeg can't read it");
    nas.song("s-love").is_made = false;
    nas.song("s-first").status = Some(404);
    nas.song("s-stop").status = Some(409);
    nas.song("s-tnt").is_made = false;
    let mut rig = Rig::new(nas);
    rig.app.download(Form::Opus);
    rig.app.until("the others", |library| library["here"] == 5 && library["state"] == "waits");
    let library = rig.app.library();
    assert_eq!((&library["why"], &library["ready"], &library["exact"]), (&json!("Less than 200 GB are free on the NAS."), &json!(7), &json!(false)));
    let lost = |id: &str, title: &str, why: &str| json!({"id": id, "title": title, "artist": "宇多田ヒカル", "album": "初恋 (First Love)", "album_id": "al-love", "cover": "al-al-love_66f1", "track": if id == "s-love" { 1 } else { 2 }, "of": 2, "why": why});
    assert_eq!(library["lost"], json!([lost("s-first", "First Love", "It is not in the library any more."), lost("s-love", "ラブソング (Love Song)", "Ffmpeg can't read it.")]));

    // It stays so after the app was closed, and nothing is asked for twice.
    let songs = fetched(&rig.navidrome).len();
    held(&rig.nas).song("s-stop").status = None;
    rig.opened_again();
    rig.app.until("the one that was late", |library| library["here"] == 6);
    assert_eq!(rig.fetched_since(songs), BTreeSet::from(["s-stop.opus".to_string()]));
    // "Try again", and the last copy is made.
    {
        let mut nas = held(&rig.nas);
        (nas.song("s-first").status, nas.song("s-tnt").is_made) = (None, true);
    }
    rig.app.all.library_retry();
    rig.app.go();
    rig.app.is_here();
    let library = rig.app.library();
    assert_eq!((&library["here"], library["lost"].as_array().unwrap().len(), &library["exact"]), (&json!(8), 1, &json!(true)));
}

/// Atlas has just started, or the line went: no song is at fault, and it goes on by itself.
#[test]
fn it_goes_on_when_the_nas_is_back() {
    let nas = Nas::small();
    let rig = Rig::new(nas);
    held(&rig.nas).atlas = Some(503);
    let no = rig.app.all.library_download(&rig.app.desk, &rig.app.server, &rig.app.pages, Form::Opus).unwrap_err();
    assert_eq!((no.as_str(), rig.app.library()), ("Atlas says: Atlas has just started.", json!(null)), "it does not begin with what nobody knows");
    held(&rig.nas).atlas = None;
    held(&rig.nas).song("s-stop").status = Some(503);
    rig.app.download(Form::Opus);
    rig.app.until("the first songs", |library| library["here"] == 2 && library["why"].is_string());
    held(&rig.nas).atlas = Some(503);
    held(&rig.nas).song("s-stop").status = None;
    std::thread::sleep(Duration::from_secs(5));
    let library = rig.app.library();
    assert_eq!((&library["state"], &library["why"], &library["lost"]), (&json!("waits"), &json!("Atlas says: Atlas has just started."), &json!([])));
    rig.app.all.library_pause(true);
    assert_eq!(rig.app.library()["state"], "paused");
    held(&rig.nas).atlas = None;
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(rig.app.library()["here"], 2);
    rig.app.all.library_pause(false);
    rig.app.go();
    rig.app.is_here();
    rig.goes_down();
    assert_eq!(rig.app.library()["state"], "here", "it is here without the NAS too");
}

/// iOS fetches while ATLAS is closed. It opens the app in the background for what has come: nobody is signed in yet, and there may
/// be no line.
#[test]
fn the_system_fetches_while_the_app_is_closed() {
    let rig = Rig::new(Nas::small());
    rig.app.all.may_fetch(false);
    rig.app.download(Form::Opus);
    assert_eq!(rig.app.library()["state"], "waits");
    let give = |app: &App, most: usize| app.all.give(&app.desk, &app.server, most);
    let given = give(&rig.app, 3);
    assert_eq!(given[0], json!({"id": "s-love", "mark": "50d0.050d0", "address": format!("{}/atlas/api/copies/s-love.opus", rig.navidrome.base), "bytes": 3000}));
    assert_eq!(give(&rig.app, 1)[0]["id"], "s-take", "each is given once");
    rig.app.all.give_back(&["s-take".to_string()]);

    // What is given is not fetched here, also not after a restart.
    let holder = |base: &str| Server::new(base, "joey", "nobody knows").unwrap();
    drop(rig.app);
    held(&rig.nas).library.down = true;
    let server = holder(&rig.navidrome.base);
    let _ = server.ping();
    let (before, app) = (rig.navidrome.calls().len(), App::opens(&rig.folder, server));
    assert_eq!(app.all.given(), json!([{"id": "s-first", "mark": "50d1.050d1"}, {"id": "s-love", "mark": "50d0.050d0"}, {"id": "s-stop", "mark": "50d2.050d2"}]));
    let put = |name: &str, bytes: &[u8]| { let path = rig.folder.0.join(name); std::fs::write(&path, bytes).unwrap(); path };
    let take = |id: &str, mark: &str, path: &Path| app.all.take(&app.desk, &app.server, id, mark, path);
    let love = held(&rig.nas).song("s-love").opus.clone();
    let file = put("love", &love);
    assert_eq!(take("s-love", "50d0.050d0", &file), json!({"taken": true, "why": null}));
    assert!(!file.exists() && app.desk.downloaded(&app.server, "s-love"), "it is moved");
    app.desk.come_small(None, true);
    assert!(app.plays("s-love") == love);

    // Half of one, and the words of an error.
    let first = held(&rig.nas).song("s-first").opus.clone();
    assert_eq!(take("s-first", "50d1.050d1", &put("half", &first[..2000])), json!({"taken": false, "why": "It is not as long as it should be."}));
    assert_eq!(app.all.given(), json!([{"id": "s-stop", "mark": "50d2.050d2"}]));
    assert_eq!(give(&app, 1)[0]["id"], "s-first", "it is given again");
    assert_eq!(take("s-first", "50d1.050d1", &put("words", &vec![b'<'; first.len()])), json!({"taken": false, "why": "It is no song."}));
    assert_eq!(take("s-stop", "another.1", &put("other", &first)), json!({"taken": false, "why": "It is not the one that was asked for."}));
    assert_eq!(take("s-gone", "1.1", &put("gone", &first)), json!({"taken": false, "why": "It is not in the library any more."}));
    // What did not come: the line broke, it is later, it is gone.
    app.all.missed("s-stop", "50d2.050d2", None);
    assert_eq!(app.all.given(), json!([]));
    let ids = |given: &Json| given.as_array().unwrap().iter().map(|one| one["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(ids(&give(&app, 3)), ["s-first", "s-stop", "s-take"]);
    app.all.missed("s-first", "50d1.050d1", Some(409));
    app.all.missed("s-stop", "50d2.050d2", Some(404));
    app.all.missed("s-take", "a mark from before", Some(404));
    assert_eq!((ids(&app.all.given()), ids(&give(&app, 1))), (vec!["s-take".to_string()], vec!["s-tnt".to_string()]));
    let library = app.library();
    assert_eq!((&library["here"], &library["lost"][0]["title"], &library["lost"][0]["why"]), (&json!(1), &json!("Don't Stop"), &json!("It is not in the library any more.")));
    app.all.library_pause(true);
    assert_eq!(give(&app, 5), json!([]));
    assert_eq!(rig.navidrome.calls().len(), before, "none of this asks anybody");

    // Somebody signs in, and the rest comes here. What iOS has is left to it.
    held(&rig.nas).library.down = false;
    let mut rig = Rig { app, ..rig };
    rig.opened_again();
    rig.app.all.library_pause(false);
    rig.app.go();
    rig.app.until("the rest", |library| library["here"] == 6);
    std::thread::sleep(Duration::from_millis(300));
    let songs: BTreeSet<String> = rig.fetched_since(0);
    assert!(!songs.contains("s-take.opus") && !songs.contains("s-tnt.opus") && !songs.contains("s-love.opus"), "{songs:?}");
    rig.app.all.give_back(&ids(&rig.app.all.given()));
    rig.app.go();
    rig.app.is_here();
}

/// A song that was downloaded by itself stays as it is, and the rest changes its form.
#[test]
fn another_form_takes_the_place_of_the_first() {
    let mut rig = Rig::new(Nas::small());
    let app = &rig.app;
    app.all.library_download(&app.desk, &app.server, &app.pages, Form::Opus).unwrap();
    app.all.add(&app.desk, &app.server, &app.pages, Kind::Album, "al-high", "High & Dry!").unwrap();
    app.go();
    app.until("the album", |library| library["here"].as_u64() >= Some(2));
    assert_eq!(fetched(&rig.navidrome)[0], "s-stop.opus", "what was asked for by itself comes first");
    app.is_here();
    assert!(rig.navidrome.calls().iter().all(|call| call.path != "/rest/stream"), "nobody else fetches it");
    assert_eq!(app.told()["wants"][0]["here"], 2);

    app.all.may_fetch(false);
    app.download(Form::Whole);
    let library = app.library();
    assert_eq!((&library["form"], &library["here"], app.told()["songs"].as_array().unwrap().len()), (&json!("whole"), &json!(2), 9), "the old ones play until the new ones are here");
    app.all.may_fetch(true);
    app.go();
    app.is_here();
    let (high, rest): (u64, u64) = {
        let mut nas = held(&rig.nas);
        let high = ["s-stop", "s-take"].map(|id| nas.song(id).opus.len() as u64).iter().sum();
        (high, nas.copies.iter().filter(|song| !["s-stop", "s-take"].contains(&song.id.as_str())).map(|song| song.whole.len() as u64).sum())
    };
    assert_eq!(app.library()["bytes_here"], high + rest);
    let love = held(&rig.nas).song("s-love").whole.clone();
    assert!(app.plays("s-love") == love);
    // It is not asked for by itself any more: then it has the library's form.
    app.all.remove(&app.desk, &app.server, &app.pages, Kind::Album, "al-high").unwrap();
    app.until("the last two", |library| library["here"] == 9 && library["state"] == "here");
    assert_eq!(rig.app.library()["bytes_here"], held(&rig.nas).bytes(false));
    rig.opened_again();
    assert_eq!(rig.app.library()["here"], 9);
}

#[test]
fn taking_it_off_gives_all_the_room_back() {
    let rig = Rig::new(Nas::small());
    let app = &rig.app;
    app.all.add(&app.desk, &app.server, &app.pages, Kind::Song, "s-lovesong", "Lovesong").unwrap();
    held(&rig.nas).song("s-lullaby").cut = Some(100);
    app.download(Form::Opus);
    app.until("most of it", |library| library["here"] == 8);
    app.until("the last one to break off", |library| library["why"].is_string());
    app.all.library_stop(&app.desk, &app.server, &app.pages, false).unwrap();
    std::thread::sleep(Duration::from_millis(600));
    let told = app.told();
    assert_eq!((&told["library"], &told["songs"], &told["albums"]), (&json!(null), &json!(["s-lovesong"]), &json!([])));
    rig.goes_down();
    assert!(app.page("lyrics/s-lovesong").is_ok(), "what was asked for by itself keeps what belongs to it");
    app.all.remove(&app.desk, &app.server, &app.pages, Kind::Song, "s-lovesong").unwrap();
    assert_eq!((app.told()["bytes"].clone(), files(&rig.folder.0.join("settings/downloads/songs"))), (json!(0), vec![]));
    assert_eq!(files(&rig.folder.0.join("settings/downloads")).len(), 1, "but for the list of what is wanted");
}

#[test]
fn what_came_can_stay() {
    let mut rig = Rig::new(Nas::small());
    let app = &rig.app;
    // Three whole albums are here, and half of one.
    app.all.room(FREE + 6 * 3010);
    held(&rig.nas).song("s-take").opus.truncate(3003);
    app.download(Form::Opus);
    app.until("the device to be full", |library| library["state"] == "full");
    let here = app.told()["songs"].clone();
    app.all.library_stop(&app.desk, &app.server, &app.pages, true).unwrap();
    let told = app.told();
    assert_eq!((&told["library"], &told["songs"]), (&json!(null), &here));
    let wants: BTreeSet<(String, String, String)> = told["wants"].as_array().unwrap().iter().map(|want| ["kind", "id", "name"].map(|part| want[part].as_str().unwrap().to_string())).map(|[kind, id, name]| (kind, id, name)).collect();
    let want = |kind: &str, id: &str, name: &str| (kind.to_string(), id.to_string(), name.to_string());
    assert_eq!(wants, BTreeSet::from([want("album", "al-love", "初恋 (First Love)"), want("album", "al-high", "High & Dry!"), want("album", "al-live", "Live (1992)"), want("song", "s-ore", "Ágætis Øre")]));
    rig.opened_again();
    assert_eq!(rig.app.told()["songs"], here);
    rig.goes_down();
    assert!(rig.app.page("album/al-high").is_ok() && rig.app.page("lyrics/s-stop").is_ok());
    assert!(rig.app.moving.small(&rig.app.server, &rig.app.desk, "al-high").unwrap().is_some());
}

/// The same goes for what is downloaded by itself: its lyrics come along, and its small moving cover.
#[test]
fn an_album_brings_its_lyrics_and_the_cover_that_moves() {
    let mut rig = Rig::new(Nas::small());
    let app = &rig.app;
    app.all.add(&app.desk, &app.server, &app.pages, Kind::Album, "al-high", "High & Dry!").unwrap();
    app.go();
    until("the album", || app.told()["albums"] == json!(["al-high"]));
    until("what belongs to it", || rig.navidrome.calls().iter().any(|call| call.path.starts_with("/atlas/live/")) && rig.navidrome.calls().iter().filter(|call| call.path == "/rest/getLyricsBySongId").count() == 2);
    std::thread::sleep(Duration::from_millis(300));
    held(&rig.nas).library.down = true;
    let _ = std::fs::remove_dir_all(rig.folder.0.join("cache"));
    let server = signs_in(&rig.navidrome);
    let _ = server.ping();
    rig.app = App::opens(&rig.folder, server);
    let app = &rig.app;
    assert_eq!(app.page("lyrics/s-stop").unwrap()["lines"][0]["text"], "The rain won't stop");
    assert!(app.moving.small(&app.server, &app.desk, "al-high").unwrap().is_some());
    app.all.remove(&app.desk, &app.server, &app.pages, Kind::Album, "al-high").unwrap();
    assert_eq!((app.told()["bytes"].clone(), files(&rig.folder.0.join("settings/downloads/songs"))), (json!(0), vec![]));
}
