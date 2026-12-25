//! The playlists from Apple Music that are not in Navidrome yet, against a pretend Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use audio_probe::subsonic::Server;
use audio_probe::{imports, playlists};
use common::*;
use serde_json::{Value, json};

fn list(id: &str, name: &str, n: u32, have: u32, modified: &str, more: Value) -> Value {
    let mut list = json!({"id": id, "name": name, "source": "Apple Music", "n": n, "have": have, "modified": modified, "nd": {"on": false}, "art": null, "faces": [], "within": null});
    list.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    list
}

fn atlas(lists: Vec<Value>) -> (FakeNavidrome, Server) {
    let is = FakeNavidrome::start(move |call| match (call.request_line.split(' ').next().unwrap(), call.path.as_str()) {
        ("GET", "/rest/getPlaylists") => Reply::ok(r#""playlists":{}"#),
        ("GET", "/atlas/api/playlist-folders") => Reply::json(r#"{"v":0,"folders":[],"in":{}}"#),
        ("GET", "/atlas/api/playlists") if lists.is_empty() => Reply::page(502, "text/html", b"<p>Bad gateway"),
        ("GET", "/atlas/api/playlists") => Reply::json(&json!({"playlists": lists, "removed": [], "built": true}).to_string()),
        ("GET", "/atlas/api/playlists/am1") => {
            let songs = json!([{"title": "505", "artist": "Arctic Monkeys", "album": "Favourite Worst Nightmare", "state": "have"}, {"title": "Sudno", "artist": "Molchat Doma", "album": "Etazhi", "state": "missing"}]);
            Reply::json(&list("am1", "Rock", 2, 1, "2024-10-17", json!({"items": songs})).to_string())
        }
        ("POST", "/atlas/api/playlists") => {
            let sent: Value = serde_json::from_slice(&call.body).unwrap();
            if sent["ids"] == json!(["nope"]) { Reply { status: 400, ..Reply::json(r#"{"error":"That playlist isn't there any more."}"#) } } else { Reply::json(&json!({"ok": true, "ids": sent["ids"]}).to_string()) }
        }
        _ => Reply { status: 404, ..Reply::json(r#"{"error":"That playlist isn't there."}"#) },
    });
    let server = Server::new(&is.base, "joey", "open-sesame-42").unwrap();
    (is, server)
}

#[test]
fn what_waits_is_listed_with_copies_behind_the_one_that_has_all_their_songs() {
    let on = |copy: Value| json!({"nd": copy});
    let (_is, server) = atlas(vec![
        list("am5", "rock", 30, 0, "2024-12-01", json!({"within": "am1"})),
        list("am1", "Rock", 34, 12, "2024-10-17", json!({"art": "plcovers/am1.jpg?v=67a1", "faces": ["a", "b"]})),
        list("am2", "Calm", 1, 1, "2023-01-02", json!({})),
        list("am9", "Rock", 20, 20, "2024-12-24", json!({"within": "am1"})),
        list("am3", "Being made", 3, 1, "", on(json!({"on": true, "waiting": true}))),
        list("am4", "Did not go", 3, 1, "", on(json!({"on": true, "error": "Navidrome: no room"}))),
        list("am6", "No sign-in", 3, 1, "", on(json!({"on": true, "off": true}))),
        list("am7", "In Navidrome", 3, 1, "", on(json!({"on": true, "id": "x", "count": 1}))),
        list("am8", "Deleted there", 3, 1, "", on(json!({"on": true, "gone": "2024-01-01"}))),
        list("sp1", "From Spotify", 3, 1, "", json!({"source": "Spotify"})),
    ]);
    let page = imports::waiting(&server).unwrap();
    let ids: Vec<_> = page["lists"].as_array().unwrap().iter().map(|list| list["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["am3", "am2", "am4", "am6", "am1", "am9", "am5"]);
    assert_eq!((&page["left"], &page["copies"]), (&json!(4), &json!(["am9", "am5"])));
    assert_eq!(
        page["lists"][4],
        json!({"id": "am1", "name": "Rock", "here": 12, "line": ["34 songs", "12 here", "Changed Oct 17, 2024"], "copy": false, "stands": "", "said": "", "art": "/sleeve/am1/v67a1", "faces": ["mf-a", "mf-b"]})
    );
    let of = |n: usize| (page["lists"][n]["line"].clone(), page["lists"][n]["stands"].as_str().unwrap(), page["lists"][n]["said"].as_str().unwrap());
    assert_eq!(of(0), (json!(["3 songs", "1 here"]), "moving", "On its way to your playlists"));
    assert_eq!(of(1).0, json!(["1 song", "All here", "Changed Jan 2, 2023"]));
    assert_eq!((of(2).1, of(2).2), ("wrong", "Not made yet. Navidrome: no room. Library Doctor tries again in a few minutes"));
    assert_eq!((of(3).1, of(3).2), ("wrong", "Library Doctor has no sign-in for Navidrome, so it can't make it"));
    assert_eq!(of(6).0, json!(["30 songs", "None here yet", "Changed Dec 1, 2024"]));
    // The page of all playlists knows how many there are, and nothing when Atlas can't be asked.
    assert_eq!(playlists::shelf(&server).unwrap()["imports"], 7);
    let (_is, server) = atlas(Vec::new());
    assert_eq!(playlists::shelf(&server).unwrap()["imports"], Value::Null);
    assert!(imports::waiting(&server).is_err());
}

#[test]
fn an_older_atlas_that_knows_no_copies_will_do() {
    let mut old = list("am1", "Rock", 2, 0, "x", json!({}));
    for part in ["art", "faces", "within"] {
        old.as_object_mut().unwrap().remove(part);
    }
    let (_is, server) = atlas(vec![old]);
    let page = imports::waiting(&server).unwrap();
    assert_eq!(page["lists"][0], json!({"id": "am1", "name": "Rock", "here": 0, "line": ["2 songs", "None here yet"], "copy": false, "stands": "", "said": "", "art": null, "faces": []}));
}

#[test]
fn one_is_opened_brought_in_deleted_and_put_back() {
    let (is, server) = atlas(Vec::new());
    let page = imports::one(&server, "am1").unwrap();
    assert_eq!((&page["name"], &page["line"][0]), (&json!("Rock"), &json!("2 songs")));
    assert_eq!(page["songs"][1], json!({"title": "Sudno", "artist": "Molchat Doma", "album": "Etazhi", "here": false}));
    assert_eq!(imports::one(&server, "am7/../x").unwrap_err(), "Atlas says: That playlist isn't there.");
    let ids = ["am1".to_string(), "am2".to_string()];
    let asked = is.calls().len();
    assert_eq!(imports::bring(&server, &ids).unwrap(), json!({"ids": ids}));
    assert_eq!(imports::delete(&server, &ids).unwrap(), json!({"ids": ids}));
    imports::put_back(&server, &ids).unwrap();
    let sent: Vec<Value> = is.calls()[asked..].iter().map(|call| serde_json::from_slice(&call.body).unwrap()).collect();
    assert_eq!(sent, ["import", "remove", "restore"].map(|action| json!({"action": action, "ids": ids})));
    assert_eq!(imports::bring(&server, &["nope".to_string()]).unwrap_err(), "Atlas says: That playlist isn't there any more.");
}
