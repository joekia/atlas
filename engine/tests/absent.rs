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

// ---- an album, and the songs of its release

/// Navidrome with an Atlas that says this of the album "al-1". Null: an Atlas from before this.
fn release(album: Value) -> (FakeNavidrome, Server) {
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/atlas/api/album/al-1/songs" if !album.is_null() => Reply::json(&json!({"album": album}).to_string()),
        "/atlas/api/album/two/songs" => Reply { status: 404, ..Reply::json(r#"{"error":"Navidrome shows 2 of your albums as this one.","why":"two"}"#) },
        _ => Reply::page(404, "text/plain", b"Not found"),
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    (navidrome, server)
}

/// A release of `of` songs, of which these are here, by number: "s1" is the first one.
fn songs_of(of: usize, here: &[usize]) -> Value {
    let rows: Vec<Value> = (1..=of)
        .map(|n| {
            let is_here = here.contains(&n);
            json!({"disc": 1, "no": n, "title": format!("Song {n}"), "artist": "Bobby Womack", "length": 129.0, "song": is_here.then(|| format!("s{n}")), "here": is_here, "apart": false, "want": null,
                   "wish": (!is_here).then(|| json!({"kind": "song", "title": format!("Song {n}")})), "elsewhere": null})
        })
        .collect();
    json!({"id": "al-1", "title": "Fly Me to the Moon", "artist": "Bobby Womack", "state": "known", "why": null, "hunting": true, "rows": rows, "others": [], "want": null,
           "wish": {"kind": "album", "title": "Fly Me to the Moon", "why": "replace", "ref": "a548"}})
}

fn page_of(album: &Value, songs: &[&str]) -> Value {
    let (_navidrome, server) = release(album.clone());
    absent::on_album(&server, "al-1", &songs.iter().map(|one| one.to_string()).collect::<Vec<_>>())
}

/// The rows in short: "s10" for a song that is here, "1 Song 1" for one that is not, and "other s20" for one on no row of the release.
fn in_short(page: &Value) -> Vec<String> {
    let rows = page["rows"].as_array().unwrap().iter();
    rows.map(|row| match (row["song"].as_str(), &row["absent"]) {
        (Some(song), _) => format!("{}{song}", if row["disc"].is_null() { "other " } else { "" }),
        (None, away) => format!("{} {}", away["number"], away["title"].as_str().unwrap()),
    })
    .collect()
}

#[test]
fn an_albums_page_has_every_song_of_its_release() {
    let page = page_of(&songs_of(12, &[10]), &["s10"]);
    assert_eq!(in_short(&page)[8..11], ["9 Song 9", "s10", "11 Song 11"]);
    assert_eq!((page["state"].as_str(), page["count"].as_str(), page["line"].as_str()), (Some("known"), Some("1 of 12 songs"), Some("This release has 12 songs. 11 are not in your library.")));
    assert_eq!(page["all"], json!({"words": "Bookmark all 11", "what": {"kind": "album", "title": "Fly Me to the Moon", "why": "replace", "ref": "a548"}}));
    assert_eq!((&page["off"], &page["missing"], &page["discs"], &page["more"], &page["again_in"], &page["anew"]), (&Value::Null, &json!(11), &json!(1), &Value::Null, &Value::Null, &json!(false)));
    assert_eq!(
        page["rows"][0],
        json!({"disc": 1, "absent": {"number": 1, "title": "Song 1", "artist": "Bobby Womack", "who": "", "album": "Fly Me to the Moon", "seconds": 129.0, "late": false, "with_album": false, "elsewhere": null,
                                     "again": {"kind": "song", "title": "Song 1"}, "wanted": null, "line": "", "more": "", "stands": "", "far": null, "retry": null}})
    );
    // Whoever plays on it with others is named.
    let mut with_gull = songs_of(3, &[1]);
    with_gull["rows"][1]["artist"] = "Bobby Womack feat. Gull".into();
    assert_eq!(page_of(&with_gull, &["s1"])["rows"][1]["absent"]["who"], "Bobby Womack feat. Gull");
}

#[test]
fn nothing_of_the_page_gets_lost() {
    // Songs on no row of the release stand at the end, also those Atlas never heard of. And each stands once.
    let page = page_of(&songs_of(4, &[2, 4]), &["s4", "x", "s2", "y"]);
    assert_eq!(in_short(&page), ["1 Song 1", "s2", "3 Song 3", "s4", "other x", "other y"]);
    assert_eq!(page["count"], "2 of 4 songs, 2 more");
    // One that came in since the page was drawn: the page is to ask for the album again.
    let page = page_of(&songs_of(3, &[1, 2]), &["s1"]);
    assert_eq!((&page["anew"], page["rows"][1]["absent"]["line"].as_str(), &page["rows"][1]["absent"]["again"]), (&json!(true), Some("Imported. Here in a few minutes"), &Value::Null));
}

#[test]
fn an_album_that_is_whole_stays_as_it_is() {
    for all in [songs_of(3, &[1, 2, 3]), json!({"state": "whole", "rows": [], "others": [], "want": null, "wish": null})] {
        let page = page_of(&all, &["s2", "s1", "s3", "x"]);
        assert_eq!(page, absent::as_it_is("known"));
    }
}

#[test]
fn what_navidrome_has_elsewhere_or_not_yet_is_not_missing() {
    let mut album = songs_of(4, &[1, 2, 3]);
    album["rows"][1]["apart"] = true.into();
    album["rows"][2]["song"] = Value::Null;
    album["rows"][3]["elsewhere"] = json!({"song": "b7", "album": "The Best of", "album_id": "al-9"});
    let page = page_of(&album, &["s1"]);
    let line = |at: usize| page["rows"][at]["absent"]["line"].as_str().unwrap().to_string();
    assert_eq!((line(1), line(2), line(3)), ("In your library, under another album".into(), "Imported. Here in a few minutes".into(), "You have it on “The Best of”".into()));
    assert_eq!((&page["rows"][1]["absent"]["again"], &page["rows"][3]["absent"]["again"]["kind"], &page["rows"][3]["absent"]["elsewhere"]["album_id"]), (&Value::Null, &json!("song"), &json!("al-9")));
    // One is missing: its own bookmark does it.
    assert_eq!((page["line"].as_str(), &page["all"], &page["missing"], &page["again_in"], &page["anew"]), (Some("This release has 4 songs. One is not in your library."), &Value::Null, &json!(1), &json!(30), &json!(false)));
}

#[test]
fn songs_on_the_wishlist_say_how_they_stand() {
    let want = |dl: Value| json!({"id": "w1", "kind": "song", "title": "x", "hold": null, "dl": dl});
    let mut album = songs_of(12, &[10]);
    album["rows"][0]["want"] = want(Value::Null);
    let page = page_of(&album, &["s10"]);
    assert_eq!((page["line"].as_str(), page["all"]["words"].as_str(), &page["again_in"]), (Some("One of the 11 is on your wishlist."), Some("Bookmark the other 10"), &json!(30)));
    album["rows"][2]["want"] = want(json!({"state": "waiting", "label": "In line"}));
    album["rows"][5]["want"] = want(json!({"state": "downloading", "label": "Downloading 40%", "pct": 40}));
    album["rows"][6]["want"] = want(json!({"state": "inbox", "finished": true, "label": "In your Inbox. Import it there"}));
    let page = page_of(&album, &["s10"]);
    assert_eq!((page["line"].as_str(), page["all"]["words"].as_str()), (Some("4 of the 11 are on your wishlist."), Some("Bookmark the other 7")));
    let told = |at: usize| (page["rows"][at]["absent"]["line"].as_str().unwrap().to_string(), page["rows"][at]["absent"]["stands"].as_str().unwrap().to_string(), page["rows"][at]["absent"]["wanted"].clone());
    let says = |line: &str, stands: &str| (line.to_string(), stands.to_string(), json!("w1"));
    assert_eq!((told(0), told(2), told(5), told(6)), (says("On your wishlist", ""), says("In line at deepcrate", ""), says("Downloading 40%", "moving"), says("Waits in your Inbox", "here")));
    assert_eq!(page["rows"][5]["absent"]["far"], 0.4);
    for row in album["rows"].as_array_mut().unwrap().iter_mut().filter(|row| row["here"] != true) {
        row["want"] = want(Value::Null);
    }
    let page = page_of(&album, &["s10"]);
    assert_eq!((page["line"].as_str(), &page["all"]), (Some("All 11 are on your wishlist."), &Value::Null));
    album["rows"][0]["want"] = Value::Null;
    assert_eq!(page_of(&album, &["s10"])["all"], Value::Null);
    let mut one = songs_of(2, &[1]);
    one["rows"][1]["want"] = want(Value::Null);
    assert_eq!(page_of(&one, &["s1"])["line"], "The one that is not in your library is on your wishlist.");
}

#[test]
fn the_album_is_wanted_as_one() {
    let mut album = songs_of(12, &[10]);
    let whole = |dl: Value, hold: Value| json!({"id": "w9", "kind": "album", "title": "Fly Me to the Moon", "hold": hold, "dl": dl});
    let mut with = |want: Value| {
        for row in album["rows"].as_array_mut().unwrap().iter_mut().filter(|row| row["here"] != true) {
            row["want"] = want.clone();
        }
        album["rows"][1]["want"] = json!({"id": "w1", "kind": "song", "title": "x", "hold": null, "dl": null});
        album["want"] = want;
        page_of(&album, &["s10"])
    };
    let page = with(whole(json!({"state": "waiting", "label": "In line"}), Value::Null));
    assert_eq!((page["line"].as_str(), &page["off"], &page["all"]), (Some("The album is on your wishlist: in line at deepcrate."), &json!({"words": "Take it off", "id": "w9"}), &Value::Null));
    // Its songs are marked with it, and can't be taken off one by one. One that had its own bookmark keeps it.
    let row = &page["rows"][0]["absent"];
    assert_eq!((row["line"].as_str(), &row["with_album"], &row["wanted"], &row["retry"]), (Some("With the album"), &json!(true), &Value::Null, &Value::Null));
    assert_eq!((&page["rows"][1]["absent"]["wanted"], &page["rows"][1]["absent"]["with_album"]), (&json!("w1"), &json!(false)));
    assert_eq!(with(whole(Value::Null, Value::Null))["line"], "The album is on your wishlist.");
    assert_eq!(with(whole(Value::Null, true.into()))["line"], "The album is on your wishlist, for you to find.");
    let page = with(whole(json!({"state": "inbox", "finished": true, "label": "In your Inbox. Import it there"}), Value::Null));
    assert_eq!((page["line"].as_str(), page["stands"].as_str()), (Some("The album is on your wishlist: waits in your Inbox."), Some("here")));
    let page = with(whole(json!({"state": "lost", "finished": true, "retry": "Get another copy", "label": "No files came through. The other user most likely refused them"}), Value::Null));
    assert_eq!((page["line"].as_str(), &page["retry"], page["stands"].as_str()), (Some("The album is on your wishlist: no files came through."), &json!("w9"), Some("wrong")));
}

#[test]
fn a_long_release_shows_the_first_ten_at_first() {
    let late = |page: &Value| page["rows"].as_array().unwrap().iter().filter(|row| row["absent"]["late"] == true).count();
    let page = page_of(&songs_of(57, &[3]), &["s3"]);
    assert_eq!((page["more"].as_str(), late(&page), &page["rows"][10]["absent"]["late"], &page["rows"][11]["absent"]["late"]), (Some("Show all 56"), 46, &json!(false), &json!(true)));
    let page = page_of(&songs_of(26, &[3]), &["s3"]);
    assert_eq!((&page["more"], late(&page)), (&Value::Null, 0));
    // Two discs of it: a heading for each, also for one with nothing of yours.
    let mut two = songs_of(4, &[1]);
    (two["rows"][2]["disc"], two["rows"][3]["disc"]) = (2.into(), 2.into());
    assert_eq!(page_of(&two, &["s1"])["discs"], 2);
}

#[test]
fn what_nobody_can_say_leaves_the_page_as_it_is() {
    let (_navidrome, server) = release(Value::Null);
    let ask = |id: &str| absent::on_album(&server, id, &["s1".to_string()]);
    assert_eq!((ask("al-1"), ask("two")), (absent::as_it_is("unsure"), absent::as_it_is("unsure")));
    let state = |state: &str| page_of(&json!({"state": state, "why": "MusicBrainz doesn't answer right now.", "rows": [], "others": [], "want": null, "wish": null}), &["s1"]);
    assert_eq!(state("failed"), absent::as_it_is("unsure"));
    let asked = state("looking");
    assert_eq!((asked["state"].as_str(), &asked["again_in"], &asked["rows"], &asked["count"]), (Some("looking"), &json!(3), &json!([]), &Value::Null));
    let none = state("none");
    assert_eq!((none["state"].as_str(), none["line"].as_str(), &none["again_in"]), (Some("none"), Some("ATLAS does not know which release this is, so it cannot tell which songs are missing."), &Value::Null));
}
