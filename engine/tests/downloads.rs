//! Songs made small, the ones kept for good, and the list of them, against a pretend Navidrome.

#![cfg(feature = "navidrome")]

mod common;

use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use audio_probe::downloads::{Downloads, Kind};
use audio_probe::media::Desk;
use audio_probe::offline::Snapshots;
use audio_probe::subsonic::{Server, SubsonicError};
use common::*;
use serde_json::json;

static WHOLE: LazyLock<Vec<u8>> = LazyLock::new(|| fixture_bytes("tone-16-44.flac"));
static SMALL: LazyLock<Vec<u8>> = LazyLock::new(|| fixture_bytes("tone.opus"));

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!("atlas-downloads-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What goes wrong with the small ones.
#[derive(Default)]
struct Line {
    down: AtomicBool,
    cut: AtomicBool,
    small: AtomicUsize,
    whole: AtomicUsize,
    /// The one song that always breaks off: "s-1".
    bad: AtomicBool,
    /// "al-1" has one song more: "s-4".
    more: AtomicBool,
    /// How many times the files in the library were changed.
    changed: AtomicUsize,
}

/// Two albums of one artist, "al-1" with s-1 and s-2 and "al-2" with s-2 and s-3. Navidrome is asked for the small ones as Opus.
fn navidrome(line: &Arc<Line>) -> FakeNavidrome {
    let line = line.clone();
    FakeNavidrome::start(move |call| {
        let song = |id: &str| json!({"id": id, "title": format!("Song {id}"), "artist": "Someone", "duration": 60, "suffix": "flac", "size": 1000 + line.changed.load(Ordering::SeqCst)});
        let album = |id: &str| {
            let songs: &[&str] = if id != "al-1" { &["s-2", "s-3"] } else if line.more.load(Ordering::SeqCst) { &["s-1", "s-2", "s-4"] } else { &["s-1", "s-2"] };
            json!({"id": id, "name": id, "coverArt": id, "songCount": songs.len(), "song": songs.iter().map(|id| song(id)).collect::<Vec<_>>()})
        };
        let id = call.param("id").unwrap_or_default();
        if line.down.load(Ordering::SeqCst) {
            return Reply::page(502, "text/plain", b"down");
        }
        match call.path.as_str() {
            "/rest/stream" if call.param("format") == Some("raw") => {
                line.whole.fetch_add(1, Ordering::SeqCst);
                Reply::file(call, "audio/flac", &WHOLE)
            }
            "/rest/stream" if (call.param("format"), call.param("maxBitRate")) == (Some("opus"), Some("320")) => {
                line.small.fetch_add(1, Ordering::SeqCst);
                // One channel, which Opus can't have at 320: Navidrome 0.66 says so in words, and calls them audio.
                if id == "s-mono" {
                    return Reply::audio("audio/ogg", Reply::refused(0, "Internal Server Error").body);
                }
                let end = if line.cut.load(Ordering::SeqCst) || (id == "s-1" && line.bad.load(Ordering::SeqCst)) { SMALL.len() - 300 } else { SMALL.len() };
                Reply::audio("audio/ogg", SMALL[..end].to_vec())
            }
            "/rest/stream" if (call.param("format"), call.param("maxBitRate")) == (Some("opus"), Some("256")) && id == "s-mono" => Reply::audio("audio/ogg", SMALL.to_vec()),
            "/rest/getAlbum" => Reply::ok(&format!(r#""album":{}"#, album(id))),
            "/rest/getArtist" => Reply::ok(&format!(r#""artist":{}"#, json!({"id": id, "name": "Someone", "album": [album("al-1"), album("al-2")]}))),
            "/rest/getSong" => Reply::ok(&format!(r#""song":{}"#, song(id))),
            "/rest/getCoverArt" => Reply::page(200, "image/jpeg", b"a picture"),
            _ => Reply::refused(70, "not found"),
        }
    })
}

fn server(navidrome: &FakeNavidrome) -> Arc<Server> {
    Arc::new(Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap())
}

fn desk(folder: &Folder) -> Arc<Desk> {
    let desk = Desk::new(2).keeping_on_disk(&folder.0.join("songs"), 1 << 30);
    desk.keep_downloads(&folder.0.join("downloads/songs"));
    Arc::new(desk)
}

fn plays(desk: &Arc<Desk>, server: &Arc<Server>, id: &str) -> Vec<u8> {
    let mut song = Vec::new();
    desk.reader(server, id, Arc::default()).read_to_end(&mut song).unwrap();
    song
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(20), "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_small_song_comes_whole_or_not_at_all() {
    let line = Arc::<Line>::default();
    let navidrome = navidrome(&line);
    let server = server(&navidrome);
    let (song, kind) = server.small("s-1", || true).unwrap();
    assert!(song == *SMALL && kind == "audio/ogg");
    assert!(matches!(server.small("s-1", || false), Err(SubsonicError::Unreachable(_))));
    line.cut.store(true, Ordering::SeqCst);
    assert!(matches!(server.small("s-1", || true), Err(SubsonicError::Unreachable(_))), "one without its last page is not a song");
}

/// A song in mono can't be had at 320, and what Navidrome says to that is no song, though it is called audio.
#[test]
fn a_song_in_mono_comes_at_256_and_a_refusal_is_never_kept() {
    let (folder, line) = (Folder::new(), Arc::<Line>::default());
    let navidrome = navidrome(&line);
    let (server, desk) = (server(&navidrome), desk(&folder));
    desk.download(&server, "s-mono", false, || true).unwrap();
    assert!(server.small("s-mono", || true).unwrap().0 == *SMALL);
    // One that was kept before this was known goes when the folder is opened.
    let kept = std::fs::read_dir(folder.0.join("downloads/songs")).unwrap().map(|one| one.unwrap().path()).find(|one| one.is_file()).unwrap();
    let words = Reply::refused(0, "Internal Server Error").body;
    let first = { let file = std::fs::read(&kept).unwrap(); let end = file.iter().position(|byte| *byte == b'\n').unwrap(); String::from_utf8(file[..end].to_vec()).unwrap() };
    std::fs::write(&kept, [first.replace(&SMALL.len().to_string(), &words.len().to_string()).as_bytes(), b"\n", &words].concat()).unwrap();
    let desk = self::desk(&folder);
    assert!(!desk.downloaded(&server, "s-mono"), "the words of a refusal are no download");
}

/// Nobody chose: a song is the file as it is, and no small one is ever asked for.
#[test]
fn until_somebody_chooses_a_song_is_as_it_is() {
    let (folder, line) = (Folder::new(), Arc::<Line>::default());
    let navidrome = navidrome(&line);
    let (server, desk) = (server(&navidrome), desk(&folder));
    desk.download(&server, "s-1", false, || true).unwrap();
    assert!(plays(&desk, &server, "s-1") == *WHOLE);
    line.down.store(true, Ordering::SeqCst);
    assert!(!desk.song_on_disk(&server, "s-2"));
}

/// The file as it is and the small one are two songs, whichever of them is on the disk.
#[test]
fn the_whole_file_and_the_small_one_are_never_mixed_up() {
    let (folder, line) = (Folder::new(), Arc::<Line>::default());
    let navidrome = navidrome(&line);
    let (server, desk) = (server(&navidrome), desk(&folder));
    assert!(!desk.comes_small(&server, "s-1"), "nobody chose");
    desk.come_small(Some(&server), true);
    assert!(desk.comes_small(&server, "s-1"), "it is said before the first of it has come");
    assert!(plays(&desk, &server, "s-1") == *SMALL);
    until("the small one on disk", || desk.song_on_disk(&server, "s-1"));
    // The small one is on the disk. On a line that costs nothing the whole file is fetched all the same.
    assert!(plays(&desk, &server, "s-2") == *SMALL);
    desk.come_small(Some(&server), false);
    assert!(plays(&desk, &server, "s-1") == *WHOLE);
    until("the whole one on disk", || !desk.is_busy());
    // The whole file is here now: it plays, also where small ones are wanted.
    assert!(plays(&desk, &server, "s-3") == *WHOLE);
    desk.come_small(Some(&server), true);
    let asked = line.small.load(Ordering::SeqCst);
    assert!(!desk.comes_small(&server, "s-1") && desk.comes_small(&server, "s-4"));
    assert!(plays(&desk, &server, "s-1") == *WHOLE);
    assert_eq!(line.small.load(Ordering::SeqCst), asked);
}

/// Whoever is in the middle of a song reads it to its end as it began.
#[test]
fn a_song_stays_as_it_began() {
    let (folder, line) = (Folder::new(), Arc::<Line>::default());
    let navidrome = navidrome(&line);
    let (server, desk) = (server(&navidrome), desk(&folder));
    desk.come_small(Some(&server), false);
    let mut reader = desk.reader(&server, "s-1", Arc::default());
    let mut song = vec![0; 4000];
    reader.read_exact(&mut song).unwrap();
    desk.come_small(Some(&server), true);
    reader.read_to_end(&mut song).unwrap();
    assert!(song == *WHOLE);
    assert!(plays(&desk, &server, "s-1") == *WHOLE, "a jump opens it anew");
    assert!(plays(&desk, &server, "s-2") == *SMALL, "the next one goes the new way");
}

#[test]
fn a_download_plays_without_a_line_and_survives_the_app() {
    let (folder, line) = (Folder::new(), Arc::<Line>::default());
    let navidrome = navidrome(&line);
    let server = server(&navidrome);
    let first = desk(&folder);
    first.download(&server, "s-1", false, || true).unwrap();
    assert!(first.downloaded(&server, "s-1") && first.downloads_take() > SMALL.len() as u64);
    drop(first);
    let desk = desk(&folder);
    desk.come_small(Some(&server), false);
    line.down.store(true, Ordering::SeqCst);
    let _ = server.ping();
    assert!(desk.song_on_disk(&server, "s-1") && !desk.song_on_disk(&server, "s-2"));
    assert!(!server.line().up);
    assert!(plays(&desk, &server, "s-1") == *SMALL);
    desk.undownload(&server, "s-1");
    assert!(!desk.downloaded(&server, "s-1") && desk.downloads_take() == 0);
}

struct Rig {
    folder: Folder,
    line: Arc<Line>,
    desk: Arc<Desk>,
    server: Arc<Server>,
    pages: Arc<Snapshots>,
    all: Arc<Downloads>,
    _navidrome: FakeNavidrome,
}

impl Rig {
    fn new() -> Rig {
        let (folder, line) = (Folder::new(), Arc::<Line>::default());
        let navidrome = navidrome(&line);
        let (server, desk) = (server(&navidrome), Arc::new(Desk::new(2)));
        let pages = Snapshots::default();
        pages.open(&folder.0.join("pages"), 16);
        let all = Arc::<Downloads>::default();
        all.open(&folder.0.join("kept"), &desk, &pages, &server);
        Rig { folder, line, desk, server, pages: Arc::new(pages), all, _navidrome: navidrome }
    }

    fn go(&self) {
        let server = self.server.clone();
        self.all.go(self.desk.clone(), self.pages.clone(), move || Some(server.clone()));
    }

    fn told(&self) -> serde_json::Value {
        self.all.told(&self.desk, &self.server)
    }

    fn here(&self) -> serde_json::Value {
        self.told()["songs"].clone()
    }

    fn add(&self, kind: Kind, id: &str) {
        self.all.add(&self.desk, &self.server, &self.pages, kind, id, id).unwrap();
    }

    /// The app is opened again, and the folder for what can be fetched again was emptied meanwhile.
    fn opened_again(&mut self) {
        let (pages, folder) = (Snapshots::default(), self.folder.0.join("other pages"));
        let _ = std::fs::remove_dir_all(&folder);
        pages.open(&folder, 16);
        (self.pages, self.desk, self.all) = (Arc::new(pages), Arc::new(Desk::new(2)), Arc::default());
        self.all.open(&self.folder.0.join("kept"), &self.desk, &self.pages, &self.server);
        self.all.may_fetch(true);
    }

    fn goes_down(&self) {
        self.line.down.store(true, Ordering::SeqCst);
        let _ = self.server.ping();
        assert!(!self.server.line().up);
    }
}

#[test]
fn an_artist_is_fetched_whole_and_what_two_want_stays() {
    let rig = Rig::new();
    rig.all.add(&rig.desk, &rig.server, &rig.pages, Kind::Artist, "ar-1", "Someone").unwrap();
    rig.add(Kind::Album, "al-1");
    rig.go();
    assert_eq!(rig.here(), json!([]), "not over a line that costs");
    rig.all.may_fetch(true);
    rig.go();
    until("all of it", || rig.here() == json!(["s-1", "s-2", "s-3"]));
    let told = rig.told();
    assert_eq!(told["wants"][0], json!({"kind": "artist", "id": "ar-1", "name": "Someone", "songs": 3, "here": 3, "lost": []}));
    assert_eq!((&told["albums"], &told["trouble"]), (&json!(["al-1", "al-2"]), &json!(null)));
    assert_eq!(rig.line.small.load(Ordering::SeqCst), 3, "each song once");
    rig.all.remove(&rig.desk, &rig.server, &rig.pages, Kind::Artist, "ar-1").unwrap();
    assert_eq!(rig.here(), json!(["s-1", "s-2"]));
    // Its album's page opens without a line.
    rig.goes_down();
    assert!(rig.pages.page(&rig.server, "album/al-2", || Err("no line".to_string())).is_ok());
    // The list is there again the next time.
    let again = Downloads::default();
    again.open(&rig.folder.0.join("kept"), &rig.desk, &rig.pages, &rig.server);
    assert_eq!(again.told(&rig.desk, &rig.server)["wants"], json!([{"kind": "album", "id": "al-1", "name": "al-1", "songs": 2, "here": 2, "lost": []}]));
}

#[test]
fn a_song_that_was_cut_off_is_no_download_and_comes_later() {
    let rig = Rig::new();
    rig.line.cut.store(true, Ordering::SeqCst);
    rig.all.may_fetch(true);
    rig.add(Kind::Song, "s-1");
    rig.go();
    until("the trouble", || !rig.told()["trouble"].is_null());
    assert_eq!(rig.here(), json!([]));
    rig.line.cut.store(false, Ordering::SeqCst);
    until("the song", || rig.here() == json!(["s-1"]));
    until("no more trouble", || rig.told()["trouble"].is_null());
}

/// One that always breaks off is set aside after a few tries, by its name, and the others come meanwhile.
#[test]
fn one_song_that_can_not_be_had_holds_up_no_other() {
    let rig = Rig::new();
    rig.line.bad.store(true, Ordering::SeqCst);
    rig.all.may_fetch(true);
    rig.add(Kind::Album, "al-1");
    rig.add(Kind::Album, "al-2");
    rig.go();
    until("the others", || rig.here() == json!(["s-2", "s-3"]));
    assert!(rig.server.line().up, "one song says nothing of the line");
    assert_eq!(rig.told()["waits"], 1);
    until("the end of the tries", || rig.told()["waits"] == 0);
    let told = rig.told();
    let lost = json!([{"id": "s-1", "name": "Song s-1", "why": "Navidrome does not send all of it."}]);
    assert_eq!((&told["wants"][0]["lost"], &told["wants"][0]["here"], &told["wants"][1]["lost"], &told["trouble"]), (&lost, &json!(1), &json!([]), &json!(null)));
    assert_eq!(rig.line.small.load(Ordering::SeqCst), 2 + 3, "three tries, and no more");
    // Asked for again it is tried again, and stays where it was on the list.
    rig.line.bad.store(false, Ordering::SeqCst);
    rig.add(Kind::Album, "al-1");
    rig.go();
    until("the song", || rig.here() == json!(["s-1", "s-2", "s-3"]));
    assert_eq!((&rig.told()["wants"][0]["id"], &rig.told()["wants"][0]["lost"]), (&json!("al-1"), &json!([])));
}

/// A device that is full, or takes nothing for another reason: the songs are not at fault, and go on by themselves.
#[test]
fn a_device_that_takes_nothing_loses_no_song() {
    use std::os::unix::fs::PermissionsExt;
    let rig = Rig::new();
    let takes = |mode| std::fs::set_permissions(rig.folder.0.join("kept/songs"), std::fs::Permissions::from_mode(mode)).unwrap();
    rig.all.may_fetch(true);
    rig.add(Kind::Artist, "ar-1");
    takes(0o555);
    rig.go();
    until("the trouble", || rig.told()["trouble"].as_str().is_some_and(|why| why.contains("can't be written to this device")));
    assert_eq!((&rig.told()["waits"], &rig.told()["wants"][0]["lost"], rig.line.small.load(Ordering::SeqCst)), (&json!(3), &json!([]), 1), "it does not go through all of them");
    takes(0o755);
    until("all of it", || rig.here() == json!(["s-1", "s-2", "s-3"]));
    assert_eq!(rig.told()["trouble"], json!(null));
}

/// iOS may empty the folder for what can be fetched again. What belongs to a download is not in there.
#[test]
fn the_page_and_the_cover_of_a_download_stay_with_its_songs() {
    let mut rig = Rig::new();
    rig.all.may_fetch(true);
    rig.add(Kind::Album, "al-1");
    rig.go();
    until("all of it", || rig.here() == json!(["s-1", "s-2"]));
    rig.pages.page(&rig.server, "album/al-2", || Ok(json!({"id": "al-2"}))).unwrap();
    rig.goes_down();
    rig.opened_again();
    let page = |id: &str| rig.pages.page(&rig.server, &format!("album/{id}"), || Err("no line".to_string()));
    assert_eq!(page("al-1").unwrap()["tracks"][1]["id"], "s-2");
    assert!(page("al-2").is_err(), "nobody wanted that one");
    // In each size that is asked for, and with the mark of a change at its end.
    for path in ["/cover/al-1/400", "/cover/al-1/whole", "/cover/al-1/96", "/cover/al-1/400/v7"] {
        assert_eq!(rig.desk.answer(&rig.server, path, None).body, b"a picture", "{path}");
    }
    assert_eq!(rig.desk.answer(&rig.server, "/cover/al-2/400", None).status, 404);
    assert_eq!(rig.here(), json!(["s-1", "s-2"]));
    // No longer wanted, they are pages and covers as any other.
    rig.all.remove(&rig.desk, &rig.server, &rig.pages, Kind::Album, "al-1").unwrap();
    assert!(page("al-1").is_ok());
    rig.opened_again();
    assert!(rig.pages.page(&rig.server, "album/al-1", || Err("no line".to_string())).is_err());
}

/// An album has a song more by now. It comes as soon as anyone saw it on the album's page, and at the latest some hours later.
#[test]
fn what_was_added_to_it_comes_too() {
    let mut rig = Rig::new();
    rig.all.may_fetch(true);
    rig.add(Kind::Album, "al-1");
    rig.go();
    let is_due = |rig: &Rig| rig.all.is_due(&rig.server, &rig.pages);
    until("the first two", || rig.here() == json!(["s-1", "s-2"]));
    until("the end of the work", || { rig.go(); !is_due(&rig) });
    rig.line.more.store(true, Ordering::SeqCst);
    assert!(!is_due(&rig));
    rig.pages.page(&rig.server, "album/al-1", || audio_probe::browse::album(&rig.server, "al-1")).unwrap();
    until("the work", || is_due(&rig));
    rig.go();
    until("the third", || rig.here() == json!(["s-1", "s-2", "s-4"]));
    // And when the app is opened again, once there is a line.
    rig.line.more.store(false, Ordering::SeqCst);
    rig.goes_down();
    rig.opened_again();
    assert!(!is_due(&rig), "without a line there is nothing to ask");
    rig.line.down.store(false, Ordering::SeqCst);
    let _ = rig.server.ping();
    assert!(is_due(&rig));
    rig.go();
    until("the third to go", || rig.here() == json!(["s-1", "s-2"]));
}

/// A song was repaired in the library: what is kept of it was made from the old file.
#[test]
fn a_song_whose_file_is_another_one_is_fetched_anew() {
    let mut rig = Rig::new();
    rig.all.may_fetch(true);
    rig.add(Kind::Album, "al-1");
    rig.go();
    until("both", || rig.here() == json!(["s-1", "s-2"]));
    until("the end of the work", || !rig.all.is_due(&rig.server, &rig.pages));
    assert_eq!(rig.line.small.load(Ordering::SeqCst), 2);
    rig.line.changed.store(1, Ordering::SeqCst);
    rig.opened_again();
    rig.desk.come_small(Some(&rig.server), true);
    assert!(plays(&rig.desk, &rig.server, "s-1") == *SMALL);
    rig.go();
    until("the one that does not play", || rig.line.small.load(Ordering::SeqCst) == 3);
    until("the end of the work", || !rig.all.is_due(&rig.server, &rig.pages));
    assert_eq!((rig.here(), rig.told()["waits"].clone()), (json!(["s-1", "s-2"]), json!(0)), "the old one is here until the new one is");
    // The one that played is over.
    assert!(plays(&rig.desk, &rig.server, "s-2") == *SMALL);
    rig.go();
    until("the other one", || rig.line.small.load(Ordering::SeqCst) == 4);
    std::thread::sleep(Duration::from_millis(500));
    rig.go();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(rig.line.small.load(Ordering::SeqCst), 4, "once is enough");
}
