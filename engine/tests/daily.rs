//! The daily mix and the Explore page, against a pretend Navidrome.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use audio_probe::daily::{self, OF_ONE, SONGS};
use audio_probe::subsonic::{Server, Song};
use common::*;
use serde_json::{Value, json};

/// A song made from its number, in the words of Navidrome's own API or of Subsonic.
fn row(kind: &str, n: usize, plays: u64, genre: &str, bpm: u32, native: bool) -> Value {
    let mut song = json!({"id": format!("{kind}{n}"), "title": format!("{kind} {n}"), "artist": format!("{kind} artist {}", n / 3), "duration": 200, "suffix": "flac", "bpm": bpm, "playCount": plays, "genres": [{"name": genre}]});
    if native {
        song["albumId"] = json!("al");
    }
    song
}

fn library() -> FakeNavidrome {
    FakeNavidrome::start(library_answers())
}

fn library_answers() -> impl Fn(&Call) -> Reply + Send + Sync + 'static {
    |call| match call.path.as_str() {
        "/auth/login" => Reply::json(r#"{"token":"t"}"#),
        "/api/song" => {
            let songs: Vec<Value> = match (call.param("starred"), call.param("_sort")) {
                (Some("true"), _) => (0..5).map(|n| row("loved", n, 0, "House", 122, true)).collect(),
                (_, Some("play_date")) => (0..40).map(|n| row("late", n, 5, "House", 120, true)).collect(),
                (_, Some("play_count")) => (0..40).map(|n| row("late", n, 5, "House", 120, true)).chain((0..9).map(|n| row("never", n, 0, "Polka", 60, true))).collect(),
                _ => return Reply::page(400, "text/plain", b""),
            };
            Reply::json(&json!(songs).to_string())
        }
        "/rest/getRandomSongs" => {
            let songs: Vec<Value> = (0..100).map(|n| row("new", n, 0, "House", 121, false)).chain((0..100).map(|n| row("odd", n, 0, "Polka", 85, false))).chain((0..9).map(|n| row("old", n, 9, "House", 120, false))).collect();
            Reply::ok(&format!(r#""randomSongs":{{"song":{}}}"#, json!(songs)))
        }
        "/rest/getAlbumList2" => match call.param("type").unwrap() {
            "frequent" => Reply::ok(r#""albumList2":{}"#),
            kind => Reply::ok(&format!(r#""albumList2":{{"album":[{{"id":"{kind}","name":"{kind}"}}]}}"#)),
        },
        "/atlas/api/songkeys" => Reply::json(r#"{"songs":{"new1":{"use":"Am"}}}"#),
        _ => Reply::refused(70, "not found"),
    }
}

fn names(page: &Value) -> Vec<String> {
    page["mix"].as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_mix_starts_with_a_song_played_lately_and_takes_turns_with_new_ones_that_fit() {
    let navidrome = library();
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let dir = std::env::temp_dir().join(format!("atlas-daily-{}-a", std::process::id()));
    for seed in 1..=20 {
        let page = daily::page(&server, &dir.join("mix.json"), "2026-12-16", true, true, seed * 7_777_777).unwrap();
        let mix = names(&page);
        assert_eq!(mix.len(), SONGS);
        let first: usize = mix[0].strip_prefix("late").unwrap().parse().unwrap();
        assert!(first < 10, "one of the ten played last: {first}");
        let is = |name: &String, kinds: &[&str]| kinds.iter().any(|kind| name.starts_with(kind));
        let fitting = mix.iter().filter(|name| is(name, &["new"])).count();
        assert!(fitting >= 12, "the ones that fit come far more often than the ones that don't: {mix:?}");
        assert!(mix.iter().filter(|name| is(name, &["late", "loved"])).count() >= 12, "{mix:?}");
        // Never played though on the list of the most played, or played often though it came by chance.
        assert!(!mix.iter().any(|name| is(name, &["never", "old"])), "{mix:?}");
        let mut artists: HashMap<&str, usize> = HashMap::new();
        page["mix"].as_array().unwrap().iter().for_each(|song| *artists.entry(song["artist"].as_str().unwrap()).or_default() += 1);
        assert!(artists.values().all(|count| *count <= OF_ONE), "{artists:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_mix_stays_the_same_all_day_and_for_one_person() {
    let navidrome = library();
    let joey = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let dir = std::env::temp_dir().join(format!("atlas-daily-{}-b", std::process::id()));
    let file = dir.join("folder").join("mix.json");
    let ask = |server: &Server, day: &str, again: bool, seed: u64| daily::page(server, &file, day, again, true, seed).unwrap();
    let first = ask(&joey, "2026-12-16", false, 1);
    let logins = || navidrome.calls().iter().filter(|call| call.path == "/rest/getRandomSongs").count();
    assert_eq!(logins(), 1);
    assert_eq!(ask(&joey, "2026-12-16", false, 2), first);
    assert_eq!(logins(), 1, "nothing to choose from is asked for again");
    let another = ask(&joey, "2026-12-16", true, 3);
    assert_ne!(names(&another), names(&first));
    assert_eq!(ask(&joey, "2026-12-16", false, 4), another, "the new one is the one that is kept");
    assert_ne!(names(&ask(&joey, "2026-12-17", false, 5)), names(&another));
    let other = Server::new(&navidrome.base, "somebody", "open-sesame-42").unwrap();
    let before = logins();
    ask(&other, "2026-12-17", false, 6);
    assert_eq!(logins(), before + 1);
    // A file that can't be read is as good as none.
    std::fs::write(&file, "{\"shape\":1,").unwrap();
    assert_eq!(names(&ask(&other, "2026-12-17", false, 7)).len(), SONGS);
    assert!(!std::fs::read_to_string(&file).unwrap().contains("open-sesame"));
    assert_eq!(daily::page(&joey, &file, "../../etc/x", false, true, 1).unwrap_err(), "That is not a day.");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn rows_with_no_albums_are_left_out() {
    let navidrome = library();
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let dir = std::env::temp_dir().join(format!("atlas-daily-{}-c", std::process::id()));
    let page = daily::page(&server, &dir.join("mix.json"), "2026-12-16", false, true, 1).unwrap();
    let rows: Vec<_> = page["rows"].as_array().unwrap().iter().map(|row| (row["label"].as_str().unwrap(), row["albums"][0]["id"].as_str().unwrap())).collect();
    assert_eq!(rows, [("Played last", "recent"), ("Added last", "newest")]);
    assert_eq!(page["albums"][0]["id"], "random");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_mix_leaves_out_interludes_whole_sets_and_the_same_song_twice() {
    let navidrome = FakeNavidrome::start(|_| {
        Reply::ok(&format!(
            r#""randomSongs":{{"song":{}}}"#,
            json!([
                {"id": "a", "title": "One", "artist": "X", "duration": 200},
                {"id": "b", "title": "ONE", "artist": "x", "duration": 201},
                {"id": "c", "title": "Intro", "artist": "Y", "duration": 59},
                {"id": "d", "title": "Set", "artist": "Z", "duration": 3600},
                {"id": "e", "title": "No length", "artist": "W"},
                {"id": "f", "title": "Two", "artist": "V", "duration": 300},
            ])
        ))
    });
    let songs: Vec<Song> = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap().random_songs(9).unwrap();
    assert_eq!(navidrome.calls()[0].param("size"), Some("9"));
    for seed in 1..30 {
        // A library where nothing was ever played: all of it is new. And one where everything was.
        for (known, fresh) in [(&[][..], &songs[..]), (&songs[..], &[][..])] {
            let mix = daily::mix(known, fresh, &BTreeMap::new(), &mut (seed * 99_991));
            let mut titles: Vec<String> = mix.iter().map(|song| song.title.to_lowercase()).collect();
            titles.sort();
            assert_eq!(titles, ["one", "two"]);
        }
    }
    assert!(daily::mix(&[], &[], &BTreeMap::new(), &mut 1).is_empty());
}

#[test]
fn its_cover_has_a_dot_for_each_of_the_first_eleven_albums() {
    // Every song by somebody else, two on an album, and one album without a cover.
    let navidrome = FakeNavidrome::start(|call| match call.path.as_str() {
        "/auth/login" => Reply::json(r#"{"token":"t"}"#),
        "/api/song" => Reply::json("[]"),
        "/rest/getRandomSongs" => {
            let songs: Vec<Value> = (0..60).map(|n| {
                let mut song = json!({"id": format!("s{n}"), "title": format!("Song {n}"), "artist": format!("Artist {n}"), "duration": 200, "suffix": "flac", "albumId": format!("al{}", n / 2)});
                if n / 2 != 3 {
                    song["coverArt"] = json!(format!("c{}", n / 2));
                }
                song
            }).collect();
            Reply::ok(&format!(r#""randomSongs":{{"song":{}}}"#, json!(songs)))
        }
        "/rest/getAlbumList2" => Reply::ok(r#""albumList2":{}"#),
        _ => Reply::refused(70, "not found"),
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let dir = std::env::temp_dir().join(format!("atlas-daily-{}-d", std::process::id()));
    let page = daily::page(&server, &dir.join("mix.json"), "2026-12-16", false, true, 5).unwrap();
    let mut wanted: Vec<Value> = Vec::new();
    for song in page["mix"].as_array().unwrap().iter().filter(|song| !song["cover"].is_null()) {
        let dot = json!({"cover": song["cover"], "album": song["album_id"]});
        if !wanted.contains(&dot) {
            wanted.push(dot);
        }
    }
    assert!(wanted.len() > 11, "there are more albums in it than dots: {}", wanted.len());
    assert_eq!(page["dots"], json!(wanted[..11]));
    // One that a version before the covers kept gets the same ones.
    let mut old = page.clone();
    old.as_object_mut().unwrap().remove("dots");
    assert_eq!(daily::with_dots(old), page);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn asked_for_twice_at_once_it_is_one_mix() {
    let navidrome = library();
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let dir = std::env::temp_dir().join(format!("atlas-daily-{}-e", std::process::id()));
    let file = dir.join("mix.json");
    // Playlists for its cover and Explore for the page, at the first start of a day.
    let pages: Vec<Value> = std::thread::scope(|threads| {
        let asks: Vec<_> = (1..=4).map(|seed| threads.spawn({ let (server, file) = (&server, &file); move || daily::page(server, file, "2026-12-16", false, true, seed).unwrap() })).collect();
        asks.into_iter().map(|ask| ask.join().unwrap()).collect()
    });
    assert!(pages.iter().all(|page| *page == pages[0]));
    assert_eq!(navidrome.calls().iter().filter(|call| call.path == "/rest/getRandomSongs").count(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

/// The mix is written beside the old one, which it then takes the place of. So a computer that stops in between has one of
/// the two, and never half of one: whoever has the old file open still reads all of it.
#[test]
fn the_old_mix_is_whole_until_the_new_one_is() {
    use std::io::Read;
    let navidrome = library();
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let dir = std::env::temp_dir().join(format!("atlas-daily-{}-f", std::process::id()));
    let file = dir.join("mix.json");
    daily::page(&server, &file, "2026-12-16", false, true, 1).unwrap();
    let old = std::fs::read_to_string(&file).unwrap();
    let (mut open, mut still) = (std::fs::File::open(&file).unwrap(), String::new());
    daily::page(&server, &file, "2026-12-17", false, true, 2).unwrap();
    open.read_to_string(&mut still).unwrap();
    assert!(still == old && std::fs::read_to_string(&file).unwrap() != old);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

// ---- One mix for all devices

/// The part of Atlas that keeps the mix (`server/atlas_mix.py` there), as the top of that file has it. Atlas's own side is tested there.
#[derive(Default)]
struct Keeps {
    /// (mark, songs) of each day.
    days: HashMap<String, (String, Value)>,
    /// What it answers instead: nobody there (502), or an Atlas from before all this (404).
    instead: Option<u16>,
    /// What comes in just before the next POST, from another device.
    quicker: Option<Value>,
    posts: usize,
    /// Where Atlas's own is asked in its place.
    real: Option<String>,
}

impl Keeps {
    fn told(&self, day: &str) -> Reply {
        let (mark, songs) = self.days.get(day).cloned().unwrap_or((String::new(), json!([])));
        Reply::json(&json!({"day": day, "mark": mark, "songs": songs}).to_string())
    }

    fn keep(&mut self, day: &str, songs: &Value) {
        self.days.insert(day.to_string(), (format!("mark of {songs}"), songs.clone()));
    }

    fn answer(&mut self, call: &Call) -> Reply {
        if let Some(real) = &self.real {
            let (agent, at): (ureq::Agent, _) = (ureq::Agent::config_builder().http_status_as_error(false).build().into(), format!("{real}/api/daily-mix?{}", call.raw_query));
            let sent = if call.request_line.starts_with("POST") { agent.post(at.trim_end_matches('?')).header("Content-Type", "application/json").send(&call.body[..]) } else { agent.get(&at).call() };
            let mut answer = sent.unwrap();
            return Reply::page(answer.status().as_u16(), "application/json", &answer.body_mut().read_to_vec().unwrap());
        }
        if let Some(status) = self.instead {
            return Reply::page(status, "application/json", br#"{"error":"not found"}"#);
        }
        if !call.request_line.starts_with("POST") {
            return self.told(call.param("day").unwrap());
        }
        self.posts += 1;
        let body: Value = serde_json::from_slice(&call.body).unwrap();
        assert!(body.as_object().unwrap().keys().all(|name| ["day", "songs", "instead"].contains(&name.as_str())) && body["songs"].as_array().unwrap().iter().all(Value::is_string), "more than ids and a day: {body}");
        let day = body["day"].as_str().unwrap();
        if let Some(songs) = self.quicker.take() {
            self.keep(day, &songs);
        }
        if self.days.get(day).map_or("", |(mark, _)| mark.as_str()) == body["instead"] {
            self.keep(day, &body["songs"]);
        }
        self.told(day)
    }
}

/// Several devices in one home, each with a file of its own.
struct Home {
    atlas: Arc<Mutex<Keeps>>,
    navidrome: FakeNavidrome,
    server: Server,
    dir: PathBuf,
}

const DAY: &str = "2026-12-16";

impl Home {
    /// `name` is this test's own. Songs whose names start with "gone" are not in the library any more.
    fn new(name: &str) -> Home {
        let (atlas, songs) = (Arc::new(Mutex::new(Keeps::default())), library_answers());
        let keeps = atlas.clone();
        let navidrome = FakeNavidrome::start(move |call| match (call.path.as_str(), call.param("id")) {
            ("/atlas/api/daily-mix", _) => keeps.lock().unwrap().answer(call),
            ("/rest/getSong", Some(id)) if id.starts_with("gone") => Reply::refused(70, "not found"),
            ("/rest/getSong", Some("down")) => Reply::page(502, "text/plain", b"busy"),
            ("/rest/getSong", Some(id)) => Reply::ok(&format!(r#""song":{{"id":"{id}","title":"{id}","artist":"Somebody","duration":200}}"#)),
            _ => songs(call),
        });
        let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
        Home { atlas, server, navidrome, dir: std::env::temp_dir().join(format!("atlas-daily-{}-{name}", std::process::id())) }
    }

    fn file(&self, device: &str) -> PathBuf {
        self.dir.join(device).join("mix.json")
    }

    fn asks(&self, device: &str, day: &str, again: bool, seed: u64) -> Value {
        daily::page(&self.server, &self.file(device), day, again, true, seed).unwrap()
    }

    /// The mix that this device shows now.
    fn on(&self, device: &str) -> Vec<String> {
        names(&self.asks(device, DAY, false, device.len() as u64 * 99_991))
    }

    fn atlas(&self, what: impl FnOnce(&mut Keeps)) {
        what(&mut self.atlas.lock().unwrap());
    }

    /// The mix that Atlas has for the day.
    fn everybodys(&self) -> Vec<String> {
        let songs = self.atlas.lock().unwrap().days.get(DAY).map_or(json!([]), |(_, songs)| songs.clone());
        serde_json::from_value(songs).unwrap()
    }

    fn mixes_made(&self) -> usize {
        self.navidrome.calls().iter().filter(|call| call.path == "/rest/getRandomSongs").count()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn all_devices_show_the_mix_that_the_first_one_made() {
    let home = Home::new("g");
    let first = home.asks("the PC", DAY, false, 1);
    assert_eq!((names(&first), names(&first).len()), (home.everybodys(), SONGS));
    let second = home.asks("the iPhone", DAY, false, 777);
    assert_eq!((names(&second), home.mixes_made()), (names(&first), 1), "only the first made one");
    // As a page has songs, and with a cover of its own.
    assert!(second["mix"][0]["title"].is_string() && second["mix"][0]["seconds"] == 200 && second["dots"].is_array() && second["albums"][0]["id"] == "random", "{second}");
    // Asked for again it is the same page, to the letter, and its songs are not asked for again.
    let asked = || home.navidrome.calls().iter().filter(|call| call.path == "/rest/getSong").count();
    let before = asked();
    assert_eq!((home.asks("the iPhone", DAY, false, 5), home.asks("the PC", DAY, false, 6), asked()), (second, first, before));
    // The next day is another one's to make.
    let next = names(&home.asks("the iPhone", "2026-12-17", false, 3));
    assert_eq!((names(&home.asks("the PC", "2026-12-17", false, 4)), home.mixes_made()), (next, 2));
    // And one that travels goes on seeing its own day.
    assert_eq!(home.on("the iPad"), home.everybodys());
}

#[test]
fn a_new_one_on_one_device_is_the_new_one_on_all() {
    let home = Home::new("h");
    let first = home.on("the PC");
    assert_eq!(home.on("the iPhone"), first);
    let second = names(&home.asks("the iPhone", DAY, true, 31));
    assert!(second != first && home.everybodys() == second);
    assert_eq!(home.on("the PC"), second);
    // On one that has not seen the last one yet it is a new one all the same.
    let third = names(&home.asks("the PC", DAY, true, 47));
    let fourth = names(&home.asks("the iPhone", DAY, true, 53));
    assert!(fourth != third && home.everybodys() == fourth);
    assert_eq!(home.on("the PC"), fourth);
}

#[test]
fn two_at_once_end_with_one() {
    let home = Home::new("i");
    // The first of the day, made on both: another device's comes in while this one is being made.
    home.atlas(|atlas| atlas.quicker = Some(json!(["late1", "late2"])));
    assert_eq!(home.on("the PC"), ["late1", "late2"]);
    assert_eq!(home.on("the PC"), ["late1", "late2"]);
    // And "Get a new one", pressed on both.
    home.atlas(|atlas| atlas.quicker = Some(json!(["new1", "new2"])));
    assert_eq!(names(&home.asks("the PC", DAY, true, 3)), ["new1", "new2"]);
    assert_eq!((home.on("the iPhone"), home.everybodys()), (vec!["new1".to_string(), "new2".into()], vec!["new1".to_string(), "new2".into()]));
}

/// An Atlas from before this, and one that can't be reached: each makes its own, as it always did.
#[test]
fn without_atlas_each_has_its_own_and_with_it_again_all_have_one() {
    for (name, status) in [("j", 404), ("k", 502)] {
        let home = Home::new(name);
        home.atlas(|atlas| atlas.instead = Some(status));
        let (pc, phone) = (home.on("the PC"), home.on("the iPhone"));
        assert!(pc != phone && pc.len() == SONGS && phone.len() == SONGS);
        assert_eq!((home.on("the PC"), home.on("the iPhone")), (pc.clone(), phone), "each keeps its own all day");
        // Atlas is there again: the first to ask brings its mix, and nobody makes another one.
        let made = home.mixes_made();
        home.atlas(|atlas| atlas.instead = None);
        assert_eq!((home.on("the PC"), home.on("the iPhone"), home.everybodys(), home.mixes_made()), (pc.clone(), pc.clone(), pc.clone(), made));
        // Away once more: the one that all have stays.
        home.atlas(|atlas| atlas.instead = Some(status));
        assert_eq!((home.on("the PC"), home.on("the iPhone")), (pc.clone(), pc));
    }
}

#[test]
fn a_new_one_that_was_made_without_atlas_counts_unless_somebody_else_made_one_since() {
    let home = Home::new("l");
    let first = home.on("the PC");
    home.on("the iPhone");
    let away = |is_away: bool| home.atlas(|atlas| atlas.instead = is_away.then_some(502));
    away(true);
    let second = names(&home.asks("the PC", DAY, true, 91));
    assert_eq!((home.on("the PC"), home.on("the iPhone")), (second.clone(), first.clone()));
    away(false);
    assert_eq!((home.on("the PC"), home.on("the iPhone")), (second.clone(), second));
    // This time the iPhone gets one while the PC can't ask.
    away(true);
    home.asks("the PC", DAY, true, 17);
    away(false);
    let third = names(&home.asks("the iPhone", DAY, true, 23));
    assert_eq!((home.on("the PC"), home.everybodys()), (third.clone(), third.clone()));
    // Atlas lost its file: a device brings back what it has.
    home.atlas(|atlas| atlas.days.clear());
    let made = home.mixes_made();
    assert_eq!((home.on("the iPhone"), home.on("the PC"), home.mixes_made()), (third.clone(), third, made));
}

#[test]
fn songs_that_left_the_library_are_left_out_and_with_none_left_there_is_a_new_mix() {
    let home = Home::new("m");
    home.atlas(|atlas| atlas.keep(DAY, &json!(["late1", "gone1", "new2"])));
    let asked = || home.navidrome.calls().iter().filter(|call| call.path == "/rest/getSong").count();
    assert_eq!(home.on("the PC"), ["late1", "new2"]);
    let before = asked();
    assert_eq!(home.on("the PC"), ["late1", "new2"]);
    assert_eq!((asked(), home.atlas.lock().unwrap().posts), (before, 0), "that a song is missing is no news the second time");
    // A song that can't be asked for is not gone. What is here stays, and it is tried again with the next look.
    home.atlas(|atlas| atlas.keep(DAY, &json!(["late1", "down"])));
    assert_eq!(home.on("the PC"), ["late1", "new2"]);
    assert!(daily::page(&home.server, &home.file("the iPad"), DAY, false, true, 1).is_err(), "and with nothing here there is nothing to show");
    home.atlas(|atlas| atlas.keep(DAY, &json!(["gone1", "gone2"])));
    let new = home.on("the PC");
    assert_eq!((new.len(), home.everybodys()), (SONGS, new.clone()));
    assert_eq!(home.on("the iPhone"), new);
}

/// A version that is only being tried changes nothing for anybody (`WRITES` in shared/).
#[test]
fn a_version_that_is_tried_takes_the_mix_and_gives_none() {
    let home = Home::new("n");
    let tries = |again: bool, seed: u64| names(&daily::page(&home.server, &home.file("the trial"), DAY, again, false, seed).unwrap());
    let own = tries(false, 8);
    assert_eq!((own.len(), home.everybodys().len()), (SONGS, 0));
    let first = home.on("the PC");
    assert_eq!(tries(false, 9), first);
    let another = tries(true, 10);
    assert!(another != first && tries(false, 11) == another);
    assert_eq!((home.everybodys(), home.atlas.lock().unwrap().posts), (first, 1));
}

/// A file from the version before this has no word of Atlas in it.
#[test]
fn the_mix_of_the_version_before_is_given_to_all_when_nobody_was_quicker() {
    let home = Home::new("o");
    home.atlas(|atlas| atlas.instead = Some(404));
    let (pc, _) = (home.on("the PC"), home.on("the iPhone"));
    for device in ["the PC", "the iPhone"] {
        let mut kept: Value = serde_json::from_str(&std::fs::read_to_string(home.file(device)).unwrap()).unwrap();
        ["mark", "given"].iter().for_each(|name| drop(kept.as_object_mut().unwrap().remove(*name)));
        std::fs::write(home.file(device), kept.to_string()).unwrap();
    }
    home.atlas(|atlas| atlas.instead = None);
    assert_eq!((home.on("the PC"), home.on("the iPhone"), home.everybodys()), (pc.clone(), pc.clone(), pc));
}

/// The pretend one above could take what the real one refuses, so this is Atlas's own `server/atlas_mix.py`.
#[test]
#[ignore = "needs tools/nas-try-connect.sh"]
fn with_atlass_own_keeper_all_devices_have_one() {
    let home = Home::new("real");
    home.atlas.lock().unwrap().real = Some(std::env::var("ATLAS_REAL").expect("tools/nas-try-connect.sh says where it is"));
    let given = |device: &str| serde_json::from_str::<Value>(&std::fs::read_to_string(home.file(device)).unwrap()).unwrap()["given"].clone();
    let first = names(&home.asks("the PC", DAY, true, 3));
    if given("the PC") != true {
        return println!("           this Atlas keeps no Daily mix");
    }
    assert_eq!((home.on("the iPhone"), given("the iPhone")), (first.clone(), json!(true)));
    let second = names(&home.asks("the iPhone", DAY, true, 31));
    assert_ne!(second, first);
    assert_eq!((home.on("the PC"), second.len()), (second, SONGS));
    println!("           one Daily mix on both, and a new one too");
}
