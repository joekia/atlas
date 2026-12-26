//! One dot per playable recording in the signed-in library. ATLAS contributes
//! sound coordinates and listening counts but never decides which IDs can play.

use std::collections::{HashMap, HashSet};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::atlas;
use crate::browse::{a_song, in_words, marked, unless_had};
use crate::offline::Snapshots;
use crate::subsonic::{Server, Song, SongOrder, Songs};

/// How many songs one ask is for. Navidrome sorts the whole library for every ask, however few songs it is for,
/// so a few large asks are less work for it than many small ones. (Ten asks of 500, one after the other, took
/// half a minute on Dec 25, 2026, while the NAS was busy.)
const BATCH: usize = 2000;
/// How many asks Navidrome has from the map at a time, however large the library is.
const AT_ONCE: usize = 4;
const CHANGED: &str = "The library changed while Orbits was loading. Refresh to try again.";
/// The map's name among the saved pages.
const SAVED: &str = "orbits/v1";

/// How long each part of the map took to come, for the record.
#[derive(Default)]
struct Took {
    songs: Duration,
    asks: usize,
    atlas: Duration,
    /// Atlas did not tell everything, so what it told before was kept.
    kept: bool,
}

/// What the page is handed: `{mark, page, took}`, or `{same, took}` when it has the answer already (`have`).
/// With `saved` it is what this computer has of the map, at once and without a word to Navidrome, as
/// `{mark, page}`. Null when it has none: then the page has to wait for the real answer.
pub fn answer(pages: &Snapshots, server: &Server, have: Option<&str>, saved: bool) -> Result<Value, String> {
    if saved {
        let map = pages.saved(server, SAVED).filter(|map| map.as_array().is_some_and(|songs| !songs.is_empty()));
        return Ok(map.map_or(Value::Null, marked));
    }
    let mut took = None;
    let map = pages.page(server, SAVED, || {
        let (map, parts) = read(server, || pages.saved(server, SAVED))?;
        took = Some(parts);
        Ok(map)
    });
    let mut answer = unless_had(map, have)?;
    if let Some(took) = took {
        answer["took"] = json!({"songs": took.songs.as_millis() as u64, "asks": took.asks, "atlas": took.atlas.as_millis() as u64, "kept": took.kept});
    }
    Ok(answer)
}

/// Read every song, and in how many asks. The first ask says how many there are, and the rest are asked for a
/// few at a time. A partial fetch must not replace a complete offline map.
fn library(server: &Server) -> Result<(Vec<Song>, usize), String> {
    let ask = |from| server.songs(SongOrder::ByTitle, BATCH, from).map_err(in_words);
    let mut parts: Vec<Songs> = vec![ask(0)?];
    let total = parts[0].total;
    let mut from = parts[0].taken;
    match total.and_then(|total| usize::try_from(total).ok()) {
        Some(total) if from < total => {
            if from < BATCH {
                return Err(CHANGED.into());
            }
            let rest: Vec<usize> = (from..total).step_by(BATCH).collect();
            for some in rest.chunks(AT_ONCE) {
                parts.extend(thread::scope(|asks| {
                    let asked: Vec<_> = some.iter().map(|&from| asks.spawn(move || ask(from))).collect();
                    asked.into_iter().map(|one| one.join().unwrap_or_else(|_| Err(CHANGED.into()))).collect::<Result<Vec<_>, _>>()
                })?);
            }
        }
        Some(_) => {}
        // Navidrome did not say how many: one after the other, until a part is not full.
        None => {
            while parts.last().is_some_and(|part| part.taken == BATCH) {
                parts.push(ask(from)?);
                from += BATCH;
            }
        }
    }
    let asks = parts.len();
    let mut seen = HashSet::new();
    let songs: Vec<Song> = parts.into_iter().flat_map(|part| part.songs).filter(|song| seen.insert(song.id.clone())).collect();
    if total.is_some_and(|total| songs.len() as u64 != total) {
        return Err(CHANGED.into());
    }
    Ok((songs, asks))
}

/// The whole map, asked for now.
pub fn page(server: &Server) -> Result<Value, String> {
    read(server, || None).map(|(map, _)| map)
}

/// The songs and what Atlas knows of them are asked for at the same time. The two optional ATLAS reads are
/// bounded so that a slow companion server cannot hold up the map indefinitely. What it did not tell this time
/// is taken from the map that was saved (`before`): a busy moment must not take the colours off the songs.
fn read(server: &Server, before: impl FnOnce() -> Option<Value>) -> Result<(Value, Took), String> {
    let began = Instant::now();
    let read = |path| atlas::get_with_timeout(server, path, Duration::from_secs(5)).unwrap_or_default();
    let (songs, lib, keys, mut took) = thread::scope(|asks| {
        let companion = asks.spawn(|| {
            let lib = read("/api/lib");
            let keys = if lib["tracks"].is_array() { read("/api/songkeys?by=nd") } else { Value::Null };
            (lib, keys, began.elapsed())
        });
        let songs = library(server);
        let here = began.elapsed();
        let (lib, keys, atlas) = companion.join().unwrap_or_default();
        songs.map(|(songs, asks)| (songs, lib, keys, Took { songs: here, asks, atlas, kept: false }))
    })?;
    if songs.is_empty() {
        return Ok((json!([]), took));
    }
    let whole = lib["tracks"].is_array() && keys["songs"].is_object();
    let mut map = join(songs, &lib, &keys);
    if !whole && let Some(before) = before() {
        keep(&mut map, &before);
        took.kept = true;
    }
    Ok((map, took))
}

/// Puts what the map of before knew of a song where the map of now knows nothing.
fn keep(map: &mut Value, before: &Value) {
    let knew: HashMap<_, _> = before.as_array().into_iter().flatten().filter_map(|row| Some((row["song"]["id"].as_str()?, row))).collect();
    for row in map.as_array_mut().into_iter().flatten() {
        let Some(old) = row["song"]["id"].as_str().and_then(|id| knew.get(id)) else { continue };
        for what in ["year", "g", "colour"] {
            if row[what].is_null() {
                row[what] = old[what].clone();
            }
        }
        if row["family"] == 8 && !old["family"].is_null() {
            row["family"] = old["family"].clone();
        }
        if old["plays"].as_u64() > row["plays"].as_u64() {
            row["plays"] = old["plays"].clone();
        }
    }
}

fn join(songs: Vec<Song>, lib: &Value, keys: &Value) -> Value {
    // lib_rows in ATLAS. Album keys and Navidrome album IDs occupy
    // different namespaces. Never join recordings by their display names.
    let albums = lib["albums"].as_array().into_iter().flatten();
    let mut by_album = HashMap::new();
    let mut by_nd = HashMap::new();
    for row in albums {
        if let Some(id) = row[0].as_str() {
            by_album.insert(id, row);
        }
        if let Some(id) = row[13].as_str().filter(|id| !id.is_empty()) {
            by_nd.insert(id, row);
        }
    }
    let tracks: HashMap<_, _> = lib["tracks"].as_array().into_iter().flatten()
        .filter_map(|row| Some((row[0].as_str()?, row))).collect();

    Value::Array(songs.into_iter().map(|song| {
        let track = keys["songs"][&song.id]["t"].as_str()
            .and_then(|id| tracks.get(id).copied()).unwrap_or(&Value::Null);
        let album = track[2].as_str().and_then(|id| by_album.get(id))
            .or_else(|| song.album_id.as_deref().and_then(|id| by_nd.get(id)))
            .copied().unwrap_or(&Value::Null);
        let family = album[5].as_u64().filter(|n| *n < 9).unwrap_or(8);
        let point = track[10].as_array().filter(|p| p.len() == 3 && p.iter().all(|x| x.as_f64().is_some_and(|v| v.abs() <= 10.0)));
        let plays = song.plays.max(track[7].as_u64().unwrap_or(0));
        let year = song.year.map(u64::from).or_else(|| album[4].as_u64()).filter(|y| *y <= 9999);
        // The main colour of the album's cover, as ATLAS worked it out: "#" and six hex digits. Anything else is
        // no colour, and the map then draws the song in its genre's.
        let colour = album[11].as_str().filter(|c| c.len() == 7 && c.starts_with('#') && c.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit));
        // Do not forward the key index, file paths or any other user's songs.
        json!({"song": a_song(&song), "plays": plays, "year": year, "family": family, "g": point, "colour": colour})
    }).collect())
}
