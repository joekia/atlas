//! A pretend Navidrome, and the bit of Atlas a player asks, on this computer only. For running a version of ATLAS without
//! Joey's library:
//!
//!   cargo run --release --example pretend -- ../swift/build/songs
//!
//! It prints its address and answers until it is stopped, or until whoever started it closes its input. Any user name and
//! password will do but "wrong". The songs and covers are made by `swift/pretend/songs.sh`.

#[path = "../../engine/tests/common/mod.rs"]
mod common;
#[path = "../../engine/tests/common/atlas.rs"]
mod atlas;
#[path = "parts/backup.rs"]
mod backup;
#[path = "parts/brought.rs"]
mod brought;
#[path = "parts/moves.rs"]
mod moves;
#[path = "parts/credits.rs"]
mod credits;
#[path = "parts/fixes.rs"]
mod fixes;
#[path = "parts/heard.rs"]
mod heard;
#[path = "parts/lists.rs"]
mod lists;
#[path = "parts/tray.rs"]
mod tray;
#[path = "parts/vibe.rs"]
mod vibe;
#[path = "parts/videos.rs"]
mod videos;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex};

use common::{FakeNavidrome, Reply, noise};
use serde_json::{Value as Json, json};

/// id, title, artist, album, its number there, seconds, bits, rate, the file's ending.
type Song = (&'static str, &'static str, &'static str, &'static str, u32, u32, u32, u32, &'static str);

/// The ones with a sound of their own. The rest of the library (`SONGS`) is made of names only, and sounds like "Interlude".
const HEARD: [Song; 9] = [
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
type Album = (&'static str, &'static str, &'static str, &'static str, u32);
const FIRST: [Album; 3] = [("al-1", "Low Tide", "Mira Vale", "ar-1", 2021), ("al-2", "Signals from the Coast", "Northern Relay", "ar-2", 2018), ("al-3", "Late Trains", "Hoshi Trio", "ar-3", 2024)];

const PLACES: [&str; 14] = ["Harbour", "Orchard", "Station", "Glacier", "Lantern", "Meridian", "Quarry", "Atrium", "Tundra", "Viaduct", "Estuary", "Belfry", "Causeway", "Nocturne"];
const KINDS: [&str; 9] = ["Songs", "Letters", "Weather", "Static", "Gardens", "Signals", "Rooms", "Engines", "Tides"];
const BANDS: [&str; 17] = ["Alder Row", "Beacon Hour", "Cold Atlas", "Dovetail", "Ember & Ash", "Fathom", "Greyhound Choir", "Ivory Coastline", "Juniper Static", "Kite Season", "Lowlight", "Orla Finch", "Pale Meridian", "Quiet Machines", "Rook", "Saltwater Radio", "Velvet Antenna"];

/// The three with sound, and 70 more by 17 others, so that there is something to scroll.
static ALBUMS: LazyLock<Vec<Album>> = LazyLock::new(|| {
    // For measuring the map: as many as a real library has.
    let many = std::env::var("PRETEND_ALBUMS").ok().and_then(|many| many.parse().ok()).unwrap_or(70);
    let more = (0..many).map(|at: usize| {
        let name = if at % 7 == 3 { format!("{} {} and Other Things We Meant to Say", PLACES[at % 14], KINDS[at % 9]) } else { format!("{} {}", PLACES[at % 14], KINDS[at % 9]) };
        (&*format!("al-{}", at + 10).leak(), &*name.leak(), BANDS[at * 5 % 17], &*format!("ar-{}", at * 5 % 17 + 10).leak(), 1974 + (at * 11 % 52) as u32)
    });
    FIRST.into_iter().chain(more).collect()
});
static SONGS: LazyLock<Vec<Song>> = LazyLock::new(|| {
    let more = ALBUMS.iter().skip(3).enumerate().flat_map(|(at, album)| {
        (0..3 + at as u32 * 7 % 11).map(move |nth| {
            let title = format!("{} {}", KINDS[(at + nth as usize) % 9].trim_end_matches('s'), PLACES[(at * 3 + nth as usize) % 14]);
            let (bits, rate) = [(16, 44_100), (24, 96_000), (24, 48_000), (16, 44_100), (24, 192_000)][at % 5];
            (&*format!("s-{}-{nth}", at + 10).leak(), &*title.leak(), if nth == 2 { "Mira Vale" } else { album.2 }, album.0, nth + 1, 121 + (at as u32 * 37 + nth * 53) % 260, bits, rate, "flac")
        })
    });
    HEARD.into_iter().chain(more).collect()
});

fn album(id: &str) -> &'static Album {
    ALBUMS.iter().find(|album| album.0 == id).unwrap()
}

fn song(song: &Song, loved: &BTreeSet<String>) -> Json {
    let (id, title, artist, of, track, seconds, bits, rate, ending) = *song;
    let mut told = json!({
        "id": id, "title": title, "artist": artist, "album": album(of).1, "albumId": of, "artistId": album(of).3, "track": track,
        "duration": seconds, "suffix": ending, "contentType": if ending == "mp3" { "audio/mpeg" } else { "audio/flac" },
        "samplingRate": rate, "channelCount": 2, "coverArt": cover(of), "genre": "Electronic", "year": album(of).4,
        "playCount": (seconds * 7) % 41,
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
    let number: usize = album.trim_start_matches("al-").parse().unwrap_or(1);
    format!("c-{}", (number - 1) % 3 + 1)
}

/// The library as Atlas has it, for the map: each album's year, family and colour, and where each song's sound is.
fn map_told(heard: usize) -> Json {
    let nobody = Json::Null;
    let albums: Vec<Json> = ALBUMS.iter().enumerate().map(|(at, one)| {
        // One album in seven has no colour, and wears its genre's.
        let colour = if at % 7 == 4 { Json::Null } else { json!(["#d98f3c", "#5f8f2e", "#a83a5e", "#3c78c4", "#8c63c9"][at % 5]) };
        json!([format!("a-{}", one.0), nobody, one.1, nobody, one.4, at % 9, nobody, nobody, nobody, nobody, nobody, colour, nobody, one.0, nobody, nobody, nobody, moves::moves(one.0) as u8])
    }).collect();
    let tracks: Vec<Json> = SONGS.iter().enumerate().map(|(at, one)| {
        let far = at as f64;
        let point = if at % 9 == 5 { Json::Null } else { json!([(far * 23.0).sin() * 0.6, far.sin() * 0.25, (far * 9.0).cos() * 0.6]) };
        json!([format!("k-{}", one.0), nobody, format!("a-{}", one.3), nobody, nobody, nobody, nobody, at * 7 % 59, nobody, nobody, point])
    }).collect();
    json!({"albums": albums, "tracks": tracks, "listensN": heard})
}

/// A song as Navidrome's own page gets it.
fn row(one: &Song, loved: &BTreeSet<String>) -> Json {
    let (id, title, artist, of, track, seconds, bits, rate, ending) = *one;
    // What only rules ask for.
    let kind = album_told(of)["releaseTypes"].as_array().map(|kinds| kinds.iter().filter_map(|kind| Some(kind.as_str()?.to_lowercase())).collect::<Vec<_>>());
    let genres = [&["Electronic"][..], &["Electronic", "Ambient"], &["Dream Pop"], &["Folk"], &["Electronic", "Trip Hop"]][seconds as usize % 5];
    let key = ["Am", "C", "Em", "F#m"][seconds as usize % 4];
    let day = |many: u32| format!("2026-{:02}-{:02}T20:36:57.57Z", 1 + many % 12, 1 + many % 28);
    json!({
        "tags": {"genre": genres, "key": [key], "releasetype": kind},
        "participants": {"artist": [{"id": album(of).3, "name": artist}]}, "sortArtistName": artist.to_lowercase(),
        "createdAt": day(seconds), "playDate": if (seconds * 7) % 41 > 0 { json!(day(seconds / 3)) } else { Json::Null }, "starredAt": if loved.contains(id) { json!(STARRED) } else { Json::Null },
        "id": id, "title": title, "artist": artist, "album": album(of).1, "albumId": of, "artistId": album(of).3, "trackNumber": track, "duration": seconds, "suffix": ending,
        "bitDepth": bits, "sampleRate": rate, "channels": 2, "bitRate": 900, "size": seconds as u64 * 110_000, "bpm": 90 + seconds % 60, "genres": [{"name": "Electronic"}], "year": album(of).4,
        "playCount": (seconds * 7) % 41, "starred": loved.contains(id),
    })
}

fn album_told(id: &str) -> Json {
    let (id, name, artist, artist_id, year) = *album(id);
    let of: Vec<&Song> = SONGS.iter().filter(|song| song.3 == id).collect();
    let kinds: &[&str] = [&["Album"][..], &["EP"], &["Single"], &["Album", "Live"]][id.trim_start_matches("al-").parse::<usize>().unwrap_or(0) / 17 % 4];
    json!({"id": id, "name": name, "artist": artist, "artistId": artist_id, "year": year, "coverArt": cover(id), "releaseTypes": kinds, "songCount": of.len(), "duration": of.iter().map(|song| song.5).sum::<u32>(), "created": "2026-11-02T10:00:00Z", "artists": [{"id": artist_id, "name": artist}], "playCount": of.iter().map(|song| (song.5 * 7) % 41).sum::<u32>(), "genres": [{"name": "Electronic"}, {"name": "Ambient"}]})
}

const STARRED: &str = "2026-12-01T10:00:00Z";

/// With its star, when it has one.
fn starred(mut told: Json, loved: &BTreeSet<String>) -> Json {
    if told["id"].as_str().is_some_and(|id| loved.contains(id)) {
        told["starred"] = STARRED.into();
    }
    told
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

fn lyrics(id: &str) -> Json {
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
    [("夜の窓に", "yoru no mado ni", "At the window at night"), ("雨が降る", "ame ga furu", "the rain comes down"), ("きみの声が", "kimi no koe ga", "your voice"), ("まだ残る", "mada nokoru", "is still here, long after the last train has left the platform and the rain has gone"), ("遠い駅で", "tooi eki de", "At a station far away"), ("灯りが消える", "akari ga kieru", "the lights go out")]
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
    let loved = Mutex::new(["s-2", "al-14", "al-1", "al-9", "al-31", "ar-13", "ar-15", "ar-10", "ar-1"].iter().copied().chain(SONGS.iter().skip(20).step_by(23).map(|song| song.0)).map(String::from).collect::<BTreeSet<_>>());
    let lists = Mutex::new(lists::Lists::new(&SONGS.iter().map(|song| song.0).collect::<Vec<_>>()));
    let brought = Mutex::new(brought::Brought::new(&SONGS.iter().map(|song| song.0).collect::<Vec<_>>()));
    let heard = Mutex::new(heard::Heard::default());
    let tray = Mutex::new(tray::Tray::new());
    let connect = atlas::Atlas::new();
    let moves = moves::Moves::new();
    let videos = videos::Videos::new();
    // How long each answer takes, but for songs and covers: as a real server that has to think.
    let waits = std::time::Duration::from_millis(std::env::var("PRETEND_WAIT").ok().and_then(|ms| ms.parse().ok()).unwrap_or(0));
    let english_waits = AtomicUsize::new(std::env::var("PRETEND_ENGLISH_WAITS").ok().and_then(|times| times.parse().ok()).unwrap_or(0));
    let server = FakeNavidrome::start_with_open_lines(move |call| {
        if !["/rest/stream", "/rest/getCoverArt"].contains(&call.path.as_str()) {
            std::thread::sleep(waits);
        }
        // First: one that takes long keeps nobody else waiting.
        if let Some(reply) = connect.answer(call).or_else(|| moves.answer(call, &files)).or_else(|| videos.answer(call, &files)).or_else(|| backup::answer(call, &files)) {
            return reply;
        }
        let id = call.param("id").unwrap_or("");
        let found = SONGS.iter().find(|song| song.0 == id);
        let mut loved = loved.lock().unwrap();
        let mut lists = lists.lock().unwrap();
        let hearts: Vec<String> = SONGS.iter().filter(|one| loved.contains(one.0)).map(|one| one.0.to_string()).collect();
        if let Some(reply) = lists.answer(call, &hearts, |id| SONGS.iter().find(|one| one.0 == id).map_or(Json::Null, |one| row(one, &loved))) {
            return reply;
        }
        let its: Vec<heard::Song> = SONGS.iter().map(|song| (song.0, song.1, song.2, song.3, song.5)).collect();
        if let Some(reply) = heard.lock().unwrap().answer(call, &its, &ALBUMS.iter().map(|album| (album.0, album.1, album.2, album.4)).collect::<Vec<_>>()) {
            return reply;
        }
        let mut brought = brought.lock().unwrap();
        for (name, songs) in brought.made() {
            lists.add(&name, songs);
        }
        if let Some(reply) = brought.answer(call, &SONGS.iter().map(|song| song.0).collect::<Vec<_>>(), lists.songs("p-2")) {
            return reply;
        }
        if let Some(cover) = tray::Tray::cover(&call.path) {
            return cover.map_or_else(|| Reply::page(404, "application/json", b"{}"), |cover| Reply::page(200, "image/jpeg", &files[&cover]));
        }
        if let Some(reply) = tray.lock().unwrap().answer(call) {
            return reply;
        }
        if let Some(reply) = vibe::answer(call, &SONGS.iter().map(|song| song.0).collect::<Vec<_>>()) {
            return reply;
        }
        let asked = || serde_json::from_slice::<Json>(&call.body).unwrap_or_default();
        let lines = |asked: &Json| asked["lines"].as_array().cloned().unwrap_or_default();
        match call.path.as_str() {
            // The file that may take the place of one that breaks off.
            path if path.starts_with("/atlas/api/repair/") => Reply::file(call, "audio/flac", &files["s-4.flac"]),
            "/rest/ping" if call.param("u") == Some("wrong") => Reply::refused(40, "Wrong username or password"),
            "/rest/ping" | "/rest/scrobble" => Reply::ok(""),
            "/rest/stream" if call.param("format") == Some("opus") => match found.and_then(|song| files.get(&format!("{}.opus", song.0)).or_else(|| files.get("s-6.opus"))) {
                Some(file) => Reply::audio("audio/ogg", file.clone()),
                None => Reply::refused(70, "Song not found"),
            },
            "/rest/stream" => match found.and_then(|song| Some((song, files.get(&format!("{}.{}", song.0, song.8)).or_else(|| files.get("s-6.flac"))?))) {
                Some((song, file)) => Reply::file(call, if song.8 == "mp3" { "audio/mpeg" } else { "audio/flac" }, file),
                None => Reply::refused(70, "Song not found"),
            },
            "/rest/getSong" => found.map_or_else(|| Reply::refused(70, "Song not found"), |found| inside("song", song(found, &loved))),
            "/rest/getCoverArt" if lists.cover(id).is_some() => match lists.cover(id) {
                Some(Ok(sent)) => Reply::page(200, "image/jpeg", sent),
                Some(Err(nth)) => Reply::page(200, "image/jpeg", &files[&format!("c-{nth}.jpg")]),
                None => Reply::refused(70, "Artwork not found"),
            },
            // Navidrome's own page names no covers: there an album's goes by the album.
            "/rest/getCoverArt" => match files.get(&format!("{}.jpg", match (id.strip_prefix("al-"), id.strip_prefix("mf-").and_then(|id| SONGS.iter().find(|song| song.0 == id))) { (Some(album), _) => cover(album), (_, Some(song)) => cover(song.3), _ => id.to_string() })) {
                Some(cover) => Reply::page(200, "image/jpeg", cover),
                None => Reply::refused(70, "Artwork not found"),
            },
            "/rest/getLyricsBySongId" => inside("lyricsList", match lyrics(id) { Json::Null => json!({}), lines => json!({"structuredLyrics": lines}) }),
            // One song whose heart is refused, to see that said.
            "/rest/star" | "/rest/unstar" if id == "s-7" => Reply::refused(50, "Not today"),
            "/rest/star" | "/rest/unstar" => {
                // An album and an artist are named another way than a song.
                let one = ["id", "albumId", "artistId"].iter().find_map(|name| call.param(name)).unwrap_or_default().to_string();
                if call.path == "/rest/star" { loved.insert(one); } else { loved.remove(&one); }
                Reply::ok("")
            }
            "/rest/getRandomSongs" => inside("randomSongs", json!({"song": HEARD.iter().map(|one| song(one, &loved)).collect::<Vec<_>>()})),
            "/rest/getAlbumList2" => {
                let number = |name: &str, or: usize| call.param(name).and_then(|told| told.parse().ok()).unwrap_or(or);
                let mut all: Vec<&Album> = ALBUMS.iter().collect();
                match call.param("type") {
                    Some("alphabeticalByName") => all.sort_by_key(|album| album.1),
                    Some("alphabeticalByArtist") => all.sort_by_key(|album| (album.2, album.1)),
                    _ => {}
                }
                inside("albumList2", json!({"album": all.into_iter().skip(number("offset", 0)).take(number("size", 10)).map(|album| album_told(album.0)).collect::<Vec<_>>()}))
            }
            "/auth/login" => Reply::json(r#"{"token":"t"}"#),
            "/api/song" => {
                let number = |name: &str, or: usize| call.param(name).and_then(|told| told.parse().ok()).unwrap_or(or);
                let mut all: Vec<&Song> = SONGS.iter().filter(|one| call.param("starred") != Some("true") || loved.contains(one.0)).collect();
                match call.param("_sort") {
                    Some("title") => all.sort_by_key(|one| one.1),
                    Some("artist") => all.sort_by_key(|one| (one.2, one.1)),
                    Some("play_count") => all.sort_by_key(|one| std::cmp::Reverse((one.5 * 7) % 41)),
                    _ => {}
                }
                let count = all.len();
                let (from, to) = (number("_start", 0).min(count), number("_end", 100).min(count));
                let mut reply = Reply::json(&Json::from(all[from..to].iter().map(|one| row(one, &loved)).collect::<Vec<_>>()).to_string());
                reply.more.push(("X-Total-Count", count.to_string()));
                reply
            }
            // What there is to read about one album: Apple's few words, and an article with a part that opens.
            "/atlas/api/stories" => Reply::json(r#"{"albums":{"al-1":"0123456789abcdef0123.json"},"artists":[{"name":"Mira Vale","albums":["al-1"],"f":"0123456789abcdef0124.json"},{"name":"Dovetail","albums":["al-14"],"f":"0123456789abcdef0124.json"}]}"#),
            "/atlas/stories/0123456789abcdef0123.json" => Reply::json(&json!({"facts": {}, "parts": [
                {"by": "Apple Music", "text": [{"p": ["Written over one winter in a boathouse with no heating, ", {"i": "Low Tide"}, " is the record on which Mira Vale stopped hiding behind the band. The songs are short, the rooms are small, and the water is never far. She played nearly everything herself, on borrowed instruments, with the windows open, and kept the gulls that came in with the takes. What was left out matters as much: there are no cymbals anywhere, and only two songs have a bass."]}]},
                {"by": "Wikipedia", "page": "Low Tide (album)", "text": [{"p": [{"i": "Low Tide"}, " is the third album by Mira Vale."]}, {"h2": "Recording"}, {"p": ["It was recorded in eleven days."]}, {"h3": "Instruments"}, {"li": ["A harmonium"]}, {"li": ["A tape machine"]}, {"h2": "Reception"}, {"p": ["It was well received."]}]}]}).to_string()),
            "/atlas/stories/0123456789abcdef0124.json" => Reply::json(&json!({"facts": {"since": "2009", "group": true, "from": "Harbour City"}, "parts": [
                {"by": "Apple Music", "text": [{"p": ["They met on a night ferry and wrote their first songs in its car deck, where the walls sang back. Every record since has been made in a room with an echo of its own: a boathouse, a dry dock, a water tower."]}, {"p": ["On stage they play in the dark."]}]},
            ]}).to_string()),
            // What artists' pages are dressed in: one has it all, one a square photo, one a wide picture, one a video that can't be had. The rest have nothing.
            "/atlas/api/looks" => {
                let of = |name: &str| ALBUMS.iter().filter(|album| album.2 == name).map(|album| album.0).collect::<Vec<_>>();
                let film = json!({"f": "00112233445566778801.mp4", "w": 1600, "h": 900, "s": 8.0});
                let part = |nth: u32, wide: u32, high: u32, kind: &str| json!({"f": format!("0011223344556677880{nth}.webp"), "w": wide, "h": high, "kind": kind});
                Reply::json(&json!({"artists": [
                    {"name": "Dovetail", "albums": of("Dovetail"), "video": film, "still": part(2, 1600, 900, "wide"), "logo": {"f": "00112233445566778804.webp", "w": 900, "h": 240, "white": true}},
                    {"name": "Fathom", "albums": of("Fathom"), "still": part(3, 1100, 1100, "photo")},
                    {"name": "Ivory Coastline", "albums": of("Ivory Coastline"), "still": part(2, 1600, 900, "wide")},
                    // Its video is not there any more.
                    {"name": "Rook", "albums": of("Rook"), "video": {"f": "00112233445566778809.mp4", "w": 1600, "h": 900, "s": 8.0}},
                ]}).to_string())
            }
            "/atlas/api/credits" => {
                let (songs, albums): (Vec<_>, Vec<_>) = (SONGS.iter().map(|one| (one.0, one.2, one.3)).collect(), ALBUMS.iter().map(|one| (one.0, one.2)).collect());
                Reply::json(&credits::list(&songs, &albums).to_string())
            }
            path if credits::FACES.iter().any(|face| path == format!("/atlas/covers/{face}")) => Reply::file(call, "image/webp", &files["00112233445566778803.webp"]),
            path if path.starts_with("/atlas/looks/") => match files.get(path.trim_start_matches("/atlas/looks/")) {
                Some(file) => Reply::file(call, if path.ends_with(".mp4") { "video/mp4" } else { "image/webp" }, file),
                None => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
            },
            "/rest/getAlbum" if ALBUMS.iter().any(|album| album.0 == id) => {
                let mut told = starred(album_told(id), &loved);
                told["song"] = SONGS.iter().filter(|song| song.3 == id).map(|one| song(one, &loved)).collect();
                inside("album", told)
            }
            "/rest/getArtists" => {
                let mut letters: BTreeMap<&str, BTreeMap<&str, Json>> = BTreeMap::new();
                for of in ALBUMS.iter() {
                    letters.entry(&of.2[..1]).or_default().insert(of.2, json!({"id": of.3, "name": of.2, "albumCount": ALBUMS.iter().filter(|album| album.3 == of.3).count()}));
                }
                inside("artists", json!({"index": letters.iter().map(|(letter, all)| json!({"name": letter, "artist": all.values().collect::<Vec<_>>()})).collect::<Vec<_>>()}))
            }
            "/rest/getArtist" => match ALBUMS.iter().filter(|album| album.3 == id).collect::<Vec<_>>() {
                all if all.is_empty() => Reply::refused(70, "Artist not found"),
                all => inside("artist", starred(json!({"id": id, "name": all[0].2, "albumCount": all.len(), "album": all.iter().map(|album| album_told(album.0)).collect::<Vec<_>>()}), &loved)),
            },
            "/rest/getStarred2" => inside("starred2", json!({
                "album": ALBUMS.iter().filter(|one| loved.contains(one.0)).map(|one| starred(album_told(one.0), &loved)).collect::<Vec<_>>(),
                "artist": ALBUMS.iter().map(|one| (one.3, one.2)).collect::<BTreeSet<_>>().into_iter().filter(|one| loved.contains(one.0)).map(|(id, name)| json!({"id": id, "name": name, "albumCount": ALBUMS.iter().filter(|album| album.3 == id).count(), "starred": STARRED})).collect::<Vec<_>>(),
                "song": SONGS.iter().filter(|one| loved.contains(one.0)).map(|one| song(one, &loved)).collect::<Vec<_>>()})),
            "/rest/search3" => {
                let (words, number) = (call.param("query").unwrap_or("").to_lowercase(), |name: &str| call.param(name).and_then(|told| told.parse().ok()).unwrap_or(20));
                let has = |name: &str| name.to_lowercase().contains(&words);
                let artists: BTreeMap<&str, Json> = ALBUMS.iter().filter(|album| has(album.2)).map(|album| (album.2, json!({"id": album.3, "name": album.2, "albumCount": ALBUMS.iter().filter(|other| other.3 == album.3).count()}))).collect();
                inside("searchResult3", json!({
                    "artist": artists.values().take(number("artistCount")).collect::<Vec<_>>(),
                    "album": ALBUMS.iter().filter(|album| has(album.1)).take(number("albumCount")).map(|album| album_told(album.0)).collect::<Vec<_>>(),
                    "song": SONGS.iter().filter(|one| has(one.1)).take(number("songCount")).map(|one| song(one, &loved)).collect::<Vec<_>>(),
                }))
            }
            "/atlas/api/songkeys" => {
                let mut songs: serde_json::Map<String, Json> = SONGS.iter().map(|song| (song.0.to_string(), json!({"t": format!("k-{}", song.0)}))).collect();
                for (id, key) in [("s-1", "Am"), ("s-2", "C"), ("s-3", "Em"), ("s-4", "G")] {
                    songs[id]["use"] = key.into();
                }
                Reply::json(&json!({"songs": songs}).to_string())
            }
            "/atlas/plcovers/am1.jpg" => Reply::page(200, "image/jpeg", &files["c-2.jpg"]),
            "/atlas/api/readings" => {
                let told: Vec<Json> = lines(&asked()).iter().map(|line| line.as_str().and_then(|line| Some(json!([[0, line.chars().count(), line_told(line)?.0]]))).unwrap_or(Json::Null)).collect();
                Reply::json(&json!({"lines": told}).to_string())
            }
            "/atlas/api/english" => {
                let told: Vec<Json> = lines(&asked()).iter().map(|line| line.as_str().and_then(line_told).map_or(Json::Null, |told| told.1.into())).collect();
                let is_foreign = told.iter().any(|line| !line.is_null());
                // To see it come later: so many times it is still to be made.
                if is_foreign && english_waits.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1)).is_ok() {
                    return Reply::json(r#"{"of": "ja", "state": "waiting", "lines": []}"#);
                }
                Reply::json(&if !is_foreign { json!({"of": "en", "state": "none"}) } else { json!({"of": "ja", "state": "made", "by": "a model", "lines": told}) }.to_string())
            }
            // What is found in the lyrics: every song has a line, and one sings in Japanese and is found by its sound.
            "/atlas/api/lyrics/search" => {
                let wanted = call.param("q").unwrap_or("").to_lowercase();
                if wanted.chars().count() < 2 {
                    return Reply::page(400, "application/json", br#"{"error":"too short"}"#);
                }
                // To see that said: nobody can look, or not at once.
                if wanted == "nobody" {
                    return Reply::page(503, "application/json", br#"{"error":"the lyrics are being read"}"#);
                }
                if wanted == "the wind" {
                    std::thread::sleep(std::time::Duration::from_millis(1200));
                }
                let told = |one: &Song, line: &str, at: Json, sound: Option<&str>| json!({"id": one.0, "title": one.1, "artist": one.2, "album": album(one.3).1, "line": line, "prev": "", "next": "", "at": at, "how": if sound.is_some() { "sound" } else { "words" }, "sound": sound});
                let night = NIGHT.iter().enumerate().filter_map(|(at, line)| Some((at, *line, line_told(line)?.0))).filter(|(_, line, sound)| line.contains(&wanted) || sound.contains(&wanted)).take(1).map(|(at, line, sound)| {
                    told(&HEARD[4], line, json!(3.0 + at as f64 * 5.0), Some(sound).filter(|_| !line.contains(&wanted)))
                });
                let sung = SONGS.iter().filter(|one| one.3 != "al-3").enumerate().map(|(at, one)| (at, one, PAPER[(at * 5 + 6) % 48].trim_start_matches("2:"))).filter(|(_, _, line)| line.contains(&wanted)).map(|(at, one, line)| {
                    told(one, line, if at % 4 == 3 { Json::Null } else { json!(20.4 + at as f64) }, None)
                });
                let found: Vec<Json> = night.chain(sung).take(30).collect();
                // Songs that mean it: only for rain.
                let rain = [("雨が降る", "The rain comes down"), ("Дождь идёт весь день, а я всё жду", "All day the rain falls, and I still wait"), ("La lluvia cae sobre la ciudad", "Over the city the rain falls")];
                let mean: Vec<Json> = SONGS.iter().skip(8).take(if call.param("english").is_some() { 8 } else { 0 }).enumerate().map(|(at, one)| (one, rain[at % 3], at)).filter(|(_, (_, english), _)| english.to_lowercase().contains(&wanted)).map(|(one, (line, english), at)| {
                    let mut told = told(one, line, json!(14.0 + at as f64), None);
                    (told["how"], told["english"]) = (json!("english"), json!(english));
                    told
                }).collect();
                Reply::json(&json!({"q": wanted, "total": found.len(), "results": found, "english": {"total": mean.len(), "results": mean}}).to_string())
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
