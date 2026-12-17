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
}

impl SongOrder {
    /// What the API calls it, and which way round it goes.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            SongOrder::ByTitle => ("title", "ASC"),
            SongOrder::ByArtist => ("artist", "ASC"),
            SongOrder::Newest => ("recently_added", "DESC"),
            SongOrder::MostPlayed => ("play_count", "DESC"),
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
        let (sort, way) = order.words();
        let (start, end) = (from.to_string(), (from + count).to_string());
        // Navidrome remembers songs whose files are gone. They can't be played, so they are not asked for.
        let query = [("_sort", sort), ("_order", way), ("_start", start.as_str()), ("_end", end.as_str()), ("missing", "false")];
        let mut response = self.native("GET", "/api/song", &query, None)?;
        let total = header(&response, "x-total-count").and_then(|value| value.parse().ok());
        let answer = native_json(&mut response)?;
        let rows = answer.as_array().ok_or_else(|| SubsonicError::BadAnswer("no list of songs in it".into()))?;
        Ok(Songs { songs: rows.iter().filter_map(a_native_song).collect(), taken: rows.len(), total })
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
    /// that need one at the same time wait for one sign-in: Navidrome turns away callers who sign in often.
    fn native_token(&self, stale: Option<&str>) -> Result<String, SubsonicError> {
        let mut kept = self.token.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(token) = kept.as_deref().filter(|token| Some(*token) != stale) {
            return Ok(token.to_string());
        }
        *kept = None;
        let who = serde_json::json!({"username": self.user, "password": self.password}).to_string();
        let mut response = self.native_once("POST", &format!("{}/auth/login", self.base), Some(("application/json", who.as_bytes())), None)?;
        match response.status().as_u16() {
            200 => {}
            // 429: too many sign-ins in a short while.
            401 | 429 => return Err(refused_sign_in()),
            status => return Err(SubsonicError::Http(status)),
        }
        let token = text(&native_json(&mut response)?, "token").filter(|token| !token.is_empty()).ok_or_else(|| SubsonicError::BadAnswer("no token in it".into()))?;
        *kept = Some(token.clone());
        Ok(token)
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
            None => self.agent.run(request.body(()).map_err(unmade)?),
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
}

fn refused_sign_in() -> SubsonicError {
    SubsonicError::Refused { code: 40, message: "the sign-in was refused".into() }
}

fn native_json(response: &mut ureq::http::Response<ureq::Body>) -> Result<Value, SubsonicError> {
    serde_json::from_str(&read_text(response)?).map_err(|_| SubsonicError::BadAnswer("it isn't JSON. Is the address right?".into()))
}

/// Text as it stands in an address: every mark that means something there is written out of the way.
pub(super) fn written_out(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

/// Reads one song as this API tells it: other names than Subsonic's for the same things. None when it has no
/// id, or when its file is gone.
fn a_native_song(song: &Value) -> Option<Song> {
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
        cover_art: album_id.as_ref().map(|id| format!("al-{id}")),
        // Here with fractions of a second.
        duration: song.get("duration").and_then(Value::as_f64).filter(|seconds| *seconds >= 0.0).map(|seconds| seconds as u64),
        suffix: text(song, "suffix").map(|suffix| suffix.to_lowercase()),
        size: number("size"),
        bit_depth: number("bitDepth").and_then(|n| u32::try_from(n).ok()),
        sampling_rate: number("sampleRate").and_then(|n| u32::try_from(n).ok()),
        channel_count: number("channels").and_then(|n| u32::try_from(n).ok()),
        track: above_zero(song, "trackNumber"),
        disc: above_zero(song, "discNumber"),
        starred: song.get("starred").and_then(Value::as_bool).unwrap_or(false),
        album_id,
        artist_id: text(song, "artistId").filter(|id| !id.is_empty()),
        genres: names(song, "genres"),
        bpm: above_zero(song, "bpm"),
        bit_rate: above_zero(song, "bitRate"),
        plays: number("playCount").unwrap_or(0),
        year: above_zero(song, "year"),
    })
}
