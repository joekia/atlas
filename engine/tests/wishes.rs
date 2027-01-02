//! The wishlist and the new releases: what is told of them for the day it is, and what Atlas is asked to do. Against a
//! pretend Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicU64, Ordering};

use audio_probe::credits::Credits;
use audio_probe::subsonic::Server;
use audio_probe::wishes::{self, Now, Sleeves};
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        Folder(std::env::temp_dir().join(format!("atlas-wishes-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// December 22, 2026, 23:30 in New York: the 23rd already in Greenwich.
const NOW: Now = Now { time: 1_798_000_200, ahead: -300 };

fn id(n: u32) -> String {
    format!("{n:08x}-1111-4111-8111-{n:012x}")
}

fn release(n: u32, title: &str, artist: &str, date: &str, kind: &str, more: Value) -> Value {
    let mut one = json!({"mbid": id(n), "title": title, "artist": artist, "date": date, "type": kind, "secondary": [], "arids": [artist], "owned": null, "wanted": null, "ignored": false});
    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    one
}

/// Mine are Tall Houses, who have a page, and Mira Vale, who has none. Kit is a guest.
fn all() -> Value {
    json!({
        "mine": {"houses": "ar-1", "vale": null},
        "releases": {"ts": NOW.time - 3 * 3600 - 5, "running": false, "groups": [
            release(1, "Far Off", "houses", "2027-04-09", "album", json!({"wanted": "w-far", "owned": "a1", "nd": "al-1"})),
            release(2, "Soon", "kit", "2026-12-25", "ep", json!({})),
            release(3, "Some Day", "vale", "2027", "album", json!({})),
            release(4, "Out Today", "houses", "2026-12-22", "album", json!({})),
            release(5, "Tomorrow", "houses", "2026-12-23", "single", json!({})),
            release(6, "Last Month", "vale", "2026-11-20", "ep", json!({"secondary": ["live"]})),
            release(7, "In October", "houses", "2026-10", "album", json!({"secondary": ["soundtrack"], "owned": "a2", "nd": "al-2"})),
            release(8, "This Year", "houses", "2026", "album", json!({})),
            release(9, "Too Old", "houses", "2026-09-22", "album", json!({})),
            release(10, "Just New", "houses", "2026-09-23", "album", json!({})),
            release(11, "A Guest's", "kit", "2026-12-01", "album", json!({})),
            release(12, "A Guest's Single", "kit", "2026-12-01", "single", json!({})),
            release(13, "Mine Alone", "vale", "2026-12-01", "single", json!({"secondary": ["remix"]})),
            release(14, "On An Album", "houses", "2026-12-02", "single", json!({"song": true})),
            release(15, "Here By Itself", "houses", "2026-12-03", "single", json!({"owned": "a3", "nd": "al-3"})),
            release(16, "Never Mind", "houses", "2026-12-04", "album", json!({"ignored": true})),
            release(17, "Never Mind Either", "kit", "2026-12-04", "single", json!({"ignored": true})),
            release(18, "No Such Day", "houses", "2026-02-31", "album", json!({})),
            json!({"title": "No date at all"}),
        ]},
        "wants": {"deepcrate": {"on": false, "paused": true}, "items": [
            {"id": "w-far", "kind": "album", "artist": "houses", "title": "Far Off", "mbid": id(1), "added": "2026-12-16T00:00:00Z", "have": "a1", "nd": "al-1", "came": NOW.time - 86_400},
            {"id": "w-old", "kind": "album", "artist": "Doom", "title": "Doomsday", "year": "1999", "mbid": id(50), "type": "album", "source": "musicbrainz", "added": "2026-12-19T00:49:30Z", "status": "wanted", "have": null, "dl": {"state": "lost", "label": "No files came through", "finished": true, "retry": "Get another copy"}},
            {"id": "w-mine", "kind": "album", "artist": "Pilots", "title": "Stadium", "mbid": id(51), "added": "2026-12-22T04:00:00Z", "have": null, "hold": true},
            {"id": "w-song", "kind": "song", "artist": "Joji", "title": "Run", "mbid": id(52), "added": "2026-12-23T01:00:00Z", "have": null},
            {"id": "w-clean", "kind": "album", "artist": "Pixies", "title": "Rosa", "why": "replace", "ref": "a437", "was": "al-9", "note": "Clean copy: Track 12 plays 1:19 of 1:43", "source": "doctor", "added": "2026-12-21T06:18:25Z", "have": null},
            {"id": "w-came", "kind": "album", "artist": "Keys", "title": "Rock", "added": "2026-12-01T18:21:07Z", "have": "a200", "nd": "al-5", "came": NOW.time - 3600},
            {"id": "w-clean-came", "kind": "album", "artist": "Friend", "title": "Fall", "why": "replace", "added": "2026-12-18T12:00:00Z", "have": "a9", "nd": "al-7", "came": NOW.time - 5 * 86_400},
            {"id": "w-came-first", "kind": "song", "artist": "Punk", "title": "Harder", "added": "2026-12-20T00:00:00Z", "have": "a7", "nd": "al-6", "came": NOW.time - 5 * 86_400},
            {"id": "w-was-here", "kind": "song", "artist": "Punk", "title": "Better", "added": "2026-12-20T00:00:00Z", "have": "a7", "nd": "al-6", "came": 1_700_000_000},
            {"id": "w-nowhere", "kind": "album", "artist": "Gone", "title": "Gone", "added": "2026-12-01T00:00:00Z", "have": "a8"},
        ]},
    })
}

fn titles(cards: &Value) -> Vec<&str> {
    cards.as_array().unwrap().iter().map(|card| card["title"].as_str().unwrap()).collect()
}

#[test]
fn releases_are_sorted_by_whose_they_are_and_when() {
    let told = wishes::told(&all(), NOW);
    assert_eq!(titles(&told["coming"]), ["Tomorrow", "Soon", "Some Day", "Far Off"], "the next one first, whoever it is by");
    assert_eq!(titles(&told["fresh"]), ["Out Today", "Last Month", "In October", "Just New"], "a year alone says nothing about new");
    assert_eq!(titles(&told["guests"]), ["A Guest's"]);
    assert_eq!(titles(&told["singles"]), ["Mine Alone"], "not one whose song is here, on an album or by itself");
    assert_eq!(titles(&told["ignored"]), ["Never Mind"]);
    let far = &told["coming"][3];
    assert_eq!(
        far,
        &json!({"id": id(1), "title": "Far Off", "artist": "houses", "artist_id": "ar-1", "kind": "Album", "type": "album", "year": "2027", "day": "April 9", "far": "in 108 days", "album": "al-1", "wanted": "w-far"})
    );
    let said = |list: &str| told[list].as_array().unwrap().iter().map(|card| format!("{} {}", card["kind"].as_str().unwrap(), card["day"].as_str().unwrap())).collect::<Vec<_>>();
    assert_eq!(said("fresh"), ["Album Today", "Live EP November 20", "Soundtrack October 2026", "Album September 23"]);
    assert_eq!((said("singles"), &told["singles"][0]["artist_id"]), (vec!["Remix single December 1".to_string()], &Value::Null));
    assert_eq!((told["looked"].as_str(), &told["looking"]), (Some("Atlas looked 3 hours ago"), &json!(false)));
    assert_eq!(told["count"], json!({"wanted": 4, "releases": told["coming"].as_array().unwrap().len() + 4, "arrived": 2}));
}

#[test]
fn with_nobody_known_to_be_mine_everyone_is() {
    let mut all = all();
    all["mine"] = json!({});
    let told = wishes::told(&all, NOW);
    assert_eq!((titles(&told["fresh"]).len(), titles(&told["guests"]).len()), (5, 0));
}

#[test]
fn what_is_wanted_says_how_it_stands_and_what_came_is_told_apart() {
    let mut all = all();
    let lines = |told: &Value| told["wants"].as_array().unwrap().iter().map(|one| format!("{}: {}", one["title"].as_str().unwrap(), one["line"].as_str().unwrap())).collect::<Vec<_>>();
    let told = wishes::told(&all, NOW);
    assert_eq!(told["hunting"], false);
    assert_eq!(lines(&told), ["Run: Added today", "Stadium: Added yesterday", "Rosa: A clean copy. Track 12 plays 1:19 of 1:43", "Doomsday: Added 4 days ago"]);
    let clean = &told["wants"][2];
    assert_eq!((&clean["album"], &clean["sleeve"]), (&json!("al-9"), &Value::Null), "the cover of the copy that is here");
    assert_eq!(clean["again"], json!({"kind": "album", "artist": "Pixies", "title": "Rosa", "source": "doctor", "note": "Clean copy: Track 12 plays 1:19 of 1:43", "why": "replace", "ref": "a437"}));
    assert_eq!((&told["wants"][0]["sleeve"], &told["wants"][3]["sleeve"]), (&Value::Null, &json!(id(50))), "a song's id has no cover");

    // What came, the last one first. Not what was here long before it was wanted, or an album with only some songs out.
    let came = told["arrived"].as_array().unwrap();
    assert_eq!(titles(&told["arrived"]), ["Rock", "Fall"]);
    assert_eq!((&came[0]["album"], &came[0]["day"], &came[0]["came"], &came[0]["when"]), (&json!("al-5"), &json!("Today"), &json!(NOW.time - 3600), &json!("The last 7 days")));

    // With deepcrate at work, its own words. And one that comes out later says when.
    all["wants"]["deepcrate"] = json!({"on": true, "paused": false});
    all["releases"]["groups"][1]["wanted"] = "w-mine".into();
    let told = wishes::told(&all, NOW);
    assert_eq!((&told["hunting"], &lines(&told)[1], &lines(&told)[3]), (&json!(true), &"Stadium: Comes out Friday".to_string(), &"Doomsday: No files came through".to_string()));
    all["releases"]["groups"][1]["wanted"] = Value::Null;
    // Of one it is only the year that is known.
    all["releases"]["groups"][2]["wanted"] = "w-mine".into();
    assert_eq!(lines(&wishes::told(&all, NOW))[1], "Stadium: Comes out in 2027");
    all["releases"]["groups"][2]["wanted"] = Value::Null;
    assert_eq!(lines(&wishes::told(&all, NOW))[1], "Stadium: Added yesterday");
}

#[test]
fn each_is_on_a_list_with_a_mark_for_how_it_stands() {
    let mut all = all();
    all["wants"]["deepcrate"] = json!({"on": true, "paused": false});
    let told = |all: &Value| {
        let told = wishes::told(all, NOW);
        told["wants"].as_array().unwrap().iter().map(|one| [&one["title"], &one["list"], &one["stands"], &one["line"]].map(|part| part.as_str().unwrap().to_string()).join(" | ") + if one["retry"] == true { " | again" } else { "" }).collect::<Vec<_>>()
    };
    assert_eq!(
        told(&all),
        ["Run | theirs |  | Added today", "Stadium | mine |  | Added yesterday", "Rosa | clean |  | A clean copy. Track 12 plays 1:19 of 1:43", "Doomsday | theirs | wrong | No files came through | again"]
    );

    // What says no more than since when it is wanted says so.
    assert_eq!(wishes::told(&all, NOW)["wants"].as_array().unwrap().iter().map(|one| one["quiet"] == true).collect::<Vec<_>>(), [true, true, false, false]);

    // On its way, and in the Inbox: before the others, whenever they were added.
    let items = |all: &mut Value, at: usize, download: Value| all["wants"]["items"][at]["dl"] = download;
    items(&mut all, 1, json!({"state": "downloading", "label": "Downloading 40%", "pct": 40}));
    items(&mut all, 4, json!({"state": "inbox", "label": "In your Inbox. Import it there", "finished": true}));
    items(&mut all, 3, json!({"state": "waiting", "label": "Waiting for deepcrate's next run (hourly)"}));
    assert_eq!(told(&all)[..3], ["Rosa | clean | here | Waits in your Inbox", "Doomsday | theirs | moving | Downloading 40%", "Run | theirs |  | Waiting for deepcrate's next run (hourly)"]);
    assert_eq!(wishes::told(&all, NOW)["wants"][1]["far"], 0.4);

    // Deleted in the Inbox instead of imported: his to find, and deepcrate isn't asked again.
    items(&mut all, 2, json!({"state": "dropped", "label": "Downloaded, then deleted", "finished": true, "retry": "Get another copy"}));
    assert_eq!(told(&all)[3], "Stadium | mine |  | You deleted its download in the Inbox");
    // Just imported: the time it was is put in Atlas's words.
    items(&mut all, 3, json!({"state": "imported", "label": "Imported {when}. The Library lists it a few minutes later", "at": NOW.time - 90, "finished": true}));
    assert!(told(&all).contains(&"Run | theirs |  | Imported a minute ago. The Library lists it a few minutes later".to_string()));

    // With deepcrate switched off, what already came in is still told, and nothing else of it.
    all["wants"]["deepcrate"] = json!({"on": true, "paused": true});
    items(&mut all, 1, json!({"state": "failed", "label": "Didn't download", "retry": "Try again"}));
    assert_eq!((told(&all)[0].as_str(), told(&all).last().unwrap().as_str()), ("Rosa | clean | here | Waits in your Inbox", "Doomsday | theirs |  | Added 4 days ago"));
}

#[test]
fn an_artist_s_best_known_songs_are_here_or_can_be_wanted() {
    let (is, server, _folder, credits) = nas();
    let top = |name: &str, album: &str| wishes::top(&server, &credits, name, &[album.to_string()]);
    let told = top("Tall Houses", "al-1").unwrap();
    let songs = told["songs"].as_array().unwrap();
    assert_eq!(songs.len(), 3, "one that the library has no more is left out: {songs:?}");
    assert_eq!((&songs[0]["song"]["id"], &songs[0]["song"]["album_id"]), (&json!("s-1"), &json!("al-1")));
    assert_eq!(songs[1], json!({"release": {"id": id(12), "title": "Not here", "artist": "Tall Houses", "of": "Later", "kind": "song", "wanted": null}}));
    assert_eq!((&songs[2]["release"]["id"], &songs[2]["release"]["wanted"]), (&Value::Null, &json!("w-9")));
    // Without a token, and for an artist nobody knows, there is nothing to say. That it is busy is said.
    assert_eq!((top("No Token", "al-4"), top("Mira Vale", "al-3")), (Ok(Value::Null), Ok(Value::Null)));
    assert_eq!(top("Busy", "al-5"), Err("Atlas says: ListenBrainz is busy.".to_string()));
    // The song goes on the wishlist as a song, with its album's name.
    wishes::want(&server, &json!({"id": id(12), "title": "Not here", "artist": "Tall Houses", "album": "Later", "kind": "song", "source": "top-songs"})).unwrap();
    assert_eq!(sent(&is), [json!({"action": "add", "kind": "song", "title": "Not here", "artist": "Tall Houses", "album": "Later", "mbid": id(12), "source": "top-songs"})]);
}

/// A song that could not be asked for is not one that is gone: it is asked for once more, and a list with a hole never comes.
#[test]
fn best_known_songs_have_no_holes() {
    static ASKED: AtomicU64 = AtomicU64::new(0);
    static LATER: AtomicU64 = AtomicU64::new(1);
    let is = FakeNavidrome::start(|call: &Call| match (call.path.as_str(), call.param("id")) {
        ("/atlas/api/credits", _) => Reply::json(&json!({"v": 1, "people": [], "what": [], "albums": [], "songs": {}, "artists": [{"id": id(77), "name": "Tall Houses", "albums": ["al-1"]}]}).to_string()),
        (path, _) if path.contains("topsongs") => {
            let songs = ["s-1", "s-gone", "s-2"].map(|song| json!({"mbid": id(1), "title": song, "nd": song}));
            Reply::json(&json!({"songs": songs}).to_string())
        }
        ("/rest/getSong", Some("s-gone")) => Reply::refused(70, "not found"),
        // It answers the second time it is asked, and later not at all.
        ("/rest/getSong", Some("s-2")) if ASKED.fetch_add(1, Ordering::SeqCst) != LATER.load(Ordering::SeqCst) => Reply::page(502, "text/plain", b"busy"),
        ("/rest/getSong", Some(song)) => Reply::ok(&format!(r#""song":{{"id":"{song}","title":"{song}"}}"#)),
        _ => Reply::page(404, "application/json", b"{}"),
    });
    let (server, folder, credits) = (Server::new(&is.base, "joey-test", "zebra-7").unwrap(), Folder::new(), Credits::default());
    credits.open(folder.0.join("credits"));
    let top = || wishes::top(&server, &credits, "Tall Houses", &["al-1".to_string()]);
    let songs: Vec<Value> = top().unwrap()["songs"].as_array().unwrap().iter().map(|one| one["song"]["id"].clone()).collect();
    assert_eq!(songs, ["s-1", "s-2"]);
    LATER.store(u64::MAX, Ordering::SeqCst);
    assert_eq!(top(), Err("Navidrome's address answered with HTTP 502.".to_string()));
}

#[test]
fn when_atlas_looked_is_said_in_words() {
    let mut all = all();
    for (ago, words) in [(60, "less than an hour ago"), (3700, "an hour ago"), (47 * 3600, "47 hours ago"), (3 * 86_400, "3 days ago")] {
        all["releases"]["ts"] = (NOW.time - ago).into();
        assert_eq!(wishes::told(&all, NOW)["looked"], format!("Atlas looked {words}"));
    }
    all["releases"]["ts"] = 0.into();
    assert_eq!(wishes::told(&all, NOW)["looked"], "Atlas has not looked for new releases yet");
}

fn nas() -> (FakeNavidrome, Server, Folder, Credits) {
    let is = FakeNavidrome::start(|call: &Call| {
        let said: Value = serde_json::from_slice(&call.body).unwrap_or_default();
        match (call.request_line.split(' ').next().unwrap(), call.path.as_str()) {
            ("GET", "/atlas/api/releases") => Reply::json(&all()["releases"].to_string()),
            ("GET", "/atlas/api/wants") => Reply::json(&all()["wants"].to_string()),
            ("GET", "/atlas/api/credits") => Reply::json(
                &json!({"v": 1, "people": [], "what": [], "albums": [], "songs": {},
                    "artists": [{"id": id(77), "name": "Tall Houses", "albums": ["al-1", "al-2"]}, {"id": "vale", "name": "Mira Vale", "albums": ["al-3"]}, {"id": id(78), "name": "No Token", "albums": ["al-4"]}, {"id": id(79), "name": "Busy", "albums": ["al-5"]}]})
                .to_string(),
            ),
            ("GET", path) if path.contains("getArtists") => {
                Reply::json(r#"{"subsonic-response":{"status":"ok","version":"1.16.1","artists":{"index":[{"name":"T","artist":[{"id":"ar-1","name":"Tall Houses","albumCount":2}]}]}}}"#)
            }
            ("GET", path) if path == format!("/atlas/api/mb/artist/{}/albums", id(77)) => {
                let one = |n: u32, title: &str, year: &str, kind: &str, more: Value| {
                    let mut one = json!({"mbid": id(n), "title": title, "artist": "Tall Houses", "year": year, "type": kind, "secondary": [], "owned": null, "wanted": null});
                    one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
                    one
                };
                Reply::json(
                    &json!({"mbid": id(77), "name": "Tall Houses", "groups": [
                        one(1, "First", "1999", "album", json!({"owned": "a1", "nd": "al-1"})), one(2, "Early", "1997", "ep", json!({})), one(3, "Later", "2008", "album", json!({"wanted": "w-3"})),
                        one(4, "At Home", "2001", "album", json!({"secondary": ["live"]})), one(5, "The Film", "2003", "album", json!({"secondary": ["soundtrack"]})),
                        one(6, "A Song", "1999", "single", json!({"song": true})), one(7, "Another", "2000", "single", json!({})), one(8, "Undated", "", "album", json!({})),
                    ]})
                    .to_string(),
                )
            }
            ("GET", path) if path == format!("/atlas/api/topsongs/{}", id(77)) => Reply::json(
                &json!({"artist": id(77), "at": 1, "songs": [
                    {"mbid": id(11), "title": "Here", "artist": "Tall Houses", "album": "First", "ms": 200_000, "plays": 900, "nd": "s-1", "owned": "a", "ownedAlbum": "b", "wanted": null},
                    {"mbid": id(12), "title": "Not here", "artist": "Tall Houses", "album": "Later", "ms": 1, "plays": 800, "nd": null, "owned": null, "ownedAlbum": null, "wanted": null},
                    {"mbid": id(13), "title": "Gone since", "artist": "Tall Houses", "album": "", "ms": 1, "plays": 700, "nd": "s-gone", "owned": null, "ownedAlbum": null, "wanted": null},
                    {"mbid": "no id", "title": "Wanted", "artist": "Tall Houses & Mira Vale", "album": "", "ms": 1, "plays": 600, "nd": null, "owned": null, "ownedAlbum": null, "wanted": "w-9"},
                ]})
                .to_string(),
            ),
            ("GET", path) if path == format!("/atlas/api/topsongs/{}", id(78)) => Reply::page(409, "application/json", br#"{"why":"token","error":"Atlas has no ListenBrainz token yet."}"#),
            ("GET", path) if path == format!("/atlas/api/topsongs/{}", id(79)) => Reply::page(503, "application/json", br#"{"why":"later","error":"ListenBrainz is busy."}"#),
            ("GET", path) if path.contains("getSong") && call.param("id").as_deref() == Some("s-1") => {
                Reply::json(r#"{"subsonic-response":{"status":"ok","version":"1.16.1","song":{"id":"s-1","title":"Here","artist":"Tall Houses","artistId":"ar-1","album":"First","albumId":"al-1","duration":200}}}"#)
            }
            ("GET", path) if path.contains("getSong") => Reply::refused(70, "not found"),
            ("POST", "/atlas/api/wants") if said["title"] == "Full" => Reply::page(400, "application/json", br#"{"error":"the wishlist is full (5,000 items)"}"#),
            ("POST", "/atlas/api/wants") if said["action"] == "retry" => Reply::json(r#"{"ok":true,"msg":"deepcrate will look for another copy of Doomsday."}"#),
            ("POST", "/atlas/api/wants") => Reply::json(r#"{"ok":true,"already":false,"item":{"id":"w-new"}}"#),
            ("POST", "/atlas/api/releases") if said["action"] == "check" => Reply::page(202, "application/json", br#"{"ok":true}"#),
            ("POST", "/atlas/api/releases") => Reply::json(r#"{"ok":true,"ignored":1}"#),
            ("GET", path) if path == format!("/atlas/api/caa/{}", id(1)) => Reply::page(200, "image/jpeg", format!("cover {}", call.param("s").unwrap()).as_bytes()),
            ("GET", path) if path == format!("/atlas/api/caa/{}", id(2)) => Reply::page(502, "application/json", br#"{"error":"Cover Art Archive didn't answer"}"#),
            ("GET", "/atlas/plcovers/am2.jpg") => Reply::page(200, "image/jpeg", b"a playlist's"),
            ("GET", path) if path == format!("/atlas/api/caa/{}", id(3)) => Reply::page(200, "text/html", b"<p>something else"),
            _ => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
        }
    });
    let (server, folder, credits) = (Server::new(&is.base, "joey-test", "zebra-7").unwrap(), Folder::new(), Credits::default());
    credits.open(folder.0.join("credits"));
    (is, server, folder, credits)
}

fn sent(is: &FakeNavidrome) -> Vec<Value> {
    is.calls().iter().filter(|call| call.request_line.starts_with("POST")).map(|call| serde_json::from_slice(&call.body).unwrap()).collect()
}

#[test]
fn atlas_is_asked_for_both_lists_and_who_is_in_the_library() {
    let (_is, server, _folder, credits) = nas();
    let all = wishes::ask(&server, &credits).unwrap();
    assert_eq!(all["mine"], json!({id(77): "ar-1", id(78): null, id(79): null, "vale": null}));
    assert_eq!((all["releases"]["groups"].as_array().unwrap().len(), all["wants"]["items"].as_array().unwrap().len()), (19, 10));
}

#[test]
fn an_artist_s_page_can_show_what_is_not_here() {
    let (is, server, _folder, credits) = nas();
    let missing = wishes::missing(&server, &credits, "Tall Houses", &["al-1".to_string(), "al-2".to_string()]).unwrap();
    assert_eq!((titles(&missing["albums"]), titles(&missing["others"]), titles(&missing["singles"])), (vec!["Later", "The Film", "Early", "Undated"], vec!["At Home"], vec!["Another"]));
    assert_eq!((&missing["albums"][0]["wanted"], &missing["albums"][0]["day"], &missing["others"][0]["kind"]), (&json!("w-3"), &json!("2008"), &json!("Live album")));
    // An artist MusicBrainz has no id for, and one Atlas doesn't know: nobody is asked.
    let asked = is.calls().len();
    assert_eq!(wishes::missing(&server, &credits, "Mira Vale", &["al-3".to_string()]), Ok(Value::Null));
    assert_eq!(wishes::missing(&server, &credits, "Nobody", &["al-99".to_string()]), Ok(Value::Null));
    assert_eq!(is.calls().len(), asked);
}

#[test]
fn wanting_and_no_longer_wanting() {
    let (is, server, _folder, _credits) = nas();
    let card = &wishes::told(&all(), NOW)["fresh"][0];
    assert_eq!(wishes::want(&server, card), Ok(json!({"id": "w-new"})));
    // Something that was on the list goes back as it was.
    let clean = &wishes::told(&all(), NOW)["wants"][2];
    wishes::want(&server, &clean["again"]).unwrap();
    wishes::unwant(&server, "w-new").unwrap();
    assert_eq!(wishes::want(&server, &json!({"kind": "Album", "title": "Full", "artist": "x", "id": id(1)})), Err("Atlas says: the wishlist is full (5,000 items)".to_string()));
    let sent = sent(&is);
    assert_eq!(sent[0], json!({"action": "add", "kind": "album", "artist": "houses", "title": "Out Today", "year": "2026", "mbid": id(4), "type": "album", "source": "releases"}));
    assert_eq!((&sent[1]["why"], &sent[1]["ref"], &sent[1]["source"], &sent[1]["mbid"]), (&json!("replace"), &json!("a437"), &json!("doctor"), &Value::Null));
    assert_eq!(sent[2], json!({"action": "remove", "id": "w-new"}));
}

/// Joey, Dec 30, 2026, of the songs heard on this day in other years: "Give an option to add the song (Bookmark glyph)".
#[test]
fn songs_that_were_heard_know_whether_they_are_wanted() {
    let is = FakeNavidrome::start(|_: &Call| {
        let one = |id: &str, kind: &str, title: &str, have: Value| json!({"id": id, "kind": kind, "artist": "New Order", "title": title, "have": have});
        Reply::json(&json!({"items": [one("w-1", "song", "Blue Monday", Value::Null), one("w-2", "album", "Movement", Value::Null), one("w-3", "song", "Ceremony", json!("a7"))]}).to_string())
    });
    let server = Server::new(&is.base, "joey-test", "zebra-7").unwrap();
    let song = |artist: &str, title: &str| json!({"artist": artist, "title": title});
    // As the wishlist has it, as another service writes it, somebody else's, an album by that name, one that came in, and one with no name.
    let songs = [song("New Order", "Blue Monday"), song("NEW ORDER", "Blue\u{2010}Monday"), song("Orgy", "Blue Monday"), song("New Order", "Movement"), song("New Order", "Ceremony"), json!({})];
    assert_eq!(wishes::wanted(&server, &songs), Ok(json!(["w-1", "w-1", null, null, null, null])));
    assert_eq!(is.calls().len(), 1, "one question for all of them");
}

#[test]
fn one_can_be_handed_over_and_looked_for_once_more() {
    let (is, server, _folder, _credits) = nas();
    wishes::hand_over(&server, "w-old", true).unwrap();
    wishes::hand_over(&server, "w-old", false).unwrap();
    assert_eq!(wishes::try_again(&server, "w-old"), Ok(json!({"said": "deepcrate will look for another copy of Doomsday."})));
    assert_eq!(sent(&is), [json!({"action": "hold", "id": "w-old", "on": true}), json!({"action": "hold", "id": "w-old", "on": false}), json!({"action": "retry", "id": "w-old"})]);
}

#[test]
fn a_release_can_be_left_out_and_atlas_can_look_again() {
    let (is, server, _folder, _credits) = nas();
    let card = &wishes::told(&all(), NOW)["fresh"][0];
    wishes::ignore(&server, card, true).unwrap();
    wishes::ignore(&server, card, false).unwrap();
    wishes::look_again(&server).unwrap();
    let sent = sent(&is);
    assert_eq!(sent[0], json!({"action": "ignore", "mbid": id(4), "artist": "houses", "title": "Out Today"}));
    assert_eq!((&sent[1]["action"], &sent[2]), (&json!("unignore"), &json!({"action": "check"})));
}

#[test]
fn a_cover_is_fetched_once_in_the_size_that_is_shown() {
    let (is, server, folder, _credits) = nas();
    let sleeves = Sleeves::default();
    let of = |n: u32, size: &str| {
        let answer = sleeves.answer(&server, &format!("/sleeve/{}/{size}", id(n)));
        (answer.status, String::from_utf8(answer.body).unwrap())
    };
    assert_eq!(of(1, "500").0, 404, "there is no folder yet");
    let dir = folder.0.join("sleeves");
    std::fs::create_dir_all(&dir).unwrap();
    let (old, other) = (dir.join(format!("{}-500.jpg", id(9))), dir.join("notes.txt"));
    for file in [&old, &other] {
        let file = std::fs::File::create(file).unwrap();
        file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(61 * 86_400)).unwrap();
    }
    sleeves.open(dir);
    assert!(!old.exists() && other.exists(), "only an old cover is let go of");
    assert_eq!([of(1, "500"), of(1, "1200"), of(1, "500")], [(200, "cover 500".into()), (200, "cover 1200".into()), (200, "cover 500".into())]);
    let asked = is.calls().len();
    assert_eq!(asked, 2);
    assert_eq!((of(4, "500").0, of(2, "500").0, of(3, "500").0), (404, 502, 502), "none, no answer, and no picture");
    assert_eq!(sleeves.bytes(&server, &format!("/sleeve/{}/500", id(1))), Ok(b"cover 500".to_vec()));
    assert_eq!(sleeves.bytes(&server, &format!("/sleeve/{}/500", id(4))), Err("Nobody has a cover of it.".to_string()));
    let asked = is.calls().len();
    for path in ["/sleeve/../500", "/sleeve/", "/sleeve/x/500", "/sleeve"] {
        assert_eq!(sleeves.answer(&server, path).status, 404);
    }
    assert_eq!((of(1, "250").0, of(1, "../500").0, is.calls().len()), (404, 404, asked));
    // The cover of a playlist from Apple Music, by the mark that changes with it.
    for (path, status) in [("/sleeve/am2/v67a1", 200), ("/sleeve/am2/v67a1", 200), ("/sleeve/am2/v", 404), ("/sleeve/am.2/v1", 404), ("/sleeve/am2/v1/..", 404)] {
        assert_eq!(sleeves.answer(&server, path).status, status, "{path}");
    }
    assert_eq!(is.calls()[asked..].iter().map(|call| (call.path.clone(), call.param("v").unwrap().to_string())).collect::<Vec<_>>(), [("/atlas/plcovers/am2.jpg".to_string(), "67a1".to_string())]);
    assert!(wishes::is_sleeve("/sleeve/x/500") && !wishes::is_sleeve("/cover/x"));
}
