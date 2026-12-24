//! One dot per playable recording in the signed-in library. ATLAS contributes
//! sound coordinates and listening counts but never decides which IDs can play.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde_json::{Value, json};

use crate::atlas;
use crate::browse::{a_song, in_words};
use crate::subsonic::{Server, Song, SongOrder};

const BATCH: usize = 500;
const CHANGED: &str = "The library changed while Orbits was loading. Refresh to try again.";

/// Read every page. A partial fetch must not replace a complete offline map.
fn library(server: &Server) -> Result<Vec<Song>, String> {
    let mut songs = Vec::new();
    let mut seen = HashSet::new();
    let mut from = 0;
    loop {
        let page = server.songs(SongOrder::ByTitle, BATCH, from).map_err(in_words)?;
        let before = songs.len();
        songs.extend(page.songs.into_iter().filter(|s| seen.insert(s.id.clone())));
        from += page.taken;
        if let Some(total) = page.total {
            if from as u64 >= total {
                if songs.len() as u64 != total {
                    return Err(CHANGED.into());
                }
                break;
            }
        } else if page.taken < BATCH {
            break;
        }
        if before == songs.len() {
            return Err(CHANGED.into());
        }
    }
    Ok(songs)
}

/// The two optional ATLAS reads are bounded so that a slow companion
/// server cannot hold up the map indefinitely.
pub fn page(server: &Server) -> Result<Value, String> {
    let songs = library(server)?;
    if songs.is_empty() {
        return Ok(json!([]));
    }
    let read = |path| atlas::get_with_timeout(server, path, Duration::from_secs(5)).unwrap_or_default();
    let lib = read("/api/lib");
    let keys = if lib["tracks"].is_array() { read("/api/songkeys?by=nd") } else { Value::Null };
    Ok(join(songs, &lib, &keys))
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
