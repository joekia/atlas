//! The favourites, against a pretend Navidrome on this machine.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use audio_probe::loved;
use audio_probe::subsonic::Server;
use common::*;
use serde_json::json;

const USER: &str = "joey";
const PASSWORD: &str = "open-sesame-42";

fn sign_in(navidrome: &FakeNavidrome) -> Server {
    Server::new(&navidrome.base, USER, PASSWORD).unwrap()
}

#[test]
fn an_album_and_an_artist_get_the_star_from_their_own_page() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let server = sign_in(&navidrome);
    assert_eq!(loved::mark(&server, "album", "al-1", true).unwrap(), json!({"loved": true}));
    assert_eq!(loved::mark(&server, "artist", "ar-1", false).unwrap(), json!({"loved": false}));
    assert!(loved::mark(&server, "playlist", "pl-1", true).is_err());
    let calls = navidrome.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!((calls[0].path.as_str(), calls[0].param("albumId"), calls[0].param("id")), ("/rest/star", Some("al-1"), None));
    assert_eq!((calls[1].path.as_str(), calls[1].param("artistId"), calls[1].param("id")), ("/rest/unstar", Some("ar-1"), None));
}

#[test]
fn the_favorites_page_has_everything_with_a_star_and_the_newest_first() {
    let navidrome = FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getStarred2" => Reply::ok(
            r#""starred2":{"artist":[{"id":"ar-1","name":"alt-J","albumCount":4,"starred":"2026-01-02T10:00:00Z"}],
            "album":[{"id":"al-1","name":"ZABA","starred":"2026-01-02T10:00:00Z"},{"id":"al-2","name":"hue","starred":"2026-11-02T10:00:00.5Z"}],
            "song":[{"id":"s-1","title":"Cut","duration":100,"starred":"2025-12-31T23:00:00Z"},{"id":"s-2","title":"Drum Show","duration":50,"starred":"2026-12-01T08:00:00Z"},{"id":"s-3","title":"1997","starred":"2026-03-01T08:00:00Z"}]}"#,
        ),
        _ => Reply::refused(70, "not found"),
    });
    let page = loved::page(&sign_in(&navidrome)).unwrap();
    let ids = |kind: &str| page[kind].as_array().unwrap().iter().map(|one| one["id"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" ");
    assert_eq!((ids("songs"), ids("albums"), ids("artists")), ("s-2 s-3 s-1".to_string(), "al-2 al-1".to_string(), "ar-1".to_string()));
    assert_eq!((&page["seconds"], &page["songs"][0]["loved"], &page["albums"][0]["loved"], &page["artists"][0]["albums"]), (&json!(150), &json!(true), &json!(true), &json!(4)));
    // Nothing loved yet: Navidrome sends the box with nothing in it.
    let empty = FakeNavidrome::start(|_| Reply::ok(r#""starred2":{}"#));
    assert_eq!(loved::page(&sign_in(&empty)).unwrap(), json!({"songs": [], "seconds": 0, "albums": [], "artists": []}));
}
