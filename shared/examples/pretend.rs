//! A pretend Navidrome, and the bit of Atlas a player asks, on this computer only. For running a version of ATLAS without
//! Joey's library:
//!
//!   cargo run --release --example pretend -- ../swift/build/songs
//!
//! It prints its address and answers until it is stopped, or until whoever started it closes its input. Any user name and
//! password will do but "wrong". The songs and covers are made by `swift/pretend/songs.sh`.

#[path = "../../engine/tests/common/mod.rs"]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use common::{FakeNavidrome, Reply, noise};
use serde_json::{Value as Json, json};

/// id, title, artist, album, its number there, seconds, bits, rate, the file's ending.
type Song = (&'static str, &'static str, &'static str, &'static str, u32, u32, u32, u32, &'static str);

const SONGS: [Song; 9] = [
    ("s-1", "Paper Boats", "Mira Vale", "al-1", 1, 214, 16, 44_100, "flac"),
    ("s-2", "The Long Way Down to the Water", "Mira Vale", "al-1", 2, 187, 16, 44_100, "flac"),
    ("s-3", "Glasshouse", "Northern Relay", "al-2", 1, 241, 24, 96_000, "flac"),
    ("s-4", "Afterimage", "Northern Relay", "al-2", 2, 172, 24, 48_000, "flac"),
    ("s-5", "夜の窓", "Hoshi Trio", "al-3", 1, 199, 0, 44_100, "mp3"),
    ("s-6", "Interlude", "Hoshi Trio", "al-3", 2, 12, 16, 44_100, "flac"),
    ("s-7", "Interlude, Again", "Hoshi Trio", "al-3", 3, 12, 16, 44_100, "flac"),
    ("s-8", "Small Hours", "Hoshi Trio", "al-3", 4, 12, 24, 96_000, "flac"),
    ("x-1", "A File That Is No Song", "Hoshi Trio", "al-3", 5, 60, 16, 44_100, "flac"),
];
const ALBUMS: [(&str, &str, &str, &str, u32); 3] = [("al-1", "Low Tide", "Mira Vale", "ar-1", 2021), ("al-2", "Signals from the Coast", "Northern Relay", "ar-2", 2018), ("al-3", "Late Trains", "Hoshi Trio", "ar-3", 2024)];

fn album(id: &str) -> &'static (&'static str, &'static str, &'static str, &'static str, u32) {
    ALBUMS.iter().find(|album| album.0 == id).unwrap()
}

fn song(song: &Song, loved: &BTreeSet<String>) -> Json {
    let (id, title, artist, of, track, seconds, bits, rate, ending) = *song;
    let mut told = json!({
        "id": id, "title": title, "artist": artist, "album": album(of).1, "albumId": of, "artistId": album(of).3, "track": track,
        "duration": seconds, "suffix": ending, "contentType": if ending == "mp3" { "audio/mpeg" } else { "audio/flac" },
        "samplingRate": rate, "channelCount": 2, "coverArt": cover(of), "genre": "Electronic", "year": album(of).4,
    });
    if bits > 0 {
        told["bitDepth"] = bits.into();
    }
    if loved.contains(id) {
        told["starred"] = "2026-12-13T10:00:00Z".into();
    }
    told
}

fn cover(album: &str) -> String {
    album.replace("al", "c")
}

fn album_told(id: &str) -> Json {
    let (id, name, artist, artist_id, year) = *album(id);
    let of: Vec<&Song> = SONGS.iter().filter(|song| song.3 == id).collect();
    json!({"id": id, "name": name, "artist": artist, "artistId": artist_id, "year": year, "coverArt": cover(id), "songCount": of.len(), "duration": of.iter().map(|song| song.5).sum::<u32>(), "created": "2026-11-02T10:00:00Z"})
}

/// Lines sung word by word, one every `every` ms from `from`. A line that starts with "2:" is the second singer's, and what
/// stands after " / " is sung behind it.
fn sung(lines: &[&str], from: u64, every: u64) -> Json {
    let cues = |text: &str, from: u64, to: u64| -> Json {
        let words: Vec<&str> = text.split_inclusive(' ').collect();
        let all: usize = words.iter().map(|word| word.trim_end().chars().count() + 1).sum();
        let (mut at, mut place) = (0, 0);
        words
            .iter()
            .map(|word| {
                let long = word.trim_end().chars().count() + 1;
                let moment = |part: usize| from + (to - from) * part as u64 / all as u64;
                let told = json!({"start": moment(at), "end": moment(at + long), "byteStart": place, "byteEnd": place + word.trim_end().len() - 1});
                at += long;
                place += word.len();
                told
            })
            .collect()
    };
    let mut all = Vec::new();
    for (index, line) in lines.iter().enumerate().filter(|(_, line)| !line.is_empty()) {
        let (start, end) = (from + index as u64 * every, from + (index as u64 + 1) * every - 300);
        let (who, line) = line.strip_prefix("2:").map_or(("a", *line), |line| ("c", line));
        let (front, back) = line.split_once(" / ").map_or((line, None), |(front, back)| (front, Some(back)));
        all.push(json!({"index": all.len(), "start": start, "end": end, "value": front, "agentId": who, "cue": cues(front, start, end)}));
        if let Some(back) = back {
            let index = all.len() - 1;
            all.push(json!({"index": index, "start": start + every / 2, "end": end, "value": back, "agentId": "b", "cue": cues(back, start + every / 2, end)}));
        }
    }
    json!([{"lang": "en", "synced": true, "agents": [{"id": "a", "role": "main"}, {"id": "b", "role": "bg"}, {"id": "c", "role": "voice"}], "cueLine": all}])
}

fn lyrics(id: &str) -> Json {
    const PAPER: [&str; 48] = [
        "I folded up the morning", "and set it on the stream", "it went without a warning", "the way you leave a dream / leave a dream",
        "paper boats", "we were paper boats / ooooh", "leaning on the wind until the water took our names", "",
        "", "2:You wrote me from the harbour", "2:a line in fading blue", "2:the tide is getting farther",
        "and I am getting through / getting through", "paper boats", "we were paper boats / ooooh", "leaning on the wind until the water took our names",
        "hold", "hold on", "hold on to the light", "it is only the night / only the night",
        "", "", "Somebody counts the lanterns", "somebody counts the rain",
        "I count the days since August", "and start the count again", "2:paper boats", "2:we were paper boats",
        "leaning on the wind until the water took our names", "and if they ask who made us", "say no one ever knew", "a hand, a fold, a river",
        "a colour close to blue / close to blue", "", "paper boats", "we were paper boats / ooooh",
        "leaning on the wind", "leaning on the wind until the water took our names", "2:goodnight", "goodnight",
        "2:goodnight", "paper boats", "", "", "slow", "slower", "slower now", "gone",
    ];
    const NIGHT: [&str; 6] = ["夜の窓に", "雨が降る", "きみの声が", "まだ残る", "遠い駅で", "灯りが消える"];
    match id {
        "s-1" => sung(&PAPER, 6_000, 4_300),
        "s-2" => json!([{"lang": "en", "synced": true, "line": (0..30).map(|at| json!({"start": 4_000 + at * 6_000, "value": PAPER[at as usize % 7]})).collect::<Vec<_>>()}]),
        "s-3" => json!([{"lang": "en", "synced": false, "line": PAPER.iter().take(16).map(|line| json!({"value": line.trim_start_matches("2:")})).collect::<Vec<_>>()}]),
        "s-5" => json!([{"lang": "ja", "synced": true, "line": NIGHT.iter().cycle().take(36).enumerate().map(|(at, line)| json!({"start": 3_000 + at * 5_000, "value": line})).collect::<Vec<_>>()}]),
        _ => Json::Null,
    }
}

/// What Atlas answers for the Japanese lines: how they sound, and what they mean.
fn line_told(line: &str) -> Option<(&'static str, &'static str)> {
    [("夜の窓に", "yoru no mado ni", "At the window at night"), ("雨が降る", "ame ga furu", "the rain comes down"), ("きみの声が", "kimi no koe ga", "your voice"), ("まだ残る", "mada nokoru", "is still here"), ("遠い駅で", "tooi eki de", "At a station far away"), ("灯りが消える", "akari ga kieru", "the lights go out")]
        .into_iter()
        .find(|told| told.0 == line)
        .map(|told| (told.1, told.2))
}

fn inside(name: &str, what: Json) -> Reply {
    Reply::ok(&format!("\"{name}\":{what}"))
}

fn main() {
    let folder = PathBuf::from(std::env::args().nth(1).expect("the folder with the songs"));
    let mut files: BTreeMap<String, Vec<u8>> = std::fs::read_dir(&folder).expect("the songs: run swift/pretend/songs.sh").flatten().map(|file| (file.file_name().to_string_lossy().into_owned(), std::fs::read(file.path()).unwrap_or_default())).collect();
    files.insert("x-1.flac".to_string(), noise(50_000, 3));
    let loved = Mutex::new(BTreeSet::from(["s-2".to_string()]));
    let server = FakeNavidrome::start_with_open_lines(move |call| {
        let id = call.param("id").unwrap_or("");
        let found = SONGS.iter().find(|song| song.0 == id);
        let mut loved = loved.lock().unwrap();
        let asked = || serde_json::from_slice::<Json>(&call.body).unwrap_or_default();
        let lines = |asked: &Json| asked["lines"].as_array().cloned().unwrap_or_default();
        match call.path.as_str() {
            "/rest/ping" if call.param("u") == Some("wrong") => Reply::refused(40, "Wrong username or password"),
            "/rest/ping" | "/rest/scrobble" => Reply::ok(""),
            "/rest/stream" => match found.and_then(|song| Some((song, files.get(&format!("{}.{}", song.0, song.8))?))) {
                Some((song, file)) => Reply::file(call, if song.8 == "mp3" { "audio/mpeg" } else { "audio/flac" }, file),
                None => Reply::refused(70, "Song not found"),
            },
            "/rest/getSong" => found.map_or_else(|| Reply::refused(70, "Song not found"), |found| inside("song", song(found, &loved))),
            "/rest/getCoverArt" => match files.get(&format!("{id}.jpg")) {
                Some(cover) => Reply::page(200, "image/jpeg", cover),
                None => Reply::refused(70, "Artwork not found"),
            },
            "/rest/getLyricsBySongId" => inside("lyricsList", match lyrics(id) { Json::Null => json!({}), lines => json!({"structuredLyrics": lines}) }),
            // One song whose heart is refused, to see that said.
            "/rest/star" | "/rest/unstar" if id == "s-7" => Reply::refused(50, "Not today"),
            "/rest/star" => { loved.insert(id.to_string()); Reply::ok("") }
            "/rest/unstar" => { loved.remove(id); Reply::ok("") }
            "/rest/getRandomSongs" => inside("randomSongs", json!({"song": SONGS.iter().map(|one| song(one, &loved)).collect::<Vec<_>>()})),
            "/rest/getAlbumList2" => inside("albumList2", if call.param("offset").is_some_and(|from| from != "0") { json!({}) } else { json!({"album": ALBUMS.iter().map(|album| album_told(album.0)).collect::<Vec<_>>()}) }),
            "/rest/getAlbum" if ALBUMS.iter().any(|album| album.0 == id) => {
                let mut told = album_told(id);
                told["song"] = SONGS.iter().filter(|song| song.3 == id).map(|one| song(one, &loved)).collect();
                inside("album", told)
            }
            "/rest/getArtists" => inside("artists", json!({"index": ALBUMS.iter().map(|album| json!({"name": album.2[..1], "artist": [{"id": album.3, "name": album.2, "albumCount": 1}]})).collect::<Vec<_>>()})),
            "/rest/getArtist" => ALBUMS.iter().find(|album| album.3 == id).map_or_else(|| Reply::refused(70, "Artist not found"), |album| inside("artist", json!({"id": id, "name": album.2, "albumCount": 1, "album": [album_told(album.0)]}))),
            "/rest/getStarred2" => inside("starred2", json!({"song": SONGS.iter().filter(|one| loved.contains(one.0)).map(|one| song(one, &loved)).collect::<Vec<_>>()})),
            "/rest/search3" => inside("searchResult3", json!({"song": SONGS.iter().filter(|one| one.1.to_lowercase().contains(&call.param("query").unwrap_or("").to_lowercase())).map(|one| song(one, &loved)).collect::<Vec<_>>()})),
            "/rest/getPlaylists" => inside("playlists", json!({})),
            "/atlas/api/songkeys" => Reply::json(r#"{"songs":{"s-1":{"use":"Am"},"s-2":{"use":"C"},"s-3":{"use":"Em"},"s-4":{"use":"G"}}}"#),
            "/atlas/api/readings" => {
                let told: Vec<Json> = lines(&asked()).iter().map(|line| line.as_str().and_then(|line| Some(json!([[0, line.chars().count(), line_told(line)?.0]]))).unwrap_or(Json::Null)).collect();
                Reply::json(&json!({"lines": told}).to_string())
            }
            "/atlas/api/english" => {
                let told: Vec<Json> = lines(&asked()).iter().map(|line| line.as_str().and_then(line_told).map_or(Json::Null, |told| told.1.into())).collect();
                Reply::json(&if told.iter().all(Json::is_null) { json!({"of": "en", "state": "none"}) } else { json!({"of": "ja", "state": "made", "by": "a model", "lines": told}) }.to_string())
            }
            path if path.starts_with("/rest/") => Reply::refused(70, "not found"),
            path if path.starts_with("/doctor") => Reply::page(404, "application/json", br#"{"msg":"not found"}"#),
            _ => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
        }
    });
    println!("{}", server.base);
    let _ = std::io::stdout().flush();
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
}
