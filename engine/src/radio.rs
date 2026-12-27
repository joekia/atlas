//! Song Radio: one song, and songs like it after it.
//!
//! Each is picked by how well it fits that song first and the one before it second, by tempo, genres and key
//! (`smart`). They come from the library's songs of the same genres, other ones each time. Once they have played,
//! autoplay goes on from there.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::atlas;
use crate::browse::{Json, a_song, in_words};
use crate::daily::{LENGTHS, facts};
use crate::smart;
use crate::subsonic::{Server, Song};

/// How many songs follow the first.
pub const SONGS: usize = 25;
/// The most songs of one artist among them. They never come one right after the other.
pub const OF_ONE: usize = 2;
/// How much the fit counts, 0 to 100: these are to be like the song, more than autoplay's are.
const STRENGTH: u32 = 100;
/// How many of a song's genres are asked for, and how many songs of each.
const GENRES: usize = 3;
const OF_A_GENRE: usize = 300;
/// With fewer songs than this to choose from, the rest of the library is asked too.
const ENOUGH: usize = 150;

/// Picks the songs that follow `first` from those on offer. `luck` is not 0.
pub fn pick(first: &Song, offered: &[Song], keys: &BTreeMap<String, String>, luck: &mut u64) -> Vec<Song> {
    let artist = |song: &Song| song.artist.to_lowercase();
    // The same song on a single and on its album is one song.
    let name = |song: &Song| (artist(song), song.title.to_lowercase());
    let mut names = HashSet::from([name(first)]);
    let mut of_artist = HashMap::from([(artist(first), 1)]);
    let mut pool: Vec<&Song> = offered.iter().filter(|song| song.id != first.id && song.duration.is_some_and(|seconds| LENGTHS.contains(&seconds))).collect();
    let mut picked: Vec<Song> = Vec::new();
    while picked.len() < SONGS {
        let before = picked.last().unwrap_or(first);
        let on_offer: Vec<_> = pool.iter().map(|song| facts(song, keys)).collect();
        // The one named last counts most (`smart::fit_after`).
        let Some(at) = smart::next(&on_offer, &[facts(before, keys), facts(first, keys)], STRENGTH, luck) else { break };
        let song = pool.swap_remove(at);
        let many = of_artist.entry(artist(song)).or_insert(0);
        if *many >= OF_ONE || artist(before) == artist(song) || !names.insert(name(song)) {
            continue;
        }
        *many += 1;
        picked.push(song.clone());
    }
    picked
}

/// The song with this id and the ones that follow it, each as a page is told a song. `seed` is any number, such as
/// the clock's: it sets how the picks fall.
pub fn songs(server: &Server, id: &str, seed: u64) -> Result<Json, String> {
    let first = server.song(id).map_err(in_words)?;
    let mut offered = Vec::new();
    for genre in first.genres.iter().take(GENRES) {
        offered.extend(server.random_songs_of(genre, OF_A_GENRE).map_err(in_words)?);
    }
    if offered.len() < ENOUGH {
        offered.extend(server.random_songs(500).map_err(in_words)?);
    }
    let mut seen = HashSet::new();
    offered.retain(|song| seen.insert(song.id.clone()));
    // Without Atlas there are no keys, and the picks go by tempo and genres.
    let keys = atlas::keys(server).unwrap_or_default();
    let picked = pick(&first, &offered, &keys, &mut seed.max(1));
    if picked.is_empty() {
        return Err("There is no other song in the library that could follow this one.".to_string());
    }
    Ok(std::iter::once(&first).chain(&picked).map(a_song).collect())
}
