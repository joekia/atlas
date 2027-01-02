//! The list of the whole library that is kept on the device: how it is read, the pages out of it, and a search without a
//! connection, against a pretend Navidrome.

#![cfg(feature = "navidrome")]

mod common;
#[path = "common/library.rs"]
mod library;

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio_probe::browse;
use audio_probe::catalogue::{Catalogue, Known};
use audio_probe::lyrics;
use audio_probe::media::Desk;
use audio_probe::offline::Snapshots;
use audio_probe::subsonic::Server;
use common::*;
use library::{Library, Who};
use serde_json::{Value as Json, json};

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Rig {
    navidrome: FakeNavidrome,
    library: Arc<Mutex<Library>>,
    server: Arc<Server>,
    desk: Arc<Desk>,
    catalogue: Arc<Catalogue>,
    folder: Folder,
}

impl Rig {
    fn of(library: Library) -> Rig {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let folder = Folder(std::env::temp_dir().join(format!("atlas-catalogue-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))));
        let (navidrome, library) = library.starts();
        let server = Arc::new(Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap());
        let desk = Arc::new(Desk::new(2).keeping_on_disk(&folder.0.join("songs"), 1 << 30));
        let rig = Rig { navidrome, library, server, desk, catalogue: Arc::default(), folder };
        rig.catalogue.open(rig.folder.0.join("library"));
        rig
    }

    fn small() -> Rig {
        let rig = Rig::of(Library::small());
        assert_eq!(rig.look(), Ok(true));
        rig
    }

    fn look(&self) -> Result<bool, String> {
        self.catalogue.look(&self.server, || {})
    }

    fn known(&self) -> Arc<Known> {
        self.catalogue.known(&self.server).expect("a list")
    }

    fn plays(&self, id: &str) {
        self.desk.reader(&self.server, id, Arc::default()).read_to_end(&mut Vec::new()).unwrap();
        let began = Instant::now();
        while !self.desk.song_on_disk(&self.server, id) {
            assert!(began.elapsed() < Duration::from_secs(10), "{id} is not kept");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.catalogue.forget_here();
    }

    fn search(&self, words: &str) -> Json {
        self.known().search(&self.desk, &self.server, words).unwrap()
    }

    /// The ids of what was found: artists, albums, songs.
    fn finds(&self, words: &str) -> [Vec<String>; 3] {
        let found = self.search(words);
        ["artists", "albums", "songs"].map(|kind| ids(&found[kind]))
    }

    /// Lets this much time go by, as far as the list knows.
    fn later(&self, seconds: u64) {
        let note = std::fs::read_dir(self.folder.0.join("library")).unwrap().map(|one| one.unwrap().path()).find(|path| path.to_string_lossy().ends_with(".note.json")).expect("a note");
        let mut told: Json = serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
        told["read"] = (told["read"].as_u64().unwrap() - seconds).into();
        if let Some(since) = told["short"].get_mut(1) {
            *since = (since.as_u64().unwrap() - seconds).into();
        }
        std::fs::write(note, told.to_string()).unwrap();
    }

    fn songs_asked(&self) -> usize {
        self.navidrome.calls().iter().filter(|call| call.path == "/rest/search3").count()
    }
}

fn ids(all: &Json) -> Vec<String> {
    all.as_array().unwrap().iter().map(|one| one["id"].as_str().unwrap().to_string()).collect()
}

const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;

// ---- The pages

/// What the same page is with a connection, but for the songs' covers: the list has the album's, which a download keeps.
fn online(page: Result<Json, String>) -> Json {
    fn covers(page: &mut Json) {
        match page {
            Json::Array(all) => all.iter_mut().for_each(covers),
            Json::Object(all) => {
                if let Some(album) = all.get("album_id").and_then(Json::as_str).map(str::to_string) {
                    all.insert("cover".into(), format!("al-{album}_66f1").into());
                }
                all.values_mut().for_each(covers);
            }
            _ => {}
        }
    }
    let mut page = page.unwrap();
    covers(&mut page);
    page
}

#[test]
fn a_page_out_of_the_list_is_the_page_there_is_with_a_connection() {
    let (rig, known) = { let rig = Rig::small(); let known = rig.known(); (rig, known) };
    let server = &rig.server;
    assert_eq!(known.count(), 9);
    for id in ["al-love", "al-high", "al-live", "al-cafe", "al-dis"] {
        assert_eq!(known.album(id).unwrap(), online(browse::album(server, id)), "{id}");
    }
    assert_eq!((&known.album("al-live").unwrap()["title"], &known.album("al-live").unwrap()["disambig"]), (&"Live".into(), &"1992".into()));
    for id in ["p-utada", "p-aha", "p-bjork", "p-guest"] {
        assert_eq!(known.artist(id).unwrap(), online(browse::artist(server, id)), "{id}");
    }
    assert_eq!(known.artists(), browse::artists(server).unwrap());
    assert_eq!(known.song("s-tnt").unwrap(), online(browse::song(server, "s-tnt")));
    for order in ["newest", "name"] {
        assert_eq!(known.albums(order, 0, None).unwrap(), online(browse::albums(server, order, 0)), "{order}");
    }
    assert_eq!(ids(&known.albums("artist", 0, None).unwrap()["albums"]), ["al-high", "al-live", "al-cafe", "al-dis", "al-love"]);
    assert_eq!(known.songs("title", 0, None).unwrap(), online(browse::songs(server, "title", 0)));
    assert_eq!(ids(&known.songs("plays", 0, None).unwrap()["songs"])[0], "s-take");
    assert_eq!(ids(&known.songs("newest", 0, None).unwrap()["songs"])[..2], ["s-lovesong", "s-lullaby"]);
    assert_eq!(ids(&known.songs("artist", 0, None).unwrap()["songs"])[..3], ["s-stop", "s-take", "s-tnt"]);
    assert_eq!([known.album("gone"), known.artist("gone"), known.song("gone"), known.albums("size", 0, None), known.songs("size", 0, None)], [const { None }; 5]);
}

/// 130 albums of one song each.
fn many() -> Library {
    const SOMEONE: Who = ("p-1", "Someone", "Someone");
    let mut all = Library::empty();
    for n in 0..130 {
        all.album(&format!("al-{n}"), &format!("Album {n}"), &format!("album {n:03}"), 2000, &[SOMEONE]).song(&format!("s-{n}"), &format!("Song {n}"), &format!("song {n:03}"), &[SOMEONE], &[]);
    }
    all
}

#[test]
fn the_list_goes_on_page_by_page_and_behind_a_page_that_is_older() {
    let rig = Rig::of(many());
    rig.look().unwrap();
    let known = rig.known();
    let first = known.albums("newest", 0, None).unwrap();
    assert_eq!((ids(&first["albums"]).len(), &first["next"], ids(&first["albums"])[0].as_str()), (60, &json!(60), "al-129"));
    let last = known.albums("newest", 120, None).unwrap();
    assert_eq!((ids(&last["albums"]).len(), &last["next"]), (10, &Json::Null));
    // The page before was kept two albums ago, and ended with this one. None comes twice, and the count goes on from there.
    let after = known.albums("newest", 60, Some("al-68")).unwrap();
    assert_eq!((ids(&after["albums"])[0].as_str(), &after["next"]), ("al-67", &json!(122)));
    // One that is gone says nothing.
    assert_eq!(ids(&known.albums("newest", 60, Some("gone")).unwrap()["albums"])[0], "al-69");
    let songs = known.songs("title", 100, None).unwrap();
    assert_eq!((ids(&songs["songs"]).len(), &songs["next"], &songs["total"]), (30, &Json::Null, &json!(130)));
    assert_eq!(known.songs("title", 500, None).unwrap()["songs"], json!([]));
}

// ---- The search

#[test]
fn a_search_finds_what_navidromes_finds() {
    let rig = Rig::small();
    // Held against a real Navidrome 0.66 with the same names on Jan 1, 2027: all that it found is found here. This finds more by
    // who wrote a song in signs, and by a mark alone.
    for (words, artists, albums, songs) in [
        ("dont", "", "", "s-stop"),
        ("don't", "", "", "s-stop"),
        ("don t", "", "", "s-stop"),
        ("Don’t stop", "", "", "s-stop"),
        ("DONT STOP", "", "", "s-stop"),
        ("utada", "p-utada", "al-love", "s-first s-love"),
        ("hikaru utada", "p-utada", "al-love", "s-first s-love"),
        ("宇多田", "p-utada", "al-love", "s-first s-love"),
        ("first love", "", "al-love", "s-first s-love"),
        ("ブソ", "", "", "s-love"),
        ("ラブ 宇多田", "", "", "s-love"),
        ("hisaishi", "p-hisaishi", "al-love", "s-love"),
        ("久石", "p-hisaishi", "al-love", "s-love"),
        ("aha", "p-aha", "al-high", "s-take s-stop"),
        ("a-ha", "p-aha", "al-high", "s-take s-stop"),
        ("a ha", "p-aha", "al-high", "s-take s-stop"),
        ("acdc", "p-acdc", "al-live", "s-tnt"),
        ("ac dc", "p-acdc", "al-live", "s-tnt"),
        ("AC/DC tnt", "", "", "s-tnt"),
        ("t.n.t.", "", "", "s-tnt"),
        ("strasse", "", "al-cafe", "s-marks s-ore"),
        ("straße cafe", "", "al-cafe", "s-marks s-ore"),
        ("agaetis bjork", "", "", "s-ore"),
        ("guest", "p-guest", "al-cafe", "s-ore"),
        ("High & Dry!", "", "al-high", "s-take s-stop"),
        ("stop aha high", "", "", "s-stop"),
        ("!!!", "", "", "s-marks"),
        ("!", "", "al-high", "s-marks s-stop s-take"),
        ("love bjork", "", "", ""),
        ("\"first love\"", "", "al-love", "s-first s-love"),
        ("zebra", "", "", ""),
    ] {
        let found = rig.finds(words).map(|all| all.join(" "));
        let mut sorted = found.clone();
        for (found, wanted) in sorted.iter_mut().zip([artists, albums, songs]) {
            let sort = |all: &str| { let mut all: Vec<String> = all.split(' ').map(str::to_string).collect(); all.sort(); all.join(" ") };
            *found = sort(found);
            assert_eq!(*found, sort(wanted), "{words}");
        }
    }
    // A name that has the words in a row without a space is meant too, and the nearest comes first.
    assert_eq!(rig.finds("love song")[2], ["s-lovesong", "s-love"]);
    assert_eq!(rig.finds("lovesong")[2], ["s-lovesong", "s-love"]);
    assert_eq!(rig.finds("l")[2][..3], ["s-lovesong", "s-lullaby", "s-love"]);
}

#[test]
fn what_is_here_comes_first_and_the_rest_is_still_shown() {
    let rig = Rig::small();
    let found = rig.search("aha");
    assert_eq!((&found["offline"], &found["words"], &found["more"]), (&json!(true), &json!("aha"), &json!({"artists": false, "albums": false, "songs": false})));
    assert_eq!(found["songs"].as_array().unwrap().iter().map(|song| (song["id"].as_str().unwrap(), song["here"].as_bool().unwrap())).collect::<Vec<_>>(), [("s-take", false), ("s-stop", false)]);
    assert_eq!([&found["albums"][0]["here"], &found["artists"][0]["here"]], [false, false]);
    rig.plays("s-stop");
    let found = rig.search("aha");
    assert_eq!(found["songs"].as_array().unwrap().iter().map(|song| (song["id"].as_str().unwrap(), song["here"].as_bool().unwrap())).collect::<Vec<_>>(), [("s-stop", true), ("s-take", false)]);
    assert_eq!([&found["albums"][0]["here"], &found["artists"][0]["here"]], [true, true]);
    // But for what only an answer without a connection has, it is the page there is with one.
    let mut song = found["songs"][0].clone();
    song.as_object_mut().unwrap().remove("here");
    assert_eq!(song, online(browse::song(&rig.server, "s-stop")));
    // Nothing typed, and far too much.
    let nothing = rig.search("  ");
    assert_eq!([&nothing["songs"], &nothing["words"], &nothing["offline"]], [&json!([]), &json!(""), &json!(true)]);
    assert!(rig.known().search(&rig.desk, &rig.server, &"a".repeat(101)).unwrap_err().contains("too long"));
}

#[test]
fn a_long_list_is_cut_where_a_search_cuts_it() {
    let rig = Rig::of(many());
    rig.look().unwrap();
    let found = rig.search("someone");
    assert_eq!(["artists", "albums", "songs"].map(|kind| found[kind].as_array().unwrap().len()), [1, browse::FOUND_ALBUMS, browse::FOUND_SONGS]);
    assert_eq!(found["more"], json!({"artists": false, "albums": true, "songs": true}));
}

#[test]
fn a_song_is_found_by_a_line_that_is_kept_and_by_what_it_means() {
    let rig = Rig::small();
    let pages = Snapshots::default();
    pages.open(&rig.folder.0.join("pages"), 64);
    let keeps = |id: &str, lines: Json| {
        let kept = |_: &()| Ok::<_, String>(json!({"timing": "line", "lang": "ja", "lines": lines}));
        pages.page(&rig.server, &format!("lyrics/{id}"), || kept(&())).unwrap();
    };
    keeps("s-stop", json!([{"at": 1000, "end": 2000, "text": "Close the door"}, {"at": 12_500, "end": 14_000, "text": "Don’t stop the rain"}]));
    keeps("s-love", json!([{"at": 1000, "end": 2000, "text": "ああ 君の目に雨", "sound": "aa kimi no me ni ame", "english": "Ah, rain in your eyes"}]));
    keeps("s-take", json!([{"at": null, "end": null, "text": "Training day, and the door is closed"}]));
    let find = |words: &str, all: Option<&str>| rig.known().lines(&rig.desk, &rig.server, &pages, words, all);
    let songs = |list: &Json| list["songs"].as_array().unwrap().iter().map(|one| one["song"]["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();

    let found = find("dont stop the rain", None);
    assert_eq!((&found["offline"], &found["why"], songs(&found["sung"]), songs(&found["english"])), (&json!(true), &json!(""), vec!["s-stop".to_string()], vec![]));
    let one = &found["sung"]["songs"][0];
    assert_eq!((&one["line"], &one["from"], &one["song"]["here"]), (&json!([["Don’t stop the rain", true]]), &json!(10.5), &json!(false)));
    // Where it begins a word before where it stands within one, and what means it in a list of its own.
    let found = find("rain", None);
    assert_eq!((songs(&found["sung"]), songs(&found["english"])), (vec!["s-stop".to_string(), "s-take".to_string()], vec!["s-love".to_string()]));
    assert_eq!(found["english"]["songs"][0]["english"], json!([["Ah, ", false], ["rain", true], [" in your eyes", false]]));
    assert_eq!(find("rain", Some("sung"))["english"], Json::Null);
    // As it sounds, in its signs over a space, and words that are not in a row.
    assert_eq!(songs(&find("kimi no me", None)["sung"]), ["s-love"]);
    assert_eq!(songs(&find("ああ君", None)["sung"]), ["s-love"]);
    assert_eq!(songs(&find("door day", None)["sung"]), ["s-take"]);
    assert_eq!((songs(&find("ra", None)["sung"]), songs(&find("zebra", None)["sung"])), (vec![], vec![]));
    // What is here comes first.
    rig.plays("s-take");
    assert_eq!(songs(&find("rain", None)["sung"]), ["s-take", "s-stop"]);
    // And it is what the lyrics' own page keeps.
    assert!(lyrics::kept(&pages, &rig.server, "s-lullaby").is_ok());
}

// ---- Reading it

#[test]
fn it_is_read_when_the_library_has_changed_and_not_before() {
    let rig = Rig::of(Library::small());
    assert!(rig.catalogue.known(&rig.server).is_none(), "nothing is known before it was read");
    assert_eq!(rig.look(), Ok(true));
    let packed = rig.navidrome.calls();
    assert!(packed.iter().filter(|call| call.path != "/auth/login").all(|call| call.header("accept-encoding") == Some("gzip")), "every long answer comes packed");
    assert_eq!((rig.look(), rig.songs_asked()), (Ok(false), 1));
    // Something came in.
    {
        let mut library = rig.library.lock().unwrap();
        library.album("al-new", "New", "new", 2026, &[("p-new", "Somebody New", "New, Somebody")]).song("s-new", "Brand New", "brand new", &[("p-new", "Somebody New", "New, Somebody")], &[]);
        library.sign = "2026-12-31T10:00:00Z".into();
    }
    assert!(rig.finds("brand new")[2].is_empty());
    assert_eq!(rig.look(), Ok(true));
    assert_eq!(rig.finds("brand new")[2], ["s-new"], "the new list takes the place of the one that is open");
    // Plays and hearts change nothing that Navidrome tells of it: they come once a day.
    rig.later(23 * HOUR);
    assert_eq!(rig.look(), Ok(false));
    rig.later(2 * HOUR);
    assert_eq!(rig.look(), Ok(true));
    // Another app is opened: the list is there, and it is the same.
    let again = Catalogue::default();
    again.open(rig.folder.0.join("library"));
    assert_eq!(again.known(&rig.server).unwrap().count(), 10);
    let other = Server::new(&rig.navidrome.base, "somebody-else", "open-sesame-42").unwrap();
    assert!(again.known(&other).is_none(), "it is the list of whoever is signed in");
}

#[test]
fn an_answer_that_breaks_off_or_is_far_too_short_takes_nothing_away() {
    let rig = Rig::small();
    let changes = |change: &dyn Fn(&mut Library)| {
        let mut library = rig.library.lock().unwrap();
        change(&mut library);
        library.sign.push('1');
    };
    let is_whole = |why: &str| assert_eq!(rig.known().count(), 9, "{why}");
    changes(&|library| library.cut = true);
    assert!(rig.look().is_err());
    is_whole("cut off");
    changes(&|library| library.down = true);
    assert!(rig.look().is_err());
    is_whole("down");
    // Navidrome's search failed inside, and says that there is nothing, or a part of it.
    changes(&|library| (library.cut, library.down, library.only) = (false, false, Some(0)));
    assert!(rig.look().is_err());
    is_whole("nothing");
    rig.later(5 * HOUR);
    assert_eq!(rig.look(), Ok(false), "it is not asked for again and again");
    rig.later(2 * HOUR);
    rig.library.lock().unwrap().only = Some(7);
    assert!(rig.look().is_err());
    is_whole("a part");
    rig.later(7 * HOUR);
    rig.library.lock().unwrap().only = None;
    assert_eq!(rig.look(), Ok(true));
    is_whole("all of it");

    // The disk with the music is away, and Navidrome tells of one album. When that stays so for days, it is what there is.
    let all = rig.library.lock().unwrap().clone();
    changes(&|library| {
        library.albums.truncate(1);
        let album = library.albums[0]["id"].clone();
        library.songs.retain(|song| song["albumId"] == album);
    });
    assert!(rig.look().is_err());
    is_whole("only one album");
    rig.later(2 * DAY);
    assert!(rig.look().is_err());
    is_whole("still after two days");
    rig.later(2 * DAY);
    assert_eq!((rig.look(), rig.known().count()), (Ok(true), 2));
    *rig.library.lock().unwrap() = Library { sign: "back".into(), ..all };
    assert_eq!((rig.look(), rig.known().count()), (Ok(true), 9));
}

#[test]
fn it_looks_by_itself_a_moment_after_the_sign_in() {
    let rig = Rig::of(Library::small());
    let began = Instant::now();
    while rig.catalogue.known(&rig.server).is_none() {
        assert!(began.elapsed() < Duration::from_secs(30), "it was never read");
        rig.catalogue.tick(&rig.desk, &rig.server);
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(began.elapsed() > Duration::from_secs(8), "the app starts first");
    let asked = rig.navidrome.calls().len();
    (0..100).for_each(|_| rig.catalogue.tick(&rig.desk, &rig.server));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(rig.navidrome.calls().len(), asked, "and then it lets Navidrome be");
}

// ---- How much it weighs and how long it takes

/// Counts what is in memory.
struct Counts;
static USED: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: everything is the system's own to do, as it is asked. Only the sizes are added up.
unsafe impl GlobalAlloc for Counts {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        MOST.fetch_max(USED.fetch_add(layout.size(), Ordering::Relaxed) + layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        USED.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static COUNTS: Counts = Counts;

/// `tools/nas-cargo.sh test --test catalogue -- --ignored --nocapture measured`
#[test]
#[ignore = "a measurement"]
fn measured() {
    const WORDS: [&str; 20] = ["love", "night", "the", "of", "blue", "river", "dance", "dream", "初恋", "夜", "don't", "city", "light", "remix", "heart", "summer", "café", "rain", "soul", "gone"];
    let name = |n: usize, long: usize| (0..long).map(|at| WORDS[(n / WORDS.len().pow(at as u32) + n * at) % WORDS.len()]).collect::<Vec<_>>().join(" ");
    // As long as Navidrome's, and as hard to pack.
    let id = |kind: u32, n: usize| -> &'static str {
        let id: String = noise(22, kind * 1_000_000 + n as u32 + 1).iter().map(|byte| char::from(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789ab"[usize::from(byte % 64)])).collect();
        Box::leak(id.into_boxed_str())
    };
    let ms = |began: Instant| began.elapsed().as_secs_f64() * 1000.0;
    let mb = |bytes: usize| bytes as f64 / 1e6;
    for (songs, albums) in [(5_211, 445), (50_000, 4_300)] {
        let (mut all, artists) = (Library::empty(), albums / 2);
        let named = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
        let people: Vec<Who> = (0..artists * 3).map(|n| (id(1, n), named(format!("{} {n}", name(n * 7, 2))), named(format!("Sorted {}", name(n * 3, 2))))).collect();
        for album in 0..albums {
            all.album(id(2, album), &name(album * 13, 3), &name(album * 13, 3), 1970 + (album % 55) as u32, &[people[album % artists]]);
            for at in songs * album / albums..songs * (album + 1) / albums {
                let title = name(at * 31, 1 + at % 5);
                all.song(id(3, at), &title, &title, &[people[album % artists]], &[people[artists + at % artists], people[artists * 2 + at % artists]]);
                // What a real answer has besides.
                all.songs[at]["path"] = format!("Someone/An Album/{title}.flac").into();
                all.songs[at]["musicBrainzId"] = id(4, at).into();
                all.songs[at]["replayGain"] = json!({"trackGain": -7.03 - at as f64 / 1e4, "albumGain": -7.1, "trackPeak": 0.98, "albumPeak": 1.0});
            }
        }
        let rig = Rig::of(all);
        let (began, before) = (Instant::now(), USED.load(Ordering::Relaxed));
        MOST.store(before, Ordering::Relaxed);
        rig.look().unwrap();
        let (calls, most) = (rig.navidrome.calls(), mb(MOST.load(Ordering::Relaxed) - before));
        let came: usize = calls.iter().map(|call| rig.library.lock().unwrap().answer(call).body.len()).sum();
        let weighs: u64 = std::fs::read_dir(rig.folder.0.join("library")).unwrap().map(|one| one.unwrap().metadata().unwrap().len()).sum();
        println!("{songs} songs: read in {:.0} ms with {} calls, {:.2} MB over the line, {most:.1} MB in memory at the most (also the pretend Navidrome's), {:.1} MB on disk", ms(began), calls.len(), mb(came), mb(weighs as usize));

        let (began, before) = (Instant::now(), USED.load(Ordering::Relaxed));
        let known = rig.known();
        println!("{songs} songs: opened in {:.1} ms, {:.1} MB in memory", ms(began), mb(USED.load(Ordering::Relaxed) - before));
        let began = Instant::now();
        rig.search("a");
        println!("{songs} songs: the first search, with what is here, {:.1} ms", ms(began));
        for words in ["l", "love", "love n", "night river summer", "初", "sorted blue", "zebra"] {
            let began = Instant::now();
            (0..20).for_each(|_| drop(rig.search(words)));
            println!("{songs} songs: \"{words}\" {:.2} ms", ms(began) / 20.0);
        }
        let began = Instant::now();
        known.songs("artist", 1000, None).unwrap();
        println!("{songs} songs: a page of songs by artist {:.1} ms", ms(began));
        let began = Instant::now();
        known.album(id(2, 7)).unwrap();
        println!("{songs} songs: an album {:.1} ms", ms(began));
    }
}
