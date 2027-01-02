//! Playlists, against a pretend Navidrome that keeps them.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use audio_probe::offline::Snapshots;
use audio_probe::playlists::{self, BIGGEST_COVER, LONGEST_NAME, Moved, Placed};
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

const CHANGED: &str = "The playlist was changed from somewhere else meanwhile. Nothing was done. Try again.";

/// What becomes of a change.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Change {
    /// It is not made, and the line says so.
    Refused,
    /// It is made, and its answer is lost.
    Lost,
    /// The same, and it takes Navidrome a moment: the first look finds all as it was.
    Late,
    /// The same as `Lost`, and nobody answers anything after it.
    Gone,
}

/// How many changes still go through, and what becomes of each after them.
type Breaks = Arc<Mutex<Option<(usize, Change)>>>;

/// One playlist, "pl-1", with these songs in it. It answers as 0.65.0 does: tried on a real one, Dec 16.
fn keeping(songs: &[&str]) -> (FakeNavidrome, Server, Arc<Mutex<Vec<String>>>) {
    breaking(songs, Breaks::default())
}

fn breaking(songs: &[&str], breaks: Breaks) -> (FakeNavidrome, Server, Arc<Mutex<Vec<String>>>) {
    let held = holding(songs);
    let navidrome = FakeNavidrome::start(answering(held.clone(), breaks));
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    (navidrome, server, held)
}

/// One that answers many at the same time, and takes its time for each.
fn slowly(songs: &[&str]) -> (FakeNavidrome, Server, Arc<Mutex<Vec<String>>>) {
    let held = holding(songs);
    let answer = answering(held.clone(), Breaks::default());
    let navidrome = FakeNavidrome::start_with_open_lines(move |call| {
        let reply = answer(call);
        thread::sleep(Duration::from_millis(120));
        reply
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    (navidrome, server, held)
}

fn holding(songs: &[&str]) -> Arc<Mutex<Vec<String>>> {
    Arc::new(Mutex::new(songs.iter().map(|song| song.to_string()).collect()))
}

fn answering(kept: Arc<Mutex<Vec<String>>>, breaks: Breaks) -> impl Fn(&Call) -> Reply + Send + Sync + 'static {
    // What the next look finds, and whether nobody answers any more.
    let (before, gone) = (Mutex::new(None::<Vec<String>>), AtomicBool::new(false));
    move |call| {
        let mut songs = kept.lock().unwrap();
        let method = call.request_line.split(' ').next().unwrap();
        let mut breaks = breaks.lock().unwrap();
        gone.fetch_and(breaks.is_some(), Ordering::SeqCst);
        if gone.load(Ordering::SeqCst) {
            return Reply::lost();
        }
        let mut lost = false;
        if method != "GET" && call.path != "/auth/login" {
            match &mut *breaks {
                Some((0, Change::Refused)) => return Reply::page(503, "text/plain", b"down"),
                Some((0, how)) => {
                    lost = true;
                    gone.store(*how == Change::Gone, Ordering::SeqCst);
                    *before.lock().unwrap() = (*how == Change::Late).then(|| songs.clone());
                }
                Some((left, _)) => *left -= 1,
                None => {}
            }
        }
        let answer = match (method, call.path.as_str()) {
            ("GET", "/rest/getPlaylists") => Reply::ok(&format!(
                r#""playlists":{{"playlist":[{{"id":"pl-1","name":"Mine","songCount":{},"duration":600,"owner":"joey","changed":"2026-12-17T02:06:08.179Z","coverArt":"pl-pl-1","readonly":false}},{{"id":"pl-2","name":"Smart","songCount":1,"duration":1,"readonly":true}},{{"name":"no id"}}]}}"#,
                songs.len()
            )),
            ("GET", "/rest/createPlaylist") => Reply::ok(&format!(r#""playlist":{{"id":"pl-1","name":{}}}"#, json!(call.param("name").unwrap()))),
            ("GET", "/rest/ping" | "/rest/updatePlaylist" | "/rest/deletePlaylist") => Reply::ok(r#""x":1"#),
            ("POST", "/auth/login") => Reply::json(r#"{"token":"t"}"#),
            ("GET", "/api/playlist/pl-1/tracks") => {
                let all = before.lock().unwrap().take().unwrap_or_else(|| songs.clone());
                let rows: Vec<Value> = all.iter().enumerate().map(|(n, song)| json!({"id": (n + 1).to_string(), "mediaFileId": song, "title": song.to_uppercase(), "missing": song.starts_with("gone")})).collect();
                Reply::json(&json!(rows).to_string())
            }
            ("POST", "/api/playlist/pl-1/tracks") => {
                let sent: Value = serde_json::from_slice(&call.body).unwrap();
                songs.extend(sent["ids"].as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()));
                Reply::json(r#"{"added":1}"#)
            }
            ("DELETE", "/api/playlist/pl-1/tracks") => {
                let out: Vec<usize> = call.query.iter().filter(|(key, _)| key == "id").map(|(_, place)| place.parse().unwrap()).collect();
                let mut place = 0;
                songs.retain(|_| {
                    place += 1;
                    !out.contains(&place)
                });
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
        };
        if lost { Reply::lost() } else { answer }
    }
}

fn ids_of(songs: &[&str]) -> Vec<String> {
    songs.iter().map(|song| song.to_string()).collect()
}

#[test]
fn the_playlists_are_listed_and_one_comes_with_its_songs_and_their_places() {
    let (_navidrome, server, _) = keeping(&["a", "gone", "b"]);
    assert_eq!(
        playlists::all(&server).unwrap(),
        json!([
            {"id": "pl-1", "name": "Mine", "songs": 3, "counted": "3 songs", "seconds": 600, "cover": "pl-pl-1", "turn": "20261217T020608179Z", "fixed": false, "audiomuse": false, "month": null},
            {"id": "pl-2", "name": "Smart", "songs": 1, "counted": "1 song", "seconds": 1, "cover": null, "turn": "", "fixed": true, "audiomuse": false, "month": null},
        ])
    );
    let page = playlists::one(&server, &Snapshots::default(), "pl-1").unwrap();
    assert_eq!(page["name"], "Mine");
    // One whose file is gone is left out. The places of the others do not close up.
    let tracks: Vec<_> = page["tracks"].as_array().unwrap().iter().map(|song| (song["id"].as_str().unwrap(), song["title"].as_str().unwrap(), song["at"].as_u64().unwrap())).collect();
    assert_eq!(tracks, [("a", "A", 1), ("b", "B", 3)]);
    assert_eq!(playlists::one(&server, &Snapshots::default(), "pl-9").unwrap_err(), "That playlist isn't there any more.");
}

/// AudioMuse's playlists can be left out of the page, and only those: named by Doctor or not yet, but not one that
/// was given a name of its own, and not one that only looks like it.
#[test]
fn the_playlists_audiomuse_makes_can_be_left_out() {
    const NOTE: &str = "AudioMuse mood mix. A fresh one replaces it each time AudioMuse re-clusters.";
    let lists = [
        ("m1", "Relaxed & Happy · Rock, Indie", NOTE),
        ("m2", "Danceable & Relaxed · Electronic, Indie 2", NOTE),
        ("m3", "Slow, Sad & Party · Mixed (2)", NOTE),
        ("m4", "Rock_Indie_Medium_Relaxed_Happy_automatic", ""),
        ("m5", "Rock_Fast_Sad_automatic (12)", ""),
        ("o1", "Songs for the car", NOTE),
        ("o2", "Joey · Rock, Indie", NOTE),
        ("o3", "Relaxed & Happy · Rock, Indie", "mine"),
        ("o4", "Workout", ""),
        ("o5", "automatic (2)", ""),
        ("o6", " · ", NOTE),
    ];
    let rows: Vec<Value> = lists.iter().map(|(id, name, note)| json!({"id": id, "name": name, "comment": note})).collect();
    let answer = format!(r#""playlists":{{"playlist":{}}}"#, json!(rows));
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getPlaylists" => Reply::ok(&answer),
        "/atlas/api/playlist-folders" => Reply::json(&json!({"v": 1, "folders": [{"id": "f", "name": "F", "parent": null}], "in": {"m1": "f", "m2": "f", "o4": "f"}}).to_string()),
        _ => Reply::page(404, "text/plain", b""),
    });
    let server = Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap();
    let ids = |page: &Value| page["lists"].as_array().unwrap().iter().map(|list| list["id"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" ");
    let shelf = playlists::shelf(&server).unwrap();
    assert_eq!(shelf["why"], Value::Null);
    let pins = ids_of(&["o4", "m2", "gone", "o1"]);
    let (all, own) = (playlists::shown(shelf.clone(), true, &pins), playlists::shown(shelf, false, &pins));
    assert_eq!(ids(&all), "m1 m2 m3 m4 m5 o1 o2 o3 o4 o5 o6");
    assert_eq!(ids(&own), "o1 o2 o3 o4 o5 o6");
    // A folder counts and shows what can be seen in it.
    assert_eq!((&all["folders"][0]["counted"], &all["folders"][0]["holds"]), (&json!("3 playlists"), &json!(["m1", "m2", "o4"])));
    assert_eq!((&own["folders"][0]["counted"], &own["folders"][0]["holds"]), (&json!("1 playlist"), &json!(["o4"])));
    assert!(all.get("without").is_none() && own.get("without").is_none());
    // Pinned ones stand in the order they were pinned in, those that can be seen.
    assert_eq!((&all["pinned"], &own["pinned"]), (&json!(["o4", "m2", "o1"]), &json!(["o4", "o1"])));
    // A copy kept by an app from before this: nothing is known to be AudioMuse's, so all of it is shown.
    let old = json!({"lists": [{"id": "m1"}], "folders": [], "why": null});
    let told = playlists::shown(old.clone(), false, &[]);
    assert_eq!((&told["lists"], &told["pinned"]), (&old["lists"], &json!([])));
}

#[test]
fn a_playlist_is_made_renamed_and_deleted() {
    let (navidrome, server, held) = keeping(&[]);
    assert_eq!(playlists::make(&server, "  Late \n night ", &ids_of(&["a", "b"])).unwrap(), json!({"id": "pl-1", "name": "Late night"}));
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
    assert_eq!(playlists::add(&server, "pl-1", &ids_of(&["b", "c", "c", "d"])).unwrap(), json!({"added": 2, "had": 2}));
    assert_eq!(*held.lock().unwrap(), ["a", "b", "c", "d"]);
    let before = navidrome.calls().len();
    assert_eq!(playlists::add(&server, "pl-1", &ids_of(&["a"])).unwrap(), json!({"added": 0, "had": 1}));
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
    playlists::take(&server, "pl-1", &placed(&[(2, "b")])).unwrap();
    assert_eq!(now(), "dca");
    // The page still shows the list as it was.
    assert_eq!(playlists::take(&server, "pl-1", &placed(&[(3, "c")])).unwrap_err(), CHANGED);
    assert_eq!(playlists::take(&server, "pl-1", &placed(&[(9, "c")])).unwrap_err(), CHANGED);
    assert_eq!(playlists::shift(&server, "pl-1", 1, "a", 2).unwrap_err(), CHANGED);
    assert_eq!(now(), "dca");
}

fn placed(all: &[(usize, &str)]) -> Vec<Placed> {
    all.iter().map(|&(at, song)| Placed { at, song: song.to_string() }).collect()
}

/// Two presses that follow each other faster than Navidrome answers. Were the second to look before the first is done, it
/// would go by places that are old by then, and take out the song that moved up.
#[test]
fn two_fast_presses_do_not_get_into_each_others_way() {
    type Press<'a> = &'a (dyn Fn(&Server) -> Result<Value, String> + Sync);
    let both = |one: Press, other: Press| {
        let (_navidrome, server, held) = slowly(&["a", "b", "c", "d"]);
        let done = thread::scope(|now| {
            let first = now.spawn(|| one(&server));
            thread::sleep(Duration::from_millis(50));
            [other(&server), first.join().unwrap()]
        });
        let songs = held.lock().unwrap().join("");
        (songs, done.iter().filter(|done| done.is_ok()).count(), done.into_iter().filter_map(Result::err).collect::<Vec<_>>())
    };
    let out = |at, song: &'static str| move |server: &Server| playlists::take(server, "pl-1", &placed(&[(at, song)]));
    assert_eq!(both(&out(2, "b"), &out(2, "b")), ("acd".to_string(), 1, vec![CHANGED.to_string()]), "the same song twice");
    let (songs, went, why) = both(&out(2, "b"), &out(3, "c"));
    assert!(["acd", "abd"].contains(&songs.as_str()) && went == 1 && why == [CHANGED], "two songs, one after the other: {songs}");
    let down = |server: &Server| playlists::shift(server, "pl-1", 1, "a", 2);
    assert_eq!(both(&down, &down), ("bacd".to_string(), 2, vec![]), "moved by the same press twice");
    let add = |server: &Server| playlists::add(server, "pl-1", &ids_of(&["e", "a"]));
    assert_eq!(both(&add, &add), ("abcde".to_string(), 2, vec![]), "put in by the same press twice");
}

#[test]
fn several_songs_are_taken_out_in_one_go_and_put_back_where_they_were() {
    let (navidrome, server, held) = keeping(&["a", "b", "c", "d", "e", "f"]);
    let now = || held.lock().unwrap().join("");
    // The sign-in is one request more.
    playlists::one(&server, &Snapshots::default(), "pl-1").unwrap();
    // In whatever order they were picked, next to each other or not, from the first to the last.
    for (some, left) in [(vec![(5, "e"), (2, "b"), (3, "c")], "adf"), (vec![(1, "a"), (6, "f")], "bcde"), (vec![(1, "a"), (2, "b")], "cdef"), (vec![(5, "e"), (6, "f")], "abcd"), ((1..=6).zip(["a", "b", "c", "d", "e", "f"]).collect(), "")] {
        let before = navidrome.calls().len();
        playlists::take(&server, "pl-1", &placed(&some)).unwrap();
        assert_eq!(now(), left);
        assert_eq!(navidrome.calls().len(), before + 2, "one look, and one request for all of them");
        playlists::back(&server, "pl-1", &placed(&some), None).unwrap();
        assert_eq!(now(), "abcdef", "after {some:?}");
    }
    // One that is not where the page shows it any more: then none goes.
    assert_eq!(playlists::take(&server, "pl-1", &placed(&[(1, "a"), (2, "c")])).unwrap_err(), CHANGED);
    assert_eq!(now(), "abcdef");
    let before = navidrome.calls().len();
    playlists::take(&server, "pl-1", &[]).unwrap();
    playlists::back(&server, "pl-1", &[], None).unwrap();
    assert_eq!(navidrome.calls().len(), before, "nothing picked, nothing asked");
}

#[test]
fn songs_whose_file_is_gone_have_their_places_too() {
    for songs in [&["a", "b", "c", "d", "gone1"][..], &["a", "b", "gone1", "c", "d"], &["a", "b", "c", "d", "gone1", "gone2"], &["a", "gone1", "b", "gone2"]] {
        let (_navidrome, server, held) = keeping(songs);
        let some: Vec<Placed> = songs.iter().enumerate().filter(|(_, song)| ["a", "b"].contains(song)).map(|(n, song)| Placed { at: n + 1, song: song.to_string() }).collect();
        for some in [&some[..1], &some[1..], &some[..]] {
            let taken = playlists::take(&server, "pl-1", some).unwrap();
            assert_eq!(taken, json!({"left": songs.len() - some.len()}));
            playlists::back(&server, "pl-1", some, None).unwrap();
            assert_eq!(*held.lock().unwrap(), songs);
        }
        // And one that is moved to the very end goes behind them.
        playlists::shift(&server, "pl-1", 1, "a", 99).unwrap();
        assert_eq!(held.lock().unwrap().last().unwrap(), "a");
    }
}

/// The answer to a change is lost, and the change is made all the same. The page is told what became of it: what it is told when
/// nothing goes wrong, so that it has an Undo.
#[test]
fn a_change_whose_answer_is_lost_is_looked_for() {
    for how in [Change::Lost, Change::Late] {
        let breaks = Breaks::default();
        let (_navidrome, server, held) = breaking(&["a", "b", "gone", "c", "d"], breaks.clone());
        let now = || held.lock().unwrap().join(" ");
        *breaks.lock().unwrap() = Some((0, how));
        let out = placed(&[(2, "b"), (4, "c")]);
        assert_eq!(playlists::take(&server, "pl-1", &out).unwrap(), json!({"left": 3}), "{how:?}");
        assert_eq!(now(), "a gone d");
        assert!(server.line().up, "Navidrome has answered since");
        playlists::back(&server, "pl-1", &out, Some(3)).unwrap();
        assert_eq!(now(), "a b gone c d");
        assert_eq!(playlists::add(&server, "pl-1", &ids_of(&["d", "e", "f"])).unwrap(), json!({"added": 2, "had": 1}));
        assert_eq!(now(), "a b gone c d e f");
        let ways = [(1, 6, "a"), (4, 7, "c")].map(|(at, to, song)| Moved { from: Placed { at, song: song.to_string() }, to });
        playlists::places(&server, "pl-1", &ways).unwrap();
        assert_eq!(now(), "b gone d e f a c");
    }
    let breaks = Breaks::default();
    let (_navidrome, server, held) = breaking(&[], breaks.clone());
    *breaks.lock().unwrap() = Some((0, Change::Lost));
    assert_eq!(playlists::make(&server, "New", &ids_of(&["a", "b"])).unwrap()["id"], "pl-1");
    assert_eq!(held.lock().unwrap().join(" "), "a b");
}

#[test]
fn a_change_that_was_not_made_is_an_error_and_so_is_one_that_nobody_knows_of() {
    const DOWN: &str = "Navidrome's address answered with HTTP 503.";
    let breaks = Breaks::default();
    let (_navidrome, server, held) = breaking(&["a", "b", "c"], breaks.clone());
    *breaks.lock().unwrap() = Some((0, Change::Refused));
    let now = || held.lock().unwrap().join("");
    assert_eq!(playlists::take(&server, "pl-1", &placed(&[(2, "b")])).unwrap_err(), DOWN);
    assert_eq!(playlists::add(&server, "pl-1", &ids_of(&["d"])).unwrap_err(), DOWN);
    assert_eq!(playlists::shift(&server, "pl-1", 1, "a", 3).unwrap_err(), DOWN);
    assert_eq!(now(), "abc");
    // The line is gone with the answer: that it is not known is said.
    *breaks.lock().unwrap() = Some((0, Change::Gone));
    let why = playlists::take(&server, "pl-1", &placed(&[(2, "b")])).unwrap_err();
    assert!(why.starts_with("couldn't reach Navidrome: ") || why.starts_with("Couldn't reach Navidrome: "), "{why}");
    assert!(why.ends_with(" Whether it was done shows once Navidrome answers again."), "{why}");
    assert!(!server.line().up);
}

/// Pressed again, an Undo that stopped halfway goes on from there: nothing is in the playlist twice, and all is in its place.
#[test]
fn what_stopped_halfway_goes_on_from_there() {
    let out = |how: Change, all: &[&str], some: &[(usize, &str)], through: usize| {
        let breaks = Breaks::default();
        let (_navidrome, server, held) = breaking(all, breaks.clone());
        let left = playlists::take(&server, "pl-1", &placed(some)).unwrap()["left"].as_u64().map(|left| left as usize);
        *breaks.lock().unwrap() = Some((through, how));
        let stopped = playlists::back(&server, "pl-1", &placed(some), left);
        *breaks.lock().unwrap() = None;
        if stopped.is_err() {
            playlists::back(&server, "pl-1", &placed(some), left).unwrap();
        }
        assert_eq!(*held.lock().unwrap(), all, "{some:?}, stopped after {through}, {how:?}");
    };
    const ALL: [&str; 7] = ["a", "b", "c", "a", "d", "b", "e"];
    thread::scope(|all_of_them| {
        for how in [Change::Refused, Change::Lost, Change::Gone] {
            for (all, some) in [
                (&ALL[..], vec![(1, "a")]),
                (&ALL, vec![(4, "a")]),
                (&ALL, vec![(6, "b"), (2, "b")]),
                (&ALL, vec![(3, "c"), (1, "a"), (5, "d"), (7, "e")]),
                (&ALL, (1..=7).zip(ALL).collect()),
                // With the first of the two back, the end is as it was before.
                (&["a", "b", "c", "a"], vec![(1, "a"), (2, "b")]),
            ] {
                all_of_them.spawn(move || (0..=some.len()).for_each(|through| out(how, all, &some, through)));
            }
        }
    });
    // Somebody else put as many in meanwhile: those are not taken for the ones that were to come back.
    let (_navidrome, server, held) = keeping(&["a", "b", "c"]);
    let left = playlists::take(&server, "pl-1", &placed(&[(1, "a")])).unwrap()["left"].as_u64().map(|left| left as usize);
    playlists::add(&server, "pl-1", &ids_of(&["x"])).unwrap();
    playlists::back(&server, "pl-1", &placed(&[(1, "a")]), left).unwrap();
    assert_eq!(held.lock().unwrap().join(""), "abcx");
}

/// The same for several songs that were moved, and for the Undo of that: it is the same with the places the other way round. Also
/// where a song is in the playlist twice, and when it stops again and again.
#[test]
fn songs_that_were_moved_go_on_from_where_that_stopped() {
    type Ways = &'static [(usize, usize)];
    const MOVED: [(&str, Ways); 7] = [
        ("abcdef", &[(2, 4), (3, 5), (6, 6)]),
        ("abcdefgh", &[(1, 6), (2, 7), (3, 8)]),
        ("abcdefgh", &[(6, 1), (7, 2), (8, 3)]),
        ("abcdefgh", &[(2, 5), (5, 6), (8, 7)]),
        ("abcabcab", &[(1, 5), (4, 6), (6, 7)]),
        ("aabaab", &[(1, 4), (4, 5), (5, 6)]),
        ("aaab", &[(1, 3), (2, 4)]),
    ];
    let stops = |how: Change, songs: &str, ways: &[(usize, usize)], through: usize, turns: usize| {
        let (breaks, all) = (Breaks::default(), songs.split("").filter(|song| !song.is_empty()).collect::<Vec<_>>());
        let (_navidrome, server, held) = breaking(&all, breaks.clone());
        let moved = |back: bool| ways.iter().map(|&(at, to)| Moved { from: Placed { at: if back { to } else { at }, song: all[at - 1].to_string() }, to: if back { at } else { to } }).collect::<Vec<_>>();
        playlists::places(&server, "pl-1", &moved(false)).unwrap();
        let there = held.lock().unwrap().join("");
        for (back, ends) in [(true, songs), (false, &there)] {
            for _ in 0..turns {
                *breaks.lock().unwrap() = Some((through, how));
                let stopped = playlists::places(&server, "pl-1", &moved(back));
                *breaks.lock().unwrap() = None;
                if stopped.is_ok() {
                    break;
                }
            }
            if held.lock().unwrap().join("") != ends {
                playlists::places(&server, "pl-1", &moved(back)).unwrap();
            }
            assert_eq!(held.lock().unwrap().join(""), ends, "{songs} {ways:?}, back {back}, stopped {turns} times after {through}, {how:?}");
        }
    };
    thread::scope(|all| {
        for how in [Change::Refused, Change::Lost, Change::Gone] {
            for (songs, ways) in MOVED {
                all.spawn(move || {
                    for (through, turns) in [(1, 1), (2, 1), (0, 2)] {
                        stops(how, songs, ways, through, turns);
                    }
                });
            }
        }
    });
}

#[test]
fn several_songs_are_moved_together_and_back_again() {
    let (navidrome, server, held) = keeping(&["a", "b", "c", "d", "e", "f"]);
    let now = || held.lock().unwrap().join("");
    let moved = |all: &[(usize, usize)], turned: bool| {
        let songs: Vec<String> = held.lock().unwrap().clone();
        all.iter().map(|&(at, to)| if turned { (to, at) } else { (at, to) }).map(|(at, to)| Moved { from: Placed { at, song: songs[at - 1].clone() }, to }).collect::<Vec<_>>()
    };
    // Every pile of the six, in front of every other song and at the end.
    for picked in 1..64_usize {
        let pile: Vec<usize> = (1..=6).filter(|place| picked >> (place - 1) & 1 == 1).collect();
        let rest: Vec<usize> = (1..=6).filter(|place| !pile.contains(place)).collect();
        for gap in 0..=rest.len() {
            let ways: Vec<(usize, usize)> = pile.iter().enumerate().map(|(nth, &at)| (at, gap + nth + 1)).collect();
            let wanted: String = rest[..gap].iter().chain(&pile).chain(&rest[gap..]).map(|place| char::from(b'`' + u8::try_from(*place).unwrap())).collect();
            let before = navidrome.calls().len();
            playlists::places(&server, "pl-1", &moved(&ways, false)).unwrap();
            assert_eq!(now(), wanted, "{ways:?}");
            assert!(navidrome.calls().len() - before <= pile.len() + 2, "no more moves than songs, one look and the sign-in");
            playlists::places(&server, "pl-1", &moved(&ways, true)).unwrap();
            assert_eq!(now(), "abcdef", "back from {ways:?}");
        }
    }
    let stale = vec![Moved { from: Placed { at: 1, song: "b".to_string() }, to: 4 }];
    assert_eq!(playlists::places(&server, "pl-1", &stale).unwrap_err(), CHANGED);
    assert_eq!(now(), "abcdef");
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
