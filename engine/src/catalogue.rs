//! The engine's own list of the whole library, for when there is no connection: every song, album and artist. The pages are
//! made from it then (`pages`), and a search is answered from it (`finding`). What a search says of files, "24/96", is found in it
//! with a connection too (`formats`).
//!
//! - It is one file in a folder that stays, beside the settings: what the system empties may be gone when it is needed most.
//! - It is read anew behind everything else, when Navidrome says that the library has changed (`Server::library_sign`), and
//!   once a day for the plays and the hearts.
//! - It is written whole or not at all. An answer that broke off changes nothing, and neither does one that is far too short:
//!   Navidrome can say "nothing" while its disk is away. Only when that stays so for days is it believed.
//! - Nothing of it is in memory until it is needed, and what nobody asked for in a while is let go.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::ser::SerializeSeq;
use serde::{Deserialize, Serialize, Serializer};

use crate::kept::key;
use crate::media::Desk;
use crate::shelf::put;
use crate::source::lock;
use crate::subsonic::{Album, Filed, Letter, Server, Someone, Song};
use crate::when::plain;

mod finding;
mod formats;
mod pages;
mod sung;

pub use formats::{Beside, asks_for, not_yet};
pub(crate) use pages::About;
pub use pages::Known;

/// Goes up with any change to the rows below: a list of another shape is read anew.
const SHAPE: u32 = 1;
/// How long after the sign-in Navidrome is asked whether the library has changed, how often after that, and how soon again when
/// it could not be asked. In seconds.
const FIRST_LOOK: u64 = 10;
const LOOK: u64 = 15 * 60;
const LOOK_AGAIN: u64 = 60;
/// How long the list is good while the library stays as it is, and one that came too short. In seconds.
const GOOD: u64 = 24 * 3600;
const SHORT_GOOD: u64 = 6 * 3600;
/// How long it has to come too short before that is what there is. In seconds.
const SHORT_FOR: u64 = 3 * 24 * 3600;
/// How long it stays in memory after it was needed.
const LET_GO: Duration = Duration::from_secs(60);
/// How long a part of the list waits for the song that plays, at the most.
const WAITS: Duration = Duration::from_secs(20);

// ---- The list

/// A row is written as its fields one after the other, without their names: there are as many as there are songs.
macro_rules! rows {
    ($($(#[$about:meta])* struct $row:ident { $($(#[$of:meta])* $field:ident: $kind:ty,)* })*) => {$(
        $(#[$about])*
        #[derive(Deserialize)]
        struct $row { $($(#[$of])* $field: $kind,)* }

        impl Serialize for $row {
            fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                let mut row = to.serialize_seq(None)?;
                $(row.serialize_element(&self.$field)?;)*
                row.end()
            }
        }
    )*};
}

// A number that is not known is 0. Everything that is the same for many stands once in the list, and is named by its place.
rows! {
    struct List {
        shape: u32,
        /// By name, the way Navidrome sorts them.
        people: Vec<Person>,
        letters: Vec<(String, Vec<u32>)>,
        /// The one added last first.
        albums: Vec<Record>,
        /// By title.
        songs: Vec<Track>,
        /// What songs and albums say they are by, and the endings of files.
        names: Vec<Box<str>>,
        genres: Vec<Vec<String>>,
        kinds: Vec<Vec<String>>,
    }

    struct Person {
        id: Box<str>,
        name: Box<str>,
        /// The name it is sorted by, when that is another one: "Utada, Hikaru".
        sort: Box<str>,
        albums: u32,
        loved: bool,
    }

    struct Record {
        id: Box<str>,
        name: Box<str>,
        artist: u32,
        /// Who it is by. The first is the one its name leads to.
        by: Box<[u32]>,
        year: u32,
        songs: u32,
        seconds: u32,
        cover: Option<Box<str>>,
        #[serde(default)]
        version: Option<Box<str>>,
        kinds: u32,
        compilation: bool,
        genres: u32,
        plays: u32,
        loved: bool,
        /// Its place among the albums by name.
        place: u32,
    }

    struct Track {
        id: Box<str>,
        title: Box<str>,
        artist: u32,
        /// Everyone who had a part in it. The first is the one its artist leads to.
        by: Box<[u32]>,
        album: Option<u32>,
        track: u32,
        disc: u32,
        seconds: u32,
        suffix: u32,
        bytes: u64,
        depth: u32,
        rate: u32,
        bit_rate: u32,
        bpm: u32,
        genres: u32,
        plays: u32,
        year: u32,
        loved: bool,
        /// When it came into the library, in milliseconds since 1970.
        added: u64,
    }
}

/// Gives each thing one place, however often it comes.
struct Once<T>(HashMap<T, u32>);

impl<T: Eq + Hash> Once<T> {
    fn of(&mut self, what: T) -> u32 {
        let next = place(self.0.len());
        *self.0.entry(what).or_insert(next)
    }

    fn all(self) -> Vec<T> {
        let mut all: Vec<(T, u32)> = self.0.into_iter().collect();
        all.sort_unstable_by_key(|(_, at)| *at);
        all.into_iter().map(|(what, _)| what).collect()
    }
}

fn place(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

fn small(number: u64) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}

/// The ids of everyone who had a part in something, the one its name leads to first.
fn whose(first: Option<&String>, people: &[(String, String)]) -> Vec<String> {
    let first = first.filter(|id| !id.is_empty());
    first.into_iter().chain(people.iter().map(|(id, _)| id).filter(|id| Some(*id) != first)).cloned().collect()
}

impl List {
    /// Joins what Navidrome told.
    fn of(letters: Vec<Letter>, people: Vec<Someone>, mut albums: Vec<Filed<Album>>, mut songs: Vec<Filed<Song>>) -> List {
        // While a page of them is asked for, one can be added in front: then another comes twice.
        let mut seen = HashSet::new();
        albums.retain(|album| seen.insert(album.what.id.clone()));
        let mut seen = HashSet::new();
        songs.retain(|song| seen.insert(song.what.id.clone()));
        drop(seen);

        // Everyone who is on an album or in the list by letter, by the name they are sorted by.
        let mut everyone: HashMap<String, (String, Person)> = HashMap::new();
        let mut take = |id: &str, name: &str, sort: &str, order: &str| {
            let order = if order.is_empty() { plain(name) } else { order.to_string() };
            let sort = if sort == name { "" } else { sort };
            everyone.entry(id.to_string()).or_insert_with(|| (order, Person { id: id.into(), name: name.into(), sort: sort.into(), albums: 0, loved: false }));
        };
        let on_something: HashSet<&String> = albums.iter().flat_map(|album| &album.people).chain(songs.iter().flat_map(|song| &song.people)).map(|(id, _)| id).collect();
        people.iter().filter(|one| on_something.contains(&one.id)).for_each(|one| take(&one.id, &one.name, &one.sort, &one.order));
        letters.iter().flat_map(|letter| &letter.artists).for_each(|one| take(&one.id, &one.name, "", ""));
        albums.iter().flat_map(|album| &album.people).chain(songs.iter().flat_map(|song| &song.people)).for_each(|(id, name)| take(id, name, "", ""));
        for artist in letters.iter().flat_map(|letter| &letter.artists) {
            if let Some((_, one)) = everyone.get_mut(&artist.id) {
                (one.albums, one.loved) = (small(artist.album_count.unwrap_or(0)), artist.starred);
            }
        }
        let mut everyone: Vec<(String, Person)> = everyone.into_values().collect();
        everyone.sort_unstable_by(|(one, a), (other, b)| (one, &a.name, &a.id).cmp(&(other, &b.name, &b.id)));
        let people: Vec<Person> = everyone.into_iter().map(|(_, one)| one).collect();
        let who: HashMap<String, u32> = people.iter().enumerate().map(|(at, one)| (one.id.to_string(), place(at))).collect();
        let places = |ids: Vec<String>| -> Box<[u32]> { ids.iter().filter_map(|id| who.get(id).copied()).collect() };
        let letters = letters.into_iter().map(|letter| (letter.name, letter.artists.iter().filter_map(|one| who.get(&one.id).copied()).collect())).collect();

        let (mut names, mut genres, mut kinds) = (Once(HashMap::new()), Once(HashMap::new()), Once(HashMap::new()));
        let mut by_name: Vec<usize> = (0..albums.len()).collect();
        let whose_place = |artist: Option<&String>| artist.and_then(|id| who.get(id)).copied();
        by_name.sort_by_cached_key(|at| (albums[*at].order.clone(), whose_place(albums[*at].what.artist_id.as_ref())));
        let mut its_place = vec![0; albums.len()];
        by_name.iter().enumerate().for_each(|(place_, at)| its_place[*at] = place(place_));
        let on: HashMap<String, u32> = albums.iter().enumerate().map(|(at, album)| (album.what.id.clone(), place(at))).collect();
        let albums = albums
            .into_iter()
            .zip(its_place)
            .map(|(Filed { what, people, .. }, place)| Record {
                by: places(whose(what.artist_id.as_ref(), &people)),
                id: what.id.into(),
                name: what.name.into(),
                artist: names.of(what.artist.unwrap_or_default().into_boxed_str()),
                year: what.year.unwrap_or(0),
                songs: small(what.song_count.unwrap_or(0)),
                seconds: small(what.duration.unwrap_or(0)),
                cover: what.cover_art.map(Into::into),
                version: what.version.map(Into::into),
                kinds: kinds.of(what.release_types),
                compilation: what.compilation,
                genres: genres.of(what.genres),
                plays: small(what.plays),
                loved: what.starred,
                place,
            })
            .collect();
        songs.sort_by(|one, other| (&one.order, &one.what.artist, &one.what.id).cmp(&(&other.order, &other.what.artist, &other.what.id)));
        let songs = songs
            .into_iter()
            .map(|Filed { what, people, added, .. }| Track {
                by: places(whose(what.artist_id.as_ref(), &people)),
                id: what.id.into(),
                title: what.title.into(),
                artist: names.of(what.artist.into_boxed_str()),
                album: what.album_id.and_then(|id| on.get(&id).copied()),
                track: what.track.unwrap_or(0),
                disc: what.disc.unwrap_or(0),
                seconds: small(what.duration.unwrap_or(0)),
                suffix: names.of(what.suffix.unwrap_or_default().into_boxed_str()),
                bytes: what.size.unwrap_or(0),
                depth: what.bit_depth.unwrap_or(0),
                rate: what.sampling_rate.unwrap_or(0),
                bit_rate: what.bit_rate.unwrap_or(0),
                bpm: what.bpm.unwrap_or(0),
                genres: genres.of(what.genres),
                plays: small(what.plays),
                year: what.year.unwrap_or(0),
                loved: what.starred,
                added,
            })
            .collect();
        List { shape: SHAPE, people, letters, albums, songs, names: names.all(), genres: genres.all(), kinds: kinds.all() }
    }
}

// ---- Where it is kept, and when it is read anew

/// What is known of the list without opening it.
#[derive(Default, Serialize, Deserialize)]
struct Note {
    shape: u32,
    /// What Navidrome said of the library before it was read (`Server::library_sign`).
    sign: String,
    /// When it was read, in seconds since 1970.
    read: u64,
    songs: usize,
    /// The answer came too short: how many songs it had, and since when.
    short: Option<(usize, u64)>,
}

#[derive(Default)]
pub struct Catalogue {
    dir: OnceLock<PathBuf>,
    open: Mutex<Option<Open>>,
    /// Whose library is looked at, and when the next time is, in seconds since 1970.
    next: Mutex<(PathBuf, u64)>,
    /// Held while it is read.
    reads: Mutex<()>,
}

struct Open {
    file: PathBuf,
    known: Arc<Known>,
    used: Instant,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

impl Catalogue {
    /// `dir` is a folder that stays.
    pub fn open(&self, dir: PathBuf) {
        let _ = self.dir.set(dir);
    }

    fn file(&self, server: &Server) -> Option<PathBuf> {
        Some(self.dir.get()?.join(format!("{}.json", key(&format!("{}\n{}", server.address(), server.user())))))
    }

    /// The library as far as it is known here, or none when it was never read.
    pub fn known(&self, server: &Server) -> Option<Arc<Known>> {
        let file = self.file(server)?;
        let mut open = lock(&self.open);
        if let Some(open) = open.as_mut().filter(|open| open.file == file) {
            open.used = Instant::now();
            return Some(open.known.clone());
        }
        let list: List = serde_json::from_slice(&fs::read(&file).ok()?).ok()?;
        let known = Arc::new(Known::new((list.shape == SHAPE).then_some(list)?));
        *open = Some(Open { file, known: known.clone(), used: Instant::now() });
        Some(known)
    }

    /// The number of the cover of the album a song is on.
    pub fn cover_of(&self, server: &Server, song: &str) -> Option<String> {
        self.known(server)?.about(song)?.cover
    }

    /// Something was downloaded or taken off this device.
    pub fn forget_here(&self) {
        if let Some(open) = &*lock(&self.open) {
            open.known.forget_here();
        }
    }

    /// An album was changed: the library is not looked at only when that is due.
    pub fn look_soon(&self) {
        let mut next = lock(&self.next);
        next.1 = next.1.min(now() + LOOK_AGAIN);
    }

    /// Once a second, from whoever keeps the time. It lets go of what is not needed, and looks whether the library has changed,
    /// on a thread of its own.
    pub fn tick(self: &Arc<Self>, desk: &Arc<Desk>, server: &Arc<Server>) {
        lock(&self.open).take_if(|open| open.used.elapsed() > LET_GO);
        let Some(file) = self.file(server).filter(|_| server.line().up) else { return };
        {
            let (mut next, now) = (lock(&self.next), now());
            if next.0 != file {
                *next = (file, now + FIRST_LOOK);
            }
            // One that is further away than it can be is from before the clock was set.
            if now < next.1 && next.1 - now <= LOOK {
                return;
            }
            next.1 = now + LOOK;
        }
        let (this, desk, server) = (self.clone(), desk.clone(), server.clone());
        std::thread::spawn(move || {
            // The song that plays has the line first.
            let rests = || {
                let began = Instant::now();
                while desk.is_busy() && began.elapsed() < WAITS {
                    std::thread::sleep(Duration::from_millis(300));
                }
            };
            if this.look(&server, rests).is_err() {
                lock(&this.next).1 = now() + LOOK_AGAIN;
            }
        });
    }

    /// Reads the library anew when it has changed, and says whether it was. `rests` is called before each part.
    pub fn look(&self, server: &Server, rests: impl Fn()) -> Result<bool, String> {
        let (Some(file), Ok(_mine)) = (self.file(server), self.reads.try_lock()) else { return Ok(false) };
        let note_file = file.with_extension("note.json");
        let mut note: Note = fs::read(&note_file).ok().and_then(|text| serde_json::from_slice(&text).ok()).filter(|note: &Note| note.shape == SHAPE && file.exists()).unwrap_or_default();
        let failed = |why: crate::subsonic::SubsonicError| why.to_string();
        let unwritten = |why: std::io::Error| format!("the list of the library can't be written: {why}");
        let (sign, now) = (server.library_sign().map_err(failed)?, now());
        let good = if note.short.is_some() { SHORT_GOOD } else { GOOD };
        if note.sign == sign && now.abs_diff(note.read) < good {
            return Ok(false);
        }
        let (letters, people, albums) = (server.all_letters().map_err(failed)?, server.all_people().map_err(failed)?, server.all_albums().map_err(failed)?);
        let songs = server.all_songs(rests).map_err(failed)?;

        // Navidrome's search says "nothing" too when it failed inside. So its songs are held against what the albums say they have,
        // and against what was here.
        let told: u64 = albums.iter().filter_map(|album| album.what.song_count).sum();
        let count = songs.len();
        let is_short = (count as u64) * 50 < told * 49 || count * 2 < note.songs;
        let since = note.short.filter(|(was, _)| *was == count).map_or(now, |(_, since)| since);
        note = Note { shape: SHAPE, sign, read: now, short: is_short.then_some((count, since)), ..note };
        let is_taken = count > 0 && (!is_short || note.songs == 0 || now.saturating_sub(since) >= SHORT_FOR);
        if is_taken {
            write(&file, &List::of(letters, people, albums, songs)).map_err(unwritten)?;
            note.songs = count;
            lock(&self.open).take();
        }
        if is_taken || note.songs > 0 {
            write(&note_file, &note).map_err(unwritten)?;
        }
        if is_taken { Ok(true) } else { Err(format!("Navidrome told only {count} songs")) }
    }
}

fn write(file: &Path, what: &impl Serialize) -> std::io::Result<()> {
    put(file, &serde_json::to_vec(what).map_err(std::io::Error::other)?)
}
