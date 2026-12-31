//! The Explore page: the daily mix, some albums picked for the day, and rows of albums.
//!
//! The daily mix is thirty songs. It starts with one that was played lately. After that, songs the person
//! knows (played lately, played most, or loved) and songs they have hardly or never played take turns, and each
//! is picked by how well it follows the ones before it (`smart`): tempo, genres and key.
//!
//! It is made once a day and kept in a file, so it is the same all day long, also after the app is closed.
//! `again` makes another one. The day is the page's word: it knows what day it is where the person is.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde_json::json;

use crate::atlas;
use crate::browse::{Json, a_song, an_album, in_words};
use crate::smart::{self, Facts, key_of};
use crate::subsonic::{AlbumOrder, Server, Song, SongOrder};

/// How many songs the mix has.
pub const SONGS: usize = 30;
/// How many albums a row has.
pub const ROW: usize = 8;
/// How many albums stand round the mix's cover: as many as the app's own icon has dots.
const DOTS: usize = 11;
/// The most songs of one artist in a mix.
pub const OF_ONE: usize = 2;
/// How much the fit counts in picking, 0 to 100 (`smart::next`).
const STRENGTH: u32 = 70;
/// Shorter or longer than this is an interlude or a whole set, not a song for a mix. In seconds.
pub(crate) const LENGTHS: std::ops::RangeInclusive<u64> = 60..=900;
/// A song played this often is known. One played less is still news.
const KNOWN: u64 = 3;
/// Goes up when what is kept in the file changes shape.
const SHAPE: u64 = 1;

/// What is known of a song for fitting it to others. `keys` are Atlas's, by Navidrome's song id.
pub(crate) fn facts(song: &Song, keys: &BTreeMap<String, String>) -> Facts {
    Facts {
        bpm: song.bpm.map(f64::from),
        genres: song.genres.clone(),
        key: key_of(keys.get(&song.id)),
    }
}

/// Puts a mix together from what is known and what is fresh, both in the order they are preferred to start
/// from. `luck` is not 0. Runs dry sooner than `SONGS` when there are not enough songs.
pub fn mix(known: &[Song], fresh: &[Song], keys: &BTreeMap<String, String>, luck: &mut u64) -> Vec<Song> {
    let fits = |song: &&Song| song.duration.is_some_and(|seconds| LENGTHS.contains(&seconds));
    let mut pools: [Vec<&Song>; 2] = [known.iter().filter(fits).collect(), fresh.iter().filter(fits).collect()];
    let (mut mix, mut recent): (Vec<Song>, Vec<Facts>) = (Vec::new(), Vec::new());
    let (mut used, mut of_artist): (HashSet<(String, String)>, HashMap<String, usize>) = (HashSet::new(), HashMap::new());
    while mix.len() < SONGS {
        // They take turns. When one runs out, the other goes on.
        let turn = mix.len() % 2;
        let Some(pool) = [turn, 1 - turn].into_iter().find(|at| !pools[*at].is_empty()) else { break };
        let at = if mix.is_empty() {
            // The first is one of the ten at the front of the known ones: those were played last.
            let among = pools[pool].len().min(10);
            smart::next(&vec![Facts::default(); among], &[], 0, luck)
        } else {
            let offered: Vec<Facts> = pools[pool].iter().map(|song| facts(song, keys)).collect();
            smart::next(&offered, &recent, STRENGTH, luck)
        };
        let Some(at) = at else { break };
        let song = pools[pool].swap_remove(at);
        // The same song on a single and on its album is one song. So is one that stands in both pools.
        let name = (song.artist.to_lowercase(), song.title.to_lowercase());
        let artist = of_artist.entry(song.artist.to_lowercase()).or_insert(0);
        if *artist >= OF_ONE || !used.insert(name) {
            continue;
        }
        *artist += 1;
        recent.push(facts(song, keys));
        mix.push(song.clone());
    }
    mix
}

/// Asks Navidrome for songs to choose from, and makes a mix.
fn fresh_mix(server: &Server, luck: &mut u64) -> Result<Vec<Song>, String> {
    let mut known = server.songs(SongOrder::PlayedLast, 100, 0).map_err(in_words)?.songs;
    known.extend(server.songs(SongOrder::MostPlayed, 200, 0).map_err(in_words)?.songs);
    known.retain(|song| song.plays > 0);
    known.extend(server.loved_songs(200).map_err(in_words)?);
    let mut seen = HashSet::new();
    known.retain(|song| seen.insert(song.id.clone()));
    let mut fresh = server.random_songs(500).map_err(in_words)?;
    fresh.retain(|song| song.plays < KNOWN && !seen.contains(&song.id));
    // Without Atlas there are no keys, and the mix goes by tempo and genres.
    let keys = atlas::keys(server).unwrap_or_default();
    Ok(mix(&known, &fresh, &keys, luck))
}

/// What was kept for this day and this person, when it can be read.
fn kept(file: &Path, who: &str, day: &str) -> Option<Json> {
    let held: Json = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    let is = held["shape"] == SHAPE && held["who"] == who && held["day"] == day && held["mix"].is_array() && held["albums"].is_array();
    is.then_some(held)
}

/// The dots round the mix's cover, `[{cover, album}]`: its first albums in the order of its songs, each once.
fn dots(mix: &Json) -> Vec<Json> {
    let mut seen = HashSet::new();
    let songs = mix.as_array().into_iter().flatten().filter(|song| song["cover"].is_string());
    let once = songs.filter(|song| seen.insert(song["album_id"].as_str().or(song["cover"].as_str())));
    once.take(DOTS).map(|song| json!({"cover": song["cover"], "album": song["album_id"]})).collect()
}

/// A page that a version before the covers kept, with its dots. Any other is as it was.
pub fn with_dots(mut page: Json) -> Json {
    if !page["dots"].is_array() {
        page["dots"] = dots(&page["mix"]).into();
    }
    page
}

/// Held from looking for today's mix until it is written down: Explore and the cover in Playlists may ask at the same time,
/// and the first look of the day would make two mixes.
static MAKES: Mutex<()> = Mutex::new(());

/// The Explore page: `{day, mix: [song], dots: [{cover, album}], albums: [album], rows: [{label, albums}]}`. `dots` are
/// what the mix's cover is drawn from (docs/DIAL.md), and `albums` the ones picked for the day. `day` is like "2026-12-16". With
/// `again` a new mix and new albums are made for the day. `seed` is any number, such as the clock's: it sets how the picks fall.
pub fn page(server: &Server, file: &Path, day: &str, again: bool, seed: u64) -> Result<Json, String> {
    if day.len() != 10 || !day.bytes().all(|byte| byte.is_ascii_digit() || byte == b'-') {
        return Err("That is not a day.".to_string());
    }
    let albums = |order| Ok::<Vec<Json>, String>(server.albums(order, ROW, 0).map_err(in_words)?.iter().map(an_album).collect());
    let who = format!("{} {}", server.address(), server.user());
    let makes = MAKES.lock().unwrap_or_else(PoisonError::into_inner);
    let today = match kept(file, &who, day).filter(|_| !again) {
        Some(today) => today,
        None => {
            let mut luck = seed.max(1);
            let mix: Vec<Json> = fresh_mix(server, &mut luck)?.iter().map(a_song).collect();
            let today = json!({"shape": SHAPE, "who": who, "day": day, "mix": mix, "albums": albums(AlbumOrder::Random)?});
            // One that can't be written down is made again the next time the app is opened.
            if let Some(folder) = file.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            if let Err(why) = std::fs::write(file, today.to_string()) {
                eprintln!("The daily mix could not be kept: {why}");
            }
            today
        }
    };
    drop(makes);
    let mut rows = Vec::new();
    for (label, order) in [("Played last", AlbumOrder::PlayedLast), ("Added last", AlbumOrder::Newest), ("Played most", AlbumOrder::MostPlayed)] {
        let albums = albums(order)?;
        if !albums.is_empty() {
            rows.push(json!({"label": label, "albums": albums}));
        }
    }
    Ok(json!({"day": day, "mix": today["mix"], "dots": dots(&today["mix"]), "albums": today["albums"], "rows": rows}))
}
