//! A pretend Navidrome with a library in it: it tells of the same albums and songs in every way ATLAS asks for them, in the
//! shapes Navidrome 0.66 has.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

use serde_json::{Value as Json, json};

use crate::common::*;

/// Somebody: an id, the name, and the one to sort by.
pub type Who = (&'static str, &'static str, &'static str);

#[derive(Clone)]
pub struct Library {
    pub albums: Vec<Json>,
    pub songs: Vec<Json>,
    pub people: BTreeMap<String, (String, String)>,
    /// When Navidrome last read an album in.
    pub sign: String,
    /// Nothing gets through.
    pub down: bool,
    /// The answer to the songs breaks off, or has only so many in it.
    pub cut: bool,
    pub only: Option<usize>,
    pub lyrics: BTreeMap<String, Json>,
}

fn who(all: &[Who]) -> Json {
    all.iter().map(|(id, name, _)| json!({"id": id, "name": name})).collect()
}

impl Library {
    pub fn empty() -> Library {
        Library { albums: Vec::new(), songs: Vec::new(), people: BTreeMap::new(), sign: "2026-12-30T10:00:00Z".into(), down: false, cut: false, only: None, lyrics: BTreeMap::new() }
    }

    fn meets(&mut self, all: &[Who]) {
        self.people.extend(all.iter().map(|(id, name, sort)| (id.to_string(), (name.to_string(), sort.to_string()))));
    }

    /// Puts an album in, as the one added last. `order` is what it is sorted by.
    pub fn album(&mut self, id: &str, name: &str, order: &str, year: u32, by: &[Who]) -> &mut Library {
        self.meets(by);
        let added = format!("2026-12-{:02}T10:00:00.5Z", self.albums.len() % 28 + 1);
        self.albums.insert(0, json!({"id": id, "name": name, "artist": by[0].1, "artistId": by[0].0, "coverArt": format!("al-{id}_66f1"), "songCount": 0, "duration": 0, "created": added, "year": year,
            "genres": [{"name": "Pop"}], "isCompilation": false, "sortName": order, "version": name.rsplit_once(" (").and_then(|(_, version)| version.strip_suffix(')')).unwrap_or_default(), "releaseTypes": ["Album"], "artists": who(by), "playCount": 2}));
        self
    }

    /// Puts a song on the album that came last.
    pub fn song(&mut self, id: &str, title: &str, order: &str, by: &[Who], wrote: &[Who]) -> &mut Library {
        self.meets(by);
        self.meets(wrote);
        let album = &mut self.albums[0];
        let track = album["songCount"].as_u64().unwrap() + 1;
        (album["songCount"], album["duration"]) = (track.into(), (track * 200).into());
        self.songs.push(json!({"id": id, "title": title, "album": album["name"], "albumId": album["id"], "artist": by.iter().map(|one| one.1).collect::<Vec<_>>().join(" & "), "artistId": by[0].0, "track": track, "discNumber": 1,
            "year": album["year"], "genres": [{"name": "Pop"}, {"name": "J-Pop"}], "coverArt": format!("mf-{id}_66f1"), "size": 25_000_000, "suffix": "flac", "duration": 200, "bitRate": 981, "bitDepth": 24, "samplingRate": 96_000,
            "playCount": 0, "created": album["created"], "bpm": 120, "sortName": order, "artists": who(by), "albumArtists": album["artists"],
            "contributors": wrote.iter().map(|one| json!({"role": "composer", "artist": {"id": one.0, "name": one.1}})).collect::<Vec<_>>()}));
        self
    }

    /// Has a song be another file: "flac 24 96000 2900". A depth of 0 is none, as with an MP3.
    pub fn file(&mut self, id: &str, file: &str) -> &mut Library {
        let song = self.songs.iter_mut().find(|song| song["id"] == id).unwrap();
        let [suffix, depth, rate, bits] = file.split(' ').collect::<Vec<_>>()[..] else { panic!("{file}") };
        song["suffix"] = suffix.into();
        for (what, number) in [("bitDepth", depth), ("samplingRate", rate), ("bitRate", bits)] {
            song[what] = number.parse::<u32>().unwrap().into();
        }
        if depth == "0" {
            song.as_object_mut().unwrap().remove("bitDepth");
        }
        self
    }

    /// A few records with what is hard to find: accents, marks, Japanese, and who wrote it.
    pub fn small() -> Library {
        const UTADA: Who = ("p-utada", "宇多田ヒカル", "Utada, Hikaru");
        const HISAISHI: Who = ("p-hisaishi", "久石譲", "Hisaishi, Joe");
        const AHA: Who = ("p-aha", "a-ha", "a-ha");
        const ACDC: Who = ("p-acdc", "AC/DC", "AC/DC");
        const BJORK: Who = ("p-bjork", "Björk", "Björk");
        const GUEST: Who = ("p-guest", "Guest", "Guest");
        const CURE: Who = ("p-cure", "The Cure", "Cure, The");
        let mut all = Library::empty();
        all.album("al-love", "初恋 (First Love)", "初恋", 2018, &[UTADA]).song("s-love", "ラブソング (Love Song)", "ラブソング", &[UTADA], &[HISAISHI]).song("s-first", "First Love", "first love", &[UTADA], &[]);
        all.album("al-high", "High & Dry!", "high & dry!", 1985, &[AHA]).song("s-stop", "Don't Stop", "don't stop", &[AHA], &[]).song("s-take", "Take On Me", "take on me", &[AHA], &[]);
        all.album("al-live", "Live (1992)", "live", 1992, &[ACDC]).song("s-tnt", "T.N.T.", "t.n.t.", &[ACDC], &[]);
        all.album("al-cafe", "Café Straße", "cafe strasse", 2001, &[BJORK]).song("s-ore", "Ágætis Øre", "agaetis ore", &[BJORK, GUEST], &[]).song("s-marks", "!!!", "!!!", &[BJORK], &[]);
        all.album("al-dis", "Disintegration", "disintegration", 1989, &[CURE]).song("s-lovesong", "Lovesong", "lovesong", &[CURE], &[]).song("s-lullaby", "Lullaby", "lullaby", &[CURE], &[]);
        all.songs.iter_mut().filter(|song| song["id"] == "s-take").for_each(|song| song["playCount"] = 40.into());
        all
    }

    fn order_of(&self, id: &str) -> String {
        self.people[id].0.to_lowercase().trim_start_matches("the ").to_string()
    }

    fn albums_of(&self, artist: &str) -> Vec<&Json> {
        self.albums.iter().filter(|album| album["artists"].as_array().unwrap().iter().any(|one| one["id"] == artist)).collect()
    }

    fn artist(&self, id: &str) -> Json {
        json!({"id": id, "name": self.people[id].0, "albumCount": self.albums_of(id).len(), "coverArt": format!("ar-{id}_0")})
    }

    pub fn answer(&self, call: &Call) -> Reply {
        let number = |key: &str| call.param(key).and_then(|number| number.parse::<usize>().ok()).unwrap_or(0);
        let some = |all: &[Json], from: usize, count: usize| all.iter().skip(from).take(count).cloned().collect::<Vec<_>>();
        let id = call.param("id").unwrap_or_default();
        if self.down {
            return Reply::page(502, "text/plain", b"down");
        }
        match call.path.as_str() {
            "/rest/ping" => Reply::ok(""),
            "/auth/login" => Reply::json(r#"{"token": "a-token"}"#),
            "/api/album" => {
                let mut reply = Reply::json(&json!([{"id": "al", "importedAt": self.sign}]).to_string());
                reply.more.push(("X-Total-Count", self.albums.len().to_string()));
                packed(call, reply)
            }
            "/api/artist" => {
                let mut all: Vec<&String> = self.people.keys().collect();
                all.sort_by_key(|id| self.order_of(id));
                let rows: Vec<Json> = all.iter().map(|id| json!({"id": id, "name": self.people[*id].0, "sortArtistName": self.people[*id].1, "orderArtistName": self.order_of(id), "missing": false})).collect();
                packed(call, Reply::json(&Json::from(some(&rows, number("_start"), number("_end") - number("_start"))).to_string()))
            }
            "/api/song" => {
                let mut all = self.songs.clone();
                all.sort_by_key(|song| song["sortName"].as_str().unwrap().to_string());
                all.iter_mut().for_each(|song| (song["trackNumber"], song["sampleRate"]) = (song["track"].clone(), song["samplingRate"].clone()));
                let mut reply = Reply::json(&Json::from(some(&all, number("_start"), number("_end") - number("_start"))).to_string());
                reply.more.push(("X-Total-Count", all.len().to_string()));
                packed(call, reply)
            }
            "/rest/getArtists" => {
                let mut letters: BTreeMap<char, Vec<Json>> = BTreeMap::new();
                for id in self.people.keys().filter(|id| !self.albums_of(id).is_empty()) {
                    let first = self.order_of(id).chars().next().unwrap();
                    letters.entry(if first.is_ascii_alphabetic() { first.to_ascii_uppercase() } else { '#' }).or_default().push(self.artist(id));
                }
                let index: Vec<Json> = letters.iter().map(|(letter, all)| json!({"name": letter.to_string(), "artist": all})).collect();
                packed(call, Reply::ok(&format!(r#""artists":{}"#, json!({"index": index}))))
            }
            "/rest/getAlbumList2" => {
                let mut all = self.albums.clone();
                if call.param("type") == Some("alphabeticalByName") {
                    all.sort_by_key(|album| album["sortName"].as_str().unwrap().to_string());
                }
                packed(call, Reply::ok(&format!(r#""albumList2":{}"#, json!({"album": some(&all, number("offset"), number("size"))}))))
            }
            "/rest/search3" if call.param("query") == Some("\"\"") => {
                let all = &self.songs[..self.only.unwrap_or(self.songs.len())];
                let mut reply = packed(call, Reply::ok(&format!(r#""searchResult3":{}"#, json!({"song": some(all, number("songOffset"), number("songCount"))}))));
                if self.cut {
                    reply.body.truncate(reply.body.len() / 2);
                }
                reply
            }
            // Only as far as a test needs it: the songs with these letters in their names.
            "/rest/search3" => {
                let words = call.param("query").unwrap_or_default().to_lowercase();
                Reply::ok(&format!(r#""searchResult3":{}"#, json!({"song": self.songs.iter().filter(|song| song["title"].as_str().unwrap().to_lowercase().contains(&words)).collect::<Vec<_>>()})))
            }
            "/rest/getStarred2" => {
                let loved = |all: &[Json]| all.iter().filter(|one| one["starred"].is_string()).cloned().collect::<Vec<_>>();
                Reply::ok(&format!(r#""starred2":{}"#, json!({"song": loved(&self.songs), "album": loved(&self.albums)})))
            }
            "/rest/getAlbum" => match self.albums.iter().find(|album| album["id"] == id) {
                Some(album) => {
                    let mut album = album.clone();
                    album["song"] = self.songs.iter().filter(|song| song["albumId"] == id).cloned().collect();
                    Reply::ok(&format!(r#""album":{album}"#))
                }
                None => Reply::refused(70, "not found"),
            },
            "/rest/getArtist" if self.people.contains_key(id) => {
                let mut artist = self.artist(id);
                let mut albums = self.albums_of(id);
                albums.sort_by_key(|album| album["year"].as_u64());
                artist["album"] = albums.into_iter().cloned().collect();
                Reply::ok(&format!(r#""artist":{artist}"#))
            }
            "/rest/getSong" => self.songs.iter().find(|song| song["id"] == id).map_or_else(|| Reply::refused(70, "not found"), |song| Reply::ok(&format!(r#""song":{song}"#))),
            "/rest/getLyricsBySongId" => Reply::ok(&format!(r#""lyricsList":{}"#, self.lyrics.get(id).cloned().unwrap_or_else(|| json!({})))),
            "/rest/stream" => Reply::file(call, "audio/flac", &fixture_bytes("tone-16-44.flac")),
            _ => Reply::refused(70, "not found"),
        }
    }

    /// It answers from what is in the lock, so a test can change its library while it runs.
    pub fn starts(self) -> (FakeNavidrome, Arc<Mutex<Library>>) {
        let library = Arc::new(Mutex::new(self));
        let asked = library.clone();
        (FakeNavidrome::start_with_open_lines(move |call| asked.lock().unwrap().answer(call)), library)
    }
}

/// Packed, when it was asked for that way.
fn packed(call: &Call, mut reply: Reply) -> Reply {
    if call.header("accept-encoding") == Some("gzip") {
        let mut pack = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        pack.write_all(&reply.body).unwrap();
        reply.body = pack.finish().unwrap();
        reply.more.push(("Content-Encoding", "gzip".to_string()));
    }
    reply
}
