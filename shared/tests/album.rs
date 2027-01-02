//! What is done to an album on the NAS, and everything here that follows it: against a pretend Navidrome, Doctor and Atlas in one.

#[path = "../../engine/tests/common/mod.rs"]
mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use atlas_shared::{Home, Locker, Places};
use common::*;
use serde_json::{Value as Json, json};

/// The number the album has before, and the one it has afterwards.
const BEFORE: &str = "0ldWeezerNumber";
const AFTER: &str = "n3wWeezerNumber";

struct NoKeys;

impl Locker for NoKeys {
    fn peek(&self, _: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn read(&self, _: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn write(&self, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn remove(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

/// A folder of its own for one test, gone afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!("atlas-album-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    /// Every file with these bytes in it, by its path.
    fn with(&self, bytes: &[u8]) -> Vec<String> {
        fn all(folder: &Path, found: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                if entry.path().is_dir() { all(&entry.path(), found) } else { found.push(entry.path()) }
            }
        }
        let mut found = Vec::new();
        all(&self.0, &mut found);
        // (the app goes on writing meanwhile: one under its first name may have its own by now)
        found.retain(|file| std::fs::read(file).is_ok_and(|all| all.windows(bytes.len()).any(|part| part == bytes)));
        found.iter().map(|file| file.strip_prefix(&self.0).unwrap().to_string_lossy().into_owned()).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type News = Arc<Mutex<Vec<(String, Json)>>>;

fn home(folder: &Folder) -> (Arc<Home>, News) {
    let news = News::default();
    let told = news.clone();
    let places = Places { settings: folder.0.join("settings"), cache: folder.0.join("cache"), client: "Atlas Swift".to_string(), version: "0.1".to_string() };
    (Home::silent(places, Box::new(NoKeys), Box::new(move |name, news| told.lock().unwrap().push((name.to_string(), news.clone())))), news)
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let begun = Instant::now();
    while !is_so() {
        assert!(begun.elapsed() < Duration::from_secs(20), "{what} took too long");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A picture that is told from the others by what is in it.
fn picture(of: &str) -> Vec<u8> {
    [&b"\xff\xd8\xff\xe0"[..], format!("the picture {of}").as_bytes(), &[7; 400]].concat()
}

/// A video as short as one can be.
fn video(of: &str) -> Vec<u8> {
    let a_box = |name: &[u8], inside: &[u8]| [&(inside.len() as u32 + 8).to_be_bytes()[..], name, inside].concat();
    [a_box(b"ftyp", b"isom"), a_box(b"moov", b"1234"), a_box(b"mdat", format!("the video {of}").as_bytes())].concat()
}

/// The NAS: Navidrome, Atlas and Doctor, before the album is imported again and gets another cover (0), after both (1), and when it
/// was thrown out some hours later (2).
fn nas(after: Arc<AtomicUsize>) -> FakeNavidrome {
    let began = now();
    FakeNavidrome::start_with_open_lines(move |call| {
        let (is_after, is_gone) = (after.load(Ordering::SeqCst) > 0, after.load(Ordering::SeqCst) == 2);
        let began = if is_gone { began - 7200 } else { began };
        let (id, mark) = if is_after { (AFTER, "2") } else { (BEFORE, "1") };
        let name = if is_after { "Weezer (Blue Album)" } else { "Weezer" };
        let song = |nth: u32| json!({"id": format!("s-{nth}"), "title": format!("Song {nth}"), "artist": "Weezer", "artistId": "ar-1", "album": name, "albumId": id, "coverArt": format!("dc-{id}:1"), "track": nth, "duration": 200, "suffix": "flac"});
        let album = json!({"id": id, "name": name, "version": if is_after { "Blue Album" } else { "" }, "artist": "Weezer", "artistId": "ar-1", "songCount": 2, "duration": 400, "year": 1994, "coverArt": format!("al-{id}_{mark}"), "starred": "2026-01-01T00:00:00Z", "created": "2026-01-01T00:00:00Z"});
        let with_songs = || {
            let mut one = album.clone();
            one["song"] = json!([song(1), song(2)]);
            one
        };
        let ok = |name: &str, inside: Json| Reply::ok(&format!("\"{name}\":{inside}"));
        let job = |job: &str, kind: &str, before: &str| json!({"job": job, "kind": kind, "title": "Weezer", "artist": "Weezer", "state": "done", "words": format!("Weezer did {job}"), "album_id": AFTER, "before": before, "when": began, "undo": true, "until": began + 86_400, "undoes": null, "moving": kind == "cover"});
        match call.path.as_str() {
            "/rest/ping" => Reply::ok(""),
            "/rest/getAlbum" if call.param("id") == Some(id) && !is_gone => ok("album", with_songs()),
            "/rest/getArtist" => ok("artist", json!({"id": "ar-1", "name": "Weezer", "albumCount": 1, "album": [album]})),
            "/rest/getAlbumList2" => ok("albumList2", json!({"album": [album]})),
            "/rest/getStarred2" => ok("starred2", json!({"album": [album], "song": [song(1)]})),
            "/rest/getSong" => ok("song", song(1)),
            "/rest/getCoverArt" => Reply::page(200, "image/jpeg", &picture(mark)),
            "/doctor/api/album/jobs" => Reply::json(&json!({"ok": true, "now": null, "next": [], "done": if is_after { json!([job("j-2", "cover", AFTER), job("j-1", "release", BEFORE)]) } else { json!([]) }}).to_string()),
            path if path == format!("/doctor/api/album/{id}") => Reply::json(&json!({"ok": true, "id": id, "title": "Weezer", "disambig": "", "artist": "Weezer", "songs": 2, "size": 60_000_000, "format": "FLAC", "folder": "Weezer/(1994) Weezer", "cover": {"shown": "moving", "moving": {"seconds": 15, "bytes": 7_000_000}, "still": null}, "release": null, "imported": began, "how": "files", "job": null}).to_string()),
            path if path.starts_with("/doctor/api/album/") && !path.contains("picture") => Reply::page(404, "application/json", br#"{"ok":false,"why":"gone","msg":"Navidrome doesn't have this album any more."}"#),
            "/doctor/api/album/picture/own-1.jpg" => Reply::page(200, "image/jpeg", &picture("of Doctor's")),
            "/doctor/api/state" => Reply::json(r#"{"token":"t"}"#),
            "/doctor/api/action" => Reply::json(&json!({"ok": true, "msg": "Starts in a moment", "job": job("j-3", "name", AFTER), "looking": true}).to_string()),
            path if path == format!("/atlas/api/album/{id}/songs") && !is_gone => {
                let row = |no: u32, song: Json| json!({"disc": 1, "no": no, "title": format!("Song {no}"), "artist": "Weezer", "length": 200, "here": !song.is_null(), "song": song, "apart": false, "want": null, "wish": {"title": "x"}, "elsewhere": null});
                Reply::json(&json!({"album": {"id": id, "title": "Weezer", "artist": "Weezer", "state": "known", "why": null, "rows": [row(1, json!("s-1")), row(2, json!("s-2")), row(3, Json::Null)], "others": [], "want": null, "wish": null, "hunting": true}}).to_string())
            }
            // Atlas looks through the library less often: it has the old number for now, and the old cover.
            "/atlas/api/lib" => Reply::json(&json!({"v": 2, "albums": [["a437", "Weezer", "Weezer", "ar", 1994, 2, 400, "FLAC 16/44", "x.jpg", "", [], "#aabbcc", "album", BEFORE, 0, "", "", 1]], "tracks": []}).to_string()),
            "/atlas/live/a437.mp4" => {
                let mut reply = Reply::file(call, "video/mp4", &video("1"));
                reply.more.push(("ETag", "\"67a1-1f\"".to_string()));
                reply
            }
            _ => Reply::refused(70, "not found"),
        }
    })
}

fn signs_in(home: &Arc<Home>, nas: &FakeNavidrome) {
    home.ask("sign_in", json!({"address": nas.base, "user": "joey", "password": "sesame-7"})).unwrap();
}

#[test]
fn everything_that_keeps_an_albums_number_follows_it() {
    let (folder, after) = (Folder::new(), Arc::new(AtomicUsize::new(0)));
    let nas = nas(after.clone());
    // What takes long to come about by itself is written down here as the app writes it.
    let seed = |name: &str, what: Json| {
        let file = folder.0.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, what.to_string()).unwrap();
    };
    let cover = format!("al-{BEFORE}_1");
    seed("settings/daily-mix.json", json!({"day": "2026-12-24", "songs": [{"id": "s-1", "album_id": BEFORE, "cover": format!("dc-{BEFORE}:1")}]}));
    seed("settings/picks/picks.json", json!({"artists": {"ar-1": {"backdrop": {"cover": cover}}}, "fonts": []}));
    seed("settings/notices.json", json!({"known": ["in/", "in/h-1"], "items": [{"id": "in/h-1", "kind": "arrived", "title": "Weezer", "artist": "Weezer", "album": BEFORE, "time": now() - 60, "seen": true, "said": true}]}));
    seed("cache/videos-v1/videos.json", json!({"from": nas.base, "mark": "1", "songs": ["s-1"], "files": {}, "about": {"s-1": {"song": {"id": "s-1", "album_id": BEFORE, "cover": cover}}}}));
    let (home, news) = home(&folder);
    signs_in(&home, &nas);
    home.report(true);

    // Everything that is looked at, listened to and downloaded.
    let album = home.ask("album", json!({"id": BEFORE})).unwrap();
    for (what, with) in [("artist", json!({"id": "ar-1"})), ("albums", json!({"order": "name", "from": 0})), ("moving_albums", json!({})), ("download_add", json!({"kind": "album", "id": BEFORE, "name": "Weezer"}))] {
        home.ask(what, with).unwrap_or_else(|why| panic!("{what}: {why}"));
    }
    let songs = album["page"]["tracks"].clone();
    home.ask("queue_play", json!({"songs": songs, "at": 0, "from": {"kind": "album", "id": BEFORE, "name": "Weezer", "cover": cover}})).unwrap();
    home.ask("queue_add", json!({"songs": songs, "next": false})).unwrap();
    let shown = |home: &Arc<Home>, cover: &str| home.media(&format!("/cover/{cover}/400"), None).body;
    for one in [cover.clone(), format!("dc-{BEFORE}%3A1"), format!("dc-{BEFORE}:1")] {
        assert_eq!(shown(&home, &one), picture("1"));
    }
    home.ask("moving_small", json!({"id": BEFORE})).unwrap();
    home.ask("moving_cover", json!({"id": BEFORE})).unwrap();
    home.save().unwrap();
    until("the marks", || folder.0.join("cache/covers.json").exists());
    let kept = folder.with(BEFORE.as_bytes());
    for place in ["settings/daily-mix.json", "settings/picks/picks.json", "settings/notices.json", "settings/downloads/", "settings/queue", "cache/pages-v1/", "cache/moving-v2/albums.json", "cache/videos-v1/", "cache/covers.json"] {
        assert!(kept.iter().any(|file| file.starts_with(place)), "{place} does not keep the number, so this test says nothing of it: {kept:?}");
    }
    assert!(!folder.with(b"the picture 1").is_empty() && !folder.with(b"the video 1").is_empty());

    // It is imported again and gets another cover.
    after.store(1, Ordering::SeqCst);
    let jobs = home.ask("album_set_jobs", json!({})).unwrap();
    assert_eq!(jobs["done"][0]["cover"], format!("al-{AFTER}_2"), "the picture it has now");
    let told = |news: &News| news.lock().unwrap().iter().filter(|(name, _)| name == "album").map(|(_, what)| what.clone()).collect::<Vec<_>>();
    assert_eq!(told(&news), [json!({"before": BEFORE, "album_id": AFTER, "cover": format!("al-{AFTER}_2")}), json!({"before": AFTER, "album_id": AFTER, "cover": format!("al-{AFTER}_2")})]);

    let queue = home.ask("queue", json!({})).unwrap().to_string();
    assert!(!queue.contains(BEFORE) && queue.contains(AFTER) && queue.contains("Weezer (Blue Album)"), "{queue}");
    home.save().unwrap();
    until("the marks", || !folder.with(BEFORE.as_bytes()).iter().any(|file| file == "cache/covers.json"));
    assert_eq!(folder.with(BEFORE.as_bytes()), ["settings/albums.json"], "nothing but the list of old numbers has it");
    // (a page that is kept is another file each time it is written)
    let pages = ["cache/pages-v1/", "settings/downloads/songs/pages/"];
    for place in kept.iter().filter(|file| !pages.iter().any(|pages| file.starts_with(pages))) {
        assert!(folder.with(AFTER.as_bytes()).contains(place), "{place} has the new one");
    }
    for place in pages {
        assert!(folder.with(AFTER.as_bytes()).iter().any(|file| file.starts_with(place)), "{place} has the new one");
    }
    assert!(folder.with(b"the picture 1").is_empty(), "no copy of the old cover is left");
    assert!(folder.with(b"the video 1").is_empty(), "nor of what moved of it");
    until("the new cover", || !folder.with(b"the picture 2").is_empty());

    // Whoever still asks by the old number gets the album.
    let page = home.ask("album", json!({"id": BEFORE})).unwrap();
    assert_eq!((&page["page"]["id"], &page["page"]["title"], &page["page"]["disambig"]), (&json!(AFTER), &json!("Weezer"), &json!("Blue Album")));
    assert_eq!(home.ask("album_set", json!({"id": BEFORE, "now": now(), "ahead": 0})).unwrap()["id"], AFTER);
    assert_eq!(home.ask("downloads", json!({})).unwrap()["wants"][0]["name"], "Weezer (Blue Album)");
    // Atlas still has the old video: the new cover does not move before the new one is there.
    assert_eq!((home.ask("moving_albums", json!({})).unwrap(), home.ask("moving_small", json!({"id": AFTER})).unwrap()), (json!([AFTER]), Json::Null));
    // Each job is taken in once, also by the app that is opened the next time.
    home.ask("album_set_jobs", json!({})).unwrap();
    assert_eq!(told(&news).len(), 2);
}

#[test]
fn an_album_that_was_changed_on_another_device_is_found_by_the_number_it_had() {
    let (folder, after) = (Folder::new(), Arc::new(AtomicUsize::new(1)));
    let nas = nas(after);
    let (home, news) = home(&folder);
    signs_in(&home, &nas);
    assert_eq!(home.ask("album", json!({"id": BEFORE})).unwrap()["page"]["id"], AFTER);
    assert!(news.lock().unwrap().iter().any(|(name, _)| name == "album"));
    assert!(home.ask("album", json!({"id": "nobody's"})).is_err());
}

#[test]
fn an_album_that_left_the_library_is_not_asked_for_again_and_again() {
    let folder = Folder::new();
    let nas = nas(Arc::new(AtomicUsize::new(2)));
    let (home, news) = home(&folder);
    signs_in(&home, &nas);
    let asked = || nas.calls().iter().filter(|call| call.path == "/rest/getAlbum").count();
    home.ask("album_set_jobs", json!({})).unwrap();
    let once = asked();
    home.ask("album_set_jobs", json!({})).unwrap();
    assert!(once > 0 && asked() == once);
    assert!(!news.lock().unwrap().iter().any(|(name, _)| name == "album"));
}

#[test]
fn looking_and_pressing_wait_until_things_may_be_changed() {
    let folder = Folder::new();
    let nas = nas(Arc::new(AtomicUsize::new(1)));
    let (home, _) = home(&folder);
    signs_in(&home, &nas);
    let sent = || nas.calls().iter().filter(|call| call.path == "/doctor/api/action").map(|call| serde_json::from_slice::<Json>(&call.body).unwrap()).collect::<Vec<_>>();
    let name = json!({"id": AFTER, "title": "Weezer", "disambig": "Blue Album"});
    for (what, with) in [("album_set_name", name.clone()), ("album_set_covers", json!({"id": AFTER, "again": true, "now": now(), "ahead": 0})), ("album_set_releases", json!({"id": AFTER, "words": "Weezer - Weezer"}))] {
        assert!(home.ask(what, with).unwrap_err().contains("changes nothing"), "{what}");
    }
    assert!(sent().is_empty());
    home.report(true);
    assert_eq!(home.ask("album_set_name", name).unwrap()["mine"], true);
    assert_eq!(sent(), [json!({"op": "album_set_name", "id": AFTER, "title": "Weezer", "disambig": "Blue Album", "token": "t"})]);
    // The pictures come by the app's own address.
    assert_eq!(home.media("/album-cover/picture/own-1.jpg", None).body, picture("of Doctor's"));
    assert_eq!(home.cover_bytes("/album-cover/picture/own-1.jpg").unwrap(), picture("of Doctor's"));
}

#[test]
fn the_songs_an_album_lacks_are_asked_for_by_the_number_it_has_now_and_are_told_once() {
    let (folder, after) = (Folder::new(), Arc::new(AtomicUsize::new(0)));
    let nas = nas(after.clone());
    let (home, _) = home(&folder);
    signs_in(&home, &nas);
    after.store(1, Ordering::SeqCst);
    home.ask("album_set_jobs", json!({})).unwrap();
    let ask = |have: Json| home.ask("album_songs", json!({"id": BEFORE, "songs": ["s-1", "s-2"], "have": have})).unwrap();
    let first = ask(Json::Null);
    assert_eq!((first["page"]["count"].as_str(), &first["page"]["rows"][2]["absent"]["title"]), (Some("2 of 3 songs"), &json!("Song 3")));
    assert_eq!(ask(first["mark"].clone()), json!({"same": true}));
    // When Atlas has nothing to say that is no failure, and the page stays as it is.
    after.store(2, Ordering::SeqCst);
    let away = ask(first["mark"].clone());
    assert_eq!((away["page"]["state"].as_str(), &away["page"]["rows"]), (Some("unsure"), &json!([])));
}
