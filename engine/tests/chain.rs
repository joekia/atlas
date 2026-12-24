//! The chain of people between two artists. Against a pretend Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use audio_probe::credits::{Ask, Credits};
use audio_probe::subsonic::Server;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Tall Houses - Kit or Ana - Mira Vale - Jo - Oskar Lind, and Mira Vale made an album with Mono. Sam mixed for Tall
/// Houses, for Oskar Lind and for The Quiet Hours, who have nobody else. Ines Duarte is linked with nobody. Nobody
/// names Oskar Lind on a song.
fn list() -> Value {
    json!({
        "v": 1, "at": 5,
        "people": [["houses", "Tall Houses", ""], ["kit", "Kit Moran", "ph0123456789abcdef.webp"], ["ana", "Ana Lenz", ""], ["vale", "Mira Vale", ""], ["jo", "Jo Brandt", ""], ["sam", "Sam Oduya", ""], ["old", "[traditional]", ""], ["ines", "Ines Duarte", ""]],
        "what": [["Vocals", "lead vocals"], ["Performer", "drums (drum set)"], ["Writer", ""], ["Mixer", ""], ["Producer", ""], ["Mastering", ""]],
        "albums": [["al-1", ["houses"]], ["al-2", ["vale"]], ["al-3", ["lind"]], ["al-4", ["quiet"]], ["al-5", ["vale", "mono"]], ["al-6", ["ines"]], ["al-gone", ["houses"]]],
        "artists": [
            {"id": "houses", "name": "Tall Houses", "albums": ["al-1"]}, {"id": "vale", "name": "Mira Vale", "albums": ["al-2"]}, {"id": "lind", "name": "Oskar Lind", "albums": ["al-3"]},
            {"id": "quiet", "name": "The Quiet Hours", "albums": ["al-4"]}, {"id": "mono", "name": "Mono", "albums": []}, {"id": "ines", "name": "Ines Duarte", "albums": ["al-6"]}
        ],
        "songs": {
            // Kit is on three of Tall Houses' songs, on one of them as the drummer only.
            "h-1": [0, [[0, 0], [1, 1], [1, 2], [5, 3], [6, 2]]], "h-2": [0, [[1, 1]]], "h-3": [0, [[1, 4], [2, 1]]], "h-4": [6, [[1, 1]]],
            "v-1": [1, [[1, 2], [6, 2]]], "v-2": [1, [[2, 2], [4, 2]]],
            "l-1": [2, [[4, 2], [5, 3]]],
            "q-1": [3, [[5, 3], [6, 2]]],
            "m-1": [4, [[3, 0]]],
            "i-1": [5, [[7, 0], [7, 2]]]
        },
    })
}

/// As `browse::artists` files them. "Night Bus" is an artist Atlas knows nothing of.
fn artists() -> Value {
    let one = |id: &str, name: &str| json!({"id": id, "name": name, "albums": 1});
    json!([
        {"letter": "D", "artists": [one("ar-ines", "Ines Duarte"), one("ar-lind", "Oskar Lind")]},
        {"letter": "M", "artists": [one("ar-vale", "Mira Vale"), one("ar-mono", "Mono"), one("ar-bus", "Night Bus")]},
        {"letter": "T", "artists": [one("ar-houses", "Tall Houses"), one("ar-quiet", "The Quiet Hours")]}
    ])
}

/// An album's page. The songs are named after their ids, h-1 is loved, and h-3 was played most.
fn album(id: &str) -> Result<Value, String> {
    let songs: &[(&str, bool, u32)] = match id {
        "al-1" => &[("h-1", true, 2), ("h-2", false, 9), ("h-3", false, 40)],
        "al-2" => &[("v-1", false, 0), ("v-2", false, 1)],
        "al-3" => &[("l-1", false, 0)],
        "al-4" => &[("q-1", false, 0)],
        "al-5" => &[("m-1", false, 0)],
        _ => return Err("That album is gone.".into()),
    };
    let tracks: Vec<Value> = songs.iter().map(|(id, loved, plays)| json!({"id": id, "title": id, "cover": "", "loved": loved, "facts": {"plays": format!("{plays} plays")}})).collect();
    Ok(json!({"id": id, "name": id, "cover": format!("c-{id}"), "tracks": tracks}))
}

struct Nas {
    server: Server,
    credits: Credits,
    _is: FakeNavidrome,
    _folder: Folder,
}

fn nas() -> Nas {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let folder = Folder(std::env::temp_dir().join(format!("atlas-chain-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))));
    let is = FakeNavidrome::start(|call: &Call| match call.path.as_str() {
        "/atlas/api/credits" => Reply::json(&list().to_string()),
        _ => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
    });
    let (server, credits) = (Server::new(&is.base, "joey-test", "zebra-7").unwrap(), Credits::default());
    credits.open(folder.0.clone());
    Nas { server, credits, _is: is, _folder: folder }
}

fn between(from: &str, to: &str, seen: &[Value]) -> Ask {
    let seen = seen.iter().map(|through| through.as_array().unwrap().iter().map(|one| one.as_str().unwrap().to_string()).collect()).collect();
    let given = |id: &str| (!id.is_empty()).then(|| id.to_string());
    Ask { from: given(from), to: given(to), seen, luck: "2026-12-24".into(), whole: true }
}

impl Nas {
    fn chain(&self, ask: &Ask) -> Value {
        self.credits.chain(&self.server, &artists(), ask, &album).unwrap()
    }
}

/// "Kit Moran > Tall Houses: h-1, Drums, writer" for every step.
fn steps(chain: &Value) -> Vec<String> {
    let name = |at: usize| chain["people"][at]["name"].as_str().unwrap();
    let of = |(at, link): (usize, &Value)| {
        let who = link["who"].as_u64().map_or("both", |who| name(at + who as usize));
        format!("{} > {}: {} by {who}, {}{}", name(at), name(at + 1), link["song"]["id"].as_str().unwrap_or("no song"), link["did"].as_str().unwrap(), if link["desk"] == true { ", at the desk" } else { "" })
    };
    chain["links"].as_array().unwrap().iter().enumerate().map(of).collect()
}

#[test]
fn a_chain_goes_over_who_made_the_music_with_a_song_for_every_step() {
    let nas = nas();
    let found = nas.chain(&between("ar-houses", "ar-lind", &[]));
    // Sam mixed for both of them, and would be one step.
    assert_eq!(found["through"], json!(["kit", "vale", "jo"]));
    assert_eq!((&found["between"], &found["from"]["name"], &found["to"]["id"], &found["more"]), (&json!(3), &json!("Tall Houses"), &json!("ar-lind"), &json!(true)));
    // Of the songs where Kit did as much as on any, the loved one, and not the one that was played most.
    assert_eq!(
        steps(&found),
        [
            "Tall Houses > Kit Moran: h-1 by Kit Moran, Drums, writer",
            "Kit Moran > Mira Vale: v-1 by Kit Moran, Writer",
            "Mira Vale > Jo Brandt: v-2 by Jo Brandt, Writer",
            "Jo Brandt > Oskar Lind: l-1 by Jo Brandt, Writer",
        ]
    );
    // The songs are whole, with the cover of their album where they have none.
    assert_eq!(found["links"][0]["song"]["cover"], "c-al-1");
    let people = &found["people"];
    assert_eq!((&people[0]["artist"], &people[0]["id"]), (&json!("ar-houses"), &json!("houses")));
    assert_eq!((&people[1]["artist"], &people[1]["photo"], &people[1]["songs"]), (&Value::Null, &json!("ph0123456789abcdef.webp"), &json!(5)));
    // Nobody names him on a song, so there is no page of who he is on.
    assert_eq!((&people[4]["name"], &people[4]["id"], &people[4]["artist"]), (&json!("Oskar Lind"), &Value::Null, &json!("ar-lind")));
    // The other way round it is the same one.
    assert_eq!(nas.chain(&between("ar-lind", "ar-houses", &[]))["through"], json!(["jo", "vale", "kit"]));
}

#[test]
fn another_way_is_one_that_was_not_on_show_until_there_is_none() {
    let nas = nas();
    let first = nas.chain(&between("ar-houses", "ar-lind", &[]));
    let second = nas.chain(&between("ar-houses", "ar-lind", &[first["through"].clone()]));
    assert_eq!((&second["through"], &second["more"]), (&json!(["ana", "vale", "jo"]), &json!(false)));
    assert!(steps(&second)[0].ends_with("h-3 by Ana Lenz, Drums"), "{:?}", steps(&second));
    let third = nas.chain(&between("ar-houses", "ar-lind", &[first["through"].clone(), second["through"].clone()]));
    assert_eq!((&third["through"], &third["more"]), (&first["through"], &json!(true)));
}

#[test]
fn who_only_mixed_is_in_it_where_there_is_no_other_way() {
    let nas = nas();
    let found = nas.chain(&between("ar-quiet", "ar-houses", &[]));
    assert_eq!(steps(&found), ["The Quiet Hours > Sam Oduya: q-1 by Sam Oduya, Mixing, at the desk", "Sam Oduya > Tall Houses: h-1 by Sam Oduya, Mixing, at the desk"]);
    // From there on it goes over the others again. By way of Oskar Lind it is as long, but Kit is on more songs.
    let found = nas.chain(&between("ar-quiet", "ar-vale", &[]));
    assert_eq!(found["through"], json!(["sam", "houses", "kit"]));
    assert_eq!(found["links"].as_array().unwrap().iter().map(|link| link["desk"] == true).collect::<Vec<_>>(), [true, true, false, false]);
}

#[test]
fn an_album_of_both_links_two_with_nobody_between() {
    let nas = nas();
    let found = nas.chain(&between("ar-mono", "ar-vale", &[]));
    assert_eq!((&found["between"], &found["through"], &found["more"]), (&json!(0), &json!([]), &json!(false)));
    assert_eq!(steps(&found), ["Mono > Mira Vale: m-1 by both, An album of both"]);
}

#[test]
fn nobody_between_them_is_said_and_so_is_an_artist_who_is_gone() {
    let nas = nas();
    for other in ["ar-ines", "ar-bus"] {
        let found = nas.chain(&between("ar-houses", other, &[]));
        assert_eq!((&found["between"], &found["people"], &found["to"]["id"]), (&Value::Null, &json!([]), &json!(other)));
    }
    let asked = |from: &str, to: &str| nas.credits.chain(&nas.server, &artists(), &between(from, to, &[]), &album);
    assert!(asked("ar-houses", "ar-9").unwrap_err().contains("not in the library"));
    assert!(asked("ar-houses", "ar-houses").unwrap_err().contains("two different"));
    assert!(asked("ar-ines", "").unwrap_err().contains("Nobody links that artist"));
}

#[test]
fn one_artist_who_is_in_the_library_twice_is_not_two() {
    let nas = nas();
    let mut twice = artists();
    twice[0]["artists"].as_array_mut().unwrap().push(json!({"id": "ar-HOUSES", "name": "TALL HOUSES", "albums": 1}));
    let ask = between("ar-houses", "ar-HOUSES", &[]);
    assert_eq!(nas.credits.chain(&nas.server, &twice, &ask, &album).unwrap_err(), "Pick two different artists.");
    let ends = nas.credits.chain_ends(&nas.server, &twice, Some("ar-houses")).unwrap();
    let same = ends.as_array().unwrap().iter().find(|one| one["id"] == "ar-HOUSES").unwrap();
    assert_eq!(same["between"], Value::Null, "so the page does not offer it");
}

#[test]
fn a_step_has_no_song_when_its_album_can_not_be_had() {
    let nas = nas();
    let away = |id: &str| if id == "al-2" { Err("No connection.".to_string()) } else { album(id) };
    let found = nas.credits.chain(&nas.server, &artists(), &between("ar-houses", "ar-lind", &[]), &away).unwrap();
    let songs: Vec<Option<&str>> = found["links"].as_array().unwrap().iter().map(|link| link["song"]["id"].as_str()).collect();
    assert_eq!(songs, [Some("h-1"), None, None, Some("l-1")]);
    assert_eq!(steps(&found)[1], "Kit Moran > Mira Vale: no song by Kit Moran, Writer");
}

#[test]
fn everyone_is_listed_with_how_many_are_between() {
    let nas = nas();
    let ends = |other: Option<&str>| -> Vec<(String, Value)> {
        let all = nas.credits.chain_ends(&nas.server, &artists(), other).unwrap();
        all.as_array().unwrap().iter().map(|one| (one["name"].as_str().unwrap().to_string(), one["between"].clone())).collect()
    };
    let told = |all: &[(String, Value)]| all.iter().map(|(name, between)| format!("{name} {between}")).collect::<Vec<_>>();
    assert_eq!(told(&ends(None)), ["Ines Duarte false", "Oskar Lind true", "Mira Vale true", "Mono true", "Night Bus false", "Tall Houses true", "The Quiet Hours true"]);
    assert_eq!(told(&ends(Some("ar-houses"))), ["Ines Duarte null", "Oskar Lind 3", "Mira Vale 1", "Mono 2", "Night Bus null", "Tall Houses null", "The Quiet Hours 1"]);
    assert!(ends(Some("ar-ines")).iter().all(|(_, between)| between.is_null()));
}

#[test]
fn two_are_drawn_when_nobody_is_named_and_the_same_words_draw_the_same() {
    let nas = nas();
    let asked = Mutex::new(0);
    let count = |id: &str| {
        *asked.lock().unwrap() += 1;
        album(id)
    };
    let draw = |from: &str, to: &str, luck: &str| {
        let ask = Ask { luck: luck.into(), whole: false, ..between(from, to, &[]) };
        let found = nas.credits.chain(&nas.server, &artists(), &ask, &count).unwrap();
        assert!(found["between"].is_u64(), "{found}");
        (found["from"]["id"].as_str().unwrap().to_string(), found["to"]["id"].as_str().unwrap().to_string(), found["between"].as_u64().unwrap())
    };
    let mut drawn = std::collections::HashSet::new();
    for day in 1..=60 {
        let luck = format!("2026-12-{day}");
        let two = draw("", "", &luck);
        assert_eq!(two, draw("", "", &luck));
        assert!(two.0 != two.1 && (2..=5).contains(&two.2), "{two:?}");
        drawn.insert(two);
        // One of them is given: the other one is drawn.
        assert_eq!(draw("ar-mono", "", &luck).0, "ar-mono");
        assert_eq!(draw("", "ar-mono", &luck).1, "ar-mono");
    }
    assert!(drawn.len() > 4, "{drawn:?}");
    assert_eq!(*asked.lock().unwrap(), 0, "no album is asked for to know who the two are");
}
