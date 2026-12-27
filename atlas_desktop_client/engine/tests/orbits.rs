#![cfg(feature = "navidrome")]

mod common;

use audio_probe::{offline::Snapshots, orbits, subsonic::Server};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use common::*;
use serde_json::json;

struct Folder(std::path::PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("atlas-orbits-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn recordings_keep_their_own_ids_even_if_the_titles_match() {
    let nav = FakeNavidrome::start(|call| match call.path.as_str() {
        "/auth/login" => Reply::json(r#"{"token":"t"}"#),
        "/api/song" => Reply::json(r#"[{"id":"b","title":"Same","albumId":"nd","playCount":10},
            {"id":"a","title":"Same","albumId":"nd","playCount":2},{"id":"c","albumId":"nd"},
            {"id":"missing","missing":true}]"#),
        "/atlas/api/lib" => Reply::json(r#"{"albums":[["al","title","name","artist",2009,5,0,"","","",[],"","","nd"]],
            "tracks":[["ta","Same","al",null,null,1,10,9,0,1,[0.5,-0.1,0.3]],
                      ["tb","Same","al",null,null,2,10,3,0,1,["bad",1,2]]]}"#),
        "/atlas/api/songkeys" => Reply::json(r#"{"songs":{"a":{"t":"ta","path":"private"},"b":{"t":"tb"},"other":{"t":"ta"}}}"#),
        _ => Reply::refused(70, "not found"),
    });
    let server = Server::new(&nav.base, "test", "test").unwrap();
    let rows = orbits::page(&server).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 3);
    assert_eq!(rows[0]["song"]["id"], "b");
    assert!(rows[0]["g"].is_null());
    assert_eq!(rows[0]["plays"], 10);
    assert_eq!(rows[1]["song"]["id"], "a");
    assert_eq!(rows[1]["g"], json!([0.5, -0.1, 0.3]));
    assert_eq!(rows[1]["plays"], 9);
    assert_eq!(rows[2]["family"], 5);
    assert_eq!(rows[2]["year"], 2009);
    assert!(rows[2]["g"].is_null());
    assert!(!rows.to_string().contains("private"));
}

#[test]
fn a_song_carries_the_main_colour_of_its_album_and_nothing_that_is_not_one() {
    let nav = FakeNavidrome::start(|call| match call.path.as_str() {
        "/auth/login" => Reply::json(r#"{"token":"t"}"#),
        "/api/song" => Reply::json(r#"[{"id":"a","title":"A","albumId":"nd-1"},{"id":"b","title":"B","albumId":"nd-2"},
            {"id":"c","title":"C","albumId":"nd-3"},{"id":"d","title":"D","albumId":"nd-4"},{"id":"e","title":"E"}]"#),
        "/atlas/api/lib" => Reply::json(r##"{"albums":[["k1","t","n","ar",2001,1,0,"","","",[],"#1A2b3C","","nd-1"],
            ["k2","t","n","ar",2002,1,0,"","","",[],"","","nd-2"],["k3","t","n","ar",2003,1,0,"","","",[],"#12345","","nd-3"],
            ["k4","t","n","ar",2004,1,0,"","","",[],"url(x)#1","","nd-4"]],"tracks":[]}"##),
        "/atlas/api/songkeys" => Reply::json(r#"{"songs":{}}"#),
        _ => Reply::refused(70, "not found"),
    });
    let server = Server::new(&nav.base, "test", "test").unwrap();
    let rows = orbits::page(&server).unwrap();
    assert_eq!(rows[0]["colour"], "#1A2b3C");
    for n in 1..5 {
        assert!(rows[n]["colour"].is_null(), "song {n} has no colour to give");
    }
}

#[test]
fn every_page_is_loaded_without_atlas_and_repeated_ids_are_not_extra_dots() {
    let nav = FakeNavidrome::start(|call| match call.path.as_str() {
        "/auth/login" => Reply::json(r#"{"token":"t"}"#),
        "/api/song" => {
            let from: usize = call.param("_start").unwrap().parse().unwrap();
            let end: usize = call.param("_end").unwrap().parse().unwrap();
            let rows: Vec<_> = (from..end.min(1_103)).map(|i| json!({"id": format!("s-{}",i.min(1_101))})).collect();
            Reply::json(&json!(rows).to_string())
        }
        _ => Reply::page(404, "text/plain", b""),
    });
    let server = Server::new(&nav.base, "test", "test").unwrap();
    let rows = orbits::page(&server).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 1_102);
    assert_eq!(rows[1101]["song"]["id"], "s-1101");
    assert_eq!(rows[1101]["family"], 8);
}

#[test]
fn a_failed_later_page_is_not_a_partial_library() {
    let nav = FakeNavidrome::start(|call| match call.path.as_str() {
        "/auth/login" => Reply::json(r#"{"token":"t"}"#),
        "/api/song" if call.param("_start") == Some("0") => {
            let rows: Vec<_> = (0..2000).map(|i| json!({"id": format!("s-{i}")})).collect();
            Reply::json(&json!(rows).to_string())
        }
        _ => Reply::page(500, "text/plain", b""),
    });
    let server = Server::new(&nav.base, "test", "test").unwrap();
    assert!(orbits::page(&server).is_err());
}

/// Navidrome says how many songs there are, so the parts after the first are asked for side by side: they come in
/// the right order, none is missing, and there are few of them.
#[test]
fn a_large_library_comes_in_a_few_parts_in_the_right_order() {
    let nav = FakeNavidrome::start(|call| match call.path.as_str() {
        "/auth/login" => Reply::json(r#"{"token":"t"}"#),
        "/api/song" => {
            let from: usize = call.param("_start").unwrap().parse().unwrap();
            let end: usize = call.param("_end").unwrap().parse().unwrap();
            let rows: Vec<_> = (from..end.min(4_849)).map(|i| json!({"id": format!("s-{i}")})).collect();
            let mut reply = Reply::json(&json!(rows).to_string());
            reply.more.push(("X-Total-Count", "4849".to_string()));
            reply
        }
        _ => Reply::page(404, "text/plain", b""),
    });
    let server = Server::new(&nav.base, "test", "test").unwrap();
    let folder = Folder::new("large");
    let pages = Snapshots::default();
    pages.open(&folder.0, 8);
    let answer = orbits::answer(&pages, &server, None, false).unwrap();
    let rows = answer["page"].as_array().unwrap();
    assert_eq!(rows.len(), 4_849);
    assert!(rows.iter().enumerate().all(|(i, row)| row["song"]["id"] == format!("s-{i}")));
    assert_eq!(answer["took"]["asks"], 3);
}

/// At a start the page asks for what this computer has, and gets it without a word to Navidrome. The ask behind it
/// says when nothing is new. And when Atlas is too busy to answer, the songs keep the colours they had.
#[test]
fn the_map_opens_from_its_saved_copy_and_a_busy_atlas_takes_nothing_from_it() {
    let busy = Arc::new(AtomicBool::new(false));
    let is_busy = busy.clone();
    let nav = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/auth/login" => Reply::json(r#"{"token":"t"}"#),
        "/api/song" => Reply::json(r#"[{"id":"a","title":"A","albumId":"nd-1","playCount":1}]"#),
        "/atlas/api/lib" if !is_busy.load(Ordering::SeqCst) => Reply::json(r##"{"albums":[["k1","t","n","ar",2001,1,0,"","","",[],"#1A2b3C","","nd-1"]],
            "tracks":[["ta","A","k1",null,null,1,10,9,0,1,[0.123456789,-0.1,0.3]]]}"##),
        "/atlas/api/songkeys" => Reply::json(r#"{"songs":{"a":{"t":"ta"}}}"#),
        _ => Reply::page(503, "text/plain", b"busy"),
    });
    let server = Server::new(&nav.base, "test", "test").unwrap();
    let folder = Folder::new("saved");
    let pages = Snapshots::default();
    pages.open(&folder.0, 1);
    assert!(orbits::answer(&pages, &server, None, true).unwrap().is_null(), "nothing was saved yet");
    let first = orbits::answer(&pages, &server, None, false).unwrap();
    assert_eq!(first["page"][0]["plays"], 9);
    let asked = nav.calls().len();
    let saved = orbits::answer(&pages, &server, None, true).unwrap();
    assert_eq!(nav.calls().len(), asked, "Navidrome was not asked");
    assert_eq!((&saved["mark"], &saved["page"]), (&first["mark"], &first["page"]));
    let mark = saved["mark"].as_str();
    assert_eq!(orbits::answer(&pages, &server, mark, false).unwrap()["same"], true);
    busy.store(true, Ordering::SeqCst);
    let kept = orbits::answer(&pages, &server, mark, false).unwrap();
    assert_eq!((&kept["same"], &kept["took"]["kept"]), (&json!(true), &json!(true)));
}

/// A tab that is opened for the first time since the start stands there from its saved copy: Navidrome is not asked for it,
/// and its mark is the one the answer will have when nothing is new. What is of no use any more is left out.
#[test]
fn a_page_is_at_hand_from_its_saved_copy_without_a_word_to_navidrome() {
    let nav = FakeNavidrome::start(|_| Reply::refused(70, "not found"));
    let server = Server::new(&nav.base, "test", "test").unwrap();
    let folder = Folder::new("at-hand");
    let pages = Snapshots::default();
    pages.open(&folder.0, 1);
    assert!(pages.at_hand(&server, "explore", Some).is_null(), "nothing was saved yet");
    let page = json!({"day": "2026-12-27", "rows": [1, 2]});
    let told = audio_probe::browse::unless_had(pages.page(&server, "explore", || Ok(page.clone())), None).unwrap();
    let asked = nav.calls().len();
    let kept = pages.at_hand(&server, "explore", |page| (page["day"] == "2026-12-27").then_some(page));
    assert_eq!((&kept["page"], &kept["mark"]), (&page, &told["mark"]));
    assert!(pages.at_hand(&server, "explore", |page| (page["day"] == "2026-12-28").then_some(page)).is_null(), "the mix of another day");
    assert!(pages.at_hand(&server, "library", Some).is_null(), "another page has none");
    assert_eq!(nav.calls().len(), asked);
}
