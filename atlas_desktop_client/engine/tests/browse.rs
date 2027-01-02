//! What the app's pages are told about the library, against a pretend Navidrome on this machine.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use audio_probe::browse::{self, FOUND_ALBUMS, FOUND_ARTISTS, FOUND_SONGS, LONGEST_SEARCH, MOST_CHECKED, PAGE};
use audio_probe::subsonic::{AlbumOrder, Found, Server, SubsonicError};
use common::*;
use serde_json::{Value, json};

const USER: &str = "joey";
const PASSWORD: &str = "open-sesame-42";

/// Answers shaped like Navidrome's own, with the extra fields it sends that the app has no use for.
const ARTISTS: &str = r##""artists":{"ignoredArticles":"The El La","index":[
  {"name":"#","artist":[{"id":"ar-2814","name":"2814","albumCount":2,"coverArt":"ar-ar-2814_0","musicBrainzId":"x","roles":["artist"]}]},
  {"name":"B","artist":[
    {"id":"ar-balu","name":"Balu Brigada","albumCount":1,"coverArt":"ar-ar-balu_0"},
    {"name":"Nobody, with no id"},
    {"id":"ar-bjork","name":"Björk"}]},
  {"name":"E","artist":[]},
  {"name":"М","artist":[{"id":"ar-md","name":"Молчат Дома","albumCount":3}]}]}"##;

const ARTIST: &str = r#""artist":{"id":"ar-balu","name":"Balu Brigada","albumCount":2,"coverArt":"ar-ar-balu_0","starred":"2026-12-13T10:00:00Z","album":[
  {"id":"al-portal","name":"Portal","artist":"Balu Brigada","artistId":"ar-balu","coverArt":"al-al-portal_66f1","songCount":12,"duration":2467,"year":2025,"created":"2025-09-01T10:00:00Z"},
  {"id":"al-ep","title":"An EP With An Old Name","artist":"Balu Brigada","artistId":"ar-balu","songCount":4,"duration":0,"year":0},
  {"name":"An album with no id"}]}"#;

const ALBUM: &str = r#""album":{"id":"al-portal","name":"Portal","artist":"Balu Brigada","artistId":"ar-balu","coverArt":"al-al-portal_66f1","songCount":3,"duration":560,"year":2025,"song":[
  {"id":"s-1","bitRate":981,"bpm":120,"playCount":3,"year":2025,"genres":[{"name":"Indie"},{"name":"House"}],"title":"Designer","artist":"Balu Brigada","album":"Portal","albumId":"al-portal","artistId":"ar-balu","track":1,"discNumber":1,"duration":190,"suffix":"flac","bitDepth":24,"samplingRate":44100,"channelCount":2,"size":25000000,"coverArt":"mf-s-1_66f1"},
  {"id":"s-2","title":"Find a Way","artist":"Balu Brigada feat. Someone","album":"Portal","albumId":"al-portal","artistId":"ar-balu","track":2,"discNumber":1,"duration":200,"suffix":"flac","bitDepth":24,"samplingRate":44100,"genre":"Indie","bpm":0,"starred":"2026-11-02T19:04:05Z"},
  {"title":"A song with no id"},
  {"id":"s-3","title":"A Bonus","artist":"Balu Brigada","track":1,"discNumber":2,"duration":170,"suffix":"mp3","bitDepth":0,"samplingRate":44100}]}"#;

const FOUND: &str = r#""searchResult3":{
  "artist":[{"id":"ar-balu","name":"Balu Brigada","albumCount":2,"coverArt":"ar-ar-balu_0"},{"name":"Nobody, with no id"}],
  "album":[{"id":"al-portal","name":"Portal","artist":"Balu Brigada","artistId":"ar-balu","coverArt":"al-al-portal_66f1","songCount":12,"duration":2467,"year":2025},{"name":"An album with no id"}],
  "song":[
    {"id":"s-1","bitRate":981,"bpm":120,"playCount":3,"year":2025,"genres":[{"name":"Indie"},{"name":"House"}],"title":"Designer","artist":"Balu Brigada","album":"Portal","albumId":"al-portal","artistId":"ar-balu","track":1,"discNumber":1,"duration":190,"suffix":"flac","bitDepth":24,"samplingRate":44100,"size":25000000,"coverArt":"mf-s-1_66f1"},
    {"title":"A song with no id"}]}"#;

/// As many as were asked for, up to `have`, of things shaped `{"id":"<kind>-<n>", <name>:"<kind> <n>"}`.
fn some(call: &Call, count: &str, have: usize, kind: &str, name: &str) -> String {
    let asked: usize = call.param(count).unwrap().parse().unwrap();
    (0..have.min(asked)).map(|n| format!(r#"{{"id":"{kind}-{n}","{name}":"{kind} {n}"}}"#)).collect::<Vec<_>>().join(",")
}

fn sign_in(navidrome: &FakeNavidrome) -> Server {
    Server::new(&navidrome.base, USER, PASSWORD).unwrap()
}

fn library() -> FakeNavidrome {
    FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getArtists" => Reply::ok(ARTISTS),
        "/rest/getArtist" if call.param("id") == Some("ar-balu") => Reply::ok(ARTIST),
        "/rest/getAlbum" if call.param("id") == Some("al-portal") => Reply::ok(ALBUM),
        "/rest/getSong" if call.param("id") == Some("s-1") => Reply::ok(r#""song":{"id":"s-1","bitRate":981,"bpm":120,"playCount":3,"year":2025,"genres":[{"name":"Indie"},{"name":"House"}],"title":"Designer","artist":"Balu Brigada","album":"Portal","albumId":"al-portal","artistId":"ar-balu","track":1,"discNumber":1,"duration":190,"suffix":"flac","bitDepth":24,"samplingRate":44100,"size":25000000,"coverArt":"mf-s-1_66f1"}"#),
        "/rest/getAlbumList2" => {
            // A library of 130 albums, handed over the way Navidrome does: `size` of them from `offset`.
            let (size, offset): (usize, usize) = (call.param("size").unwrap().parse().unwrap(), call.param("offset").unwrap().parse().unwrap());
            let albums: Vec<String> = (offset..130.min(offset + size)).map(|n| format!(r#"{{"id":"al-{n}","name":"Album {n}","artist":"Artist {n}","artistId":"ar-{n}","year":{},"songCount":10,"duration":2400,"coverArt":"al-al-{n}_0"}}"#, 1990 + n % 30)).collect();
            if albums.is_empty() { Reply::ok(r#""albumList2":{}"#) } else { Reply::ok(&format!(r#""albumList2":{{"album":[{}]}}"#, albums.join(","))) }
        }
        "/rest/search3" => match call.param("query") {
            Some("balu") => Reply::ok(FOUND),
            // A library with exactly as many artists as a search shows, one album more than it shows, and
            // far more songs.
            Some("many") => Reply::ok(&format!(
                r#""searchResult3":{{"artist":[{}],"album":[{}],"song":[{}]}}"#,
                some(call, "artistCount", FOUND_ARTISTS, "artist", "name"),
                some(call, "albumCount", FOUND_ALBUMS + 1, "album", "name"),
                some(call, "songCount", 4000, "song", "title")
            )),
            // The other way round: more artists than a search shows, and exactly as many albums and songs.
            Some("crowd") => Reply::ok(&format!(
                r#""searchResult3":{{"artist":[{}],"album":[{}],"song":[{}]}}"#,
                some(call, "artistCount", FOUND_ARTISTS + 5, "artist", "name"),
                some(call, "albumCount", FOUND_ALBUMS, "album", "name"),
                some(call, "songCount", FOUND_SONGS, "song", "title")
            )),
            // Nothing found: Navidrome sends the result with no lists in it.
            _ => Reply::ok(r#""searchResult3":{}"#),
        },
        _ => Reply::refused(70, "not found"),
    })
}

#[test]
fn artists_come_filed_by_letter_and_one_with_no_id_is_left_out() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    let letters = server.artists().unwrap();
    let names: Vec<(&str, Vec<&str>)> = letters.iter().map(|letter| (letter.name.as_str(), letter.artists.iter().map(|artist| artist.name.as_str()).collect())).collect();
    assert_eq!(names, [("#", vec!["2814"]), ("B", vec!["Balu Brigada", "Björk"]), ("М", vec!["Молчат Дома"])], "a letter with nobody under it is left out");
    assert_eq!((letters[0].artists[0].album_count, letters[0].artists[0].cover_art.as_deref()), (Some(2), Some("ar-ar-2814_0")));
    assert_eq!((letters[1].artists[1].album_count, letters[1].artists[1].cover_art.as_deref()), (None, None));
    assert_eq!(navidrome.calls()[0].path, "/rest/getArtists");

    assert_eq!(
        browse::artists(&server).unwrap(),
        json!([
            {"letter": "#", "artists": [{"id": "ar-2814", "name": "2814", "albums": 2}]},
            {"letter": "B", "artists": [{"id": "ar-balu", "name": "Balu Brigada", "albums": 1}, {"id": "ar-bjork", "name": "Björk", "albums": null}]},
            {"letter": "М", "artists": [{"id": "ar-md", "name": "Молчат Дома", "albums": 3}]},
        ])
    );
}

#[test]
fn an_artist_comes_with_the_albums_in_navidromes_order() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    let (artist, albums) = server.artist("ar-balu").unwrap();
    assert_eq!((artist.id.as_str(), artist.name.as_str(), artist.album_count), ("ar-balu", "Balu Brigada", Some(2)));
    assert_eq!(albums.len(), 2, "an album with no id is left out");
    assert_eq!((albums[0].year, albums[0].song_count, albums[0].duration), (Some(2025), Some(12), Some(2467)));
    assert_eq!(albums[1].name, "An EP With An Old Name", "older answers call the name a title");
    assert_eq!((albums[1].year, albums[1].cover_art.as_deref()), (None, None), "a year of 0 is no year");
    let call = &navidrome.calls()[0];
    assert_eq!((call.path.as_str(), call.param("id")), ("/rest/getArtist", Some("ar-balu")));

    assert_eq!(
        browse::artist(&server, "ar-balu").unwrap(),
        json!({"id": "ar-balu", "name": "Balu Brigada", "loved": true, "albums": [
            {"id": "al-portal", "name": "Portal", "title": "Portal", "disambig": null, "artist": "Balu Brigada", "artist_id": "ar-balu", "year": 2025, "songs": 12, "seconds": 2467, "cover": "al-al-portal_66f1", "loved": false, "facts": {"plays": "0 plays", "songs": "12 songs"}},
            {"id": "al-ep", "name": "An EP With An Old Name", "title": "An EP With An Old Name", "disambig": null, "artist": "Balu Brigada", "artist_id": "ar-balu", "year": null, "songs": 4, "seconds": 0, "cover": null, "loved": false, "facts": {"plays": "0 plays", "songs": "4 songs"}},
        ], "groups": [{"kind": null, "label": "", "at": [0, 1], "newest": [0, 1], "oldest": [0, 1], "name": [1, 0]}], "newest": 0, "genre": null})
    );
}

/// An artist with four albums that were played, one that was not, and songs on them.
fn played_artist() -> FakeNavidrome {
    let album = |id: &str, kind: &str, year: u32, plays: u64, genre: &str| format!(r#"{{"id":"{id}","name":"{id}","artistId":"ar-1","year":{year},"playCount":{plays},"songCount":2,"releaseTypes":["{kind}"],"genres":[{{"name":"{genre}"}},{{"name":"Pop"}}]}}"#);
    FakeNavidrome::start(move |call| match (call.path.as_str(), call.param("id").unwrap_or_default()) {
        ("/rest/getArtist", "ar-1") => Reply::ok(&format!(r#""artist":{{"id":"ar-1","name":"Mira Vale","album":[{}]}}"#, [
            album("single", "Single", 2024, 9, "House"), album("old", "Album", 2001, 30, "Ambient"), album("new", "Album", 2024, 12, "Ambient"), album("never", "Album", 2025, 0, "House"), album("last", "EP", 2010, 1, "House"),
        ].join(","))),
        ("/rest/getArtist", "ar-2") => Reply::ok(r#""artist":{"id":"ar-2","name":"Nobody"}"#),
        ("/rest/getAlbum", id) => {
            let song = |id: &str, title: &str, by: &str, plays: u64| format!(r#"{{"id":"{id}","title":"{title}","artist":"x","artistId":"{by}","playCount":{plays}}}"#);
            let songs = match id {
                "single" => vec![song("s-1", "UNDERTOW", "ar-1", 9), song("s-2", "B-side", "ar-1", 0)],
                "old" => vec![song("s-3", "Undertow", "ar-1", 14), song("s-4", "Half Light", "ar-1", 10), song("s-5", "A guest's", "ar-9", 6)],
                "new" => vec![song("s-6", "Carousel", "ar-1", 12)],
                _ => vec![song("s-7", "Opening", "ar-1", 1)],
            };
            Reply::ok(&format!(r#""album":{{"id":"{id}","name":"{id}","song":[{}]}}"#, songs.join(",")))
        }
        _ => Reply::refused(70, "not found"),
    })
}

#[test]
fn an_artist_has_a_newest_release_and_a_genre() {
    let navidrome = played_artist();
    let server = sign_in(&navidrome);
    let artist = browse::artist(&server, "ar-1").unwrap();
    // The newest need not have been played.
    assert_eq!((&artist["albums"][artist["newest"].as_u64().unwrap() as usize]["id"], &artist["genre"]), (&json!("never"), &json!("House")));
    let nobody = browse::artist(&server, "ar-2").unwrap();
    assert_eq!((&nobody["newest"], &nobody["genre"]), (&Value::Null, &Value::Null));
}

#[test]
fn an_artists_most_played_songs_come_once_each_and_none_of_a_guest() {
    let navidrome = played_artist();
    let server = sign_in(&navidrome);
    let told = browse::most_played(&server, "ar-1").unwrap();
    assert_eq!(told["songs"].as_array().unwrap().iter().map(|one| one["song"]["id"].as_str().unwrap()).collect::<Vec<_>>(), ["s-3", "s-6", "s-4", "s-7"]);
    assert!(!navidrome.calls().iter().any(|call| call.param("id") == Some("never")), "an album nobody played is not asked for");
    assert_eq!(browse::most_played(&server, "ar-2").unwrap(), json!({"songs": []}));
}

// ---- An artist's albums by kind of release

#[test]
fn an_album_is_shown_under_the_kind_its_files_say_it_is() {
    let kind = |types: &[&str], compilation: bool| browse::kind(&types.iter().map(|kind| kind.to_string()).collect::<Vec<_>>(), compilation);
    assert_eq!((kind(&["album"], false), kind(&["ep"], false), kind(&["single"], false)), ("album", "ep", "single"));
    // What stands beside the main type wins, whichever comes first in the list.
    assert_eq!((kind(&["album", "live"], false), kind(&["live", "ep"], false)), ("live", "live"));
    assert_eq!((kind(&["album", "compilation"], false), kind(&["album", "soundtrack"], false), kind(&["album", "remix"], false)), ("compilation", "soundtrack", "remix"));
    assert_eq!((kind(&["album", "mixtape/street"], false), kind(&["mixtape"], false), kind(&["album", "dj-mix"], false), kind(&["ep", "demo"], false)), ("mixtape", "mixtape", "dj-mix", "demo"));
    assert_eq!(kind(&["album", "live", "mixtape/street"], false), "mixtape");
    assert_eq!(kind(&["album", "compilation", "live"], false), "live");
    // Navidrome's own mark counts only when the files say nothing else.
    assert_eq!((kind(&[], true), kind(&["album"], true), kind(&["broadcast"], true)), ("compilation", "album", "compilation"));
    assert_eq!((kind(&[], false), kind(&["audiobook"], false), kind(&["Album"], false)), ("other", "other", "other"));
}

#[test]
fn an_artists_albums_are_set_out_by_kind_in_a_fixed_order() {
    let navidrome = FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getArtist" => Reply::ok(
            r#""artist":{"id":"ar-1","name":"Someone","album":[
              {"id":"a-single","name":"A Single","releaseTypes":["single"]},
              {"id":"a-live","name":"Live at Home","releaseTypes":["album","live"]},
              {"id":"a-album","name":"First","releaseTypes":[" Album "],"year":2019},
              {"id":"a-none","name":"No Word"},
              {"id":"a-tape","name":"Tape","releaseTypes":["album","mixtape/street"]},
              {"id":"a-ep","name":"Four Songs","releaseTypes":["ep"]},
              {"id":"a-best","name":"Best Of","isCompilation":true},
              {"id":"a-second","name":"Second","releaseTypes":["album"],"isCompilation":false,"year":2023},
              {"id":"a-odd","name":"Odd","releaseTypes":["album", 7, ""]},
              {"id":"a-twin","name":"Twin","releaseTypes":["album"],"year":2019},
              {"id":"a-old","name":"Old","releaseTypes":["album"],"year":1999}]}"#,
        ),
        _ => Reply::refused(70, "not found"),
    });
    let told = browse::artist(&sign_in(&navidrome), "ar-1").unwrap();
    assert_eq!(told["albums"].as_array().unwrap().len(), 11, "the list itself is as Navidrome gave it");
    let groups: Vec<(&str, &str, &Value)> = told["groups"].as_array().unwrap().iter().map(|group| (group["kind"].as_str().unwrap(), group["label"].as_str().unwrap(), &group["at"])).collect();
    assert_eq!(
        groups,
        [
            ("album", "Albums", &json!([2, 7, 8, 9, 10])),
            ("ep", "EPs", &json!([5])),
            ("single", "Singles", &json!([0])),
            ("mixtape", "Mixtapes", &json!([4])),
            ("live", "Live", &json!([1])),
            ("compilation", "Compilations", &json!([6])),
            ("other", "Other releases", &json!([3])),
        ]
    );
    // By year, each kind by itself. Two of one year stay as they were, and one with no year is last
    // both ways.
    assert_eq!((&told["groups"][0]["newest"], &told["groups"][0]["oldest"]), (&json!([7, 2, 9, 10, 8]), &json!([10, 2, 9, 7, 8])));
    assert_eq!((&told["groups"][1]["newest"], &told["groups"][1]["oldest"]), (&json!([5]), &json!([5])));
    // By name: First, Odd, Old, Second, Twin.
    assert_eq!(told["groups"][0]["name"], json!([2, 8, 10, 7, 9]));
    // The album's own JSON has not changed.
    assert_eq!(told["albums"][1].as_object().unwrap().len(), 12);

    // Navidrome's mark alone is a word on the album. An empty type is none.
    let groups_of = |albums: &'static str| {
        let navidrome = FakeNavidrome::start(move |_| Reply::ok(&format!(r#""artist":{{"id":"ar-1","name":"Someone","album":[{albums}]}}"#)));
        browse::artist(&sign_in(&navidrome), "ar-1").unwrap()["groups"].clone()
    };
    assert_eq!(groups_of(r#"{"id":"a","name":"Best Of","isCompilation":true}"#), json!([{"kind": "compilation", "label": "Compilations", "at": [0], "newest": [0], "oldest": [0], "name": [0]}]));
    assert_eq!(groups_of(r#"{"id":"a","name":"a side","releaseTypes":["", " "]},{"id":"b","name":"B Side","releaseTypes":[],"year":2001}"#), json!([{"kind": null, "label": "", "at": [0, 1], "newest": [1, 0], "oldest": [1, 0], "name": [0, 1]}]));
    assert_eq!(groups_of(""), json!([]), "no albums, no groups");
}

#[test]
fn an_album_comes_with_its_songs_and_how_many_discs_they_are_on() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    let (album, songs) = server.album("al-portal").unwrap();
    assert_eq!((album.name.as_str(), album.artist_id.as_deref(), album.year), ("Portal", Some("ar-balu"), Some(2025)));
    assert_eq!(songs.iter().map(|song| song.id.as_str()).collect::<Vec<_>>(), ["s-1", "s-2", "s-3"], "a song with no id is left out");
    assert_eq!((songs[0].track, songs[0].disc, songs[0].album_id.as_deref(), songs[0].artist_id.as_deref()), (Some(1), Some(1), Some("al-portal"), Some("ar-balu")));
    assert_eq!((songs[2].track, songs[2].disc, songs[2].album_id.as_deref()), (Some(1), Some(2), None));
    let call = &navidrome.calls()[0];
    assert_eq!((call.path.as_str(), call.param("id")), ("/rest/getAlbum", Some("al-portal")));

    let page = browse::album(&server, "al-portal").unwrap();
    assert_eq!(page["discs"], 2);
    assert_eq!(
        page["tracks"],
        json!([
            {"id": "s-1", "title": "Designer", "artist": "Balu Brigada", "album": "Portal", "album_id": "al-portal", "artist_id": "ar-balu", "cover": "mf-s-1_66f1", "seconds": 190, "readout": "FLAC 24/44.1", "bytes": 25000000, "track": 1, "disc": 1, "loved": false, "bpm": 120, "genres": ["Indie", "House"], "facts": {"bitrate": "981 kbps", "genres": "Indie, House", "plays": "3 plays", "size": "25.0 MB", "tempo": "120 BPM", "year": "2025"}},
            // The one Navidrome says has a star.
            {"id": "s-2", "title": "Find a Way", "artist": "Balu Brigada feat. Someone", "album": "Portal", "album_id": "al-portal", "artist_id": "ar-balu", "cover": null, "seconds": 200, "readout": "FLAC 24/44.1", "bytes": null, "track": 2, "disc": 1, "loved": true, "bpm": null, "genres": ["Indie"], "facts": {"genres": "Indie", "plays": "0 plays"}},
            {"id": "s-3", "title": "A Bonus", "artist": "Balu Brigada", "album": null, "album_id": null, "artist_id": null, "cover": null, "seconds": 170, "readout": "MP3 44.1", "bytes": null, "track": 1, "disc": 2, "loved": false, "bpm": null, "genres": [], "facts": {"plays": "0 plays"}},
        ])
    );
    let mut rest = page.clone();
    rest.as_object_mut().unwrap().retain(|key, _| key != "tracks" && key != "discs");
    assert_eq!(rest, json!({"id": "al-portal", "name": "Portal", "title": "Portal", "disambig": null, "artist": "Balu Brigada", "artist_id": "ar-balu", "year": 2025, "songs": 3, "seconds": 560, "cover": "al-al-portal_66f1", "loved": false, "facts": {"plays": "0 plays", "songs": "3 songs"}}));
}

#[test]
fn an_album_with_no_disc_numbers_or_no_songs_counts_as_one_disc() {
    let navidrome = FakeNavidrome::start(|call| match call.param("id") {
        Some("plain") => Reply::ok(r#""album":{"id":"plain","name":"Plain","song":[{"id":"a","title":"A"},{"id":"b","title":"B","discNumber":0}]}"#),
        Some("same") => Reply::ok(r#""album":{"id":"same","name":"Same","song":[{"id":"a","title":"A","discNumber":3},{"id":"b","title":"B","discNumber":3}]}"#),
        _ => Reply::ok(r#""album":{"id":"empty","name":"Empty"}"#),
    });
    let server = sign_in(&navidrome);
    for (id, tracks) in [("plain", 2), ("same", 2), ("empty", 0)] {
        let page = browse::album(&server, id).unwrap();
        assert_eq!((page["discs"].as_u64(), page["tracks"].as_array().unwrap().len()), (Some(1), tracks), "{id}");
    }
}

#[test]
fn albums_come_a_page_at_a_time_until_the_list_runs_out() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    let first = browse::albums(&server, "newest", 0).unwrap();
    assert_eq!((first["albums"].as_array().unwrap().len(), &first["next"]), (PAGE, &json!(PAGE)));
    assert_eq!(first["albums"][0], json!({"id": "al-0", "name": "Album 0", "title": "Album 0", "disambig": null, "artist": "Artist 0", "artist_id": "ar-0", "year": 1990, "songs": 10, "seconds": 2400, "cover": "al-al-0_0", "loved": false, "facts": {"plays": "0 plays", "songs": "10 songs"}}));
    let second = browse::albums(&server, "newest", PAGE).unwrap();
    assert_eq!((second["albums"][0]["id"].as_str(), &second["next"]), (Some("al-60"), &json!(2 * PAGE)));
    let last = browse::albums(&server, "newest", 2 * PAGE).unwrap();
    assert_eq!((last["albums"].as_array().unwrap().len(), &last["next"]), (10, &Value::Null), "a short page is the end");
    let past = browse::albums(&server, "newest", 500).unwrap();
    assert_eq!(past, json!({"albums": [], "next": null}), "Navidrome leaves the list out when it is empty");

    // What Navidrome was asked.
    let asked: Vec<_> = navidrome.calls().iter().map(|call| (call.path.clone(), call.param("type").unwrap().to_string(), call.param("size").unwrap().to_string(), call.param("offset").unwrap().to_string())).collect();
    assert_eq!(asked[1], ("/rest/getAlbumList2".to_string(), "newest".to_string(), "60".to_string(), "60".to_string()));
    assert_eq!(asked.len(), 4);
}

#[test]
fn each_order_has_navidromes_word_for_it_and_any_other_is_refused_unasked() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    for (order, word) in [("newest", "newest"), ("name", "alphabeticalByName"), ("artist", "alphabeticalByArtist")] {
        browse::albums(&server, order, 0).unwrap();
        assert_eq!(navidrome.calls().pop().unwrap().param("type"), Some(word), "{order}");
    }
    let before = navidrome.calls().len();
    for wrong in ["", "random", "Newest", "newest&size=9999"] {
        assert_eq!(browse::albums(&server, wrong, 0).unwrap_err(), "That is not an order albums can be listed in.", "{wrong}");
    }
    assert_eq!(navidrome.calls().len(), before);
    // The client itself never asks for more than Navidrome hands over at once.
    server.albums(AlbumOrder::ByName, 100_000, 7).unwrap();
    let call = navidrome.calls().pop().unwrap();
    assert_eq!((call.param("size"), call.param("offset")), (Some("500"), Some("7")));
}

#[test]
fn one_song_is_told_the_same_way_as_a_song_on_an_album() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    assert_eq!(browse::song(&server, "s-1").unwrap(), browse::album(&server, "al-portal").unwrap()["tracks"][0]);
}

#[test]
fn a_failure_is_a_sentence_for_the_screen() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    assert_eq!(browse::artist(&server, "nobody").unwrap_err(), "Navidrome has nothing with that id.");
    assert_eq!(browse::album(&server, "nothing").unwrap_err(), "Navidrome has nothing with that id.");
    assert_eq!(browse::song(&server, "nothing").unwrap_err(), "Navidrome has nothing with that id.");

    // Once signed in, a refusal is most likely Navidrome's block after wrong tries. The words say so, and do
    // not name the audio test's settings.
    let refusing = FakeNavidrome::start(|_| Reply::refused(40, "Wrong username or password"));
    let server = sign_in(&refusing);
    let calls: [(&str, Result<Value, String>); 6] = [
        ("artists", browse::artists(&server)),
        ("artist", browse::artist(&server, "a")),
        ("albums", browse::albums(&server, "name", 0)),
        ("album", browse::album(&server, "a")),
        ("song", browse::song(&server, "a")),
        ("search", browse::search(&server, "a")),
    ];
    for (what, said) in calls {
        let said = said.unwrap_err();
        assert_eq!(said, "Navidrome refused the sign-in just now. After several wrong passwords, from this app or another, it turns every call away for up to 20 seconds. Try again in a moment.", "{what}");
        assert!(!said.contains("ND_") && !said.contains(PASSWORD), "{what}");
    }

    let broken = FakeNavidrome::start(|_| Reply::page(502, "text/html", b"Bad Gateway"));
    assert_eq!(browse::artists(&sign_in(&broken)).unwrap_err(), "Navidrome's address answered with HTTP 502.");
    assert_eq!(browse::search(&sign_in(&broken), "a").unwrap_err(), "Navidrome's address answered with HTTP 502.");
}

#[test]
fn an_answer_with_the_wrong_thing_in_it_is_said_and_not_shown_as_empty() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(r#""something":{"else":1}"#));
    let server = sign_in(&navidrome);
    assert_eq!(server.artists().unwrap_err(), SubsonicError::BadAnswer("no artists in it".into()));
    assert_eq!(server.artist("a").unwrap_err(), SubsonicError::BadAnswer("no artist in it".into()));
    assert_eq!(server.album("a").unwrap_err(), SubsonicError::BadAnswer("no album in it".into()));
    assert_eq!(browse::album(&server, "a").unwrap_err(), "Navidrome's answer wasn't what was expected: no album in it.");
    assert_eq!(server.search("a", 1, 1, 1).unwrap_err(), SubsonicError::BadAnswer("no search result in it".into()));
    assert_eq!(browse::search(&server, "a").unwrap_err(), "Navidrome's answer wasn't what was expected: no search result in it.");
    // An artist or an album that names no id can't be asked about again, so it is not handed on.
    let nameless = FakeNavidrome::start(|call| if call.path == "/rest/getArtist" { Reply::ok(r#""artist":{"name":"Nobody"}"#) } else { Reply::ok(r#""album":{"name":"Nothing"}"#) });
    let server = sign_in(&nameless);
    assert_eq!(server.artist("a").unwrap_err(), SubsonicError::BadAnswer("the artist has no id".into()));
    assert_eq!(server.album("a").unwrap_err(), SubsonicError::BadAnswer("the album has no id".into()));
    // Lists that are not lists are taken as empty, not as a reason to stop.
    let odd = FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getArtists" => Reply::ok(r#""artists":{"index":"none"}"#),
        "/rest/getAlbumList2" => Reply::ok(r#""albumList2":{"album":{"id":"one"}}"#),
        "/rest/search3" => Reply::ok(r#""searchResult3":{"artist":"none","album":{"id":"one"},"song":7}"#),
        _ => Reply::ok(r#""album":{"id":"a","name":"A","song":7}"#),
    });
    let server = sign_in(&odd);
    assert!(server.artists().unwrap().is_empty());
    assert!(server.albums(AlbumOrder::Newest, 10, 0).unwrap().is_empty());
    assert!(server.album("a").unwrap().1.is_empty());
    assert_eq!(server.search("a", 5, 5, 5).unwrap(), Found::default());
}

#[test]
fn a_search_finds_artists_albums_and_songs() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    let found = server.search("balu", 3, 4, 5).unwrap();
    assert_eq!((found.artists.len(), found.albums.len(), found.songs.len()), (1, 1, 1), "whatever has no id is left out");
    assert_eq!((found.artists[0].name.as_str(), found.albums[0].name.as_str(), found.songs[0].title.as_str()), ("Balu Brigada", "Portal", "Designer"));
    let call = navidrome.calls().pop().unwrap();
    assert_eq!(call.path, "/rest/search3");
    assert_eq!((call.param("query"), call.param("artistCount"), call.param("albumCount"), call.param("songCount")), (Some("balu"), Some("3"), Some("4"), Some("5")));
    // The client never asks for more than 500 of a kind.
    server.search("balu", 100_000, 501, 500).unwrap();
    let call = navidrome.calls().pop().unwrap();
    assert_eq!((call.param("artistCount"), call.param("albumCount"), call.param("songCount")), (Some("500"), Some("500"), Some("500")));

    assert_eq!(
        browse::search(&server, "balu").unwrap(),
        json!({
            "words": "balu",
            "artists": [{"id": "ar-balu", "name": "Balu Brigada", "albums": 2}],
            "albums": [{"id": "al-portal", "name": "Portal", "title": "Portal", "disambig": null, "artist": "Balu Brigada", "artist_id": "ar-balu", "year": 2025, "songs": 12, "seconds": 2467, "cover": "al-al-portal_66f1", "loved": false, "facts": {"plays": "0 plays", "songs": "12 songs"}}],
            "songs": [{"id": "s-1", "title": "Designer", "artist": "Balu Brigada", "album": "Portal", "album_id": "al-portal", "artist_id": "ar-balu", "cover": "mf-s-1_66f1", "seconds": 190, "readout": "FLAC 24/44.1", "bytes": 25000000, "track": 1, "disc": 1, "loved": false, "bpm": 120, "genres": ["Indie", "House"], "facts": {"bitrate": "981 kbps", "genres": "Indie, House", "plays": "3 plays", "size": "25.0 MB", "tempo": "120 BPM", "year": "2025"}}],
            "more": {"artists": false, "albums": false, "songs": false},
        })
    );
    // A song a search finds is told the same way as the same song on its album.
    assert_eq!(browse::search(&server, "balu").unwrap()["songs"][0], browse::album(&server, "al-portal").unwrap()["tracks"][0]);
}

#[test]
fn a_search_shows_so_many_of_each_kind_and_says_which_have_more() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    let found = browse::search(&server, "many").unwrap();
    let count = |kind: &str| found[kind].as_array().unwrap().len();
    assert_eq!((count("artists"), count("albums"), count("songs")), (FOUND_ARTISTS, FOUND_ALBUMS, FOUND_SONGS));
    assert_eq!(found["more"], json!({"artists": false, "albums": true, "songs": true}), "exactly as many as are shown is not more");
    // The ones shown are the first ones, in Navidrome's order.
    assert_eq!((found["albums"][0]["id"].as_str(), found["albums"][FOUND_ALBUMS - 1]["id"].as_str()), (Some("album-0"), Some(format!("album-{}", FOUND_ALBUMS - 1).as_str())));
    assert_eq!(found["songs"][FOUND_SONGS - 1]["title"].as_str(), Some(format!("song {}", FOUND_SONGS - 1).as_str()));
    // One more of each is asked for than is shown: that is how it is known there is more.
    let call = navidrome.calls().pop().unwrap();
    let one_more = |most: usize| (most + 1).to_string();
    assert_eq!(
        (call.param("artistCount"), call.param("albumCount"), call.param("songCount")),
        (Some(one_more(FOUND_ARTISTS).as_str()), Some(one_more(FOUND_ALBUMS).as_str()), Some(one_more(FOUND_SONGS).as_str()))
    );
    let crowd = browse::search(&server, "crowd").unwrap();
    let count = |kind: &str| crowd[kind].as_array().unwrap().len();
    assert_eq!((count("artists"), count("albums"), count("songs")), (FOUND_ARTISTS, FOUND_ALBUMS, FOUND_SONGS));
    assert_eq!(crowd["more"], json!({"artists": true, "albums": false, "songs": false}));
    assert_eq!(crowd["artists"][FOUND_ARTISTS - 1]["name"].as_str(), Some(format!("artist {}", FOUND_ARTISTS - 1).as_str()));
    // Nothing found is three empty lists, and not a failure.
    assert_eq!(browse::search(&server, "zzzz").unwrap(), json!({"words": "zzzz", "artists": [], "albums": [], "songs": [], "more": {"artists": false, "albums": false, "songs": false}}));
}

#[test]
fn the_words_of_a_search_are_tidied_and_reach_navidrome_whole() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    for (typed, sent) in [
        ("  balu ", "balu"),
        ("Balu \t  Brigada\n", "Balu Brigada"),
        ("AC/DC & #1 + 100% = \"yes\"?", "AC/DC & #1 + 100% = \"yes\"?"),
        ("Молчат  Дома", "Молчат Дома"),
        ("artistCount=9999&songCount=9999", "artistCount=9999&songCount=9999"),
    ] {
        let found = browse::search(&server, typed).unwrap();
        assert_eq!(found["words"].as_str(), Some(sent), "{typed:?}");
        let call = navidrome.calls().pop().unwrap();
        assert_eq!(call.param("query"), Some(sent), "{typed:?}");
        assert_eq!(call.param("songCount"), Some((FOUND_SONGS + 1).to_string().as_str()), "{typed:?}");
    }
}

#[test]
fn a_search_with_no_words_asks_navidrome_nothing() {
    // Navidrome takes no words to mean everything in the library.
    let navidrome = library();
    let server = sign_in(&navidrome);
    for nothing in ["", " ", "   \t\n "] {
        assert_eq!(browse::search(&server, nothing).unwrap(), json!({"words": "", "artists": [], "albums": [], "songs": [], "more": {"artists": false, "albums": false, "songs": false}}), "{nothing:?}");
    }
    assert!(navidrome.calls().is_empty());
}

#[test]
fn a_search_can_be_so_long_and_no_longer() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    // Counted in characters: these are two bytes each.
    let longest = "д".repeat(LONGEST_SEARCH);
    assert_eq!(browse::search(&server, &longest).unwrap()["words"].as_str(), Some(longest.as_str()));
    assert_eq!(navidrome.calls().pop().unwrap().param("query"), Some(longest.as_str()));
    // Spaces around it are not counted.
    assert!(browse::search(&server, &format!("   {longest}   ")).is_ok());
    let before = navidrome.calls().len();
    for too_long in [format!("{longest}д"), "a".repeat(LONGEST_SEARCH + 1), "a ".repeat(5000)] {
        assert_eq!(browse::search(&server, &too_long).unwrap_err(), "That is too long to search for. Use 100 characters or fewer.");
    }
    assert_eq!(navidrome.calls().len(), before, "Navidrome is not asked");
    // The client itself turns away what is too long for an address, in words that fit a search too.
    assert_eq!(server.search(&"a".repeat(600), 1, 1, 1).unwrap_err(), SubsonicError::Setup("that is far too long to send to Navidrome".into()));
    assert_eq!(navidrome.calls().len(), before);
}

/// Every artist in a big library is a long answer. It is taken whole.
#[test]
fn a_long_list_of_artists_is_taken_whole() {
    let artists: Vec<String> = (0..40_000).map(|n| format!(r#"{{"id":"ar-{n}","name":"An Artist With A Fairly Long Name Number {n}","albumCount":3,"coverArt":"ar-ar-{n}_0","musicBrainzId":"00000000-0000-0000-0000-000000000000","artistImageUrl":"https://music.example.net/share/img/a-long-address-{n}"}}"#)).collect();
    let body = format!(r#""artists":{{"index":[{{"name":"A","artist":[{}]}}]}}"#, artists.join(","));
    assert!(body.len() > 8 * 1024 * 1024, "{}", body.len());
    let navidrome = FakeNavidrome::start(move |_| Reply::ok(&body));
    let letters = sign_in(&navidrome).artists().unwrap();
    assert_eq!(letters[0].artists.len(), 40_000);
}

#[test]
fn an_answer_a_page_has_already_is_not_handed_over_again() {
    let navidrome = library();
    let server = sign_in(&navidrome);
    let asks: [(&str, Box<dyn Fn() -> Result<Value, String>>); 6] = [
        ("artists", Box::new(|| browse::artists(&server))),
        ("artist", Box::new(|| browse::artist(&server, "ar-balu"))),
        ("album", Box::new(|| browse::album(&server, "al-portal"))),
        ("albums", Box::new(|| browse::albums(&server, "name", 0))),
        ("search", Box::new(|| browse::search(&server, "balu"))),
        ("a search that finds nothing", Box::new(|| browse::search(&server, "zzzz"))),
    ];
    let mut marks = Vec::new();
    for (what, ask) in &asks {
        // A page with nothing on show gets the whole answer, and a mark with it.
        let first = browse::unless_had(ask(), None).unwrap();
        assert_eq!(first["page"], ask().unwrap(), "{what}");
        assert_eq!(first.as_object().unwrap().len(), 2, "{what}: a mark and the answer, nothing more");
        let mark = first["mark"].as_str().unwrap().to_string();
        assert!(mark.len() == 32 && mark.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)), "{what}: {mark}");
        // A page that has the answer with that mark is told so, and is not handed it again.
        let before = navidrome.calls().len();
        assert_eq!(browse::unless_had(ask(), Some(&mark)).unwrap(), json!({"same": true}), "{what}");
        assert_eq!(navidrome.calls().len() - before, 1, "{what}: Navidrome is asked each time");
        // Any other mark gets the whole answer again, with the mark it has now.
        for other in ["", " ", "same", "true", &mark[1..], &mark.to_uppercase().replace(|c: char| c.is_ascii_digit(), "A"), &format!("{mark} ")] {
            assert_eq!(browse::unless_had(ask(), Some(other)).unwrap(), first, "{what}: {other:?}");
        }
        marks.push(mark);
    }
    // Each answer has a mark of its own.
    let mut apart = marks.clone();
    apart.sort();
    apart.dedup();
    assert_eq!(apart.len(), marks.len(), "{marks:?}");

    // A failure is handed on as it is, whatever the page has.
    for have in [None, Some(marks[0].as_str())] {
        assert_eq!(browse::unless_had(browse::album(&server, "nothing"), have).unwrap_err(), "Navidrome has nothing with that id.");
        assert_eq!(browse::unless_had(Err("It failed.".to_string()), have).unwrap_err(), "It failed.");
    }
}

/// A library of albums that a test can change: how many there are, what the first one is called, and one
/// place in the list that Navidrome fails to hand over.
struct Shelf {
    count: AtomicUsize,
    renamed: AtomicBool,
    broken_at: AtomicUsize,
}

fn shelf(count: usize) -> (FakeNavidrome, Arc<Shelf>) {
    let shelf = Arc::new(Shelf { count: AtomicUsize::new(count), renamed: AtomicBool::new(false), broken_at: AtomicUsize::new(usize::MAX) });
    let held = shelf.clone();
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getAlbumList2" => {
            let (size, offset): (usize, usize) = (call.param("size").unwrap().parse().unwrap(), call.param("offset").unwrap().parse().unwrap());
            if offset == held.broken_at.load(Ordering::SeqCst) {
                return Reply::page(502, "text/plain", b"down");
            }
            let count = held.count.load(Ordering::SeqCst);
            let albums: Vec<String> = (offset..count.min(offset + size))
                .map(|n| {
                    let name = if n == 0 && held.renamed.load(Ordering::SeqCst) { "Album 0 (Deluxe)".to_string() } else { format!("Album {n}") };
                    format!(r#"{{"id":"al-{n}","name":"{name}","artist":"Artist {n}","songCount":10}}"#)
                })
                .collect();
            if albums.is_empty() { Reply::ok(r#""albumList2":{}"#) } else { Reply::ok(&format!(r#""albumList2":{{"album":[{}]}}"#, albums.join(","))) }
        }
        _ => Reply::refused(70, "not found"),
    });
    (navidrome, shelf)
}

/// The marks of the first `pages` pages of albums, as a page gets them one press of More after another.
fn marks_of(server: &Server, order: &str, pages: usize) -> Vec<String> {
    (0..pages).map(|at| browse::unless_had(browse::albums(server, order, at * PAGE), None).unwrap()["mark"].as_str().unwrap().to_string()).collect()
}

/// Where in the list Navidrome was asked to start, for each call since `before`.
fn offsets_since(navidrome: &FakeNavidrome, before: usize) -> Vec<String> {
    navidrome.calls()[before..].iter().map(|call| call.param("offset").unwrap().to_string()).collect()
}

#[test]
fn albums_on_show_are_left_alone_until_one_of_their_pages_has_changed() {
    let (navidrome, shelf) = shelf(130);
    let server = sign_in(&navidrome);
    let first = browse::unless_had(browse::albums(&server, "newest", 0), None).unwrap();
    let three = marks_of(&server, "newest", 3);
    assert_eq!(three[0], first["mark"].as_str().unwrap());

    // Nothing has changed: every page on show is asked for again, in order, and the page is told so.
    let before = navidrome.calls().len();
    assert_eq!(browse::albums_again(&server, "newest", &three).unwrap(), json!({"same": true}));
    assert_eq!(offsets_since(&navidrome, before), ["0", "60", "120"]);
    for call in &navidrome.calls()[before..] {
        assert_eq!((call.param("type"), call.param("size")), (Some("newest"), Some("60")));
    }
    // With one page on show, one call.
    let before = navidrome.calls().len();
    assert_eq!(browse::albums_again(&server, "newest", &three[..1]).unwrap(), json!({"same": true}));
    assert_eq!(offsets_since(&navidrome, before), ["0"]);

    // An album more, at the end. It is on the third page: with three pages on show the list starts again
    // from its first page, which is not asked for twice. With two on show, nothing on show has changed.
    shelf.count.store(131, Ordering::SeqCst);
    let before = navidrome.calls().len();
    assert_eq!(browse::albums_again(&server, "newest", &three).unwrap(), first);
    assert_eq!(offsets_since(&navidrome, before), ["0", "60", "120"]);
    let before = navidrome.calls().len();
    assert_eq!(browse::albums_again(&server, "newest", &three[..2]).unwrap(), json!({"same": true}));
    assert_eq!(offsets_since(&navidrome, before), ["0", "60"]);
    // And back to 130: the same as it was.
    shelf.count.store(130, Ordering::SeqCst);
    assert_eq!(browse::albums_again(&server, "newest", &three).unwrap(), json!({"same": true}));

    // The last page on show was the end of the list, and now it is a full one with more after it.
    shelf.count.store(120, Ordering::SeqCst);
    let two = marks_of(&server, "newest", 2);
    assert_eq!(two, three[..2]);
    assert_eq!(browse::albums_again(&server, "newest", &two).unwrap(), json!({"same": true}));
    assert_eq!(browse::albums_again(&server, "newest", &three).unwrap(), first, "the third page is empty now");
    shelf.count.store(130, Ordering::SeqCst);

    // The first album has another name: the checking stops at the first page, and the answer is the new one.
    shelf.renamed.store(true, Ordering::SeqCst);
    let before = navidrome.calls().len();
    let renamed = browse::albums_again(&server, "newest", &three).unwrap();
    assert_eq!(offsets_since(&navidrome, before), ["0"]);
    assert_eq!(renamed["page"]["albums"][0]["name"].as_str(), Some("Album 0 (Deluxe)"));
    assert_eq!(renamed, browse::unless_had(browse::albums(&server, "newest", 0), None).unwrap());
    assert_ne!(renamed["mark"], first["mark"]);
    shelf.renamed.store(false, Ordering::SeqCst);

    // A mark in the middle that is not the page's: the checking stops there.
    let before = navidrome.calls().len();
    assert_eq!(browse::albums_again(&server, "newest", &[three[0].clone(), three[2].clone(), three[2].clone()]).unwrap(), first);
    assert_eq!(offsets_since(&navidrome, before), ["0", "60"]);
    // The marks in another order of albums are checked against that order.
    let before = navidrome.calls().len();
    assert_eq!(browse::albums_again(&server, "name", &three).unwrap(), json!({"same": true}), "the pretend Navidrome lists every order alike");
    assert_eq!(navidrome.calls()[before].param("type"), Some("alphabeticalByName"));

    // A page with nothing on show gets the first page, in one call.
    let before = navidrome.calls().len();
    assert_eq!(browse::albums_again(&server, "newest", &[]).unwrap(), first);
    assert_eq!(offsets_since(&navidrome, before), ["0"]);

    // An order that is not one is refused unasked. A failure part way is said, and nothing is handed over.
    let before = navidrome.calls().len();
    for have in [&three[..], &[]] {
        assert_eq!(browse::albums_again(&server, "random", have).unwrap_err(), "That is not an order albums can be listed in.");
    }
    assert_eq!(navidrome.calls().len(), before);
    shelf.broken_at.store(60, Ordering::SeqCst);
    assert_eq!(browse::albums_again(&server, "newest", &three).unwrap_err(), "Navidrome's address answered with HTTP 502.");
    assert_eq!(browse::albums_again(&server, "newest", &three[..1]).unwrap(), json!({"same": true}), "the page that fails is not on show");
    shelf.broken_at.store(0, Ordering::SeqCst);
    assert_eq!(browse::albums_again(&server, "newest", &[]).unwrap_err(), "Navidrome's address answered with HTTP 502.");
}

#[test]
fn a_whole_list_comes_back_as_long_as_it_was() {
    let (navidrome, shelf) = shelf(130);
    let server = sign_in(&navidrome);
    let again = |have: &[String]| browse::check_parts(have, |from| browse::albums(&server, "name", from));
    let three = marks_of(&server, "name", 3);
    let before = navidrome.calls().len();
    assert_eq!(again(&three).unwrap(), json!({"same": true}));
    assert_eq!(offsets_since(&navidrome, before), ["0", "60", "120"]);

    // Another name in the first part: that one is handed over, and the others are as they were.
    shelf.renamed.store(true, Ordering::SeqCst);
    let told = again(&three).unwrap();
    assert_eq!(told["parts"][0]["page"]["albums"][0]["name"].as_str(), Some("Album 0 (Deluxe)"));
    assert_eq!((&told["parts"][1], &told["parts"][2], told["parts"].as_array().unwrap().len()), (&json!({"same": true}), &json!({"same": true}), 3));
    shelf.renamed.store(false, Ordering::SeqCst);

    // A page that wants all of it drawn again has marks that are none, as many as it has parts.
    let told = again(&[String::new(), String::new()]).unwrap();
    assert_eq!(told["parts"].as_array().unwrap().iter().map(|part| part["mark"].as_str().unwrap().to_string()).collect::<Vec<_>>(), three[..2]);
    assert_eq!(told["parts"][1]["page"]["next"], 120);

    // The list has become longer in its last part, or shorter by one.
    shelf.count.store(131, Ordering::SeqCst);
    assert_eq!(again(&three).unwrap()["parts"][2]["page"]["albums"].as_array().unwrap().len(), 11);
    shelf.count.store(100, Ordering::SeqCst);
    let told = again(&three).unwrap();
    assert_eq!((told["parts"].as_array().unwrap().len(), &told["parts"][1]["page"]["next"]), (2, &Value::Null));
    // More parts than `albums_again` checks are no reason to start anew.
    shelf.count.store(PAGE * (MOST_CHECKED + 2), Ordering::SeqCst);
    assert_eq!(again(&marks_of(&server, "name", MOST_CHECKED + 1)).unwrap(), json!({"same": true}));
    shelf.broken_at.store(60, Ordering::SeqCst);
    assert_eq!(again(&three).unwrap_err(), "Navidrome's address answered with HTTP 502.");
}

#[test]
fn only_so_many_pages_of_albums_are_checked() {
    let (navidrome, _shelf) = shelf(PAGE * (MOST_CHECKED + 2));
    let server = sign_in(&navidrome);
    let first = browse::unless_had(browse::albums(&server, "name", 0), None).unwrap();
    let marks = marks_of(&server, "name", MOST_CHECKED + 1);

    // As many pages as are checked at the most: every one is asked for.
    let before = navidrome.calls().len();
    assert_eq!(browse::albums_again(&server, "name", &marks[..MOST_CHECKED]).unwrap(), json!({"same": true}));
    assert_eq!(navidrome.calls().len() - before, MOST_CHECKED);
    assert_eq!(navidrome.calls().pop().unwrap().param("offset"), Some(((MOST_CHECKED - 1) * PAGE).to_string().as_str()));

    // One page more: none is checked, and the list starts again from its first page.
    let before = navidrome.calls().len();
    assert_eq!(browse::albums_again(&server, "name", &marks).unwrap(), first);
    assert_eq!(offsets_since(&navidrome, before), ["0"]);
}

// ---- What a list can show beside a name

#[test]
fn an_album_says_what_a_list_can_show_of_it() {
    let navidrome = FakeNavidrome::start(|_| {
        Reply::ok(r#""album":{"id":"a","name":"A","year":2024,"playCount":1,"songCount":1,"starred":"2026-01-01T00:00:00Z","genres":[{"name":"House"},{"name":""},{"name":"Pop"}]}"#)
    });
    let told = browse::album(&sign_in(&navidrome), "a").unwrap();
    assert_eq!((&told["loved"], &told["facts"]), (&json!(true), &json!({"genres": "House, Pop", "plays": "1 play", "songs": "1 song"})));
}

#[test]
fn what_tells_albums_of_one_name_apart_is_told_apart_from_the_title() {
    let navidrome = FakeNavidrome::start(|call| {
        let (name, version) = [
            ("Weezer (Blue Album)", "Blue Album"), ("Weezer", ""), ("Weezer", "Blue Album"), ("Live (Live)", "Live"), ("Weezer (Blue Album)", "Album)"),
            // The English name of one in another script, and a remark in its own.
            ("夜のしじま (Silence of the Night)", "Silence of the Night"), ("夜のしじま (初回盤)", "初回盤"),
        ][call.param("id").unwrap().parse::<usize>().unwrap()];
        Reply::ok(&format!("\"album\":{}", json!({"id": "a", "name": name, "version": version})))
    });
    let server = sign_in(&navidrome);
    let told: Vec<Value> = (0..7).map(|n| browse::album(&server, &n.to_string()).unwrap()).map(|album| json!([album["name"], album["title"], album["disambig"]])).collect();
    assert_eq!(json!(told), json!([
        ["Weezer (Blue Album)", "Weezer", "Blue Album"], ["Weezer", "Weezer", null], ["Weezer", "Weezer", "Blue Album"], ["Live (Live)", "Live", "Live"], ["Weezer (Blue Album)", "Weezer (Blue Album)", "Album)"],
        ["夜のしじま (Silence of the Night)", "夜のしじま (Silence of the Night)", null], ["夜のしじま (初回盤)", "夜のしじま", "初回盤"],
    ]));
}

/// What was kept of the old picture is not shown again: each cover of the album has another address, also those with no mark of their own.
#[test]
fn an_album_with_another_picture_has_another_cover_everywhere() {
    let picture = Arc::new(AtomicUsize::new(1));
    let now = picture.clone();
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getAlbum" => Reply::ok(&format!(r#""album":{{"id":"a","name":"A","coverArt":"al-a_{}","song":[{{"id":"s-1","coverArt":"dc-a:1"}}]}}"#, now.load(Ordering::SeqCst))),
        _ => Reply::ok(r#""song":{"id":"s-1","coverArt":"dc-a:1"}"#),
    });
    let server = sign_in(&navidrome);
    let covers = || {
        let album = browse::album(&server, "a").unwrap();
        [album["cover"].clone(), album["tracks"][0]["cover"].clone(), browse::song(&server, "s-1").unwrap()["cover"].clone()]
    };
    assert_eq!(covers(), ["al-a_1", "dc-a:1", "dc-a:1"]);
    picture.store(2, Ordering::SeqCst);
    assert_eq!(covers(), ["al-a_2", "dc-a:1_2", "dc-a:1_2"]);
}

// ---- Every song, from Navidrome's own API

/// Navidrome's own API with a library of `count` songs. A token works until `spent` of them have been given.
fn all_songs(count: usize, spent: Arc<AtomicUsize>) -> FakeNavidrome {
    let given = AtomicUsize::new(0);
    FakeNavidrome::start(move |call| match call.path.as_str() {
        "/auth/login" => {
            let who: Value = serde_json::from_slice(&call.body).unwrap();
            if who != json!({"username": USER, "password": PASSWORD}) {
                return Reply::page(401, "application/json", br#"{"error":"Invalid username or password"}"#);
            }
            Reply::json(&format!(r#"{{"id":"u","token":"token-{}"}}"#, given.fetch_add(1, Ordering::SeqCst)))
        }
        "/api/song" => {
            let token = call.header("x-nd-authorization").and_then(|held| held.strip_prefix("Bearer token-")).and_then(|number| number.parse::<usize>().ok());
            if token.is_none_or(|token| token < spent.load(Ordering::SeqCst)) {
                return Reply::page(401, "application/json", br#"{"error":"Not authenticated"}"#);
            }
            let (start, end): (usize, usize) = (call.param("_start").unwrap().parse().unwrap(), call.param("_end").unwrap().parse().unwrap());
            let songs: Vec<String> = (start..count.min(end)).map(|n| format!(r#"{{"id":"s-{n}","title":"Song {n}","artist":"Someone","artistId":"ar-1","album":"An Album","albumId":"al-1","trackNumber":{n},"discNumber":1,"duration":201.73,"suffix":"flac","bitDepth":24,"sampleRate":48000,"channels":2,"bitRate":1500,"size":812500,"bpm":0,"playCount":2,"year":2020,"starred":true,"genres":[{{"id":"g","name":"House"}}],"missing":{}}}"#, n == 3)).collect();
            Reply::json(&format!("[{}]", songs.join(",")))
        }
        _ => Reply::page(404, "text/plain", b"404 page not found"),
    })
}

#[test]
fn every_song_comes_a_page_at_a_time_with_one_sign_in() {
    let navidrome = all_songs(130, Arc::new(AtomicUsize::new(0)));
    let server = sign_in(&navidrome);
    let first = browse::songs(&server, "title", 0).unwrap();
    // One whose file is gone is left out, and the next page starts after it all the same.
    assert_eq!((first["songs"].as_array().unwrap().len(), &first["next"]), (99, &json!(100)));
    assert_eq!(
        first["songs"][1],
        json!({"id": "s-1", "title": "Song 1", "artist": "Someone", "album": "An Album", "album_id": "al-1", "artist_id": "ar-1", "cover": "al-al-1", "seconds": 201, "readout": "FLAC 24/48", "bytes": 812500, "track": 1, "disc": 1, "loved": true, "bpm": null, "genres": ["House"],
               "facts": {"genres": "House", "bitrate": "1500 kbps", "plays": "2 plays", "size": "813 KB", "year": "2020"}})
    );
    let last = browse::songs(&server, "plays", 100).unwrap();
    assert_eq!((last["songs"].as_array().unwrap().len(), &last["next"]), (30, &Value::Null));
    let calls = navidrome.calls();
    assert_eq!(calls.iter().map(|call| call.path.as_str()).collect::<Vec<_>>(), ["/auth/login", "/api/song", "/api/song"]);
    assert_eq!((calls[1].param("_sort"), calls[1].param("_order"), calls[1].param("missing")), (Some("title"), Some("ASC"), Some("false")));
    assert_eq!((calls[2].param("_sort"), calls[2].param("_order"), calls[2].param("_start"), calls[2].param("_end")), (Some("play_count"), Some("DESC"), Some("100"), Some("200")));
    // The password goes in what is sent, never in an address.
    assert!(calls.iter().all(|call| !call.request_line.contains(PASSWORD)));
    assert_eq!(browse::songs(&server, "random", 0).unwrap_err(), "That is not an order songs can be listed in.");
}

#[test]
fn all_songs_that_follow_come_in_a_few_calls() {
    let navidrome = all_songs(2_345, Arc::new(AtomicUsize::new(0)));
    let server = sign_in(&navidrome);
    let rest = browse::songs_after(&server, "artist", 200).unwrap();
    assert_eq!((rest.len(), rest[0]["id"].as_str(), rest[2_144]["id"].as_str()), (2_145, Some("s-200"), Some("s-2344")));
    assert_eq!(navidrome.calls().iter().filter(|call| call.path == "/api/song").map(|call| (call.param("_sort").unwrap(), call.param("_start").unwrap(), call.param("_end").unwrap())).collect::<Vec<_>>(), [("artist", "200", "1200"), ("artist", "1200", "2200"), ("artist", "2200", "3200")]);
    assert_eq!(browse::songs_after(&server, "random", 0).unwrap_err(), "That is not an order songs can be listed in.");
}

#[test]
fn a_token_that_ran_out_is_replaced_once_and_a_wrong_password_is_said() {
    let spent = Arc::new(AtomicUsize::new(0));
    let navidrome = all_songs(5, spent.clone());
    let server = sign_in(&navidrome);
    browse::songs(&server, "title", 0).unwrap();
    spent.store(1, Ordering::SeqCst);
    assert_eq!(browse::songs(&server, "title", 0).unwrap()["songs"].as_array().unwrap().len(), 4);
    let paths = |from: usize| navidrome.calls()[from..].iter().map(|call| call.path.clone()).collect::<Vec<_>>();
    assert_eq!(paths(2), ["/api/song", "/auth/login", "/api/song"]);
    // No token works any more: one new sign-in, and then it is said.
    spent.store(usize::MAX, Ordering::SeqCst);
    assert!(browse::songs(&server, "title", 0).unwrap_err().starts_with("Navidrome refused the sign-in just now."));
    assert_eq!(paths(5), ["/api/song", "/auth/login", "/api/song"]);

    let wrong = Server::new(&navidrome.base, USER, "zebra-9").unwrap();
    let said = browse::songs(&wrong, "title", 0).unwrap_err();
    assert!(said.starts_with("Navidrome refused the sign-in just now.") && !said.contains("zebra-9"), "{said}");
}

// ---- The keys, from Atlas

#[test]
fn atlas_gives_the_key_of_each_song_and_is_sent_no_sign_in() {
    let atlas = FakeNavidrome::start(|call| match (call.path.as_str(), call.param("by")) {
        ("/atlas/api/songkeys", Some("nd")) => Reply::json(r#"{"v":1,"by":"nd","songs":{"s-1":{"tag":"C#","use":"F#m","t":"x"},"s-2":{"use":"C"},"s-3":{"use":"nonsense"},"s-4":{}}}"#),
        _ => Reply::page(404, "text/plain", b""),
    });
    let keys = audio_probe::atlas::keys(&sign_in(&atlas)).unwrap();
    assert_eq!(keys.into_iter().collect::<Vec<_>>(), [("s-1".to_string(), "F#m 11A".to_string()), ("s-2".to_string(), "C 8B".to_string())]);
    let call = &atlas.calls()[0];
    assert_eq!(call.raw_query, "by=nd");
    assert!(!format!("{call:?}").contains(USER) && !format!("{call:?}").contains(PASSWORD));

    let gone = FakeNavidrome::start(|_| Reply::page(502, "text/html", b"Bad Gateway"));
    assert_eq!(audio_probe::atlas::keys(&sign_in(&gone)).unwrap_err(), "Atlas answered with HTTP 502.");
    let odd = FakeNavidrome::start(|_| Reply::json("[]"));
    assert_eq!(audio_probe::atlas::keys(&sign_in(&odd)).unwrap_err(), "Atlas answered, but with no song keys.");
    assert_eq!(audio_probe::atlas::keys(&Server::new("http://127.0.0.1:9", USER, PASSWORD).unwrap()).unwrap_err(), "Atlas can't be reached: connection refused.");
}
