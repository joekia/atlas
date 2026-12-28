//! Song Radio, against a pretend Navidrome.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::collections::HashMap;

use audio_probe::queue::{Queue, Then};
use audio_probe::radio::{self, OF_ONE, SONGS};
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

fn row(kind: &str, n: usize, genres: &[&str], bpm: u32) -> Value {
    let genres: Vec<Value> = genres.iter().map(|genre| json!({"name": genre})).collect();
    json!({"id": format!("{kind}{n}"), "title": format!("{kind} {n}"), "artist": format!("{kind} artist {}", n / 3), "duration": 200, "suffix": "flac", "bpm": bpm, "genres": genres})
}

/// A library with a hundred house songs at the song's tempo, a hundred slow ones, and polkas. `few`: hardly any house.
fn library(few: bool) -> FakeNavidrome {
    FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getSong" => match call.param("id") {
            Some("first") => Reply::ok(&format!(r#""song":{}"#, row("first", 0, &["House", "Disco"], 122)).replace("first0", "first")),
            _ => Reply::refused(70, "Song not found"),
        },
        "/rest/getRandomSongs" => {
            let many = if few { 4 } else { 100 };
            let songs: Vec<Value> = match call.param("genre") {
                Some("House") => (0..many).map(|n| row("near", n, &["House", "Disco"], 121)).chain((0..many).map(|n| row("slow", n, &["House"], 85))).collect(),
                Some(_) => (0..many / 2).map(|n| row("near", n, &["House", "Disco"], 121)).collect(),
                None => (0..100).map(|n| row("odd", n, &["Polka"], 122)).collect(),
            };
            Reply::ok(&format!(r#""randomSongs":{{"song":{}}}"#, json!(songs)))
        }
        "/atlas/api/songkeys" => Reply::json(r#"{"songs":{}}"#),
        _ => Reply::refused(70, "not found"),
    })
}

#[test]
fn the_song_comes_first_and_songs_like_it_follow() {
    let navidrome = library(false);
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    for seed in 1..=20 {
        let songs = radio::songs(&server, "first", seed * 7_777_777).unwrap();
        let songs = songs.as_array().unwrap();
        assert_eq!((songs.len(), &songs[0]["id"]), (SONGS + 1, &json!("first")));
        let near = songs[1..].iter().filter(|song| song["id"].as_str().unwrap().starts_with("near")).count();
        assert!(near >= SONGS - 2, "{near} of {SONGS} are of its genres and its tempo");
        let mut ids: Vec<&str> = songs.iter().map(|song| song["id"].as_str().unwrap()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SONGS + 1, "none comes twice");
        let mut of_artist: HashMap<&str, usize> = HashMap::new();
        songs.iter().for_each(|song| *of_artist.entry(song["artist"].as_str().unwrap()).or_default() += 1);
        assert!(of_artist.values().all(|many| *many <= OF_ONE), "{of_artist:?}");
        assert!(songs.windows(2).all(|two| two[0]["artist"] != two[1]["artist"]), "two of one artist never follow each other");
    }
    // Its own genres have enough: the rest of the library is not asked.
    assert!(navidrome.calls().iter().filter(|call| call.path == "/rest/getRandomSongs").all(|call| call.param("genre").is_some()));
}

#[test]
fn with_few_songs_of_its_genres_the_rest_of_the_library_helps_out() {
    let navidrome = library(true);
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let songs = radio::songs(&server, "first", 5).unwrap();
    assert_eq!(songs.as_array().unwrap().len(), SONGS + 1);
    assert!(radio::songs(&server, "gone", 5).is_err());
    assert_eq!(songs[1]["id"].as_str().unwrap()[..4], *"near", "what is most like it comes first");
}

fn list(ids: &[&str]) -> Value {
    ids.iter().map(|id| json!({"id": id, "title": id, "artist": "Kit", "seconds": 200})).collect()
}

#[test]
fn a_song_that_plays_already_plays_on_and_what_follows_changes() {
    let mut queue = Queue::new();
    queue.play(&list(&["a", "b", "c"]), 1).unwrap();
    let serial = queue.serial().unwrap();
    queue.progress("b", serial, 42);
    assert_eq!(queue.radio(&list(&["b", "x", "y"])).unwrap(), Then::Stay);
    let told = queue.told(Then::Stay);
    assert_eq!((queue.current().unwrap()["id"].clone(), queue.serial(), queue.position()), (json!("b"), Some(serial), 42));
    assert_eq!(told["songs"].as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap()).collect::<Vec<_>>(), ["b", "x", "y"]);
    // Another song is played, from its start.
    assert_eq!(queue.radio(&list(&["z", "x"])).unwrap(), Then::Play);
    assert_eq!((queue.current().unwrap()["id"].clone(), queue.position()), (json!("z"), 0));
    // Shuffled, the current song keeps its place in both orders.
    queue.shuffle(true, 9);
    let serial = queue.serial();
    assert_eq!(queue.radio(&list(&["z", "p", "q", "r"])).unwrap(), Then::Stay);
    assert_eq!(queue.serial(), serial);
    queue.shuffle(false, 9);
    assert_eq!((queue.serial(), queue.at(), queue.len()), (serial, Some(0), 4));
    // Nothing is changed by what is not a list of songs.
    assert!(queue.radio(&json!([])).is_err() && queue.radio(&json!("z")).is_err());
    assert_eq!(queue.len(), 4);
}
