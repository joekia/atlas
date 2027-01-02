//! The daily mix and the Explore page, against a pretend Navidrome.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::collections::{BTreeMap, HashMap};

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
    FakeNavidrome::start(|call| match call.path.as_str() {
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
    })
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
        let page = daily::page(&server, &dir.join("mix.json"), "2026-12-16", true, seed * 7_777_777).unwrap();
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
    let ask = |server: &Server, day: &str, again: bool, seed: u64| daily::page(server, &file, day, again, seed).unwrap();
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
    assert_eq!(daily::page(&joey, &file, "../../etc/x", false, 1).unwrap_err(), "That is not a day.");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn rows_with_no_albums_are_left_out() {
    let navidrome = library();
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let dir = std::env::temp_dir().join(format!("atlas-daily-{}-c", std::process::id()));
    let page = daily::page(&server, &dir.join("mix.json"), "2026-12-16", false, 1).unwrap();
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
    let page = daily::page(&server, &dir.join("mix.json"), "2026-12-16", false, 5).unwrap();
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
        let asks: Vec<_> = (1..=4).map(|seed| threads.spawn({ let (server, file) = (&server, &file); move || daily::page(server, file, "2026-12-16", false, seed).unwrap() })).collect();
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
    daily::page(&server, &file, "2026-12-16", false, 1).unwrap();
    let old = std::fs::read_to_string(&file).unwrap();
    let (mut open, mut still) = (std::fs::File::open(&file).unwrap(), String::new());
    daily::page(&server, &file, "2026-12-17", false, 2).unwrap();
    open.read_to_string(&mut still).unwrap();
    assert!(still == old && std::fs::read_to_string(&file).unwrap() != old);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(dir);
}
