//! Talking to Navidrome over its Subsonic API.
//!
//! Sign-in is the API's token scheme: each call sends the user name, a fresh random salt, and md5(password +
//! salt). The password itself is never sent, never printed, and never put in an error message. Neither is the
//! address of a call, because the address carries the salt and the token.

use std::fmt;
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use md5::{Digest, Md5};
use serde_json::Value;

use crate::asking::Asking;
use crate::days;
use crate::repair;
use crate::source::{hex, lock};
use crate::still::{self, Seen};

mod all;
mod marks;
mod native;
pub use all::{Filed, Someone};
pub use marks::Marks;
pub(crate) use native::written_out;
pub use native::{Playlist, Ruled, SongOrder, Songs};

/// The Subsonic API version asked for. Navidrome accepts it; Doctor uses the same.
const API_VERSION: &str = "1.16.1";
/// The name Navidrome lists the audio test tool under in its Players list. The app gives its own: `named`.
const CLIENT_NAME: &str = "audio-probe";
/// The most a JSON answer may weigh: 32 MB. One song is a few hundred bytes. The list of every artist in a
/// big library is a few million.
const MAX_ANSWER_BYTES: u64 = 32 * 1024 * 1024;
/// The most albums Navidrome hands over in one call to its album list.
pub const MAX_ALBUMS_AT_ONCE: usize = 500;
/// The most of each kind a search is asked for in one call.
pub const MAX_FOUND_AT_ONCE: usize = 500;
/// The longest value a call may carry, such as a song id. Real ids are about 22 characters.
const MAX_PARAM_BYTES: usize = 512;
/// The most a song made small may weigh: 256 MB, an hour and three quarters of it.
const MAX_SMALL_BYTES: usize = 256 * 1024 * 1024;
/// The most a picture may weigh: 32 MB. A cover is a few hundred thousand bytes.
const MAX_PICTURE_BYTES: u64 = 32 * 1024 * 1024;
/// The biggest part of a song that can be asked for in one go: 8 MB.
pub const MAX_PART_BYTES: u64 = 8 * 1024 * 1024;

/// Why a call to Navidrome failed. The text never holds the password, the token or the address called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubsonicError {
    /// Something is missing or wrong on this side, before any call was made.
    Setup(String),
    /// The server could not be reached.
    Unreachable(String),
    /// The server answered, but not with HTTP 200.
    Http(u16),
    /// Navidrome understood the call and refused it. `code` is the Subsonic error code (40: wrong sign-in,
    /// 70: not found).
    Refused { code: i64, message: String },
    /// The answer was not what the API promises.
    BadAnswer(String),
}

impl fmt::Display for SubsonicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SubsonicError::Setup(why) => write!(f, "{why}"),
            SubsonicError::Unreachable(why) => write!(f, "couldn't reach Navidrome: {why}"),
            SubsonicError::Http(status) => write!(f, "Navidrome's address answered with HTTP {status}"),
            SubsonicError::Refused { code: 40, .. } => {
                write!(f, "Navidrome refused the sign-in. Check ND_USER and ND_PASS")
            }
            SubsonicError::Refused { code: 70, .. } => write!(f, "Navidrome has nothing with that id"),
            SubsonicError::Refused { code, message } => write!(f, "Navidrome said no: {message} (code {code})"),
            SubsonicError::BadAnswer(why) => write!(f, "Navidrome's answer wasn't what was expected: {why}"),
        }
    }
}

impl std::error::Error for SubsonicError {}

/// What `ping` learns about the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerInfo {
    /// "navidrome", when the server says.
    pub kind: Option<String>,
    /// The server's own version, such as "0.65.0", when it says.
    pub version: Option<String>,
}

/// What Navidrome knows about one song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    /// What to ask `cover` for to get this song's picture.
    pub cover_art: Option<String>,
    /// How long the song plays, in whole seconds.
    pub duration: Option<u64>,
    /// The file's extension: "flac", "mp3".
    pub suffix: Option<String>,
    /// The file's size on the server, in bytes.
    pub size: Option<u64>,
    pub bit_depth: Option<u32>,
    pub sampling_rate: Option<u32>,
    /// Its number on the album, and the disc it is on.
    pub track: Option<u32>,
    pub disc: Option<u32>,
    /// The ids to ask `album` and `artist` for more.
    pub album_id: Option<String>,
    pub artist_id: Option<String>,
    /// Everyone it is by, guests too, by id.
    pub artist_ids: Vec<String>,
    /// True when the user has marked the song as a favourite: Navidrome's star.
    pub starred: bool,
    pub genres: Vec<String>,
    /// The tempo, in beats a minute.
    pub bpm: Option<u32>,
    /// In thousands of bits a second.
    pub bit_rate: Option<u32>,
    /// How often the user has played it.
    pub plays: u64,
    pub year: Option<u32>,
}

/// One artist, as a list of artists shows one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub album_count: Option<u64>,
    pub cover_art: Option<String>,
    pub starred: bool,
}

/// What can have Navidrome's star.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Starry {
    Song,
    Album,
    Artist,
}

/// The artists filed under one letter, the way Navidrome files them: "A", "B", "#".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    pub name: String,
    pub artists: Vec<Artist>,
}

/// One album, as a list of albums shows one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Album {
    pub id: String,
    /// With `version` behind it in brackets, as Navidrome shows it: "Weezer (Blue Album)".
    pub name: String,
    /// What tells it from others of the same title.
    pub version: Option<String>,
    pub artist: Option<String>,
    pub artist_id: Option<String>,
    /// Everyone it is by: an album by two artists is on both their pages.
    pub artist_ids: Vec<String>,
    pub year: Option<u32>,
    pub song_count: Option<u64>,
    /// How long the whole album plays, in whole seconds.
    pub duration: Option<u64>,
    pub cover_art: Option<String>,
    /// What kind of release the files say it is, as MusicBrainz names them, in small letters: "album",
    /// "ep", "single", and with them "live", "compilation", "soundtrack" and the like. Empty when
    /// Navidrome says nothing of it.
    pub release_types: Vec<String>,
    /// True when Navidrome marks it as a compilation.
    pub compilation: bool,
    pub genres: Vec<String>,
    /// How many times the user has played songs of it.
    pub plays: u64,
    pub starred: bool,
}

/// What a search found, each kind in the order Navidrome gives it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Found {
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    pub songs: Vec<Song>,
}

/// The order a list of albums comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlbumOrder {
    /// The ones added to the library last come first.
    Newest,
    ByName,
    ByArtist,
    /// The one played last comes first. Only albums that were played.
    PlayedLast,
    /// The one played most comes first. Only albums that were played.
    MostPlayed,
    /// Any, other ones each time.
    Random,
}

impl AlbumOrder {
    /// The word the API has for it.
    fn word(self) -> &'static str {
        match self {
            AlbumOrder::Newest => "newest",
            AlbumOrder::ByName => "alphabeticalByName",
            AlbumOrder::ByArtist => "alphabeticalByArtist",
            AlbumOrder::PlayedLast => "recent",
            AlbumOrder::MostPlayed => "frequent",
            AlbumOrder::Random => "random",
        }
    }
}

impl Song {
    /// What kind of file Navidrome says the song is, as far as it says: "FLAC 24/48", "MP3 44.1", "FLAC".
    /// Empty when it says nothing. This is Navidrome's word, read from its database, not the file's own.
    pub fn readout(&self) -> String {
        let kind = self.suffix.as_deref().unwrap_or("").to_uppercase();
        let rate = self.sampling_rate.map(crate::decode::khz);
        let numbers = match (self.bit_depth.filter(|bits| *bits > 0), rate) {
            (Some(bits), Some(rate)) => format!("{bits}/{rate}"),
            (None, Some(rate)) => rate,
            (Some(bits), None) => format!("{bits} bit"),
            (None, None) => String::new(),
        };
        [kind, numbers].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

/// A song's bytes on their way from Navidrome.
pub struct Stream {
    pub reader: Box<dyn Read + Send>,
    pub content_type: Option<String>,
    /// The length the server announced, when it did.
    pub length: Option<u64>,
}

/// A picture from Navidrome: a cover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub bytes: Vec<u8>,
    /// "image/jpeg" and the like, when the server says.
    pub content_type: Option<String>,
    /// True when the server's cover moves and this is its first picture only (`still`).
    pub first_of_moving: bool,
}

/// Part of a song's file, as it is on the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub bytes: Vec<u8>,
    /// Where in the file the first of these bytes sits.
    pub from: u64,
    /// The whole file's length, when the server says.
    pub total: Option<u64>,
    pub content_type: Option<String>,
}

/// How long a check of the line may take: 4 s. Any other call waits longer for a slow answer.
pub const CHECK_WITHIN: Duration = Duration::from_secs(4);

/// How the line to the server stands, as far as the calls made so far have shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// False once a call could not reach Navidrome, until one does again.
    pub up: bool,
    /// Why it could not be reached, while it can't.
    pub why: Option<String>,
    /// How long it has stood this way.
    pub lasted: Duration,
    /// For how long Navidrome has refused every sign-in, while it does. The password may have been changed.
    pub refused: Option<Duration>,
}

/// What the calls made so far have shown of the line.
struct Reach {
    up: bool,
    why: Option<String>,
    /// When it came to stand this way.
    since: Instant,
    /// When a call last showed how it stands. None before the first call.
    heard: Option<Instant>,
    /// True while a check is on its way.
    checking: bool,
    /// Since when it refuses the sign-in, and has not taken it once.
    refused: Option<Instant>,
}

impl Reach {
    fn told(&self) -> Line {
        Line { up: self.up, why: self.why.clone(), lasted: self.since.elapsed(), refused: self.refused.map(|since| since.elapsed()) }
    }
}

/// One Navidrome server and the account to use on it.
pub struct Server {
    base: String,
    user: String,
    password: String,
    /// The name Navidrome lists this program under in its Players list.
    client: String,
    agent: ureq::Agent,
    /// The token for Navidrome's own API, once one was needed (`native`).
    token: Mutex<Option<String>>,
    signs_in: Asking<SubsonicError>,
    reach: Mutex<Reach>,
    marks: Arc<Marks>,
}

impl fmt::Debug for Server {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Server").field("base", &self.base).field("user", &self.user).field("password", &"(hidden)").finish()
    }
}

impl Server {
    /// `base` is the server's address without `/rest`, such as `https://music.example.ts.net`.
    /// It must be https, so the sign-in can't be read on the way. Plain http is allowed only to this same
    /// machine, which is what the tests use.
    ///
    /// Calls go straight to that address and nowhere else: a redirect is not followed and a proxy named in the
    /// environment is not used. Either would hand the signed call to another machine.
    pub fn new(base: &str, user: &str, password: &str) -> Result<Server, SubsonicError> {
        let base = base.trim().trim_end_matches('/').to_string();
        let https = starts_with_ignoring_case(&base, "https://");
        if !(https || is_local_http(&base)) {
            return Err(SubsonicError::Setup(
                "ND_URL must start with https://, so the sign-in can't be read on the way".into(),
            ));
        }
        if user.is_empty() || password.is_empty() {
            return Err(SubsonicError::Setup("the Navidrome user name and password can't be empty".into()));
        }
        let agent = agent(&base, Duration::from_secs(30));
        let reach = Mutex::new(Reach { up: true, why: None, since: Instant::now(), heard: None, checking: false, refused: None });
        Ok(Server { base, user: user.to_string(), password: password.to_string(), client: CLIENT_NAME.to_string(), agent, token: Mutex::new(None), signs_in: Asking::default(), reach, marks: Arc::default() })
    }

    /// Gives the name Navidrome lists this program under in its Players list. Atlas's Lyrics page shows that
    /// name too ("Following Atlas, word by word"). Pick it once and keep it: each new name is a new row there.
    pub fn named(mut self, client: &str) -> Server {
        self.client = client.to_string();
        self
    }

    /// Has it go by these marks of the covers, and add to them: the app keeps them from one time to the next.
    pub fn with_marks(mut self, marks: Arc<Marks>) -> Server {
        self.marks = marks;
        self
    }

    pub fn marks(&self) -> &Marks {
        &self.marks
    }

    /// The server's address as it is used, without `/rest`.
    pub fn address(&self) -> &str {
        &self.base
    }

    pub fn user(&self) -> &str {
        &self.user
    }

    /// The same, of which nobody asks anything (`account::holder`).
    pub(crate) fn with_no_line(self) -> Server {
        {
            let mut reach = self.reach();
            (reach.up, reach.why) = (false, Some("nobody is signed in yet".into()));
        }
        self
    }

    /// Reads ND_URL, ND_USER and ND_PASS from the environment, the names `docs/PHASE0.md` gives.
    /// That is for Phase 0 only; the app will keep them in the system keychain.
    pub fn from_env() -> Result<Server, SubsonicError> {
        let read = |name: &str| std::env::var(name).ok().filter(|value| !value.trim().is_empty());
        let (url, user, password) = (read("ND_URL"), read("ND_USER"), read("ND_PASS"));
        let missing: Vec<&str> = [("ND_URL", &url), ("ND_USER", &user), ("ND_PASS", &password)]
            .iter()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| *name)
            .collect();
        match (url, user, password) {
            (Some(url), Some(user), Some(password)) => Server::new(&url, &user, &password),
            _ => Err(SubsonicError::Setup(format!(
                "to reach Navidrome, set ND_URL, ND_USER and ND_PASS. Not set: {}",
                missing.join(", ")
            ))),
        }
    }

    /// How the line to the server stands, as far as the calls made so far have shown. Every call says
    /// something of it: one that Navidrome answered, even with a refusal, shows the line is up. One that
    /// could not reach it, or that was answered "down" by what stands in front of it (HTTP 500 and up),
    /// shows it is not. Before any call it counts as up.
    pub fn line(&self) -> Line {
        self.reach().told()
    }

    /// How the line stands, asking Navidrome first when what is known is old news: older than `old_up`
    /// while the line is up, older than `old_down` while it is down. The asking is one small call that gives
    /// up after `CHECK_WITHIN`. One check is made at a time: whoever asks meanwhile is told what is known.
    pub fn check_line(&self, old_up: Duration, old_down: Duration) -> Line {
        {
            let mut reach = self.reach();
            let old = if reach.up { old_up } else { old_down };
            if reach.checking || reach.heard.is_some_and(|heard| heard.elapsed() < old) {
                return reach.told();
            }
            reach.checking = true;
        }
        // The call itself notes what it shows.
        let _ = self.call_within("ping", &[], None, Some(CHECK_WITHIN)).and_then(|mut response| self.answer(&mut response));
        self.reach().checking = false;
        self.line()
    }

    fn reach(&self) -> std::sync::MutexGuard<'_, Reach> {
        self.reach.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Notes what a call showed of the line: `failed` is why it could not reach Navidrome, when it could not.
    fn heard(&self, failed: Option<&SubsonicError>) {
        let mut reach = self.reach();
        let now = Instant::now();
        reach.heard = Some(now);
        // How long it has stood this way is counted from when it changed, not from each call.
        if reach.up != failed.is_none() {
            reach.up = failed.is_none();
            reach.since = now;
        }
        reach.why = failed.map(ToString::to_string);
    }

    /// Checks the address and the sign-in.
    pub fn ping(&self) -> Result<ServerInfo, SubsonicError> {
        Ok(Self::server_info(self.call_json("ping", &[])?))
    }

    /// Only a previously accepted account can open local data without a reply, or while what stands in front of Navidrome
    /// says it is down: it may be starting again. Keep the normal timeouts for interactive sign-in and streaming. A refusal
    /// or a bad reply is still an error.
    pub(crate) fn saved_ping(&self) -> Result<Option<ServerInfo>, SubsonicError> {
        let within = Duration::from_secs(2);
        let result = self.request("ping", &[], None)?.config().timeout_global(Some(within)).build().call();
        let offline = result.as_ref().is_err_and(connection_lost);
        let response = self.response(result, None);
        if offline || matches!(response, Err(SubsonicError::Http(500..))) {
            return Ok(None);
        }
        let answer = unwrap_answer(&self.read_text(&mut response?)?)?;
        Ok(Some(Self::server_info(answer)))
    }

    fn server_info(answer: Value) -> ServerInfo {
        ServerInfo {
            kind: text(&answer, "type"),
            version: text(&answer, "serverVersion"),
        }
    }

    /// Looks one song up by its Navidrome id.
    pub fn song(&self, id: &str) -> Result<Song, SubsonicError> {
        let answer = self.call_json("getSong", &[("id", id)])?;
        let song = answer.get("song").ok_or_else(|| SubsonicError::BadAnswer("no song in it".into()))?;
        self.a_song(song, Some(id)).ok_or_else(|| SubsonicError::BadAnswer("the song has no id".into()))
    }

    /// A song's lyrics, as OpenSubsonic words them: the list `structuredLyrics`, one set for each kind and
    /// language Navidrome has, with the times of each word where it knows them (`enhanced`). An empty list
    /// when it has no words for the song.
    pub fn lyrics(&self, id: &str) -> Result<Value, SubsonicError> {
        let answer = self.call_json("getLyricsBySongId", &[("id", id), ("enhanced", "true")])?;
        Ok(answer.get("lyricsList").and_then(|list| list.get("structuredLyrics")).filter(|sets| sets.is_array()).cloned().unwrap_or_else(|| Value::Array(Vec::new())))
    }

    /// Every artist who has an album, filed by letter the way Navidrome files them.
    pub fn artists(&self) -> Result<Vec<Letter>, SubsonicError> {
        letters(&self.call_json("getArtists", &[])?)
    }

    /// One artist, and the artist's albums in the order Navidrome gives them.
    pub fn artist(&self, id: &str) -> Result<(Artist, Vec<Album>), SubsonicError> {
        let answer = self.call_json("getArtist", &[("id", id)])?;
        let found = answer.get("artist").ok_or_else(|| SubsonicError::BadAnswer("no artist in it".into()))?;
        let artist = an_artist(found).ok_or_else(|| SubsonicError::BadAnswer("the artist has no id".into()))?;
        Ok((artist, list(found, "album").iter().filter_map(|album| self.an_album(album)).collect()))
    }

    /// Some of the library's albums: `count` of them (500 at most), leaving out the first `from`. Fewer come
    /// back when the list has run out.
    pub fn albums(&self, order: AlbumOrder, count: usize, from: usize) -> Result<Vec<Album>, SubsonicError> {
        let (count, from) = (count.min(MAX_ALBUMS_AT_ONCE).to_string(), from.to_string());
        let answer = self.call_json("getAlbumList2", &[("type", order.word()), ("size", &count), ("offset", &from)])?;
        // Navidrome leaves the list out altogether when there is nothing in it.
        Ok(answer.get("albumList2").map(|albums| list(albums, "album").iter().filter_map(|album| self.an_album(album)).collect()).unwrap_or_default())
    }

    /// Every album there is, the ones added last first.
    pub fn every_album(&self) -> Result<Vec<Album>, SubsonicError> {
        let mut albums = Vec::new();
        loop {
            let more = self.albums(AlbumOrder::Newest, MAX_ALBUMS_AT_ONCE, albums.len())?;
            let full = more.len() >= MAX_ALBUMS_AT_ONCE;
            albums.extend(more);
            if !full {
                return Ok(albums);
            }
        }
    }

    /// Songs from anywhere in the library, other ones each time: `count` of them, 500 at most.
    pub fn random_songs(&self, count: usize) -> Result<Vec<Song>, SubsonicError> {
        self.at_random(count, &[])
    }

    /// The same, all of one genre.
    pub fn random_songs_of(&self, genre: &str, count: usize) -> Result<Vec<Song>, SubsonicError> {
        self.at_random(count, &[("genre", genre)])
    }

    fn at_random(&self, count: usize, more: &[(&str, &str)]) -> Result<Vec<Song>, SubsonicError> {
        let size = count.min(MAX_FOUND_AT_ONCE).to_string();
        let answer = self.call_json("getRandomSongs", &[&[("size", size.as_str())], more].concat())?;
        Ok(answer.get("randomSongs").map(|songs| list(songs, "song").iter().filter_map(|song| self.a_song(song, None)).collect()).unwrap_or_default())
    }

    /// Searches the library for `words`: at most `artists` artists, `albums` albums and `songs` songs (500 of
    /// each at most). Navidrome takes no words at all to mean everything, so ask with some.
    pub fn search(&self, words: &str, artists: usize, albums: usize, songs: usize) -> Result<Found, SubsonicError> {
        let count = |most: usize| most.min(MAX_FOUND_AT_ONCE).to_string();
        let (artists, albums, songs) = (count(artists), count(albums), count(songs));
        let answer = self.call_json("search3", &[("query", words), ("artistCount", &artists), ("albumCount", &albums), ("songCount", &songs)])?;
        // Navidrome always sends this, empty when nothing was found. Each list inside is left out when empty.
        let found = answer.get("searchResult3").ok_or_else(|| SubsonicError::BadAnswer("no search result in it".into()))?;
        Ok(Found {
            artists: list(found, "artist").iter().filter_map(an_artist).collect(),
            albums: list(found, "album").iter().filter_map(|album| self.an_album(album)).collect(),
            songs: list(found, "song").iter().filter_map(|song| self.a_song(song, None)).collect(),
        })
    }

    /// One album, and its songs in the order Navidrome gives them: by disc, then by number.
    pub fn album(&self, id: &str) -> Result<(Album, Vec<Song>), SubsonicError> {
        let answer = self.call_json("getAlbum", &[("id", id)])?;
        let found = answer.get("album").ok_or_else(|| SubsonicError::BadAnswer("no album in it".into()))?;
        let album = self.an_album(found).ok_or_else(|| SubsonicError::BadAnswer("the album has no id".into()))?;
        Ok((album, list(found, "song").iter().filter_map(|song| self.a_song(song, None)).collect()))
    }

    /// Reads one song out of an answer. `id` is the id it was asked for by, to use when the answer names none.
    /// None when there is no id either way.
    fn a_song(&self, song: &Value, id: Option<&str>) -> Option<Song> {
        let number = |key: &str| song.get(key).and_then(Value::as_u64);
        Some(Song {
            id: text(song, "id").or_else(|| id.map(str::to_string))?,
            title: text(song, "title").unwrap_or_default(),
            artist: text(song, "artist").unwrap_or_default(),
            album: text(song, "album"),
            cover_art: text(song, "coverArt").map(|cover| self.marks.on(cover)),
            duration: number("duration"),
            suffix: text(song, "suffix").map(|suffix| suffix.to_lowercase()),
            size: number("size"),
            bit_depth: number("bitDepth").and_then(|n| u32::try_from(n).ok()),
            sampling_rate: number("samplingRate").and_then(|n| u32::try_from(n).ok()),
            track: above_zero(song, "track"),
            disc: above_zero(song, "discNumber"),
            // Navidrome writes when the song was starred, and leaves the field out when it is not.
            starred: text(song, "starred").is_some_and(|when| !when.is_empty()),
            album_id: text(song, "albumId"),
            artist_id: text(song, "artistId"),
            artist_ids: ids(song, "artists"),
            genres: genres(song),
            bpm: above_zero(song, "bpm"),
            bit_rate: above_zero(song, "bitRate"),
            plays: number("playCount").unwrap_or(0),
            year: above_zero(song, "year"),
        })
    }

    fn an_album(&self, album: &Value) -> Option<Album> {
        let cover = text(album, "coverArt");
        cover.iter().for_each(|cover| self.marks.hear(cover));
        Some(Album {
            id: text(album, "id")?,
            // The newer answers say "name". Older ones said "title", or "album".
            name: text(album, "name").or_else(|| text(album, "title")).or_else(|| text(album, "album")).unwrap_or_default(),
            version: text(album, "version").map(|version| version.trim().to_string()).filter(|version| !version.is_empty()),
            artist: text(album, "artist"),
            artist_id: text(album, "artistId"),
            artist_ids: ids(album, "artists"),
            year: above_zero(album, "year"),
            song_count: album.get("songCount").and_then(Value::as_u64),
            duration: album.get("duration").and_then(Value::as_u64),
            cover_art: cover,
            release_types: list(album, "releaseTypes").iter().filter_map(Value::as_str).map(|kind| kind.trim().to_lowercase()).filter(|kind| !kind.is_empty()).collect(),
            compilation: album.get("isCompilation").and_then(Value::as_bool).unwrap_or(false),
            genres: genres(album),
            plays: album.get("playCount").and_then(Value::as_u64).unwrap_or(0),
            starred: text(album, "starred").is_some_and(|when| !when.is_empty()),
        })
    }

    /// Marks something as a favourite with Navidrome's star, or takes the star off. Nothing changes when it has
    /// one already, or none.
    pub fn star(&self, what: Starry, id: &str, on: bool) -> Result<(), SubsonicError> {
        let named = match what {
            Starry::Song => "id",
            Starry::Album => "albumId",
            Starry::Artist => "artistId",
        };
        self.call_json(if on { "star" } else { "unstar" }, &[(named, id)]).map(|_| ())
    }

    /// Everything that has a star, of each kind the one starred last first.
    pub fn starred(&self) -> Result<Found, SubsonicError> {
        let answer = self.call_json("getStarred2", &[])?;
        let found = answer.get("starred2").ok_or_else(|| SubsonicError::BadAnswer("no favourites in it".into()))?;
        // When each got its star is written the same way for all, so that the words sort as the days do.
        let newest = |kind: &str| {
            let mut all: Vec<&Value> = list(found, kind).iter().collect();
            all.sort_by_key(|one| std::cmp::Reverse(text(one, "starred")));
            all
        };
        Ok(Found {
            artists: newest("artist").into_iter().filter_map(an_artist).collect(),
            albums: newest("album").into_iter().filter_map(|album| self.an_album(album)).collect(),
            songs: newest("song").into_iter().filter_map(|song| self.a_song(song, None)).collect(),
        })
    }

    /// Tells Navidrome that a song is playing now. Nothing is counted: Navidrome shows it as playing, and
    /// passes that on to ListenBrainz when the user has that set up.
    pub fn now_playing(&self, id: &str) -> Result<(), SubsonicError> {
        if repair::is_a_guest(id) {
            return Ok(());
        }
        self.call_json("scrobble", &[("id", id), ("submission", "false")]).map(|_| ())
    }

    /// Tells Navidrome that a song was listened to, starting at `since_ms` (milliseconds since 1970).
    /// Navidrome counts one play each time this is called, and passes the listen on to ListenBrainz when the
    /// user has that set up. It does not look for the same listen sent twice: call it once for each.
    pub fn listened(&self, id: &str, since_ms: u64) -> Result<(), SubsonicError> {
        if repair::is_a_guest(id) {
            return Ok(());
        }
        let since = since_ms.to_string();
        self.call_json("scrobble", &[("id", id), ("submission", "true"), ("time", &since)]).map(|_| ())
    }

    /// When a song was last played, in milliseconds since 1970, as far as Navidrome knows: that is when the latest listen it
    /// was told of began. None for one that never was, and for one that waits to go into the library.
    pub fn last_played(&self, id: &str) -> Result<Option<u64>, SubsonicError> {
        if repair::is_a_guest(id) {
            return Ok(None);
        }
        let answer = self.call_json("getSong", &[("id", id)])?;
        Ok(answer.get("song").and_then(|song| song.get("played")).and_then(Value::as_str).and_then(days::moment))
    }

    /// Asks for a song's file as it is on the server, or for a part of it. One that waits to go into the library is not
    /// Navidrome's yet (`repair`).
    fn file(&self, id: &str, part: Option<(u64, u64)>) -> Result<ureq::http::Response<ureq::Body>, SubsonicError> {
        let Some(place) = repair::place_of(id) else { return self.call("stream", &[("id", id), ("format", "raw")], part) };
        let mut request = self.agent.get(format!("{}{place}", self.base));
        if let Some((from, to)) = part {
            request = request.header("Range", format!("bytes={from}-{to}"));
        }
        self.response(request.call(), part)
    }

    /// Starts streaming a song's file as it is on the server: `format=raw` asks for no transcoding.
    pub fn stream(&self, id: &str) -> Result<Stream, SubsonicError> {
        let mut response = self.file(id, None)?;
        let content_type = self.not_a_refusal(&mut response, "it sent no audio")?;
        let length = header(&response, "content-length").and_then(|value| value.parse().ok());
        Ok(Stream { reader: Box::new(response.into_body().into_reader()), content_type, length })
    }

    /// Fetches a whole song as Opus at 320 kbit/s, which Navidrome makes of it: for a line that costs, and to be kept on a
    /// phone. Navidrome does not say how long it will be, so it can't be asked for in parts, and one that was cut off is told
    /// by its last page. `goes` is asked as it comes: once it says no, the fetching ends with `Unreachable`.
    ///
    /// Opus has 256 kbit/s at most for one channel, and Navidrome's ffmpeg refuses more: a song in mono is asked for again.
    pub fn small(&self, id: &str, goes: impl Fn() -> bool) -> Result<(Vec<u8>, String), SubsonicError> {
        match self.small_at("320", id, &goes) {
            Err(SubsonicError::Refused { code, .. }) if !matches!(code, 40 | 70) => self.small_at("256", id, &goes),
            other => other,
        }
    }

    fn small_at(&self, rate: &str, id: &str, goes: impl Fn() -> bool) -> Result<(Vec<u8>, String), SubsonicError> {
        let mut response = self.call("stream", &[("id", id), ("format", "opus"), ("maxBitRate", rate)], None)?;
        let kind = self.not_a_refusal(&mut response, "it sent no audio")?.unwrap_or_else(|| "audio/ogg".to_string());
        let told: Option<usize> = header(&response, "content-length").and_then(|value| value.parse().ok());
        let mut arriving = response.into_body().into_reader();
        let (mut song, mut piece) = (Vec::new(), vec![0; 64 * 1024]);
        let dropped = |why: &str| {
            let why = SubsonicError::Unreachable(why.into());
            self.heard(Some(&why));
            why
        };
        loop {
            if !goes() {
                return Err(SubsonicError::Unreachable("it is not wanted any more".into()));
            }
            match arriving.read(&mut piece) {
                Ok(0) => break,
                Ok(count) => song.extend_from_slice(&piece[..count]),
                Err(_) => return Err(dropped("the connection dropped before the whole song arrived")),
            }
            if song.len() > MAX_SMALL_BYTES {
                return Err(SubsonicError::BadAnswer("the song is far too long to be kept".into()));
            }
        }
        // When its ffmpeg fails, Navidrome says so in words and calls them audio all the same.
        if let Some(refused) = refusal_in(&song) {
            return Err(refused);
        }
        // Ogg says itself when it is over. A song Navidrome hands over as it is says how long it is.
        let whole = if song.starts_with(b"OggS") { ogg_is_whole(&song) } else { !song.is_empty() && told == Some(song.len()) };
        // That one song breaks off says nothing of the line.
        if whole { Ok((song, kind)) } else { Err(SubsonicError::Unreachable("the song came without its end".into())) }
    }

    /// Fetches the bytes `from` to `to` of a song's file, both counted from 0 and both included. The file is
    /// as it is on the server, as with `stream`. Fewer bytes come back when the file ends before `to`.
    ///
    /// This is what lets a player start a song before all of it has arrived, and jump about in it.
    pub fn stream_part(&self, id: &str, from: u64, to: u64) -> Result<Part, SubsonicError> {
        if to < from || to - from >= MAX_PART_BYTES {
            return Err(SubsonicError::Setup("that is not a part of a song that can be asked for in one go".into()));
        }
        let mut response = self.file(id, Some((from, to)))?;
        let content_type = self.not_a_refusal(&mut response, "it sent no audio")?;
        let wanted = to - from + 1;
        let (total, expected) = if response.status().as_u16() == 206 {
            let said = header(&response, "content-range").and_then(|value| content_range(&value));
            let Some((first, last, total)) = said else {
                return Err(SubsonicError::BadAnswer("it sent part of the song without saying which part".into()));
            };
            if first != from || last > to {
                return Err(SubsonicError::BadAnswer("it sent another part of the song than the one asked for".into()));
            }
            (total, last - first + 1)
        } else if from == 0 {
            // The whole song from its start, where a part was asked for: the start of it is the part.
            let total: Option<u64> = header(&response, "content-length").and_then(|value| value.parse().ok());
            (total, total.map_or(wanted, |total| total.min(wanted)))
        } else {
            return Err(SubsonicError::BadAnswer("it sent the whole song where a part of it was asked for".into()));
        };
        let mut bytes = Vec::new();
        let read = response.into_body().into_reader().take(wanted).read_to_end(&mut bytes);
        if read.is_err() || bytes.len() as u64 != expected {
            let dropped = SubsonicError::Unreachable("the connection dropped before the whole part arrived".into());
            self.heard(Some(&dropped));
            return Err(dropped);
        }
        Ok(Part { bytes, from, total, content_type })
    }

    /// Fetches a cover. `id` is what a song or an album names as its `coverArt`. `size` is the most the picture's
    /// longer side may measure, in pixels: Navidrome scales it down to that. None is the picture as it is.
    ///
    /// A cover that moves comes whole from Navidrome, whatever size is asked for: tens of megabytes. Of such a
    /// one only the first picture is taken (`still`), and the fetching stops as soon as that has arrived.
    pub fn cover(&self, id: &str, size: Option<u32>) -> Result<Picture, SubsonicError> {
        let size = size.map(|size| size.to_string());
        let mut params = vec![("id", id)];
        if let Some(size) = size.as_deref() {
            params.push(("size", size));
        }
        let mut response = self.call("getCoverArt", &params, None)?;
        let content_type = self.not_a_refusal(&mut response, "it sent no picture")?;
        let unread = |_| SubsonicError::BadAnswer("the picture could not be read, or is far too big".into());
        let mut arriving = response.body_mut().with_config().limit(MAX_PICTURE_BYTES).reader();
        let (mut bytes, mut some) = (Vec::new(), [0u8; 16 * 1024]);
        loop {
            let count = arriving.read(&mut some).map_err(unread)?;
            bytes.extend_from_slice(&some[..count]);
            match still::look(&bytes, count == 0) {
                Seen::More => {}
                Seen::AsItIs => {
                    arriving.read_to_end(&mut bytes).map_err(unread)?;
                    return Ok(Picture { bytes, content_type, first_of_moving: false });
                }
                // The rest of the file is never fetched.
                Seen::First(bytes) => return Ok(Picture { bytes, content_type, first_of_moving: true }),
                Seen::No(why) => return Err(SubsonicError::BadAnswer(why.into())),
            }
        }
    }

    fn call_json(&self, method: &str, params: &[(&str, &str)]) -> Result<Value, SubsonicError> {
        let mut response = self.call(method, params, None)?;
        self.answer(&mut response)
    }

    /// Reads what Navidrome answered, and notes whether it takes the sign-in.
    fn answer(&self, response: &mut ureq::http::Response<ureq::Body>) -> Result<Value, SubsonicError> {
        let answer = unwrap_answer(&self.read_text(response)?);
        let refused = matches!(answer, Err(SubsonicError::Refused { code: 40, .. }));
        let mut reach = self.reach();
        reach.refused = if refused { reach.refused.or_else(|| Some(Instant::now())) } else { None };
        answer
    }

    /// The text of an answer. The line can go away when half of it is here, and that says as much as not getting through.
    fn read_text(&self, response: &mut ureq::http::Response<ureq::Body>) -> Result<String, SubsonicError> {
        let is_packed = header(response, "content-encoding").is_some_and(|how| how == "gzip");
        let body = response.body_mut().with_config().limit(MAX_ANSWER_BYTES);
        let read = if is_packed {
            // A little may unpack to very much, so what comes out is counted too.
            let mut text = String::new();
            flate2::read::GzDecoder::new(body.reader()).take(MAX_ANSWER_BYTES).read_to_string(&mut text).map(|_| text).map_err(ureq::Error::from)
        } else {
            body.read_to_string()
        };
        read.map_err(|why| {
            let is_short = matches!(&why, ureq::Error::Io(why) if why.kind() == std::io::ErrorKind::UnexpectedEof);
            if !is_short && !connection_lost(&why) {
                return SubsonicError::BadAnswer("it couldn't be read as text".into());
            }
            let dropped = SubsonicError::Unreachable("the connection dropped before all of the answer arrived".into());
            self.heard(Some(&dropped));
            dropped
        })
    }

    /// A refused call for a file comes back as an API answer where the file should be. Gives the refusal, or else
    /// the kind of file the answer says it holds.
    fn not_a_refusal(&self, response: &mut ureq::http::Response<ureq::Body>, if_empty: &str) -> Result<Option<String>, SubsonicError> {
        let content_type = header(response, "content-type");
        let kind = content_type.as_deref().unwrap_or("").to_ascii_lowercase();
        if kind.starts_with("application/json") || kind.starts_with("text/xml") || kind.starts_with("application/xml") {
            let body = self.read_text(response)?;
            return match unwrap_answer(&body) {
                Err(refused) => Err(refused),
                Ok(_) => Err(SubsonicError::BadAnswer(if_empty.into())),
            };
        }
        Ok(content_type)
    }

    /// Makes one call. With `part`, asks for those bytes of the answer only, first and last both included.
    fn call(&self, method: &str, params: &[(&str, &str)], part: Option<(u64, u64)>) -> Result<ureq::http::Response<ureq::Body>, SubsonicError> {
        self.call_within(method, params, part, None)
    }

    /// Makes one call, as `call` does. With `within`, the whole call gives up after that long. What the
    /// call shows of the line is noted (`line`).
    fn call_within(&self, method: &str, params: &[(&str, &str)], part: Option<(u64, u64)>, within: Option<Duration>) -> Result<ureq::http::Response<ureq::Body>, SubsonicError> {
        let mut request = self.request(method, params, part)?;
        if let Some(within) = within {
            request = request.config().timeout_global(Some(within)).build();
        }
        self.response(request.call(), part)
    }

    fn request(&self, method: &str, params: &[(&str, &str)], part: Option<(u64, u64)>) -> Result<ureq::RequestBuilder<ureq::typestate::WithoutBody>, SubsonicError> {
        // An address can only be so long, and ureq stops the whole program when one is longer.
        if params.iter().any(|(_, value)| value.len() > MAX_PARAM_BYTES) {
            return Err(SubsonicError::Setup("that is far too long to send to Navidrome".into()));
        }
        let salt = new_salt()?;
        let mut request = self
            .agent
            .get(format!("{}/rest/{method}", self.base))
            .query("u", &self.user)
            .query("t", token(&self.password, &salt))
            .query("s", &salt)
            .query("v", API_VERSION)
            .query("c", &self.client)
            .query("f", "json");
        for (key, value) in params {
            request = request.query(*key, *value);
        }
        if let Some((from, to)) = part {
            request = request.header("Range", format!("bytes={from}-{to}"));
        }
        Ok(request)
    }

    fn response(&self, result: Result<ureq::http::Response<ureq::Body>, ureq::Error>, part: Option<(u64, u64)>) -> Result<ureq::http::Response<ureq::Body>, SubsonicError> {
        let response = match result {
            Ok(response) => response,
            Err(why) => {
                let why = unreachable(why);
                self.heard(Some(&why));
                return Err(why);
            }
        };
        let status = response.status().as_u16();
        // An answer of 500 and up comes from what stands in front of Navidrome, saying it is down.
        let down = (status >= 500).then_some(SubsonicError::Http(status));
        self.heard(down.as_ref());
        match status {
            200 => Ok(response),
            // "Here is the part you asked for": only an answer when a part was asked for.
            206 if part.is_some() => Ok(response),
            status => Err(SubsonicError::Http(status)),
        }
    }
}

/// What makes the calls to a server at `base`: no redirects, no proxy, and nothing but https when the address
/// is https. `patience` is how long an answer may keep it waiting.
pub(crate) fn agent(base: &str, patience: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .proxy(None)
        .https_only(starts_with_ignoring_case(base, "https://"))
        .user_agent(concat!("audio-probe/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(patience))
        .timeout_per_read(Some(patience))
        .build()
        .into()
}

/// What Navidrome said where a song was expected: a refusal under the name of audio.
pub(crate) fn refusal_in(song: &[u8]) -> Option<SubsonicError> {
    song.starts_with(br#"{"subsonic-response""#).then(|| std::str::from_utf8(song).ok().and_then(|words| unwrap_answer(words).err())).flatten()
}

/// True when the last page of an Ogg file is there, all of it, and says it is the last.
fn ogg_is_whole(file: &[u8]) -> bool {
    // A page is 65 307 bytes at the most: 27 of its head, up to 255 lengths, and what they add up to.
    let tail = &file[file.len().saturating_sub(65_307)..];
    (0..tail.len().saturating_sub(26)).rev().any(|at| {
        let page = &tail[at..];
        let Some(lengths) = page.starts_with(b"OggS").then(|| page.get(27..27 + usize::from(page[26]))).flatten() else { return false };
        page[5] & 4 != 0 && page.len() == 27 + lengths.len() + lengths.iter().map(|length| usize::from(*length)).sum::<usize>()
    })
}

/// Reads "bytes 100-299/5000": the first byte, the last, and the whole length when it is given ("*" when not).
fn content_range(value: &str) -> Option<(u64, u64, Option<u64>)> {
    let rest = value.trim().strip_prefix("bytes")?.trim_start();
    let (span, total) = rest.split_once('/')?;
    let (first, last) = span.split_once('-')?;
    let (first, last) = (first.trim().parse().ok()?, last.trim().parse().ok()?);
    let total = match total.trim() {
        "*" => None,
        total => Some(total.parse().ok()?),
    };
    (first <= last).then_some((first, last, total))
}

/// The API's sign-in token: md5(password + salt), as hex.
pub fn token(password: &str, salt: &str) -> String {
    let mut md5 = Md5::new();
    md5.update(password.as_bytes());
    md5.update(salt.as_bytes());
    hex(&md5.finalize())
}

pub(crate) fn new_salt() -> Result<String, SubsonicError> {
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes)
        .map_err(|_| SubsonicError::Setup("the system gave no random numbers for the sign-in".into()))?;
    Ok(hex(&bytes))
}

fn starts_with_ignoring_case(text: &str, start: &str) -> bool {
    text.get(..start.len()).is_some_and(|head| head.eq_ignore_ascii_case(start))
}

/// True for plain http to this same machine: `http://127.0.0.1`, `http://localhost`, `http://[::1]`.
fn is_local_http(base: &str) -> bool {
    if !starts_with_ignoring_case(base, "http://") {
        return false;
    }
    let rest = &base["http://".len()..];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Anything before an @ is a user name, not the host.
    let host_and_port = authority.rsplit('@').next().unwrap_or("");
    let host = match host_and_port.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or(""),
        None => host_and_port.split(':').next().unwrap_or(""),
    };
    host == "127.0.0.1" || host == "::1" || host.eq_ignore_ascii_case("localhost")
}

/// Takes the `subsonic-response` out of an answer, or the refusal it holds.
fn unwrap_answer(body: &str) -> Result<Value, SubsonicError> {
    let parsed: Value =
        serde_json::from_str(body).map_err(|_| SubsonicError::BadAnswer("it isn't JSON. Is the address right?".into()))?;
    let answer = parsed
        .get("subsonic-response")
        .ok_or_else(|| SubsonicError::BadAnswer("it isn't a Subsonic answer. Is the address right?".into()))?;
    match answer.get("status").and_then(Value::as_str) {
        Some("ok") => Ok(answer.clone()),
        _ => {
            let error = answer.get("error");
            Err(SubsonicError::Refused {
                code: error.and_then(|e| e.get("code")).and_then(Value::as_i64).unwrap_or(0),
                message: error.and_then(|e| text(e, "message")).unwrap_or_else(|| "no reason given".into()),
            })
        }
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

/// The list under a name. Empty when there is none, or when what is there is not a list.
fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

/// A whole number under a name, when there is one and it is above zero. Navidrome writes 0 for "not known".
fn above_zero(value: &Value, key: &str) -> Option<u32> {
    value.get(key).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0)
}

/// The names in a list of things that each have one: `[{"name": "House"}]`.
fn names(value: &Value, key: &str) -> Vec<String> {
    list(value, key).iter().filter_map(|one| text(one, "name")).filter(|name| !name.is_empty()).collect()
}

/// The genres of a song or an album: the list, or else the one genre older answers give.
fn genres(value: &Value) -> Vec<String> {
    let all = names(value, "genres");
    if all.is_empty() { text(value, "genre").filter(|genre| !genre.is_empty()).into_iter().collect() } else { all }
}

/// The ids of the artists of a song or an album. Older answers name only the first.
fn ids(what: &Value, key: &str) -> Vec<String> {
    let all: Vec<String> = list(what, key).iter().filter_map(|one| text(one, "id")).collect();
    if all.is_empty() { text(what, "artistId").into_iter().collect() } else { all }
}

fn letters(answer: &Value) -> Result<Vec<Letter>, SubsonicError> {
    let artists = answer.get("artists").ok_or_else(|| SubsonicError::BadAnswer("no artists in it".into()))?;
    Ok(list(artists, "index")
        .iter()
        .map(|letter| Letter { name: text(letter, "name").unwrap_or_default(), artists: list(letter, "artist").iter().filter_map(an_artist).collect() })
        .filter(|letter| !letter.artists.is_empty())
        .collect())
}

fn an_artist(artist: &Value) -> Option<Artist> {
    Some(Artist {
        id: text(artist, "id")?,
        name: text(artist, "name").unwrap_or_default(),
        album_count: artist.get("albumCount").and_then(Value::as_u64),
        cover_art: text(artist, "coverArt"),
        starred: text(artist, "starred").is_some_and(|when| !when.is_empty()),
    })
}

fn header(response: &ureq::http::Response<ureq::Body>, name: &str) -> Option<String> {
    response.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_string)
}

/// Check the transport error before reducing it to words. In particular, an untrusted
/// certificate, a malformed URL or an unexpected response must never select offline mode.
fn connection_lost(error: &ureq::Error) -> bool {
    use std::io::ErrorKind::*;
    match error {
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Timeout(_) => true,
        ureq::Error::Io(e) => is_name_lookup(e) || matches!(e.kind(),
            ConnectionRefused | ConnectionReset | ConnectionAborted | NotConnected | NetworkDown |
            NetworkUnreachable | HostUnreachable | TimedOut | AddrNotAvailable | BrokenPipe),
        _ => false,
    }
}

/// Says why a call didn't get through, in words that can't hold the address called.
/// (Some of ureq's own messages quote the address, and the address carries the salt and token.)
fn unreachable(err: ureq::Error) -> SubsonicError {
    SubsonicError::Unreachable(plainly(err))
}

/// The same words, without saying who could not be reached.
pub(crate) fn plainly(err: ureq::Error) -> String {
    match err {
        ureq::Error::HostNotFound => "no server by that name. Is Tailscale on?".to_string(),
        ureq::Error::ConnectionFailed => "the connection was refused".to_string(),
        ureq::Error::Timeout(_) => "it took too long to answer".to_string(),
        // A name that isn't found and a certificate that isn't trusted both arrive as plain I/O errors.
        ureq::Error::Io(err) if is_name_lookup(&err) => "no server by that name. Is Tailscale on?".to_string(),
        ureq::Error::Io(err) if err.kind() == std::io::ErrorKind::InvalidData => secure_failure(&err.to_string()),
        ureq::Error::Io(err) => err.kind().to_string(),
        ureq::Error::Tls(what) => secure_failure(what),
        ureq::Error::Rustls(err) => secure_failure(&err.to_string()),
        ureq::Error::BadUri(_) => "ND_URL isn't a web address".to_string(),
        ureq::Error::TooManyRedirects | ureq::Error::RedirectFailed => "it kept sending the call elsewhere".to_string(),
        _ => "the call failed".to_string(),
    }
}

fn is_name_lookup(err: &std::io::Error) -> bool {
    let text = err.to_string();
    // The first is what Linux and macOS say, the second Windows.
    text.contains("lookup address") || text.contains("No such host")
}

/// "The secure connection failed", with the TLS library's reason when it is safe to show.
/// Anything shaped like an address or a query is left out.
fn secure_failure(detail: &str) -> String {
    if detail.is_empty() || detail.contains("://") || detail.contains(['?', '&', '=']) {
        "the secure connection failed".to_string()
    } else {
        format!("the secure connection failed ({detail})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worked example in the Subsonic API's own documentation.
    #[test]
    fn the_token_is_md5_of_password_then_salt() {
        assert_eq!(token("sesame", "c19b2d"), "26719a1196d2a940705a59634eb18eab");
    }

    #[test]
    fn salts_are_fresh_each_time() {
        let (first, second) = (new_salt().unwrap(), new_salt().unwrap());
        assert_eq!(first.len(), 24);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

    #[test]
    fn plain_http_is_only_for_this_machine() {
        assert!(is_local_http("http://127.0.0.1:4533"));
        assert!(is_local_http("http://localhost"));
        assert!(is_local_http("http://[::1]:4533/navidrome"));
        assert!(!is_local_http("http://music.example.ts.net"));
        assert!(!is_local_http("http://127.0.0.1.example.com"));
        assert!(!is_local_http("http://localhost@example.com"));
        // What looks like this machine and a port is a user name and a password for somewhere else.
        assert!(!is_local_http("http://localhost:80@example.com"));
        assert!(!is_local_http("http://127.0.0.1:4533@example.com"));
        assert!(!is_local_http("https://localhost"));
        assert!(Server::new("http://music.example.ts.net", "joey", "secret").is_err());
        assert!(Server::new("https://music.example.ts.net/", "joey", "secret").is_ok());
        assert!(Server::new("ftp://music.example.ts.net", "joey", "secret").is_err());
    }

    #[test]
    fn the_address_is_read_without_minding_upper_and_lower_case() {
        assert!(Server::new("HTTPS://Music.Example.ts.net", "joey", "secret").is_ok());
        assert!(is_local_http("HTTP://LocalHost:4533"));
        assert!(!is_local_http("HTTP://LocalHost.example.com"));
        assert!(Server::new("https", "joey", "secret").is_err());
        assert!(Server::new("", "joey", "secret").is_err());
    }

    /// ureq's own text for these failures quotes the address called, and the address carries the salt and the
    /// token. None of it may come through.
    #[test]
    fn a_failed_call_never_repeats_the_address() {
        let address = "https://music.example.ts.net/rest/ping?u=joey&t=abc123token&s=def456salt is no good";
        let failures = [
            ureq::Error::BadUri(address.into()),
            ureq::Error::RequireHttpsOnly(address.into()),
            ureq::Error::ConnectProxyFailed(address.into()),
            ureq::Error::Io(std::io::Error::other(address)),
            ureq::Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, address)),
            ureq::Error::Other(address.into()),
        ];
        for failure in failures {
            let shown = unreachable(failure);
            for text in [shown.to_string(), format!("{shown:?}")] {
                for secret in ["abc123token", "def456salt", "/rest/", "u=joey", "music.example"] {
                    assert!(!text.contains(secret), "{secret} came through in: {text}");
                }
            }
        }
    }

    #[test]
    fn only_a_lost_connection_allows_local_startup() {
        assert!(connection_lost(&ureq::Error::ConnectionFailed));
        assert!(connection_lost(&ureq::Error::HostNotFound));
        assert!(connection_lost(&ureq::Error::Io(std::io::ErrorKind::NetworkUnreachable.into())));
        assert!(!connection_lost(&ureq::Error::Io(std::io::ErrorKind::InvalidData.into())));
        assert!(!connection_lost(&ureq::Error::BadUri("bad address".into())));
    }

    #[test]
    fn the_usual_failures_get_words_that_help() {
        let lookup = std::io::Error::other("failed to lookup address information: Name or service not known");
        assert!(unreachable(ureq::Error::Io(lookup)).to_string().contains("Is Tailscale on?"));
        let untrusted = std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid peer certificate: UnknownIssuer");
        assert_eq!(
            unreachable(ureq::Error::Io(untrusted)).to_string(),
            "couldn't reach Navidrome: the secure connection failed (invalid peer certificate: UnknownIssuer)"
        );
        assert!(unreachable(ureq::Error::ConnectionFailed).to_string().contains("refused"));
    }

    #[test]
    fn nothing_found_reads_plainly() {
        let missing = SubsonicError::Refused { code: 70, message: "data not found".into() };
        assert_eq!(missing.to_string(), "Navidrome has nothing with that id");
    }

    #[test]
    fn an_empty_user_or_password_is_refused_before_any_call() {
        assert!(Server::new("https://music.example.ts.net", "", "secret").is_err());
        assert!(Server::new("https://music.example.ts.net", "joey", "").is_err());
    }

    #[test]
    fn printing_a_server_hides_the_password() {
        let server = Server::new("https://music.example.ts.net", "joey", "open-sesame-42").unwrap();
        let printed = format!("{server:?}");
        assert!(printed.contains("joey"));
        assert!(!printed.contains("open-sesame-42"));
    }

    #[test]
    fn a_refusal_is_read_out_of_the_answer() {
        let body = r#"{"subsonic-response":{"status":"failed","version":"1.16.1","error":{"code":40,"message":"Wrong username or password"}}}"#;
        assert_eq!(
            unwrap_answer(body),
            Err(SubsonicError::Refused { code: 40, message: "Wrong username or password".into() })
        );
        assert!(unwrap_answer("<html>a sign-in page</html>").is_err());
        assert!(unwrap_answer(r#"{"something":"else"}"#).is_err());
    }
}
