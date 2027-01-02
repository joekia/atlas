//! The pages out of the list, in the shape they have with a connection (`browse`).

use std::cmp::Reverse;

use super::finding::Words;
use super::sung::Sung;
use super::*;
use crate::browse::{self, Json, PAGE, SONGS_PAGE};
use crate::subsonic::Artist;
use serde_json::json;

/// The library as far as it is known without asking anybody.
pub struct Known {
    pub(super) list: List,
    /// What each is found by, made from its names.
    pub(super) people: Words,
    pub(super) albums: Words,
    pub(super) songs: Words,
    /// Who albums and songs say they are by (`List::names`).
    pub(super) credits: Words,
    /// Everyone who had a part in an album, in any of its songs.
    pub(super) on: Vec<Box<[u32]>>,
    pub(super) here: Mutex<Option<(Instant, Arc<Here>)>>,
    pub(super) sung: OnceLock<Sung>,
}

/// What can be played now, by place. An album or an artist is here with one song that is.
pub(super) struct Here {
    pub people: Vec<bool>,
    pub albums: Vec<bool>,
    pub songs: Vec<bool>,
}

/// What a download of everything needs to know of a song, and tells of one.
#[derive(Serialize)]
pub(crate) struct About {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub album_id: Option<String>,
    /// Whose page the album stands on.
    #[serde(skip)]
    pub album_by: Option<String>,
    /// The album's.
    pub cover: Option<String>,
    pub track: Option<u32>,
    /// How many songs the album has.
    pub of: Option<u32>,
}

/// How long what can be played now is believed to be what it was.
const HERE_GOOD: Duration = Duration::from_secs(10);

fn known(number: u32) -> Option<u32> {
    (number > 0).then_some(number)
}

impl Known {
    pub(super) fn new(list: List) -> Known {
        let mut on: Vec<Vec<u32>> = list.albums.iter().map(|album| album.by.to_vec()).collect();
        for song in &list.songs {
            if let Some(album) = song.album.and_then(|at| on.get_mut(at as usize)) {
                album.extend(song.by.iter().filter(|one| !album.contains(one)).copied().collect::<Vec<_>>());
            }
        }
        Known {
            people: Words::of(list.people.iter().map(|one| [&*one.name, &*one.sort])),
            albums: Words::of(list.albums.iter().map(|album| [&*album.name])),
            songs: Words::of(list.songs.iter().map(|song| [&*song.title])),
            credits: Words::of(list.names.iter().map(|name| [&**name])),
            on: on.into_iter().map(Into::into).collect(),
            here: Mutex::default(),
            sung: OnceLock::new(),
            list,
        }
    }

    /// How many songs it has.
    pub fn count(&self) -> usize {
        self.list.songs.len()
    }

    pub(super) fn forget_here(&self) {
        *lock(&self.here) = None;
    }

    pub(super) fn here(&self, desk: &Desk, server: &Server) -> Arc<Here> {
        let mut kept = lock(&self.here);
        if let Some((_, here)) = kept.as_ref().filter(|(since, _)| since.elapsed() < HERE_GOOD) {
            return here.clone();
        }
        let mut here = Here { people: vec![false; self.list.people.len()], albums: vec![false; self.list.albums.len()], songs: Vec::new() };
        here.songs = self.list.songs.iter().map(|song| desk.song_on_disk(server, &song.id)).collect();
        for (song, _) in self.list.songs.iter().zip(&here.songs).filter(|(_, is_here)| **is_here) {
            song.album.and_then(|at| here.albums.get_mut(at as usize)).into_iter().for_each(|album| *album = true);
            song.by.iter().for_each(|at| here.people[*at as usize] = true);
        }
        let here = Arc::new(here);
        *kept = Some((Instant::now(), here.clone()));
        here
    }

    // ---- What stands at a place, as Navidrome tells it

    pub(super) fn name(&self, at: u32) -> &str {
        self.list.names.get(at as usize).map_or("", |name| name)
    }

    fn id_of(&self, by: &[u32]) -> Option<String> {
        Some(self.list.people.get(*by.first()? as usize)?.id.to_string())
    }

    pub(super) fn artist_at(&self, at: usize) -> Artist {
        let one = &self.list.people[at];
        Artist { id: one.id.to_string(), name: one.name.to_string(), album_count: Some(one.albums.into()), cover_art: None, starred: one.loved }
    }

    pub(super) fn album_at(&self, at: usize) -> Album {
        let album = &self.list.albums[at];
        Album {
            id: album.id.to_string(),
            name: album.name.to_string(),
            artist: Some(self.name(album.artist).to_string()),
            artist_id: self.id_of(&album.by),
            artist_ids: album.by.iter().filter_map(|at| self.id_of(&[*at])).collect(),
            year: known(album.year),
            song_count: Some(album.songs.into()),
            duration: Some(album.seconds.into()),
            cover_art: album.cover.as_deref().map(Into::into),
            version: album.version.as_deref().map(Into::into),
            release_types: self.list.kinds.get(album.kinds as usize).cloned().unwrap_or_default(),
            compilation: album.compilation,
            genres: self.list.genres.get(album.genres as usize).cloned().unwrap_or_default(),
            plays: album.plays.into(),
            starred: album.loved,
        }
    }

    pub(super) fn song_at(&self, at: usize) -> Song {
        let song = &self.list.songs[at];
        let album = song.album.and_then(|at| self.list.albums.get(at as usize));
        Song {
            id: song.id.to_string(),
            title: song.title.to_string(),
            artist: self.name(song.artist).to_string(),
            album: album.map(|album| album.name.to_string()),
            // The album's own: that is the one that is kept with a download.
            cover_art: album.and_then(|album| album.cover.as_deref()).map(Into::into),
            duration: Some(song.seconds.into()),
            suffix: Some(self.name(song.suffix)).filter(|suffix| !suffix.is_empty()).map(Into::into),
            size: (song.bytes > 0).then_some(song.bytes),
            bit_depth: known(song.depth),
            sampling_rate: known(song.rate),
            track: known(song.track),
            disc: known(song.disc),
            album_id: album.map(|album| album.id.to_string()),
            artist_id: self.id_of(&song.by),
            artist_ids: song.by.iter().filter_map(|at| self.id_of(&[*at])).collect(),
            starred: song.loved,
            genres: self.list.genres.get(song.genres as usize).cloned().unwrap_or_default(),
            bpm: known(song.bpm),
            bit_rate: known(song.bit_rate),
            plays: song.plays.into(),
            year: known(song.year),
        }
    }

    // ---- For a download of all of it

    /// A song by its number.
    pub(crate) fn about(&self, id: &str) -> Option<About> {
        self.list.songs.iter().position(|song| *song.id == *id).map(|at| self.about_at(at))
    }

    fn about_at(&self, at: usize) -> About {
        let (song, track) = (self.song_at(at), &self.list.songs[at]);
        let album = track.album.and_then(|at| self.list.albums.get(at as usize));
        About {
            id: song.id,
            title: song.title,
            artist: song.artist,
            album: song.album,
            album_id: song.album_id,
            album_by: album.and_then(|album| self.id_of(&album.by)),
            cover: song.cover_art,
            track: song.track,
            of: album.map(|album| album.songs),
        }
    }

    /// Every song.
    pub(crate) fn everything(&self) -> Vec<About> {
        (0..self.count()).map(|at| self.about_at(at)).collect()
    }

    /// How many albums there are.
    pub(crate) fn albums_count(&self) -> usize {
        self.list.albums.len()
    }

    /// The albums of which every song `is_here`.
    pub(crate) fn whole(&self, is_here: impl Fn(&str) -> bool) -> Vec<&str> {
        let mut whole = vec![None; self.list.albums.len()];
        for song in &self.list.songs {
            if let Some(album) = song.album.and_then(|at| whole.get_mut(at as usize)) {
                *album = Some(*album != Some(false) && is_here(&song.id));
            }
        }
        self.list.albums.iter().zip(whole).filter(|(_, whole)| *whole == Some(true)).map(|(album, _)| &*album.id).collect()
    }

    // ---- The pages

    /// As `browse::song` tells it, or none when there is no such song here.
    pub fn song(&self, id: &str) -> Option<Json> {
        self.list.songs.iter().position(|song| *song.id == *id).map(|at| browse::a_song(&self.song_at(at)))
    }

    /// As `browse::album` tells it.
    pub fn album(&self, id: &str) -> Option<Json> {
        let album = self.list.albums.iter().position(|album| *album.id == *id)?;
        let is_on_it = |song: &&Track| song.album == Some(place(album));
        let mut songs: Vec<(u32, u32, usize)> = self.list.songs.iter().enumerate().filter(|(_, song)| is_on_it(song)).map(|(at, song)| (song.disc, song.track, at)).collect();
        songs.sort_unstable();
        Some(browse::album_page(&self.album_at(album), &songs.into_iter().map(|(_, _, at)| self.song_at(at)).collect::<Vec<_>>()))
    }

    /// As `browse::artist` tells it: the albums by year, as Navidrome gives them.
    pub fn artist(&self, id: &str) -> Option<Json> {
        let artist = self.list.people.iter().position(|one| *one.id == *id)?;
        let mut albums: Vec<(u32, u32, usize)> =
            self.list.albums.iter().enumerate().filter(|(_, album)| album.by.contains(&place(artist))).map(|(at, album)| (album.year, album.place, at)).collect();
        albums.sort_unstable();
        Some(browse::artist_page(&self.artist_at(artist), &albums.into_iter().map(|(_, _, at)| self.album_at(at)).collect::<Vec<_>>()))
    }

    /// As `browse::artists` tells it.
    pub fn artists(&self) -> Json {
        let artists = |all: &[u32]| all.iter().map(|at| browse::an_artist(&self.artist_at(*at as usize))).collect::<Vec<_>>();
        self.list.letters.iter().map(|(letter, all)| json!({"letter": letter, "artists": artists(all)})).collect()
    }

    /// As `browse::albums` tells it. With `after`, an album's id, the ones behind that one, wherever it stands: a page that was
    /// kept can be older than the list, and the next one goes on where it ended.
    pub fn albums(&self, order: &str, from: usize, after: Option<&str>) -> Option<Json> {
        let albums = &self.list.albums;
        let mut all: Vec<usize> = (0..albums.len()).collect();
        match order {
            "newest" => {}
            "name" => all.sort_by_key(|at| albums[*at].place),
            "artist" => all.sort_by_key(|at| (albums[*at].compilation, albums[*at].by.first().copied().unwrap_or(u32::MAX), albums[*at].place)),
            _ => return None,
        }
        let (some, next) = part(&all, PAGE, from, |at| after == Some(&albums[at].id));
        Some(json!({"albums": some.iter().map(|at| browse::an_album(&self.album_at(*at))).collect::<Vec<_>>(), "next": next}))
    }

    /// As `browse::songs` tells it, and `after` as in `albums`.
    pub fn songs(&self, order: &str, from: usize, after: Option<&str>) -> Option<Json> {
        let songs = &self.list.songs;
        let mut all: Vec<usize> = (0..songs.len()).collect();
        match order {
            "title" => {}
            "artist" => all.sort_by_key(|at| {
                let song = &songs[*at];
                (song.by.first().copied().unwrap_or(u32::MAX), song.album.and_then(|at| self.list.albums.get(at as usize)).map(|album| album.place), song.disc, song.track)
            }),
            "newest" => all.sort_by_key(|at| Reverse(songs[*at].added)),
            "plays" => all.sort_by_key(|at| Reverse(songs[*at].plays)),
            _ => return None,
        }
        let (some, next) = part(&all, SONGS_PAGE, from, |at| after == Some(&songs[at].id));
        Some(json!({"songs": some.iter().map(|at| browse::a_song(&self.song_at(*at))).collect::<Vec<_>>(), "next": next, "total": songs.len()}))
    }
}

/// The next `most` of these, leaving out the first `from` or all up to the one that `is_last`, and what to leave out for the
/// ones after them.
fn part(all: &[usize], most: usize, from: usize, is_last: impl Fn(usize) -> bool) -> (&[usize], Option<usize>) {
    let from = all.iter().position(|at| is_last(*at)).map_or(from, |at| at + 1).min(all.len());
    let some = &all[from..(from + most).min(all.len())];
    (some, (some.len() == most).then_some(from + most))
}
