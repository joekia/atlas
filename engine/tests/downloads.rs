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
}

/// Two albums of one artist, "al-1" with s-1 and s-2 and "al-2" with s-2 and s-3. Navidrome is asked for the small ones as Opus.
fn navidrome(line: &Arc<Line>) -> FakeNavidrome {
    let line = line.clone();
    let song = |id: &str| json!({"id": id, "title": id, "artist": "Someone", "duration": 60, "suffix": "flac"});
    let album = move |id: &str| {
        let songs = if id == "al-1" { ["s-1", "s-2"] } else { ["s-2", "s-3"] };
        json!({"id": id, "name": id, "coverArt": id, "songCount": 2, "song": songs.map(song)})
    };
    FakeNavidrome::start(move |call| {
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
                let end = if line.cut.load(Ordering::SeqCst) { SMALL.len() - 300 } else { SMALL.len() };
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
        assert!(began.elapsed() < Duration::from_secs(10), "waited too long for {what}");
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
    desk.download(&server, "s-mono", || true).unwrap();
    assert!(server.small("s-mono", || true).unwrap().0 == *SMALL);
    // One that was kept before this was known goes when the folder is opened.
    let kept = std::fs::read_dir(folder.0.join("downloads/songs")).unwrap().next().unwrap().unwrap().path();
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
    desk.download(&server, "s-1", || true).unwrap();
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
    first.download(&server, "s-1", || true).unwrap();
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
        all.open(&folder.0.join("kept"), &desk, &server);
        Rig { folder, line, desk, server, pages: Arc::new(pages), all, _navidrome: navidrome }
    }

    fn go(&self) {
        let server = self.server.clone();
        self.all.go(self.desk.clone(), self.pages.clone(), move || Some(server.clone()));
    }

    fn here(&self) -> serde_json::Value {
        self.all.told(&self.desk, &self.server)["songs"].clone()
    }
}

#[test]
fn an_artist_is_fetched_whole_and_what_two_want_stays() {
    let rig = Rig::new();
    rig.all.add(&rig.server, &rig.pages, Kind::Artist, "ar-1", "Someone").unwrap();
    rig.all.add(&rig.server, &rig.pages, Kind::Album, "al-1", "al-1").unwrap();
    rig.go();
    assert_eq!(rig.here(), json!([]), "not over a line that costs");
    rig.all.may_fetch(true);
    rig.go();
    until("all of it", || rig.here() == json!(["s-1", "s-2", "s-3"]));
    let told = rig.all.told(&rig.desk, &rig.server);
    assert_eq!(told["wants"][0], json!({"kind": "artist", "id": "ar-1", "name": "Someone", "songs": 3, "here": 3}));
    assert_eq!((&told["albums"], &told["trouble"]), (&json!(["al-1", "al-2"]), &json!(null)));
    assert_eq!(rig.line.small.load(Ordering::SeqCst), 3, "each song once");
    rig.all.remove(&rig.desk, &rig.server, Kind::Artist, "ar-1").unwrap();
    assert_eq!(rig.here(), json!(["s-1", "s-2"]));
    // Its album's page opens without a line.
    rig.line.down.store(true, Ordering::SeqCst);
    let _ = rig.server.ping();
    assert!(rig.pages.page(&rig.server, "album/al-2", || Err("no line".to_string())).is_ok());
    // The list is there again the next time.
    let again = Downloads::default();
    again.open(&rig.folder.0.join("kept"), &rig.desk, &rig.server);
    assert_eq!(again.told(&rig.desk, &rig.server)["wants"], json!([{"kind": "album", "id": "al-1", "name": "al-1", "songs": 2, "here": 2}]));
}

#[test]
fn a_song_that_was_cut_off_is_no_download_and_comes_later() {
    let rig = Rig::new();
    rig.line.cut.store(true, Ordering::SeqCst);
    rig.all.may_fetch(true);
    rig.all.add(&rig.server, &rig.pages, Kind::Song, "s-1", "s-1").unwrap();
    rig.go();
    until("the trouble", || !rig.all.told(&rig.desk, &rig.server)["trouble"].is_null());
    assert_eq!(rig.here(), json!([]));
    rig.line.cut.store(false, Ordering::SeqCst);
    until("the song", || rig.here() == json!(["s-1"]));
    until("no more trouble", || rig.all.told(&rig.desk, &rig.server)["trouble"].is_null());
}
