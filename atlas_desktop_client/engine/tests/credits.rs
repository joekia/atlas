//! Who made a song, everything of one person, and how artists are connected. Against a pretend Navidrome and Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use audio_probe::credits::{self, Credits};
use audio_probe::media::Desk;
use audio_probe::subsonic::Server;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        Folder(std::env::temp_dir().join(format!("atlas-credits-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const FACE: &str = "ph0123456789abcdef.webp";

/// Tall Houses (two albums), Mira Vale and Oskar Lind have albums. Kit plays on two artists' songs, and Sam only mixes.
fn list() -> Value {
    let people = json!([["houses", "Tall Houses", "dz00000000000000ab.webp"], ["kit", "Kit Moran", FACE], ["sam", "Sam Oduya", "../../lib.webp"], ["vale", "Mira Vale", ""], ["old", "[traditional]", ""], ["jo", "Jo Brandt", ""]]);
    let what = json!([
        ["Vocals", "vocals"], ["Vocals", "lead vocals"], ["Performer", "drums (drum set)"], ["Performer", "keyboard, sampler"], ["Composer", ""], ["Lyricist", ""], ["Producer", ""],
        ["Mixer", ""], ["Engineer", "assistant"], ["Arranger", "strings"], ["Guest", ""], ["Mastering", "re"], ["Performer", ""], ["Writer", ""], ["Kazoo", "loud"]
    ]);
    json!({
        "v": 1, "at": 5, "people": people, "what": what,
        "albums": [["al-1", ["houses"]], ["al-2", ["houses"]], ["al-3", ["vale"]], ["al-4", ["lind"]], ["al-gone", ["vale"]]],
        "artists": [{"id": "houses", "name": "Tall Houses", "albums": ["al-1", "al-2"]}, {"id": "vale", "name": "Mira Vale", "albums": ["al-3"]}, {"id": "lind", "name": "Oskar Lind", "albums": ["al-4"]}],
        "songs": {
            "s-1": [0, [[2, 7], [5, 8], [1, 2], [1, 12], [1, 5], [1, 4], [0, 0], [0, 1], [0, 6], [3, 10], [4, 4]]],
            "s-2": [0, [[2, 7], [1, 3], [1, 9]]],
            "s-3": [1, [[1, 2]]],
            "s-4": [2, [[1, 6], [2, 7], [2, 11], [5, 14]]],
            "s-5": [3, [[2, 7], [4, 13]]],
            // Places that are nowhere, and a song on an album that is not there any more.
            "s-6": [99, [[1, 2]]], "s-7": [2, [[99, 1], [5, 99], [5, 13]]], "s-8": [4, [[1, 2]]],
        },
    })
}

struct Nas {
    is: FakeNavidrome,
    atlas: Arc<AtomicBool>,
    asked: Arc<AtomicUsize>,
}

fn nas(list: Value) -> Nas {
    let (atlas, asked) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicUsize::new(0)));
    let (up, count) = (atlas.clone(), asked.clone());
    let is = FakeNavidrome::start(move |call: &Call| {
        let album = |id: &str, name: &str, artist: &str, year: u32, songs: &[&str]| {
            let songs: Vec<Value> = songs.iter().enumerate().map(|(at, id)| json!({"id": id, "title": format!("Song {id}"), "artist": artist, "albumId": "x", "track": at + 1, "duration": 100})).collect();
            Reply::json(&json!({"subsonic-response": {"status": "ok", "version": "1.16.1", "album": {"id": id, "name": name, "artist": artist, "year": year, "coverArt": format!("c-{id}"), "song": songs}}}).to_string())
        };
        match call.path.as_str() {
            "/atlas/api/credits" if up.load(Ordering::SeqCst) => {
                count.fetch_add(1, Ordering::SeqCst);
                Reply::json(&list.to_string())
            }
            path if path == format!("/atlas/covers/{FACE}") => Reply::file(call, "image/webp", b"RIFF....WEBP a face"),
            path if path.contains("getArtists") => Reply::json(
                r#"{"subsonic-response":{"status":"ok","version":"1.16.1","artists":{"index":[
                {"name":"M","artist":[{"id":"ar-2","name":"Mira Vale","albumCount":1}]},{"name":"T","artist":[{"id":"ar-1","name":"Tall Houses","albumCount":2}]}]}}}"#,
            ),
            path if path.contains("getAlbum") => match call.param("id") {
                Some("al-1") => album("al-1", "First", "Tall Houses", 1999, &["s-1", "s-2", "s-9"]),
                Some("al-2") => album("al-2", "Second", "Tall Houses", 2004, &["s-3"]),
                Some("al-3") => album("al-3", "Vale", "Mira Vale", 2001, &["s-4", "s-7"]),
                _ => Reply::json(r#"{"subsonic-response":{"status":"failed","version":"1.16.1","error":{"code":70,"message":"data not found"}}}"#),
            },
            _ => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
        }
    });
    Nas { is, atlas, asked }
}

fn at(nas: &Nas) -> (Server, Folder, Credits) {
    let (server, folder, credits) = (Server::new(&nas.is.base, "joey-test", "zebra-7").unwrap(), Folder::new(), Credits::default());
    credits.open(folder.0.clone());
    (server, folder, credits)
}

/// "Kit Moran: Drums, writer" for everyone in a list of people.
fn said(people: &Value) -> Vec<String> {
    people.as_array().unwrap().iter().map(|one| format!("{}: {}", one["name"].as_str().unwrap(), one["did"].as_str().unwrap())).collect()
}

#[test]
fn everyone_on_a_song_is_named_once_with_all_they_did() {
    let nas = nas(list());
    let (server, _folder, credits) = at(&nas);
    let song = credits.song(&server, "s-1").unwrap();
    let parts: Vec<(&str, Vec<String>)> = song["parts"].as_array().unwrap().iter().map(|part| (part["name"].as_str().unwrap(), said(&part["people"]))).collect();
    assert_eq!(
        parts,
        [
            ("Performed by", vec!["Tall Houses: Lead vocals, producer".to_string(), "Kit Moran: Drums, writer".to_string(), "Mira Vale: Guest".to_string()]),
            ("Written by", vec!["Traditional: Composer".to_string()]),
            ("Recorded and mixed by", vec!["Sam Oduya: Mixing".to_string(), "Jo Brandt: Assistant engineer".to_string()]),
        ]
    );
    assert_eq!(song["people"], 6);
    // How many songs of the library somebody is on, and a photo only when that is what it is.
    let kit = &song["parts"][0]["people"][1];
    assert_eq!((&kit["id"], &kit["songs"], &kit["photo"]), (&json!("kit"), &json!(5), &json!(FACE)));
    assert_eq!(song["parts"][0]["people"][0]["photo"], "dz00000000000000ab.webp");
    assert_eq!(song["parts"][2]["people"][0]["photo"], Value::Null);
    assert_eq!(said(&credits.song(&server, "s-2").unwrap()["parts"][0]["people"]), ["Kit Moran: Keyboards, sampler, string arranger"]);
    // A role this app has no words for is said as it is.
    assert_eq!(said(&credits.song(&server, "s-4").unwrap()["parts"][1]["people"]), ["Sam Oduya: Mixing, remastering", "Jo Brandt: Kazoo"]);
    // Nobody is named, or what is said of it can't be.
    assert_eq!(credits.song(&server, "s-9").unwrap(), json!({"people": 0, "parts": []}));
    assert_eq!(credits.song(&server, "s-6").unwrap()["people"], 0);
    assert_eq!(credits.song(&server, "s-7").unwrap()["people"], 1);
    assert_eq!(nas.asked.load(Ordering::SeqCst), 1, "Atlas is asked once");
}

#[test]
fn everything_of_one_person_with_what_they_did_on_each_song() {
    let nas = nas(list());
    let (server, _folder, credits) = at(&nas);
    let kit = credits.person(&server, "kit").unwrap();
    assert_eq!((&kit["name"], &kit["did"], &kit["artist"]), (&json!("Kit Moran"), &json!("Drums, keyboards, sampler, writer"), &Value::Null));
    // The newest album first, and only the songs Kit is on. The album Navidrome no longer has is left out.
    let albums: Vec<(&str, Vec<String>)> = kit["albums"]
        .as_array()
        .unwrap()
        .iter()
        .map(|album| (album["name"].as_str().unwrap(), album["tracks"].as_array().unwrap().iter().map(|song| format!("{}: {}", song["id"].as_str().unwrap(), song["did"].as_str().unwrap())).collect()))
        .collect();
    assert_eq!(albums, [("Second", vec!["s-3: Drums".into()]), ("Vale", vec!["s-4: Producer".into()]), ("First", vec!["s-1: Drums, writer".into(), "s-2: Keyboards, sampler, string arranger".into()])] as [(&str, Vec<String>); 3]);
    assert_eq!((&kit["songs"], &kit["by"]), (&json!(4), &json!(["Tall Houses", "Mira Vale"])));
    // Not the one who only mixed, and nobody in particular either.
    let with: Vec<(&str, u64)> = kit["with"].as_array().unwrap().iter().map(|one| (one["name"].as_str().unwrap(), one["songs"].as_u64().unwrap())).collect();
    assert_eq!(with, [("Mira Vale", 1), ("Tall Houses", 1)]);
    // Someone with albums of their own has a page of their own too.
    assert_eq!(credits.person(&server, "vale").unwrap()["artist"], "ar-2");
    assert!(credits.person(&server, "nobody").unwrap_err().contains("any more"));
}

#[test]
fn artists_are_connected_by_who_made_songs_with_both() {
    let nas = nas(list());
    let (server, _folder, credits) = at(&nas);
    let albums = ["al-1".to_string(), "al-2".to_string()];
    let found = credits.connected(&server, "Tall Houses", &albums).unwrap();
    // Oskar Lind is only mixed by the same person.
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!((&found[0]["id"], &found[0]["name"], &found[0]["more"]), (&json!("ar-2"), &json!("Mira Vale"), &json!(0)));
    let through: Vec<(&str, u64, u64)> = found[0]["through"].as_array().unwrap().iter().map(|one| (one["name"].as_str().unwrap(), one["here"].as_u64().unwrap(), one["there"].as_u64().unwrap())).collect();
    // Mira Vale is a guest of theirs, and Kit made songs with both.
    assert_eq!(through, [("Kit Moran", 3, 2), ("Mira Vale", 1, 0)]);
    // The same from the other side.
    let back = credits.connected(&server, "Mira Vale", &["al-3".to_string()]).unwrap();
    let through: Vec<(&str, u64, u64)> = back[0]["through"].as_array().unwrap().iter().map(|one| (one["name"].as_str().unwrap(), one["here"].as_u64().unwrap(), one["there"].as_u64().unwrap())).collect();
    assert_eq!((back[0]["name"].as_str(), through), (Some("Tall Houses"), vec![("Kit Moran", 2, 3), ("Mira Vale", 0, 1)]));
    // An artist Atlas doesn't have.
    assert_eq!(credits.connected(&server, "Somebody", &["al-55".to_string()]).unwrap(), json!([]));
}

#[test]
fn a_face_is_fetched_once_and_nothing_else_is() {
    let nas = nas(list());
    let (server, folder, credits) = at(&nas);
    let desk = Desk::new(3);
    assert!(credits::is_face(&format!("/face/{FACE}")) && !credits::is_face("/look/x.webp"));
    for _ in 0..2 {
        let got = credits.answer(&server, &desk, &format!("/face/{FACE}"));
        assert_eq!((got.status, got.header("Content-Type"), got.body.as_slice()), (200, Some("image/webp"), b"RIFF....WEBP a face".as_slice()));
    }
    assert!(folder.0.join(FACE).is_file());
    for wrong in ["/face/../credits.json", "/face/credits.json", "/face/a22-720.webp", "/face/ph0123456789abcdeX.webp", "/face/"] {
        assert_eq!(credits.answer(&server, &desk, wrong).status, 404, "{wrong}");
    }
    assert_eq!(credits.answer(&server, &desk, "/face/ph00000000000000ff.webp").status, 502);
}

#[test]
fn the_list_is_there_without_atlas_once_it_was() {
    let nas = nas(list());
    let (server, folder, credits) = at(&nas);
    credits.song(&server, "s-1").unwrap();
    nas.atlas.store(false, Ordering::SeqCst);
    let later = Credits::default();
    later.open(folder.0.clone());
    assert_eq!(later.song(&server, "s-1").unwrap()["people"], 6);
    // An Atlas from before it had credits, and nothing kept.
    let (server, _folder, credits) = at(&nas);
    assert!(credits.song(&server, "s-1").is_err());
}
