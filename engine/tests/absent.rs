//! The songs of an imported playlist that are not in the library yet, against a pretend Navidrome with Atlas beside it.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use audio_probe::offline::Snapshots;
use audio_probe::subsonic::Server;
use audio_probe::{absent, playlists};
use common::*;
use serde_json::{Value, json};

/// The playlist "pl-1" with these songs in Navidrome, and what Atlas says is behind it.
fn with(there: &'static [&'static str], behind: Value) -> (FakeNavidrome, Server) {
    let navidrome = FakeNavidrome::start(move |call| {
        let method = call.request_line.split(' ').next().unwrap();
        match (method, call.path.as_str()) {
            ("GET", "/rest/getPlaylists") => Reply::ok(
                r#""playlists":{"playlist":[{"id":"pl-1","name":"Ambient","songCount":3,"duration":600},{"id":"pl-2","name":"Smart","songCount":1,"duration":1,"readonly":true}]}"#,
            ),
            ("POST", "/auth/login") => Reply::json(r#"{"token":"t"}"#),
            ("GET", "/api/playlist/pl-1/tracks" | "/api/playlist/pl-2/tracks") => {
                let rows: Vec<Value> = there.iter().enumerate().map(|(n, song)| json!({"id": (n + 1).to_string(), "mediaFileId": song, "title": song, "missing": song.starts_with("gone")})).collect();
                Reply::json(&json!(rows).to_string())
            }
            ("GET", "/atlas/api/playlists") if behind.is_null() => Reply::page(502, "text/html", b"<p>Bad gateway"),
            ("GET", "/atlas/api/playlists") => Reply::json(&if call.param("nd") == Some("pl-1") { json!({"playlist": behind}) } else { json!({"playlist": null}) }.to_string()),
            ("POST", "/atlas/api/playlists") => {
                let sent: Value = serde_json::from_slice(&call.body).unwrap();
                match sent["action"].as_str().unwrap() {
                    "wish" if sent["id"] == "spotify-X" => Reply::json(r#"{"ok":true,"added":2,"ids":["w1","w2"],"already":0,"full":0}"#),
                    "unwish" => Reply::json(r#"{"ok":true,"removed":2}"#),
                    _ => Reply { status: 400, ..Reply::json(r#"{"error":"That playlist isn't there any more."}"#) },
                }
            }
            _ => Reply::page(404, "text/plain", b"data not found\n"),
        }
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    (navidrome, server)
}

fn away(title: &str, want: Value) -> Value {
    json!({"artist": "Aphex Twin", "title": title, "album": "Drukqs", "year": "2001", "length": 126, "want": want})
}

fn list(songs: Value) -> Value {
    json!({"id": "spotify-X", "name": "Ambient", "source": "Spotify", "hunting": true, "songs": songs})
}

/// Which song comes behind which place: "0 Avril 14th".
fn places(page: &Value) -> Vec<String> {
    page["absent"]["songs"].as_array().unwrap().iter().map(|song| format!("{} {}", song["after"], song["title"].as_str().unwrap())).collect()
}

#[test]
fn each_song_that_is_not_here_stands_where_it_belongs() {
    let no = Value::Null;
    let all = list(json!([away("First", no.clone()), "a", away("Second", no.clone()), away("Third", no.clone()), "b", "c", away("Last", no.clone())]));
    let (_navidrome, server) = with(&["a", "b", "c"], all.clone());
    let page = playlists::one(&server, &Snapshots::default(), "pl-1").unwrap();
    assert_eq!(places(&page), ["0 First", "1 Second", "1 Third", "3 Last"]);
    // What is there is told as ever: the others are in no list that is played.
    assert_eq!(page["tracks"].as_array().unwrap().len(), 3);
    assert_eq!((&page["absent"]["id"], &page["absent"]["source"]), (&json!("spotify-X"), &json!("Spotify")));

    // Put in another order by hand, with one of somebody's own, one taken out and one whose file is away: behind the song
    // each follows, wherever that is, by the places Navidrome has.
    let (_navidrome, server) = with(&["own", "gone", "c", "a"], all.clone());
    assert_eq!(places(&playlists::one(&server, &Snapshots::default(), "pl-1").unwrap()), ["3 First", "4 Second", "4 Third", "3 Last"]);
    // With none of them there, at the end.
    let (_navidrome, server) = with(&["own"], all.clone());
    assert_eq!(places(&playlists::one(&server, &Snapshots::default(), "pl-1").unwrap()), ["1 First", "1 Second", "1 Third", "1 Last"]);
    let (_navidrome, server) = with(&[], all);
    assert_eq!(places(&playlists::one(&server, &Snapshots::default(), "pl-1").unwrap()), ["0 First", "0 Second", "0 Third", "0 Last"]);
}

#[test]
fn a_playlist_with_nothing_behind_it_is_as_it_was() {
    // Every song is here.
    let (_navidrome, server) = with(&["a", "b"], list(json!(["a", "b"])));
    assert_eq!(playlists::one(&server, &Snapshots::default(), "pl-1").unwrap()["absent"], Value::Null);
    // An older Atlas sends all playlists.
    let (_navidrome, server) = with(&["a"], json!([]));
    let page = playlists::one(&server, &Snapshots::default(), "pl-1").unwrap();
    assert_eq!((&page["absent"], &page["absent_why"], page["tracks"].as_array().unwrap().len()), (&Value::Null, &Value::Null, 1));
    // One that fills itself is not asked about.
    let (navidrome, server) = with(&["a"], list(json!([away("First", Value::Null)])));
    assert_eq!(playlists::one(&server, &Snapshots::default(), "pl-2").unwrap()["absent"], Value::Null);
    assert!(!navidrome.calls().iter().any(|call| call.path == "/atlas/api/playlists"));
}

#[test]
fn what_is_not_here_stays_while_atlas_is_slow() {
    let folder = std::env::temp_dir().join(format!("atlas-absent-test-{}", std::process::id()));
    let pages = Snapshots::default();
    pages.open(&folder, 1);
    let all = list(json!(["a", away("First", Value::Null), "b"]));
    let atlas = Arc::new(Mutex::new(Some(all)));
    let asked = atlas.clone();
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getPlaylists" => Reply::ok(r#""playlists":{"playlist":[{"id":"pl-1","name":"Ambient"},{"id":"pl-2","name":"Mine"}]}"#),
        "/auth/login" => Reply::json(r#"{"token":"t"}"#),
        "/api/playlist/pl-1/tracks" | "/api/playlist/pl-2/tracks" => Reply::json(r#"[{"id":"1","mediaFileId":"new"},{"id":"2","mediaFileId":"a"},{"id":"3","mediaFileId":"b"}]"#),
        "/atlas/api/playlists" => match &*asked.lock().unwrap() {
            Some(list) => Reply::json(&json!({"playlist": if call.param("nd") == Some("pl-1") { list } else { &Value::Null }}).to_string()),
            None => Reply::page(502, "text/html", b"<p>Bad gateway"),
        },
        _ => Reply::page(404, "text/plain", b""),
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let page = |id: &str| playlists::one(&server, &pages, id).unwrap();
    assert_eq!(places(&page("pl-1")), ["2 First"]);
    assert_eq!(page("pl-2")["absent_why"], Value::Null);
    // What was said last still goes, among the songs as they are now. One that had nothing behind it has nothing.
    *atlas.lock().unwrap() = None;
    assert_eq!((places(&page("pl-1")), &page("pl-1")["absent_why"]), (vec!["2 First".to_string()], &Value::Null));
    assert_eq!((&page("pl-2")["absent"], &page("pl-2")["absent_why"]), (&Value::Null, &Value::Null));
    // Asked for the first time it is not known, and that is said.
    let first = playlists::one(&server, &Snapshots::default(), "pl-1").unwrap();
    assert_eq!((&first["absent"], first["tracks"].as_array().unwrap().len()), (&Value::Null, 3));
    assert_eq!(first["absent_why"], "Whether songs are missing from it is not known right now. Atlas answered with HTTP 502.");
    // And back.
    *atlas.lock().unwrap() = Some(list(json!(["a", "b"])));
    assert_eq!(page("pl-1")["absent"], Value::Null);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn it_is_told_how_each_one_stands() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let want = |dl: Value| json!({"id": "w1", "kind": "song", "title": "x", "hold": null, "dl": dl});
    let told = |want: Value, hunting: bool| {
        let mut all = list(json!([away("Avril 14th", want)]));
        all["hunting"] = hunting.into();
        let (_navidrome, server) = with(&[], all);
        playlists::one(&server, &Snapshots::default(), "pl-1").unwrap()["absent"]["songs"][0].clone()
    };
    let words = |one: &Value| (one["line"].as_str().unwrap().to_string(), one["stands"].as_str().unwrap().to_string());
    let says = |line: &str, stands: &str| (line.to_string(), stands.to_string());

    let one = told(Value::Null, true);
    assert_eq!(words(&one), says("", ""));
    assert_eq!((&one["wanted"], &one["retry"], &one["seconds"]), (&Value::Null, &Value::Null, &json!(126.0)));
    assert_eq!(one["again"], json!({"kind": "song", "title": "Avril 14th", "artist": "Aphex Twin", "album": "Drukqs", "year": "2001", "source": "playlists", "note": "From your Spotify playlist “Ambient”"}));

    let one = told(want(json!({"state": "downloading", "label": "Downloading 40%", "pct": 40})), true);
    assert_eq!(words(&one), says("Downloading 40%", "moving"));
    assert_eq!((&one["far"], &one["wanted"], &one["more"]), (&json!(0.4), &json!("w1"), &json!("")));
    let lost = want(json!({"state": "lost", "finished": true, "retry": "Get another copy", "label": "No files came through. The other user most likely refused them"}));
    let one = told(lost.clone(), true);
    assert_eq!(words(&one), says("No files came through", "wrong"));
    assert_eq!((&one["retry"], &one["more"]), (&json!("w1"), &json!("No files came through. The other user most likely refused them")));
    // With deepcrate switched off nobody looks, and nobody can be told to.
    let one = told(lost, false);
    assert_eq!((words(&one), &one["retry"]), (says("On your wishlist", ""), &Value::Null));
    assert_eq!(words(&told(want(json!({"state": "inbox", "finished": true, "label": "In your Inbox. Import it there"})), false)), says("Waits in your Inbox", "here"));
    assert_eq!(words(&told(want(Value::Null), true)), says("On your wishlist", ""));

    // What was imported shows a few minutes later. When it does not, it was something else.
    let came = |ago: u64| want(json!({"state": "imported", "finished": true, "label": "Imported {when}. The Library lists it a few minutes later", "at": (now - ago) as f64}));
    assert_eq!(words(&told(came(120), true)), says("Imported. Here in a few minutes", ""));
    assert_eq!(words(&told(came(20_000), true)), says("What came in was another song", "wrong"));

    // His own to find. And an album that is wanted: that one is not taken off from here.
    let mut mine = want(Value::Null);
    mine["hold"] = true.into();
    assert_eq!(words(&told(mine, true)), says("On your wishlist, for you to find", ""));
    let mut album = want(json!({"state": "inbox", "finished": true, "label": "In your Inbox. Import it there"}));
    album["kind"] = "album".into();
    let one = told(album, true);
    assert_eq!((words(&one), &one["wanted"]), (says("Its album: waits in your Inbox", "here"), &Value::Null));
}

#[test]
fn all_of_them_go_on_the_wishlist_at_once_and_off_it_again() {
    let (navidrome, server) = with(&[], list(json!([])));
    assert_eq!(absent::want_all(&server, "spotify-X").unwrap(), json!({"ids": ["w1", "w2"]}));
    absent::unwant_all(&server, &["w1".to_string(), "w2".to_string()]).unwrap();
    let sent: Vec<Value> = navidrome.calls().iter().map(|call| serde_json::from_slice(&call.body).unwrap()).collect();
    assert_eq!(sent, [json!({"action": "wish", "id": "spotify-X"}), json!({"action": "unwish", "ids": ["w1", "w2"]})]);
    assert_eq!(absent::want_all(&server, "nope").unwrap_err(), "Atlas says: That playlist isn't there any more.");
}
