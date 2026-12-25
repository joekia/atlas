#![cfg(feature = "navidrome")]

mod common;

use audio_probe::{orbits, subsonic::Server};
use common::*;
use serde_json::json;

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
            let rows: Vec<_> = (0..500).map(|i| json!({"id": format!("s-{i}")})).collect();
            Reply::json(&json!(rows).to_string())
        }
        _ => Reply::page(500, "text/plain", b""),
    });
    let server = Server::new(&nav.base, "test", "test").unwrap();
    assert!(orbits::page(&server).is_err());
}
