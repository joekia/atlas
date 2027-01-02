//! Navidrome's own API, the one its web page uses, for what Subsonic leaves out: every song of the library
//! in an order of choice.
//!
//! It has a sign-in of its own. The user name and the password are sent once, over https like every call, and
//! Navidrome hands back a token for the calls after that. The token is kept while the app runs, in memory
//! only, and is never printed. When Navidrome no longer takes it, a new one is asked for, once.

use super::*;

/// The order a list of songs comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongOrder {
    ByTitle,
    ByArtist,
    /// The ones added to the library last come first.
    Newest,
    /// The ones played most come first.
    MostPlayed,
    /// The one played last comes first.
    PlayedLast,
}

impl SongOrder {
    /// What the API calls it, and which way round it goes.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            SongOrder::ByTitle => ("title", "ASC"),
            SongOrder::ByArtist => ("artist", "ASC"),
            SongOrder::Newest => ("recently_added", "DESC"),
            SongOrder::MostPlayed => ("play_count", "DESC"),
            SongOrder::PlayedLast => ("play_date", "DESC"),
        }
    }
}

/// Some of the library's songs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Songs {
    pub songs: Vec<Song>,
    /// How many Navidrome went through for these, also counting ones that were left out.
    pub taken: usize,
    /// How many there are in all, when Navidrome says.
    pub total: Option<u64>,
}

impl Server {
    /// Some of the library's songs: `count` of them, leaving out the first `from`.
    pub fn songs(&self, order: SongOrder, count: usize, from: usize) -> Result<Songs, SubsonicError> {
        self.some_songs(order.words(), count, from, None)
    }

    /// Songs with the user's star: `count` at most.
    pub fn loved_songs(&self, count: usize) -> Result<Vec<Song>, SubsonicError> {
        Ok(self.some_songs(("title", "ASC"), count, 0, Some(("starred", "true")))?.songs)
    }

    fn some_songs(&self, (sort, way): (&str, &str), count: usize, from: usize, only: Option<(&str, &str)>) -> Result<Songs, SubsonicError> {
        let (rows, total) = self.song_rows((sort, way), count, from, only)?;
        Ok(Songs { songs: rows.iter().filter_map(|row| self.a_native_song(row)).collect(), taken: rows.len(), total })
    }

    /// Songs with all that Navidrome tells about each, by title, for what a `Song` leaves out: `count` of them, leaving
    /// out the first `from`. And how many there are in all, when Navidrome says.
    pub fn whole_songs(&self, count: usize, from: usize) -> Result<(Vec<(Song, Value)>, Option<u64>), SubsonicError> {
        let (rows, total) = self.song_rows(("title", "ASC"), count, from, None)?;
        Ok((rows.into_iter().filter_map(|row| Some((self.a_native_song(&row)?, row))).collect(), total))
    }

    fn song_rows(&self, (sort, way): (&str, &str), count: usize, from: usize, only: Option<(&str, &str)>) -> Result<(Vec<Value>, Option<u64>), SubsonicError> {
        let (start, end) = (from.to_string(), (from + count).to_string());
        // Navidrome remembers songs whose files are gone. They can't be played, so they are not asked for.
        let mut query = vec![("_sort", sort), ("_order", way), ("_start", start.as_str()), ("_end", end.as_str()), ("missing", "false")];
        query.extend(only);
        let mut response = self.native("GET", "/api/song", &query, None)?;
        let total = header(&response, "x-total-count").and_then(|value| value.parse().ok());
        match self.native_json(&mut response)? {
            Value::Array(rows) => Ok((rows, total)),
            _ => Err(SubsonicError::BadAnswer("no list of songs in it".into())),
        }
    }

    /// Makes one call to Navidrome's own API, signed in. `body` is what kind of thing is sent, and the thing.
    pub(super) fn native(&self, method: &str, path: &str, query: &[(&str, &str)], body: Option<(&str, &[u8])>) -> Result<ureq::http::Response<ureq::Body>, SubsonicError> {
        let mut address = format!("{}{path}", self.base);
        for (at, (key, value)) in query.iter().enumerate() {
            address.push_str(&format!("{}{key}={}", if at == 0 { '?' } else { '&' }, written_out(value)));
        }
        let token = self.native_token(None)?;
        let response = self.native_once(method, &address, body, Some(&token))?;
        let response = match response.status().as_u16() {
            // The token has run out, or Navidrome was set up anew.
            401 => self.native_once(method, &address, body, Some(&self.native_token(Some(&token))?))?,
            _ => response,
        };
        match response.status().as_u16() {
            200..=299 => Ok(response),
            401 => Err(refused_sign_in()),
            404 => Err(SubsonicError::Refused { code: 70, message: "not found".into() }),
            status => Err(SubsonicError::Http(status)),
        }
    }

    /// The token: the one that is kept, or a new one when there is none or the kept one is `stale`. Calls
    /// that need one at the same time wait for one sign-in, also when it fails: Navidrome turns away callers who sign in often.
    fn native_token(&self, stale: Option<&str>) -> Result<String, SubsonicError> {
        let kept = || lock(&self.token).clone().filter(|token| Some(token.as_str()) != stale);
        self.signs_in.once(kept, || {
            let token = self.sign_in()?;
            *lock(&self.token) = Some(token.clone());
            Ok(token)
        })
    }

    fn sign_in(&self) -> Result<String, SubsonicError> {
        let who = serde_json::json!({"username": self.user, "password": self.password}).to_string();
        let mut response = self.native_once("POST", &format!("{}/auth/login", self.base), Some(("application/json", who.as_bytes())), None)?;
        match response.status().as_u16() {
            200 => {}
            // 429: too many sign-ins in a short while.
            401 | 429 => return Err(refused_sign_in()),
            status => return Err(SubsonicError::Http(status)),
        }
        text(&self.native_json(&mut response)?, "token").filter(|token| !token.is_empty()).ok_or_else(|| SubsonicError::BadAnswer("no token in it".into()))
    }

    /// One call, with whatever it answers. Only not reaching Navidrome is a failure here.
    fn native_once(&self, method: &str, address: &str, body: Option<(&str, &[u8])>, token: Option<&str>) -> Result<ureq::http::Response<ureq::Body>, SubsonicError> {
        let mut request = ureq::http::Request::builder().method(method).uri(address);
        if let Some(token) = token {
            request = request.header("X-ND-Authorization", format!("Bearer {token}"));
        }
        let unmade = |_| SubsonicError::Setup("that call to Navidrome could not be put together".into());
        let made = match body {
            Some((kind, bytes)) => self.agent.run(request.header("Content-Type", kind).body(bytes.to_vec()).map_err(unmade)?),
            // Its lists are long, so they come packed (`read_text`).
            None => self.agent.run(request.header("Accept-Encoding", "gzip").body(()).map_err(unmade)?),
        };
        match made {
            Ok(response) => {
                let status = response.status().as_u16();
                self.heard((status >= 500).then_some(SubsonicError::Http(status)).as_ref());
                Ok(response)
            }
            Err(why) => {
                let why = unreachable(why);
                self.heard(Some(&why));
                Err(why)
            }
        }
    }

    pub(super) fn native_json(&self, response: &mut ureq::http::Response<ureq::Body>) -> Result<Value, SubsonicError> {
        serde_json::from_str(&self.read_text(response)?).map_err(|_| SubsonicError::BadAnswer("it isn't JSON. Is the address right?".into()))
    }
}

fn refused_sign_in() -> SubsonicError {
    SubsonicError::Refused { code: 40, message: "the sign-in was refused".into() }
}

/// Text as it stands in an address: every mark that means something there is written out of the way.
pub(crate) fn written_out(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

impl Server {
    /// Reads one song as this API tells it: other names than Subsonic's for the same things. None when it has no
    /// id, or when its file is gone.
    fn a_native_song(&self, song: &Value) -> Option<Song> {
        let number = |key: &str| song.get(key).and_then(Value::as_u64);
        if song.get("missing").and_then(Value::as_bool).unwrap_or(false) {
            return None;
        }
        let album_id = text(song, "albumId").filter(|id| !id.is_empty());
        Some(Song {
            id: text(song, "id").filter(|id| !id.is_empty())?,
            title: text(song, "title").unwrap_or_default(),
            artist: text(song, "artist").unwrap_or_default(),
            album: text(song, "album"),
            // It names no picture. The album's is the one Subsonic would name.
            cover_art: album_id.as_ref().map(|id| self.marks.on(format!("al-{id}"))),
            // Here with fractions of a second.
            duration: song.get("duration").and_then(Value::as_f64).filter(|seconds| *seconds >= 0.0).map(|seconds| seconds as u64),
            suffix: text(song, "suffix").map(|suffix| suffix.to_lowercase()),
            size: number("size"),
            bit_depth: number("bitDepth").and_then(|n| u32::try_from(n).ok()),
            sampling_rate: number("sampleRate").and_then(|n| u32::try_from(n).ok()),
            track: above_zero(song, "trackNumber"),
            disc: above_zero(song, "discNumber"),
            starred: song.get("starred").and_then(Value::as_bool).unwrap_or(false),
            album_id,
            artist_id: text(song, "artistId").filter(|id| !id.is_empty()),
            artist_ids: text(song, "artistId").filter(|id| !id.is_empty()).into_iter().collect(),
            genres: names(song, "genres"),
            bpm: above_zero(song, "bpm"),
            bit_rate: above_zero(song, "bitRate"),
            plays: number("playCount").unwrap_or(0),
            year: above_zero(song, "year"),
        })
    }
}

// ---- Playlists
//
// Listing, making, renaming and deleting go through Subsonic. What is in a playlist goes through Navidrome's
// own API: there each song in it has its place, from 1, and songs are added in one call however many.

/// One playlist, as a list of playlists shows one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub song_count: u64,
    /// How long it plays, in whole seconds.
    pub duration: u64,
    pub cover_art: Option<String>,
    /// When it was last changed, the way Navidrome writes it. A new cover counts as a change.
    pub changed: String,
    /// When it was made, written the same way.
    pub made: String,
    /// True when its songs can't be changed: a smart playlist, or another user's.
    pub readonly: bool,
    /// What is written with it, if anything.
    pub note: String,
}

/// A smart playlist: one that Navidrome fills by rules.
#[derive(Debug, Clone, PartialEq)]
pub struct Ruled {
    pub name: String,
    /// The rules, the way Navidrome writes them (`rules` reads them).
    pub rules: Value,
    /// True when it was read from a file in the music folder and follows that. The file would put its own rules back.
    pub from_file: bool,
}

impl Server {
    /// The rules of a playlist, or None when it is an ordinary one.
    pub fn ruled(&self, id: &str) -> Result<Option<Ruled>, SubsonicError> {
        let list = self.native_json(&mut self.native("GET", &format!("/api/playlist/{}", written_out(id)), &[], None)?)?;
        let from_file = list.get("sync").and_then(Value::as_bool).unwrap_or(false) && text(&list, "path").is_some_and(|path| !path.is_empty());
        Ok(list.get("rules").filter(|rules| rules.is_object()).map(|rules| Ruled { name: text(&list, "name").unwrap_or_default(), rules: rules.clone(), from_file }))
    }

    fn send_json(&self, method: &str, path: &str, what: &Value) -> Result<ureq::http::Response<ureq::Body>, SubsonicError> {
        self.native(method, path, &[], Some(("application/json", what.to_string().as_bytes())))
    }

    /// Makes a smart playlist, and hands back its id. Navidrome fills it when its songs are asked for.
    pub fn new_ruled(&self, name: &str, rules: &Value) -> Result<String, SubsonicError> {
        let made = self.native_json(&mut self.send_json("POST", "/api/playlist", &serde_json::json!({"name": name, "rules": rules}))?)?;
        text(&made, "id").filter(|id| !id.is_empty()).ok_or_else(|| SubsonicError::BadAnswer("it does not say which playlist it made".into()))
    }

    /// Gives a smart playlist this name and these rules. One that follows a file stops following it.
    pub fn change_ruled(&self, id: &str, name: &str, rules: &Value, from_file: bool) -> Result<(), SubsonicError> {
        let mut what = serde_json::json!({"name": name, "rules": rules});
        if from_file {
            what["sync"] = Value::Bool(false);
        }
        self.send_json("PUT", &format!("/api/playlist/{}", written_out(id)), &what).map(|_| ())
    }

    /// Every playlist the user can see, by name.
    pub fn playlists(&self) -> Result<Vec<Playlist>, SubsonicError> {
        let answer = self.call_json("getPlaylists", &[])?;
        let lists = answer.get("playlists").ok_or_else(|| SubsonicError::BadAnswer("no playlists in it".into()))?;
        Ok(list(lists, "playlist").iter().filter_map(a_playlist).collect())
    }

    /// Makes a playlist with nothing in it.
    pub fn new_playlist(&self, name: &str) -> Result<Playlist, SubsonicError> {
        let answer = self.call_json("createPlaylist", &[("name", name)])?;
        answer.get("playlist").and_then(a_playlist).ok_or_else(|| SubsonicError::BadAnswer("it does not say which playlist it made".into()))
    }

    pub fn rename_playlist(&self, id: &str, name: &str) -> Result<(), SubsonicError> {
        self.call_json("updatePlaylist", &[("playlistId", id), ("name", name)]).map(|_| ())
    }

    pub fn delete_playlist(&self, id: &str) -> Result<(), SubsonicError> {
        self.call_json("deletePlaylist", &[("id", id)]).map(|_| ())
    }

    /// What is in a playlist: each song with its place, from 1. One whose file is gone is left out, and the
    /// places of the others stay what they are.
    pub fn playlist_songs(&self, id: &str) -> Result<Vec<(usize, Song)>, SubsonicError> {
        let answer = self.native_json(&mut self.native("GET", &format!("/api/playlist/{}/tracks", written_out(id)), &[], None)?)?;
        let rows = answer.as_array().ok_or_else(|| SubsonicError::BadAnswer("no list of songs in it".into()))?;
        Ok(rows
            .iter()
            .filter_map(|row| {
                // Here `id` is the place in the list, and the song's own id has another name.
                let place = text(row, "id")?.parse().ok()?;
                let mut song = self.a_native_song(row)?;
                song.id = text(row, "mediaFileId").filter(|id| !id.is_empty())?;
                Some((place, song))
            })
            .collect())
    }

    /// The ids of the songs in a playlist by their places, those whose file is gone too.
    pub fn playlist_ids(&self, id: &str) -> Result<Vec<String>, SubsonicError> {
        let answer = self.native_json(&mut self.native("GET", &format!("/api/playlist/{}/tracks", written_out(id)), &[], None)?)?;
        let mut rows: Vec<(usize, String)> = answer
            .as_array()
            .ok_or_else(|| SubsonicError::BadAnswer("no list of songs in it".into()))?
            .iter()
            .filter_map(|row| Some((text(row, "id")?.parse().ok()?, text(row, "mediaFileId").unwrap_or_default())))
            .collect();
        rows.sort_by_key(|(place, _)| *place);
        Ok(rows.into_iter().map(|(_, song)| song).collect())
    }

    /// Adds songs at the end.
    pub fn playlist_add(&self, id: &str, songs: &[String]) -> Result<(), SubsonicError> {
        self.send_json("POST", &format!("/api/playlist/{}/tracks", written_out(id)), &serde_json::json!({"ids": songs})).map(|_| ())
    }

    /// Takes the songs at these places out, all in one go.
    pub fn playlist_remove(&self, id: &str, places: &[usize]) -> Result<(), SubsonicError> {
        let places: Vec<String> = places.iter().map(usize::to_string).collect();
        let which: Vec<(&str, &str)> = places.iter().map(|place| ("id", place.as_str())).collect();
        self.native("DELETE", &format!("/api/playlist/{}/tracks", written_out(id)), &which, None).map(|_| ())
    }

    /// Moves the song at a place to another place. The ones between shift by one.
    pub fn playlist_move(&self, id: &str, from: usize, to: usize) -> Result<(), SubsonicError> {
        self.send_json("PUT", &format!("/api/playlist/{}/tracks/{from}", written_out(id)), &serde_json::json!({"insert_before": to.to_string()})).map(|_| ())
    }

    /// Gives a playlist a cover of its own. `kind` is what the picture is: "image/jpeg".
    pub fn playlist_cover(&self, id: &str, kind: &str, picture: &[u8]) -> Result<(), SubsonicError> {
        // A form with one file in it. The line between its parts must not turn up in the picture.
        let edge = format!("atlas-{}", new_salt()?);
        let end = if kind == "image/png" { "png" } else { "jpg" };
        let mut form = format!("--{edge}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"cover.{end}\"\r\nContent-Type: {kind}\r\n\r\n").into_bytes();
        form.extend_from_slice(picture);
        form.extend_from_slice(format!("\r\n--{edge}--\r\n").as_bytes());
        self.native("POST", &format!("/api/playlist/{}/image", written_out(id)), &[], Some((&format!("multipart/form-data; boundary={edge}"), &form))).map(|_| ())
    }

    /// Takes a playlist's own cover off. Navidrome then makes one from the covers of its albums.
    pub fn playlist_cover_off(&self, id: &str) -> Result<(), SubsonicError> {
        self.native("DELETE", &format!("/api/playlist/{}/image", written_out(id)), &[], None).map(|_| ())
    }
}

fn a_playlist(list: &Value) -> Option<Playlist> {
    let number = |key: &str| list.get(key).and_then(Value::as_u64).unwrap_or(0);
    Some(Playlist {
        id: text(list, "id").filter(|id| !id.is_empty())?,
        name: text(list, "name").unwrap_or_default(),
        song_count: number("songCount"),
        duration: number("duration"),
        cover_art: text(list, "coverArt").filter(|id| !id.is_empty()),
        changed: text(list, "changed").unwrap_or_default(),
        made: text(list, "created").unwrap_or_default(),
        readonly: list.get("readonly").and_then(Value::as_bool).unwrap_or(false),
        note: text(list, "comment").unwrap_or_default(),
    })
}
