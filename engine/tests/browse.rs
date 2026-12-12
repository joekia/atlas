//! What the app's pages are told about the library, against a pretend Navidrome on this machine.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use audio_probe::browse::{self, PAGE};
use audio_probe::subsonic::{AlbumOrder, Server, SubsonicError};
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

const ARTIST: &str = r#""artist":{"id":"ar-balu","name":"Balu Brigada","albumCount":2,"coverArt":"ar-ar-balu_0","album":[
  {"id":"al-portal","name":"Portal","artist":"Balu Brigada","artistId":"ar-balu","coverArt":"al-al-portal_66f1","songCount":12,"duration":2467,"year":2025,"created":"2025-09-01T10:00:00Z","genre":"Indie"},
  {"id":"al-ep","title":"An EP With An Old Name","artist":"Balu Brigada","artistId":"ar-balu","songCount":4,"duration":0,"year":0},
  {"name":"An album with no id"}]}"#;

const ALBUM: &str = r#""album":{"id":"al-portal","name":"Portal","artist":"Balu Brigada","artistId":"ar-balu","coverArt":"al-al-portal_66f1","songCount":3,"duration":560,"year":2025,"song":[
  {"id":"s-1","title":"Designer","artist":"Balu Brigada","album":"Portal","albumId":"al-portal","artistId":"ar-balu","track":1,"discNumber":1,"duration":190,"suffix":"flac","bitDepth":24,"samplingRate":44100,"channelCount":2,"size":25000000,"coverArt":"mf-s-1_66f1"},
  {"id":"s-2","title":"Find a Way","artist":"Balu Brigada feat. Someone","album":"Portal","albumId":"al-portal","artistId":"ar-balu","track":2,"discNumber":1,"duration":200,"suffix":"flac","bitDepth":24,"samplingRate":44100},
  {"title":"A song with no id"},
  {"id":"s-3","title":"A Bonus","artist":"Balu Brigada","track":1,"discNumber":2,"duration":170,"suffix":"mp3","bitDepth":0,"samplingRate":44100}]}"#;

fn sign_in(navidrome: &FakeNavidrome) -> Server {
    Server::new(&navidrome.base, USER, PASSWORD).unwrap()
}

fn library() -> FakeNavidrome {
    FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getArtists" => Reply::ok(ARTISTS),
        "/rest/getArtist" if call.param("id") == Some("ar-balu") => Reply::ok(ARTIST),
        "/rest/getAlbum" if call.param("id") == Some("al-portal") => Reply::ok(ALBUM),
        "/rest/getSong" if call.param("id") == Some("s-1") => Reply::ok(r#""song":{"id":"s-1","title":"Designer","artist":"Balu Brigada","album":"Portal","albumId":"al-portal","artistId":"ar-balu","track":1,"discNumber":1,"duration":190,"suffix":"flac","bitDepth":24,"samplingRate":44100,"coverArt":"mf-s-1_66f1"}"#),
        "/rest/getAlbumList2" => {
            // A library of 130 albums, handed over the way Navidrome does: `size` of them from `offset`.
            let (size, offset): (usize, usize) = (call.param("size").unwrap().parse().unwrap(), call.param("offset").unwrap().parse().unwrap());
            let albums: Vec<String> = (offset..130.min(offset + size)).map(|n| format!(r#"{{"id":"al-{n}","name":"Album {n}","artist":"Artist {n}","artistId":"ar-{n}","year":{},"songCount":10,"duration":2400,"coverArt":"al-al-{n}_0"}}"#, 1990 + n % 30)).collect();
            if albums.is_empty() { Reply::ok(r#""albumList2":{}"#) } else { Reply::ok(&format!(r#""albumList2":{{"album":[{}]}}"#, albums.join(","))) }
        }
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
        json!({"id": "ar-balu", "name": "Balu Brigada", "albums": [
            {"id": "al-portal", "name": "Portal", "artist": "Balu Brigada", "artist_id": "ar-balu", "year": 2025, "songs": 12, "seconds": 2467, "cover": "al-al-portal_66f1"},
            {"id": "al-ep", "name": "An EP With An Old Name", "artist": "Balu Brigada", "artist_id": "ar-balu", "year": null, "songs": 4, "seconds": 0, "cover": null},
        ]})
    );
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
            {"id": "s-1", "title": "Designer", "artist": "Balu Brigada", "album": "Portal", "album_id": "al-portal", "artist_id": "ar-balu", "cover": "mf-s-1_66f1", "seconds": 190, "readout": "FLAC 24/44.1", "track": 1, "disc": 1},
            {"id": "s-2", "title": "Find a Way", "artist": "Balu Brigada feat. Someone", "album": "Portal", "album_id": "al-portal", "artist_id": "ar-balu", "cover": null, "seconds": 200, "readout": "FLAC 24/44.1", "track": 2, "disc": 1},
            {"id": "s-3", "title": "A Bonus", "artist": "Balu Brigada", "album": null, "album_id": null, "artist_id": null, "cover": null, "seconds": 170, "readout": "MP3 44.1", "track": 1, "disc": 2},
        ])
    );
    let mut rest = page.clone();
    rest.as_object_mut().unwrap().retain(|key, _| key != "tracks" && key != "discs");
    assert_eq!(rest, json!({"id": "al-portal", "name": "Portal", "artist": "Balu Brigada", "artist_id": "ar-balu", "year": 2025, "songs": 3, "seconds": 560, "cover": "al-al-portal_66f1"}));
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
    assert_eq!(first["albums"][0], json!({"id": "al-0", "name": "Album 0", "artist": "Artist 0", "artist_id": "ar-0", "year": 1990, "songs": 10, "seconds": 2400, "cover": "al-al-0_0"}));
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
    let calls: [(&str, Result<Value, String>); 5] = [
        ("artists", browse::artists(&server)),
        ("artist", browse::artist(&server, "a")),
        ("albums", browse::albums(&server, "name", 0)),
        ("album", browse::album(&server, "a")),
        ("song", browse::song(&server, "a")),
    ];
    for (what, said) in calls {
        let said = said.unwrap_err();
        assert_eq!(said, "Navidrome refused the sign-in just now. After several wrong passwords, from this app or another, it turns every call away for up to 20 seconds. Try again in a moment.", "{what}");
        assert!(!said.contains("ND_") && !said.contains(PASSWORD), "{what}");
    }

    let broken = FakeNavidrome::start(|_| Reply::page(502, "text/html", b"Bad Gateway"));
    assert_eq!(browse::artists(&sign_in(&broken)).unwrap_err(), "Navidrome's address answered with HTTP 502.");
}

#[test]
fn an_answer_with_the_wrong_thing_in_it_is_said_and_not_shown_as_empty() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(r#""something":{"else":1}"#));
    let server = sign_in(&navidrome);
    assert_eq!(server.artists().unwrap_err(), SubsonicError::BadAnswer("no artists in it".into()));
    assert_eq!(server.artist("a").unwrap_err(), SubsonicError::BadAnswer("no artist in it".into()));
    assert_eq!(server.album("a").unwrap_err(), SubsonicError::BadAnswer("no album in it".into()));
    assert_eq!(browse::album(&server, "a").unwrap_err(), "Navidrome's answer wasn't what was expected: no album in it.");
    // An artist or an album that names no id can't be asked about again, so it is not handed on.
    let nameless = FakeNavidrome::start(|call| if call.path == "/rest/getArtist" { Reply::ok(r#""artist":{"name":"Nobody"}"#) } else { Reply::ok(r#""album":{"name":"Nothing"}"#) });
    let server = sign_in(&nameless);
    assert_eq!(server.artist("a").unwrap_err(), SubsonicError::BadAnswer("the artist has no id".into()));
    assert_eq!(server.album("a").unwrap_err(), SubsonicError::BadAnswer("the album has no id".into()));
    // Lists that are not lists are taken as empty, not as a reason to stop.
    let odd = FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getArtists" => Reply::ok(r#""artists":{"index":"none"}"#),
        "/rest/getAlbumList2" => Reply::ok(r#""albumList2":{"album":{"id":"one"}}"#),
        _ => Reply::ok(r#""album":{"id":"a","name":"A","song":7}"#),
    });
    let server = sign_in(&odd);
    assert!(server.artists().unwrap().is_empty());
    assert!(server.albums(AlbumOrder::Newest, 10, 0).unwrap().is_empty());
    assert!(server.album("a").unwrap().1.is_empty());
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
