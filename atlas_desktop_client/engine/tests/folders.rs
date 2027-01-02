//! Folders for playlists, against a pretend Atlas that keeps them as the real one does.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::{Arc, Mutex};

use audio_probe::folders;
use audio_probe::playlists;
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

struct Atlas {
    kept: Mutex<Value>,
    /// How many saves are to find that somebody else saved first, and what that somebody does.
    butting_in: Mutex<usize>,
}

fn atlas(folders: Value, held: Value) -> (FakeNavidrome, Server, Arc<Atlas>) {
    let atlas = Arc::new(Atlas { kept: Mutex::new(json!({"v": 4, "folders": folders, "in": held})), butting_in: Mutex::new(0) });
    let theirs = atlas.clone();
    let fake = FakeNavidrome::start(move |call| {
        let mut kept = theirs.kept.lock().unwrap();
        match (call.request_line.split(' ').next().unwrap(), call.path.as_str()) {
            ("GET", "/atlas/api/playlist-folders") => Reply::json(&kept.to_string()),
            ("POST", "/atlas/api/playlist-folders") => {
                let mut butting = theirs.butting_in.lock().unwrap();
                if *butting > 0 {
                    *butting -= 1;
                    let v = kept["v"].as_u64().unwrap() + 1;
                    kept["v"] = json!(v);
                    kept["folders"].as_array_mut().unwrap().push(json!({"id": format!("other{v}"), "name": "Other", "parent": null}));
                }
                let sent: Value = serde_json::from_slice(&call.body).unwrap();
                if sent["v"] != kept["v"] {
                    return Reply::page(409, "application/json", kept.to_string().as_bytes());
                }
                *kept = json!({"v": sent["v"].as_u64().unwrap() + 1, "folders": sent["folders"], "in": sent["in"]});
                Reply::json(&kept.to_string())
            }
            (_, "/rest/getPlaylists") => Reply::ok(r#""playlists":{"playlist":[{"id":"p1","name":"One"},{"id":"p2","name":"Two"},{"id":"p3","name":"Three"}]}"#),
            (_, "/rest/deletePlaylist") => Reply::ok(r#""x":1"#),
            _ => Reply::page(404, "text/plain", b"no"),
        }
    });
    let server = Server::new(&fake.base, "joey", "open-sesame-42").unwrap();
    (fake, server, atlas)
}

fn folder(id: &str, parent: Option<&str>) -> Value {
    json!({"id": id, "name": id.to_uppercase(), "parent": parent})
}

impl Atlas {
    /// The folders as "a", "b<a" (b is in a), and the playlists as "p1:b".
    fn now(&self) -> String {
        let kept = self.kept.lock().unwrap();
        let folders = kept["folders"].as_array().unwrap().iter().map(|one| match one["parent"].as_str() {
            Some(parent) => format!("{}<{parent}", one["id"].as_str().unwrap()),
            None => one["id"].as_str().unwrap().to_string(),
        });
        let held = kept["in"].as_object().unwrap().iter().map(|(list, folder)| format!("{list}:{}", folder.as_str().unwrap()));
        folders.chain(held).collect::<Vec<_>>().join(" ")
    }
}

#[test]
fn a_folder_is_made_renamed_and_filled() {
    let (fake, server, atlas) = atlas(json!([]), json!({}));
    let made = folders::make(&server, "  Late \n night", None).unwrap();
    let id = made["id"].as_str().unwrap().to_string();
    assert!(id.len() <= 40 && id.bytes().all(|byte| byte.is_ascii_alphanumeric()), "Atlas takes ids like this: {id}");
    assert_eq!(atlas.kept.lock().unwrap()["folders"], json!([{"id": id, "name": "Late night", "parent": null}]));
    folders::make(&server, "Inside", Some(&id)).unwrap();
    folders::rename(&server, &id, "Night").unwrap();
    folders::put(&server, "p1", Some(&id)).unwrap();
    let kept = atlas.kept.lock().unwrap().clone();
    assert_eq!((&kept["v"], &kept["folders"][0]["name"], &kept["folders"][1]["parent"], &kept["in"]), (&json!(8), &json!("Night"), &json!(id), &json!({"p1": id})));
    let calls = fake.calls().len();
    folders::put(&server, "p1", Some(&id)).unwrap();
    assert_eq!(fake.calls().len(), calls + 1, "nothing changed, nothing sent");
    assert_eq!(folders::make(&server, " ", None).unwrap_err(), "Give it a name first.");
    for said in [folders::make(&server, "x", Some("zz")), folders::rename(&server, "zz", "x"), folders::shift(&server, "zz", None), folders::delete(&server, "zz"), folders::put(&server, "p1", Some("zz"))] {
        assert_eq!(said.unwrap_err(), "That folder isn't there any more.");
    }
    // Atlas stands beside Navidrome and gets no sign-in.
    assert!(fake.calls().iter().all(|call| !format!("{call:?}").contains("joey")));
}

#[test]
fn a_folder_moves_with_what_is_in_it_but_never_into_itself() {
    let (_fake, server, atlas) = atlas(json!([folder("a", None), folder("b", Some("a")), folder("c", Some("b")), folder("d", None)]), json!({"p1": "c"}));
    for inside in ["a", "b", "c"] {
        assert_eq!(folders::shift(&server, "a", Some(inside)).unwrap_err(), "A folder can't go into itself.");
    }
    folders::shift(&server, "b", Some("d")).unwrap();
    assert_eq!(atlas.now(), "a b<d c<b d p1:c");
    folders::shift(&server, "b", None).unwrap();
    assert_eq!(atlas.now(), "a b c<b d p1:c");
}

#[test]
fn folders_go_eight_deep_and_no_deeper() {
    let mut deep: Vec<Value> = (1..=7).map(|n| folder(&format!("f{n}"), (n > 1).then(|| format!("f{}", n - 1)).as_deref())).collect();
    deep.extend([folder("x", None), folder("y", Some("x"))]);
    let (_fake, server, _) = atlas(json!(deep), json!({}));
    folders::make(&server, "eighth", Some("f7")).unwrap();
    // Two folders high does not fit where one does.
    assert_eq!(folders::shift(&server, "x", Some("f7")).unwrap_err(), "Folders can be 8 deep at most.");
    folders::shift(&server, "x", Some("f6")).unwrap();
    assert_eq!(folders::make(&server, "ninth", Some("y")).unwrap_err(), "Folders can be 8 deep at most.");
}

#[test]
fn what_is_in_a_deleted_folder_goes_up_one() {
    let start = || atlas(json!([folder("a", None), folder("b", Some("a")), folder("c", Some("b"))]), json!({"p1": "b", "p2": "c", "p3": "a"}));
    let (_fake, server, atlas) = start();
    folders::delete(&server, "b").unwrap();
    assert_eq!(atlas.now(), "a c<a p1:a p2:c p3:a");
    folders::delete(&server, "a").unwrap();
    assert_eq!(atlas.now(), "c p2:c");
    // A deleted playlist leaves its folder.
    playlists::delete(&server, "p2").unwrap();
    assert_eq!(atlas.now(), "c");
}

#[test]
fn a_change_is_made_to_the_newest_set_when_another_device_saved_in_between() {
    let (_fake, server, atlas) = atlas(json!([folder("a", None)]), json!({}));
    *atlas.butting_in.lock().unwrap() = 2;
    folders::put(&server, "p1", Some("a")).unwrap();
    assert_eq!(atlas.now(), "a other5 other6 p1:a", "theirs and ours are both there");
    *atlas.butting_in.lock().unwrap() = 99;
    assert_eq!(folders::put(&server, "p2", Some("a")).unwrap_err(), "The folders are being changed from somewhere else. Try again in a moment.");
}

#[test]
fn a_page_gets_the_playlists_with_their_folders() {
    let (_fake, server, _) = atlas(json!([folder("z", None), folder("b", Some("z")), folder("a", None)]), json!({"p1": "b", "p2": "z", "p3": "gone", "deleted": "a"}));
    let page = playlists::shelf(&server).unwrap();
    let at: Vec<_> = page["lists"].as_array().unwrap().iter().map(|list| (list["id"].as_str().unwrap(), list["folder"].as_str())).collect();
    assert_eq!(at, [("p1", Some("b")), ("p2", Some("z")), ("p3", None)]);
    assert_eq!(
        page["folders"],
        json!([
            {"id": "a", "name": "A", "parent": null, "depth": 0, "holds": [], "counted": "0 playlists"},
            {"id": "z", "name": "Z", "parent": null, "depth": 0, "holds": ["p1", "p2"], "counted": "2 playlists"},
            {"id": "b", "name": "B", "parent": "z", "depth": 1, "holds": ["p1"], "counted": "1 playlist"},
        ])
    );
    assert_eq!(page["why"], Value::Null);
}

#[test]
fn a_new_playlist_goes_into_its_folder_or_says_why_it_did_not() {
    let (_fake, server, atlas) = atlas(json!([folder("a", None)]), json!({}));
    let made = json!({"id": "p1", "name": "One"});
    assert_eq!(playlists::into_folder(&server, made.clone(), Some("a")), made);
    assert_eq!(atlas.now(), "a p1:a");
    assert_eq!(playlists::into_folder(&server, made.clone(), None), made);
    let told = playlists::into_folder(&server, json!({"id": "p2", "name": "Two"}), Some("zz"));
    assert_eq!((told["id"].as_str(), told["why"].as_str()), (Some("p2"), Some("It is made, but it is not in the folder. That folder isn't there any more.")));
    assert_eq!(atlas.now(), "a p1:a");
}

#[test]
fn without_atlas_the_playlists_are_there_all_the_same() {
    let fake = FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getPlaylists" => Reply::ok(r#""playlists":{"playlist":[{"id":"p1","name":"One"}]}"#),
        _ => Reply::page(500, "application/json", br#"{"error":"Atlas can't read the folders it keeps."}"#),
    });
    let server = Server::new(&fake.base, "joey", "open-sesame-42").unwrap();
    let page = playlists::shelf(&server).unwrap();
    assert_eq!((page["lists"].as_array().unwrap().len(), &page["folders"]), (1, &json!([])));
    assert_eq!(page["why"], "The folders are not here. Atlas says: Atlas can't read the folders it keeps.");
    // And no change is made to a set that could not be read.
    assert_eq!(folders::make(&server, "x", None).unwrap_err(), "Atlas says: Atlas can't read the folders it keeps.");
    assert!(fake.calls().iter().all(|call| !call.request_line.starts_with("POST")));
}
