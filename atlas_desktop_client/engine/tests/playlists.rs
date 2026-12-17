//! Playlists, against a pretend Navidrome that keeps them.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::{Arc, Mutex};

use audio_probe::playlists::{self, BIGGEST_COVER, LONGEST_NAME};
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

const CHANGED: &str = "The playlist was changed from somewhere else meanwhile. Nothing was done. Refresh, then try again.";

/// One playlist, "pl-1", with these songs in it. It answers as 0.65.0 does: tried on a real one, Dec 16.
fn keeping(songs: &[&str]) -> (FakeNavidrome, Server, Arc<Mutex<Vec<String>>>) {
    let held = Arc::new(Mutex::new(songs.iter().map(|song| song.to_string()).collect::<Vec<_>>()));
    let kept = held.clone();
    let navidrome = FakeNavidrome::start(move |call| {
        let mut songs = kept.lock().unwrap();
        let method = call.request_line.split(' ').next().unwrap();
        match (method, call.path.as_str()) {
            ("GET", "/rest/getPlaylists") => Reply::ok(&format!(
                r#""playlists":{{"playlist":[{{"id":"pl-1","name":"Mine","songCount":{},"duration":600,"owner":"joey","changed":"2026-12-17T02:06:08.179Z","coverArt":"pl-pl-1","readonly":false}},{{"id":"pl-2","name":"Smart","songCount":1,"duration":1,"readonly":true}},{{"name":"no id"}}]}}"#,
                songs.len()
            )),
            ("GET", "/rest/createPlaylist") => Reply::ok(&format!(r#""playlist":{{"id":"pl-1","name":{}}}"#, json!(call.param("name").unwrap()))),
            ("GET", "/rest/updatePlaylist" | "/rest/deletePlaylist") => Reply::ok(r#""x":1"#),
            ("POST", "/auth/login") => Reply::json(r#"{"token":"t"}"#),
            ("GET", "/api/playlist/pl-1/tracks") => {
                let rows: Vec<Value> = songs.iter().enumerate().map(|(n, song)| json!({"id": (n + 1).to_string(), "mediaFileId": song, "title": song.to_uppercase(), "missing": song == "gone"})).collect();
                Reply::json(&json!(rows).to_string())
            }
            ("POST", "/api/playlist/pl-1/tracks") => {
                let sent: Value = serde_json::from_slice(&call.body).unwrap();
                songs.extend(sent["ids"].as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()));
                Reply::json(r#"{"added":1}"#)
            }
            ("DELETE", "/api/playlist/pl-1/tracks") => {
                songs.remove(call.param("id").unwrap().parse::<usize>().unwrap() - 1);
                Reply::json("{}")
            }
            ("PUT", path) if path.starts_with("/api/playlist/pl-1/tracks/") => {
                let from: usize = path.rsplit('/').next().unwrap().parse().unwrap();
                let sent: Value = serde_json::from_slice(&call.body).unwrap();
                let song = songs.remove(from - 1);
                songs.insert(sent["insert_before"].as_str().unwrap().parse::<usize>().unwrap() - 1, song);
                Reply::json("{}")
            }
            ("POST" | "DELETE", "/api/playlist/pl-1/image") => Reply::json(r#"{"status":"ok"}"#),
            _ => Reply::page(404, "text/plain", b"data not found\n"),
        }
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    (navidrome, server, held)
}

fn ids(songs: &[&str]) -> Vec<String> {
    songs.iter().map(|song| song.to_string()).collect()
}

#[test]
fn the_playlists_are_listed_and_one_comes_with_its_songs_and_their_places() {
    let (_navidrome, server, _) = keeping(&["a", "gone", "b"]);
    assert_eq!(
        playlists::all(&server).unwrap(),
        json!([
            {"id": "pl-1", "name": "Mine", "songs": 3, "counted": "3 songs", "seconds": 600, "cover": "pl-pl-1", "turn": "20261217T020608179Z", "fixed": false},
            {"id": "pl-2", "name": "Smart", "songs": 1, "counted": "1 song", "seconds": 1, "cover": null, "turn": "", "fixed": true},
        ])
    );
    let page = playlists::one(&server, "pl-1").unwrap();
    assert_eq!(page["name"], "Mine");
    // One whose file is gone is left out. The places of the others do not close up.
    let tracks: Vec<_> = page["tracks"].as_array().unwrap().iter().map(|song| (song["id"].as_str().unwrap(), song["title"].as_str().unwrap(), song["at"].as_u64().unwrap())).collect();
    assert_eq!(tracks, [("a", "A", 1), ("b", "B", 3)]);
    assert_eq!(playlists::one(&server, "pl-9").unwrap_err(), "That playlist isn't there any more.");
}

#[test]
fn a_playlist_is_made_renamed_and_deleted() {
    let (navidrome, server, held) = keeping(&[]);
    assert_eq!(playlists::make(&server, "  Late \n night ", &ids(&["a", "b"])).unwrap(), json!({"id": "pl-1", "name": "Late night"}));
    assert_eq!(*held.lock().unwrap(), ["a", "b"]);
    playlists::rename(&server, "pl-1", "Öl & Rauch").unwrap();
    playlists::delete(&server, "pl-1").unwrap();
    let calls = navidrome.calls();
    let call = |path: &str| calls.iter().find(|call| call.path == path).unwrap();
    let (rename, delete) = (call("/rest/updatePlaylist"), call("/rest/deletePlaylist"));
    assert_eq!((rename.param("playlistId"), rename.param("name")), (Some("pl-1"), Some("Öl & Rauch")));
    assert_eq!((delete.path.as_str(), delete.param("id")), ("/rest/deletePlaylist", Some("pl-1")));
    // Names that are none.
    assert_eq!(playlists::make(&server, " \t", &[]).unwrap_err(), "Give it a name first.");
    assert!(playlists::rename(&server, "pl-1", &"x".repeat(LONGEST_NAME + 1)).unwrap_err().starts_with("That name is too long."));
    assert_eq!(navidrome.calls().len(), calls.len());
}

#[test]
fn a_song_is_not_put_in_twice() {
    let (navidrome, server, held) = keeping(&["a", "b"]);
    assert_eq!(playlists::add(&server, "pl-1", &ids(&["b", "c", "c", "d"])).unwrap(), json!({"added": 2, "had": 2}));
    assert_eq!(*held.lock().unwrap(), ["a", "b", "c", "d"]);
    let before = navidrome.calls().len();
    assert_eq!(playlists::add(&server, "pl-1", &ids(&["a"])).unwrap(), json!({"added": 0, "had": 1}));
    assert_eq!(navidrome.calls().len(), before + 1, "nothing to add, nothing sent");
}

#[test]
fn a_song_is_moved_or_taken_out_only_while_it_is_where_the_page_shows_it() {
    let (_navidrome, server, held) = keeping(&["a", "b", "c", "d"]);
    let now = || held.lock().unwrap().join("");
    playlists::shift(&server, "pl-1", 1, "a", 3).unwrap();
    assert_eq!(now(), "bcad");
    playlists::shift(&server, "pl-1", 4, "d", 1).unwrap();
    assert_eq!(now(), "dbca");
    // Past either end is the end.
    playlists::shift(&server, "pl-1", 1, "d", 99).unwrap();
    assert_eq!(now(), "bcad");
    playlists::shift(&server, "pl-1", 4, "d", 0).unwrap();
    assert_eq!(now(), "dbca");
    playlists::remove(&server, "pl-1", 2, "b").unwrap();
    assert_eq!(now(), "dca");
    // The page still shows the list as it was.
    assert_eq!(playlists::remove(&server, "pl-1", 3, "c").unwrap_err(), CHANGED);
    assert_eq!(playlists::remove(&server, "pl-1", 9, "c").unwrap_err(), CHANGED);
    assert_eq!(playlists::shift(&server, "pl-1", 1, "a", 2).unwrap_err(), CHANGED);
    assert_eq!(now(), "dca");
}

#[test]
fn a_cover_goes_up_as_a_form_and_comes_off_again() {
    let (navidrome, server, _) = keeping(&[]);
    let picture = [&[0xff, 0xd8, 0xff, 0xe0][..], b"a picture"].concat();
    playlists::cover(&server, "pl-1", Some(&picture)).unwrap();
    let call = navidrome.calls().pop().unwrap();
    assert!(call.request_line.starts_with("POST /api/playlist/pl-1/image "));
    let edge = call.header("content-type").unwrap().strip_prefix("multipart/form-data; boundary=").unwrap().to_string();
    let wanted = [format!("--{edge}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"cover.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n").as_bytes(), &picture, format!("\r\n--{edge}--\r\n").as_bytes()].concat();
    assert_eq!(call.body, wanted);
    playlists::cover(&server, "pl-1", None).unwrap();
    assert!(navidrome.calls().pop().unwrap().request_line.starts_with("DELETE /api/playlist/pl-1/image "));
    let before = navidrome.calls().len();
    assert_eq!(playlists::cover(&server, "pl-1", Some(b"GIF89a")).unwrap_err(), "That is not a picture Navidrome takes.");
    assert_eq!(playlists::cover(&server, "pl-1", Some(&vec![0xff; BIGGEST_COVER + 1])).unwrap_err(), "That picture is too big.");
    assert_eq!(navidrome.calls().len(), before);
    assert_eq!(playlists::cover(&server, "pl-9", Some(&picture)).unwrap_err(), "Navidrome has nothing with that id.");
}
