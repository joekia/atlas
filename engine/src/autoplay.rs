//! Autoplay: when the queue is about to run out, songs that fit are lined up after it, so the music goes on.
//!
//! The songs are picked by the smart rule (`smart`): each by how well it follows the ones before it, by
//! tempo, genres and key. How much the fit counts is the listener's to say, from 0 (any song) to 100 (almost
//! always a close fit). They come from Navidrome's own random songs, a few hundred at a time, so that a
//! library is drawn on evenly, and never a song that is lined up already.
//!
//! It works in three steps, so that nothing waits on Navidrome while the queue is held: `asked` notes how
//! the queue stands, `more` asks Navidrome and picks, `line_up` adds the songs, unless the queue was changed
//! meanwhile.

use std::collections::{BTreeMap, HashSet};

use serde_json::json;

use crate::atlas;
use crate::browse::{Json, a_song, in_words};
use crate::daily::{LENGTHS, facts};
use crate::queue::{Queue, Then};
use crate::smart::{self, Facts};
use crate::subsonic::{Server, Song};

/// How many songs are lined up at a time.
pub const AT_A_TIME: usize = 5;
/// How much the fit counts until the listener says otherwise, 0 to 100.
pub const STRENGTH: u32 = 70;
/// How many random songs Navidrome is asked for, to choose from.
const OFFERED: usize = 300;
/// How many of the queue's last songs the first pick is fitted to.
const TAIL: usize = 3;

/// The listener's choice: whether autoplay is on, and how much the fit counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting {
    pub on: bool,
    /// 0 to 100.
    pub strength: u32,
}

impl Default for Setting {
    /// On: the music goes on by itself, as Joey asked ("continuous autoplay").
    fn default() -> Setting {
        Setting { on: true, strength: STRENGTH }
    }
}

impl Setting {
    /// A strength over 100 is 100.
    pub fn new(on: bool, strength: u32) -> Setting {
        Setting { on, strength: strength.min(100) }
    }

    /// What `keep` wrote. Anything else, or a part that is missing, gives what a new app starts with.
    pub fn read(text: &str) -> Setting {
        let kept: Json = serde_json::from_str(text).unwrap_or(Json::Null);
        let start = Setting::default();
        Setting::new(kept["on"].as_bool().unwrap_or(start.on), kept["strength"].as_u64().map_or(start.strength, |strength| strength.min(100) as u32))
    }

    /// The setting as it is kept in a file.
    pub fn keep(&self) -> String {
        self.told().to_string()
    }

    /// The setting for a page: `{on, strength}`.
    pub fn told(&self) -> Json {
        json!({"on": self.on, "strength": self.strength})
    }
}

/// How the queue stood when more songs were asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    stamp: Vec<u64>,
    songs: Vec<Json>,
    /// Songs are mixed into each other: those that mix come sooner.
    mixed: bool,
}

/// Notes how the queue stands, when it wants more songs. None when it does not.
pub fn asked(queue: &Queue) -> Option<Asked> {
    queue.wants_more().then(|| Asked { stamp: queue.stamp(), songs: queue.songs().to_vec(), mixed: queue.is_mixed() })
}

/// A song by who plays it and what it is called. The same song on a single and on its album is one song.
fn name(artist: &str, title: &str) -> (String, String) {
    (artist.to_lowercase(), title.to_lowercase())
}

/// Picks up to `AT_A_TIME` songs from those on offer, each by how well it follows the ones before it.
/// `tail` is what is known of the queue's last songs, the newest last. `lined` are the songs lined up
/// already: none of them is picked again, by id or by name. One song of an artist at most, and nothing
/// shorter than a minute or longer than a quarter of an hour. `mixed` is whether songs are mixed into each other.
/// `luck` is not 0.
pub fn pick(tail: &[Facts], offered: &[Song], keys: &BTreeMap<String, String>, lined: &[Json], (strength, mixed): (u32, bool), luck: &mut u64) -> Vec<Song> {
    let text = |song: &Json, field: &str| song[field].as_str().unwrap_or_default().to_string();
    let ids: HashSet<String> = lined.iter().map(|song| text(song, "id")).collect();
    let mut names: HashSet<(String, String)> = lined.iter().map(|song| name(&text(song, "artist"), &text(song, "title"))).collect();
    let mut pool: Vec<&Song> = offered.iter().filter(|song| !ids.contains(&song.id) && song.duration.is_some_and(|seconds| LENGTHS.contains(&seconds))).collect();
    let (mut picked, mut recent, mut artists): (Vec<Song>, Vec<Facts>, HashSet<String>) = (Vec::new(), tail.to_vec(), HashSet::new());
    while picked.len() < AT_A_TIME {
        let on_offer: Vec<Facts> = pool.iter().map(|song| facts(song, keys)).collect();
        let next = if mixed { smart::next_to_mix } else { smart::next };
        let Some(at) = next(&on_offer, &recent, strength, luck) else { break };
        let song = pool.swap_remove(at);
        if artists.contains(&song.artist.to_lowercase()) || !names.insert(name(&song.artist, &song.title)) {
            continue;
        }
        artists.insert(song.artist.to_lowercase());
        recent.push(facts(song, keys));
        picked.push(song.clone());
    }
    picked
}

/// Asks Navidrome for songs to choose from and picks the ones to line up, each as a page is told a song,
/// with `auto` set. `strength` is how much the fit counts, 0 to 100. `seed` is any number, such as the
/// clock's: it sets how the picks fall. An empty list when the library has nothing left to offer.
pub fn more(server: &Server, asked: &Asked, strength: u32, seed: u64) -> Result<Vec<Json>, String> {
    let offered = server.random_songs(OFFERED).map_err(in_words)?;
    // Without Atlas there are no keys, and the picks go by tempo and genres.
    let keys = atlas::keys(server).unwrap_or_default();
    // The queue keeps no tempo and no genres. A song that can't be looked up is left out of the fitting.
    let from = asked.songs.len().saturating_sub(TAIL);
    let tail: Vec<Facts> = asked.songs[from..].iter().filter_map(|song| server.song(song["id"].as_str()?).ok()).map(|song| facts(&song, &keys)).collect();
    let mut luck = seed.max(1);
    let picked = pick(&tail, &offered, &keys, &asked.songs, (strength, asked.mixed), &mut luck);
    Ok(picked
        .iter()
        .map(|song| {
            let mut told = a_song(song);
            told["auto"] = json!(true);
            told
        })
        .collect())
}

/// Lines the songs up at the end of the queue, and answers as the queue tells a page. None, with the queue
/// left as it was, when there are no songs, or when the queue was changed since `asked` or no longer wants
/// more: they were picked to follow songs that are not there now.
pub fn line_up(queue: &mut Queue, asked: &Asked, songs: &[Json]) -> Option<Json> {
    if songs.is_empty() || queue.stamp() != asked.stamp || !queue.wants_more() {
        return None;
    }
    let then = queue.add(&json!(songs), false).ok()?;
    debug_assert_eq!(then, Then::Stay);
    Some(queue.told(then))
}
