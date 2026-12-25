//! The Library page, against a pretend Navidrome on this machine.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use audio_probe::library::{self, ALBUMS, ARTISTS, SONGS};
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

/// A library of `albums` albums, newest first, by ten artists in turn: "Album 3" is by "Artist 3" and played 3 times as `plays`
/// has it. Every fifth is by two.
fn navidrome(albums: usize, plays: fn(usize) -> usize) -> FakeNavidrome {
    FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getAlbumList2" => {
            assert_eq!(call.param("type"), Some("newest"));
            let number = |name: &str| call.param(name).unwrap().parse::<usize>().unwrap();
            let some: Vec<Value> = (number("offset")..albums.min(number("offset") + number("size")))
                .map(|n| {
                    let by: Vec<Value> = if n % 5 == 0 { vec![n % 10, 3] } else { vec![n % 10] }.into_iter().map(|one| json!({"id": format!("ar-{one}"), "name": format!("Artist {one}")})).collect();
                    json!({"id": format!("al-{n}"), "name": format!("Album {n}"), "artist": format!("Artist {}", n % 10), "artistId": format!("ar-{}", n % 10), "artists": by, "playCount": plays(n)})
                })
                .collect();
            Reply::ok(&format!(r#""albumList2":{}"#, json!({"album": some})))
        }
        "/rest/getArtists" => {
            let artist = |n: usize| json!({"id": format!("ar-{n}"), "name": if n == 9 { "Various Artists".to_string() } else { format!("Artist {n}") }, "albumCount": 20 - n});
            Reply::ok(&format!(r#""artists":{}"#, json!({"index": [{"name": "A", "artist": (0..6).map(artist).collect::<Vec<_>>()}, {"name": "V", "artist": (6..10).map(artist).collect::<Vec<_>>()}]})))
        }
        "/auth/login" => Reply::json(r#"{"id":"u","token":"token-1"}"#),
        "/api/song" => {
            assert_eq!((call.param("_sort"), call.param("_order"), call.param("_end")), (Some("play_count"), Some("DESC"), Some("8")));
            Reply::json(&json!((0..SONGS).map(|n| json!({"id": format!("s-{n}"), "title": format!("Song {n}"), "playCount": 90 - n})).collect::<Vec<_>>()).to_string())
        }
        _ => Reply::refused(70, "not found"),
    })
}

fn told(navidrome: &FakeNavidrome) -> Result<Value, String> {
    library::page(&Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap())
}

fn names<'a>(all: &'a Value, name: &str) -> Vec<&'a str> {
    all.as_array().unwrap().iter().map(|one| one[name].as_str().unwrap()).collect()
}

#[test]
fn a_row_of_each_with_how_many_there_are() {
    // More albums than Navidrome hands over at once.
    let navidrome = navidrome(730, |n| if n % 10 == 9 { 50 } else { n % 10 });
    let page = told(&navidrome).unwrap();
    assert_eq!([&page["albums"]["count"], &page["artists"]["count"]], [&json!(730), &json!(10)]);
    assert_eq!(names(&page["albums"]["newest"], "name"), ["Album 0", "Album 1", "Album 2", "Album 3", "Album 4", "Album 5"]);
    assert_eq!(page["albums"]["newest"].as_array().unwrap().len(), ALBUMS);
    // The albums of Artist 5 are by Artist 3 too, who is played as often as Artist 8 with them, and has more albums. Nobody
    // is called Various Artists, however often they are played.
    assert_eq!(names(&page["artists"]["often"], "name"), ["Artist 3", "Artist 8", "Artist 7", "Artist 6", "Artist 5", "Artist 4"]);
    assert_eq!(page["artists"]["often"][0], json!({"id": "ar-3", "name": "Artist 3", "albums": 17}));
    assert_eq!((page["songs"]["most"].as_array().unwrap().len(), page["songs"]["most"][0]["title"].as_str()), (SONGS, Some("Song 0")));
    let albums = navidrome.calls().iter().filter(|call| call.path == "/rest/getAlbumList2").map(|call| call.param("offset").unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(albums, ["0", "500"]);
}

#[test]
fn before_anything_was_played_those_with_the_most_albums_are_first() {
    let page = told(&navidrome(3, |_| 0)).unwrap();
    assert_eq!(names(&page["artists"]["often"], "name"), ["Artist 0", "Artist 1", "Artist 2", "Artist 3", "Artist 4", "Artist 5"]);
    assert_eq!(page["artists"]["often"].as_array().unwrap().len(), ARTISTS);
}

#[test]
fn when_one_of_them_does_not_answer_the_reason_is_a_sentence() {
    let is = FakeNavidrome::start(|call| if call.path == "/rest/getArtists" { Reply::page(502, "text/html", b"Bad Gateway") } else { Reply::ok("") });
    let why = told(&is).unwrap_err();
    assert!(why.ends_with('.') && !why.contains("open-sesame-42"), "{why}");
}
