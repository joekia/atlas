//! ATLAS Backup against a pretend Atlas: what is copied, how it is checked, and that nothing in a backup is ever lost.

#![cfg(feature = "navidrome")]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio_probe::backup::Backup;
use audio_probe::media::Desk;
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value as Json, json};

const T: i64 = 1_700_000_000_000;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!("atlas-backup-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(folder.join("drive")).unwrap();
        Folder(folder)
    }

    fn drive(&self) -> PathBuf {
        self.0.join("drive")
    }

    fn at(&self, name: &str) -> PathBuf {
        self.drive().join("ATLAS Backup").join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What the pretend Atlas has, and what goes wrong with it.
#[derive(Default)]
struct Has {
    music: Mutex<BTreeMap<String, (Vec<u8>, i64)>>,
    videos: Mutex<BTreeMap<String, (Vec<u8>, i64)>>,
    down: AtomicBool,
    old: AtomicBool,
    no_data: AtomicBool,
    /// Whether it changes a file between two parts of it.
    restless: AtomicBool,
}

impl Has {
    fn put(&self, path: &str, bytes: &[u8], changed: i64) {
        self.music.lock().unwrap().insert(path.to_string(), (bytes.to_vec(), changed));
    }
}

fn atlas(has: &Arc<Has>) -> FakeNavidrome {
    let has = has.clone();
    FakeNavidrome::start(move |call| {
        if has.down.load(Ordering::SeqCst) {
            return Reply::page(502, "text/plain", b"down");
        }
        if has.old.load(Ordering::SeqCst) {
            return Reply::page(404, "application/json", br#"{"error":"not found"}"#);
        }
        let rows = |of: &Mutex<BTreeMap<String, (Vec<u8>, i64)>>| of.lock().unwrap().iter().map(|(path, (bytes, changed))| json!([path, bytes.len(), changed])).collect::<Vec<_>>();
        match call.path.as_str() {
            "/atlas/api/backup" => Reply::json(&json!({"v": 1, "holds": {"playlists": 38, "loved": [412, 57, 9], "plays": 21304}, "music": rows(&has.music), "videos": rows(&has.videos)}).to_string()),
            "/atlas/api/backup/data" if has.no_data.load(Ordering::SeqCst) => Reply::page(503, "application/json", br#"{"error":"Atlas can't read Navidrome's database right now."}"#),
            "/atlas/api/backup/data" => Reply::file(call, "application/zip", b"PK the playlists"),
            "/atlas/api/backup/file" => {
                let of = if call.param("part") == Some("videos") { &has.videos } else { &has.music };
                let mut of = of.lock().unwrap();
                let Some((bytes, changed)) = of.get_mut(call.param("name").unwrap_or_default()) else {
                    return Reply::page(404, "application/json", br#"{"error":"That file isn't there any more."}"#);
                };
                let mut reply = Reply::file(call, "application/octet-stream", bytes);
                reply.more.push(("ETag", format!("\"{changed}-{}\"", bytes.len())));
                if has.restless.swap(false, Ordering::SeqCst) {
                    *changed += 5000;
                    bytes.iter_mut().for_each(|byte| *byte ^= 1);
                }
                reply
            }
            _ => Reply::page(404, "text/plain", b""),
        }
    })
}

struct Set {
    folder: Folder,
    has: Arc<Has>,
    atlas: FakeNavidrome,
    backup: Arc<Backup>,
}

impl Set {
    /// Three files of music, one of them of more than one part, and a folder that was chosen.
    fn new() -> Set {
        let (folder, has) = (Folder::new(), Arc::<Has>::default());
        has.put("Tall Houses/Low Rooms/01 Lanterns.flac", &noise(1_300_000, 1), T);
        has.put("Tall Houses/Low Rooms/cover.jpg", b"jpg", T);
        has.put("草東/醜奴兒/01 #1 & 50%.flac", b"abc", T);
        let atlas = atlas(&has);
        let set = Set { backup: open(&folder), folder, has, atlas };
        set.backup.choose(Some(&set.folder.drive())).unwrap();
        set
    }

    fn begin(&self, checks: bool) {
        let server = Arc::new(Server::new(&self.atlas.base, "joey", "open-sesame-42").unwrap());
        self.backup.start(Arc::new(Desk::new(2)), move || Some(server.clone()), checks).unwrap();
    }

    fn run(&self) -> Json {
        self.runs(false)
    }

    fn runs(&self, checks: bool) -> Json {
        self.begin(checks);
        until("the backup", || !self.backup.works());
        self.backup.told()
    }

    fn files_asked(&self) -> usize {
        self.atlas.calls().iter().filter(|call| call.path.ends_with("/file")).count()
    }
}

fn open(folder: &Folder) -> Arc<Backup> {
    let backup = Arc::<Backup>::default();
    backup.open(&folder.0.join("app"));
    backup
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(20), "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn all_in(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for one in fs::read_dir(folder).unwrap().flatten() {
        let name = one.file_name().into_string().unwrap();
        if one.path().is_dir() { found.extend(all_in(&one.path()).into_iter().map(|inside| format!("{name}/{inside}"))) } else { found.push(name) }
    }
    found.sort();
    found
}

#[test]
fn everything_is_copied_once_and_then_only_what_is_new() {
    let set = Set::new();
    let told = set.run();
    assert_eq!((&told["wrong"], &told["runs"], &told["due"]), (&Json::Null, &Json::Null, &json!(false)));
    assert_eq!((&told["last"]["files"], &told["last"]["bytes"], &told["last"]["older"], &told["last"]["missing"]), (&json!(3), &json!(1_300_006), &json!(0), &json!(0)));
    assert!(fs::read(set.folder.at("Music/Tall Houses/Low Rooms/01 Lanterns.flac")).unwrap() == noise(1_300_000, 1));
    assert_eq!(fs::read(set.folder.at("Music/草東/醜奴兒/01 #1 & 50%.flac")).unwrap(), b"abc");
    let changed = fs::metadata(set.folder.at("Music/Tall Houses/Low Rooms/cover.jpg")).unwrap().modified().unwrap();
    assert_eq!(changed.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64, T, "a copy has the time of the library's file");
    assert_eq!((&told["last"]["new"], &told["last"]["changed"]), (&json!(3), &json!(0)));
    assert_eq!(told["parts"], json!([{"id": "music", "count": 2, "bytes": 1_300_006, "stands": "checked"}, {"id": "playlists", "count": 38, "stands": "checked"},
        {"id": "hearts", "count": 412, "albums": 57, "artists": 9, "stands": "checked"}, {"id": "history", "count": 21304, "stands": "checked"},
        {"id": "atlas", "bytes": 16, "stands": "checked"}]));
    let folder = &told["folder"];
    assert!(folder["here"] == true && folder["free_bytes"].as_u64().is_some_and(|free| free > 0) && folder["name"].is_string(), "{folder}");
    let data = all_in(&set.folder.at("Data"));
    assert!(data.len() == 1 && data[0].starts_with("ATLAS data 20") && data[0].ends_with(".zip"), "{data:?}");
    let left: Vec<String> = all_in(&set.folder.at("")).into_iter().filter(|name| !name.contains('/')).collect();
    assert_eq!(left, ["READ ME.txt", "atlas-backup.json"], "nothing half is left");

    let asked = set.files_asked();
    set.run();
    assert_eq!(set.files_asked(), asked, "what is there is not asked for again");
    set.has.put("Tall Houses/Low Rooms/cover.jpg", b"png", T + 60_000);
    set.has.put("New/One/01.flac", b"new", T);
    let told = set.run();
    assert_eq!(set.files_asked(), asked + 2);
    assert_eq!(fs::read(set.folder.at("Music/Tall Houses/Low Rooms/cover.jpg")).unwrap(), b"png");
    assert_eq!((&told["last"]["files"], &told["last"]["new"], &told["last"]["changed"]), (&json!(4), &json!(1), &json!(1)));
}

#[test]
fn what_went_from_the_library_stays_in_the_backup() {
    let set = Set::new();
    set.run();
    set.has.music.lock().unwrap().remove("Tall Houses/Low Rooms/01 Lanterns.flac");
    let told = set.run();
    assert!(set.folder.at("Music/Tall Houses/Low Rooms/01 Lanterns.flac").is_file());
    assert_eq!((&told["last"]["files"], &told["last"]["older"], &told["last"]["older_bytes"]), (&json!(2), &json!(1), &json!(1_300_000)));
    set.has.music.lock().unwrap().clear();
    let told = set.run();
    assert_eq!(told["wrong"], "Atlas's list of the library is empty, so nothing was copied.");
    assert_eq!(told["last"]["files"], 2, "the last good one still counts");
}

#[test]
fn a_copy_that_went_bad_is_found_and_comes_anew() {
    let set = Set::new();
    set.run();
    let (song, cover) = (set.folder.at("Music/Tall Houses/Low Rooms/01 Lanterns.flac"), set.folder.at("Music/Tall Houses/Low Rooms/cover.jpg"));
    let mut bytes = fs::read(&song).unwrap();
    bytes[777_777] ^= 4;
    fs::write(&song, &bytes).unwrap();
    fs::write(&cover, b"cut off?").unwrap();
    set.run();
    assert_eq!(fs::read(&cover).unwrap(), b"jpg", "another size is seen at once");
    assert!(fs::read(&song).unwrap() == bytes, "the same size only when every copy is read");
    let told = set.runs(true);
    assert!(fs::read(&song).unwrap() == noise(1_300_000, 1));
    assert!(told["last"]["checked"].as_u64().unwrap() > 0 && told["wrong"].is_null());

    set.has.music.lock().unwrap().remove("Tall Houses/Low Rooms/cover.jpg");
    fs::write(&cover, b"gpj").unwrap();
    let told = set.runs(true);
    assert!(told["wrong"].as_str().unwrap().contains("damaged"), "one the library no longer has can't be mended: {told}");
    assert_eq!(fs::read(&cover).unwrap(), b"gpj", "and it isn't taken away");
}

#[test]
fn without_its_list_the_copies_are_found_again_and_nothing_is_written_over() {
    let set = Set::new();
    set.run();
    let asked = set.files_asked();
    fs::remove_file(set.folder.at("atlas-backup.json")).unwrap();
    let cover = set.folder.at("Music/Tall Houses/Low Rooms/cover.jpg");
    fs::write(&cover, b"mine, not ATLAS's").unwrap();
    // The other small one is the same, with another time: an older drive, or one that was copied by hand.
    let other = set.folder.at("Music/草東/醜奴兒/01 #1 & 50%.flac");
    fs::write(&other, b"abc").unwrap();
    let _ = fs::remove_file(set.folder.at("atlas-backup.before.json"));
    assert!(set.run()["wrong"].as_str().unwrap().contains("isn't in its folder any more"));
    set.backup.choose(Some(&set.folder.drive())).unwrap();
    let told = set.run();
    assert_eq!((&told["wrong"], &told["last"]["files"]), (&Json::Null, &json!(3)));
    assert_eq!(set.files_asked(), asked + 2, "the large one is known by its size and time");
    assert_eq!(fs::read(&cover).unwrap(), b"mine, not ATLAS's");
    assert_eq!(all_in(&set.folder.at("Music")), ["Tall Houses/Low Rooms/01 Lanterns.flac", "Tall Houses/Low Rooms/cover (2).jpg", "Tall Houses/Low Rooms/cover.jpg", "草東/醜奴兒/01 #1 & 50%.flac"]);
}

#[test]
fn names_that_no_other_system_takes_get_others_and_never_the_same_one() {
    let set = Set::new();
    set.has.put("Who?/Is: It/01 A.flac", b"one", T);
    set.has.put("Who?/Is: It/01 a.flac", b"two", T);
    set.has.put("Who_/Is_ It/01 A.flac", b"three", T);
    let told = set.run();
    assert_eq!(told["last"]["files"], 6);
    // What lies there is asked for, not each name: on a Mac's disk "a" and "A" are one name.
    let its = set.folder.at("Music/Who_/Is_ It");
    let mut held: Vec<String> = all_in(&its).iter().map(|name| fs::read_to_string(its.join(name)).unwrap()).collect();
    held.sort();
    assert_eq!(held, ["one", "three", "two"]);
    let asked = set.files_asked();
    set.run();
    assert_eq!(set.files_asked(), asked);
}

/// "é" in one sign or in two: two names in the library, and one on a Mac's disk.
#[test]
fn a_letter_that_is_written_in_two_ways_never_costs_a_copy() {
    let set = Set::new();
    set.has.put("Caf\u{e9}/01.flac", b"one", T);
    set.has.put("Cafe\u{301}/01.flac", b"two!", T);
    assert_eq!(set.run()["wrong"], Json::Null);
    let music = set.folder.at("Music");
    let mut held: Vec<String> = all_in(&music).iter().filter(|name| name.starts_with("Caf")).map(|name| fs::read_to_string(music.join(name)).unwrap()).collect();
    held.sort();
    assert_eq!(held, ["one", "two!"]);
    let asked = set.files_asked();
    set.run();
    assert_eq!(set.files_asked(), asked);
}

#[test]
fn a_line_that_is_down_is_waited_for_and_a_stop_is_a_stop() {
    let set = Set::new();
    set.has.down.store(true, Ordering::SeqCst);
    set.begin(false);
    until("the trouble", || !set.backup.told()["wrong"].is_null());
    let told = set.backup.told();
    assert!(told["runs"].is_object() && told["runs"]["seconds_left"].is_null() && told["parts"][0]["stands"] == "waits", "{told}");
    set.has.down.store(false, Ordering::SeqCst);
    until("the backup", || !set.backup.works());
    assert_eq!((&set.backup.told()["wrong"], &set.backup.told()["last"]["files"]), (&Json::Null, &json!(3)));

    set.has.down.store(true, Ordering::SeqCst);
    set.begin(false);
    set.backup.stop();
    until("the stop", || !set.backup.works());
    assert_eq!((&set.backup.told()["wrong"], &set.backup.told()["last"]["files"]), (&Json::Null, &json!(3)));
}

#[test]
fn a_file_that_changes_while_it_comes_is_never_half_the_one_and_half_the_other() {
    let set = Set::new();
    set.has.restless.store(true, Ordering::SeqCst);
    let told = set.run();
    assert!(told["wrong"].is_null(), "{told}");
    let there = set.has.music.lock().unwrap()["Tall Houses/Low Rooms/01 Lanterns.flac"].0.clone();
    assert!(fs::read(set.folder.at("Music/Tall Houses/Low Rooms/01 Lanterns.flac")).unwrap() == there);
}

#[test]
fn one_thing_that_does_not_come_does_not_hold_up_the_others() {
    let set = Set::new();
    set.has.no_data.store(true, Ordering::SeqCst);
    let told = set.run();
    assert_eq!(told["wrong"], "The playlists, hearts and plays did not come. Atlas says: Atlas can't read Navidrome's database right now.");
    assert_eq!((&told["last"]["files"], &told["last"]["missing"]), (&json!(3), &json!(1)));
    let stands = |told: &Json| told["parts"].as_array().unwrap().iter().map(|part| part["stands"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(stands(&told), ["checked", "failed", "failed", "failed", "failed"]);
    assert_eq!(open(&set.folder).told()["wrong"], told["wrong"], "it still says so when the app was closed");
    set.has.no_data.store(false, Ordering::SeqCst);
    let told = set.run();
    assert!(told["wrong"].is_null() && stands(&told).iter().all(|one| one == "checked"), "{told}");
}

#[test]
fn a_folder_that_is_not_there_is_not_made() {
    let set = Set::new();
    set.run();
    fs::rename(set.folder.drive(), set.folder.0.join("unplugged")).unwrap();
    assert_eq!(set.run()["wrong"], "The backup's folder isn't there. Is the drive plugged in?");
    assert!(!set.folder.drive().exists());
    fs::create_dir(set.folder.drive()).unwrap();
    assert!(set.run()["wrong"].as_str().unwrap().contains("isn't in its folder any more"), "another drive with the same name");
    assert!(all_in(&set.folder.drive()).is_empty());
}

#[test]
fn the_library_itself_is_no_place_for_it() {
    let folder = Folder::new();
    fs::create_dir_all(folder.drive().join("library/.doctor-trash")).unwrap();
    fs::create_dir_all(folder.drive().join("library/Somebody")).unwrap();
    let backup = open(&folder);
    for at in [folder.drive(), folder.drive().join("library"), folder.drive().join("library/Somebody")] {
        assert!(backup.choose(Some(&at)).unwrap_err().contains("music library itself"));
    }
    assert!(backup.choose(Some(Path::new("drive"))).is_err() && backup.choose(Some(&folder.0.join("none"))).is_err());
    assert_eq!(backup.told()["folder"], Json::Null);
    assert!(backup.start(Arc::new(Desk::new(2)), || None, false).is_err());
}

#[test]
fn an_atlas_without_its_part_says_what_is_missing() {
    let set = Set::new();
    set.has.old.store(true, Ordering::SeqCst);
    assert_eq!(set.run()["wrong"], "Atlas on the NAS has no part in the backup yet. It needs its update first.");
}

#[test]
fn another_device_goes_on_with_it_and_videos_come_when_they_are_wanted() {
    let set = Set::new();
    set.has.videos.lock().unwrap().insert("Tall Houses - Lanterns.mp4".to_string(), (b"mp4".to_vec(), T));
    set.run();
    assert!(!set.folder.at("Music videos").exists());
    let asked = set.files_asked();
    let again = Arc::<Backup>::default();
    again.open(&set.folder.0.join("another"));
    assert_eq!(again.told()["last"], Json::Null);
    again.choose(Some(&set.folder.at(""))).unwrap();
    assert_eq!(again.told()["folder"]["place"], json!(set.folder.at("")), "its own folder will do as well");
    assert_eq!(again.told()["last"], set.backup.told()["last"]);
    let set = Set { backup: again, ..set };
    set.backup.with_videos(true).unwrap();
    set.run();
    assert_eq!(set.files_asked(), asked + 1);
    assert_eq!(fs::read(set.folder.at("Music videos/Tall Houses - Lanterns.mp4")).unwrap(), b"mp4");
    let after = open(&set.folder);
    assert_eq!(after.told()["folder"]["path"], json!(set.folder.drive()), "it is remembered");
}

#[test]
fn the_reminder_comes_after_a_month_and_can_wait() {
    let set = Set::new();
    let file = set.folder.0.join("app/backup.json");
    let ago = |days: u64| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() - days * 86400;
    for (days, is_due) in [(29, false), (31, true)] {
        fs::write(&file, json!({"folder": set.folder.drive(), "last": {"at": ago(days)}, "quiet": ago(days - 1)}).to_string()).unwrap();
        let backup = open(&set.folder);
        assert_eq!(backup.told()["due"], is_due, "{days} days");
        backup.later().unwrap();
        assert_eq!(open(&set.folder).told()["due"], false);
    }
    assert_eq!(set.backup.told()["due"], false, "not on the day the folder was chosen");
    fs::write(&file, json!({"folder": set.folder.drive(), "last": {"at": ago(90)}}).to_string()).unwrap();
    let backup = open(&set.folder);
    assert_eq!((&backup.told()["due"], &backup.told()["remind"]), (&json!(true), &json!(true)));
    backup.remind(false).unwrap();
    assert_eq!((&backup.told()["due"], &open(&set.folder).told()["remind"]), (&json!(false), &json!(false)));
}
