//! The whole library in one go, for the list of it that is kept on the device (`catalogue`). Long answers come packed.

use super::*;
use crate::days;

/// How many songs, and how many people, are asked for at once.
const SONGS_AT_ONCE: usize = 500;
const PEOPLE_AT_ONCE: usize = 1000;

/// Somebody the library knows, in whatever part: who sings, who wrote it, who plays along.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Someone {
    pub id: String,
    pub name: String,
    /// The name the files give to sort by, which for many is the one in our letters: "Utada, Hikaru".
    pub sort: String,
    /// What Navidrome sorts by.
    pub order: String,
}

/// An album or a song, and what Navidrome sorts it by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filed<T> {
    pub what: T,
    pub order: String,
    /// When it came into the library, in milliseconds since 1970.
    pub added: u64,
    /// Everyone who had a part in it, by id and name: who it is by comes first.
    pub people: Vec<(String, String)>,
}

impl Server {
    /// What tells that the library has changed, in one small call: how many albums there are, and when Navidrome last read one
    /// in. A scan that finds nothing new leaves it as it is, and so do plays and hearts.
    pub fn library_sign(&self) -> Result<String, SubsonicError> {
        let mut response = self.native("GET", "/api/album", &[("_sort", "imported_at"), ("_order", "DESC"), ("_start", "0"), ("_end", "1"), ("missing", "false")], None)?;
        let count = header(&response, "x-total-count").unwrap_or_default();
        match self.native_json(&mut response)? {
            Value::Array(newest) => Ok(format!("{count} {}", newest.first().and_then(|album| text(album, "importedAt")).unwrap_or_default())),
            _ => Err(SubsonicError::BadAnswer("no list of albums in it".into())),
        }
    }

    /// Every album there is, the ones added last first.
    pub fn all_albums(&self) -> Result<Vec<Filed<Album>>, SubsonicError> {
        all_of(MAX_ALBUMS_AT_ONCE, |from| {
            let answer = self.packed("getAlbumList2", &[("type", AlbumOrder::Newest.word()), ("size", &MAX_ALBUMS_AT_ONCE.to_string()), ("offset", &from.to_string())])?;
            Ok(answer.get("albumList2").map_or(&[][..], |albums| list(albums, "album")).iter().map(|album| filed(album, |album| self.an_album(album))).collect())
        })
    }

    /// Every song there is. No words at all mean everything to Navidrome's search, and it is the one list of songs without their
    /// lyrics, which weigh many times as much as the rest. `rests` is called before each part of it.
    pub fn all_songs(&self, rests: impl Fn()) -> Result<Vec<Filed<Song>>, SubsonicError> {
        all_of(SONGS_AT_ONCE, |from| {
            rests();
            let (count, from) = (SONGS_AT_ONCE.to_string(), from.to_string());
            let answer = self.packed("search3", &[("query", "\"\""), ("artistCount", "0"), ("albumCount", "0"), ("songCount", &count), ("songOffset", &from)])?;
            let found = answer.get("searchResult3").ok_or_else(|| SubsonicError::BadAnswer("no search result in it".into()))?;
            Ok(list(found, "song").iter().map(|song| filed(song, |song| self.a_song(song, None))).collect())
        })
    }

    /// Everyone there is, also those with no album of their own.
    pub fn all_people(&self) -> Result<Vec<Someone>, SubsonicError> {
        all_of(PEOPLE_AT_ONCE, |from| {
            let (start, end) = (from.to_string(), (from + PEOPLE_AT_ONCE).to_string());
            let mut response = self.native("GET", "/api/artist", &[("_sort", "name"), ("_order", "ASC"), ("_start", &start), ("_end", &end)], None)?;
            let Value::Array(people) = self.native_json(&mut response)? else { return Err(SubsonicError::BadAnswer("no list of artists in it".into())) };
            let said = |one: &Value, key: &str| text(one, key).unwrap_or_default();
            Ok(people.iter().map(|one| Some(Someone { id: text(one, "id")?, name: said(one, "name"), sort: said(one, "sortArtistName"), order: said(one, "orderArtistName") })).collect())
        })
    }

    /// The artists by letter, as `artists` has them, packed on their way.
    pub fn all_letters(&self) -> Result<Vec<Letter>, SubsonicError> {
        letters(&self.packed("getArtists", &[])?)
    }

    /// A call whose answer is long, packed on its way.
    fn packed(&self, method: &str, params: &[(&str, &str)]) -> Result<Value, SubsonicError> {
        let request = self.request(method, params, None)?.header("Accept-Encoding", "gzip");
        let mut response = self.response(request.call(), None)?;
        unwrap_answer(&self.read_text(&mut response)?)
    }
}

/// Asks for part after part until one is not full. What can't be read is left out, and still counts as part of it.
fn all_of<T>(at_once: usize, some: impl Fn(usize) -> Result<Vec<Option<T>>, SubsonicError>) -> Result<Vec<T>, SubsonicError> {
    let (mut all, mut from) = (Vec::new(), 0);
    loop {
        let more = some(from)?;
        from += more.len();
        let full = more.len() >= at_once;
        all.extend(more.into_iter().flatten());
        if !full {
            return Ok(all);
        }
    }
}

/// Reads an album or a song with what it is filed by.
fn filed<T>(one: &Value, read: impl Fn(&Value) -> Option<T>) -> Option<Filed<T>> {
    let mut people: Vec<(String, String)> = Vec::new();
    let with = list(one, "contributors").iter().filter_map(|part| part.get("artist"));
    for someone in list(one, "artists").iter().chain(list(one, "albumArtists")).chain(with) {
        let Some(id) = text(someone, "id").filter(|id| !id.is_empty()) else { continue };
        if !people.iter().any(|(other, _)| *other == id) {
            people.push((id, text(someone, "name").unwrap_or_default()));
        }
    }
    // Older answers name only the first.
    if people.is_empty() {
        people.extend(text(one, "artistId").filter(|id| !id.is_empty()).zip(text(one, "artist")));
    }
    Some(Filed { what: read(one)?, order: text(one, "sortName").unwrap_or_default(), added: text(one, "created").and_then(|when| days::moment(&when)).unwrap_or(0), people })
}
