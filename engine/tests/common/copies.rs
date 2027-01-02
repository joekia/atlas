//! A pretend NAS to download the whole library from: Navidrome with a library in it, and Atlas with the copies of its songs, as
//! docs of both say. A test changes it while it runs.
#![allow(dead_code)]

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{Value as Json, json};

use crate::common::*;
use crate::library::Library;

/// A song in Atlas's list.
#[derive(Clone)]
pub struct Copy {
    pub id: String,
    /// The two words of its marks. The second of the Opus copy is made of the first: it has no tags.
    pub sound: String,
    pub tags: String,
    pub whole: Vec<u8>,
    pub opus: Vec<u8>,
    pub is_made: bool,
    /// Why its copy can't be made.
    pub lost: Option<&'static str>,
    /// What is answered when it is asked for, when that is not the song.
    pub status: Option<u16>,
    /// It breaks off at this byte.
    pub cut: Option<usize>,
}

impl Copy {
    pub fn whole_mark(&self) -> String {
        format!("{}.{}", self.sound, self.tags)
    }

    pub fn opus_mark(&self) -> String {
        format!("{}.0{}", self.sound, self.sound)
    }

    /// Another sound: both files are others.
    pub fn sounds(&mut self, sound: &str, seed: u32) {
        self.sound = sound.to_string();
        self.whole = [&b"fLaC"[..], &noise(self.whole.len() - 4, seed)].concat();
        self.opus = [&b"OggS"[..], &noise(self.opus.len() - 4, seed + 1)].concat();
    }
}

pub struct Nas {
    pub library: Library,
    pub copies: Vec<Copy>,
    /// Navidrome takes the sign-in no more.
    pub refuses: bool,
    /// What Atlas answers everything with while it is not up.
    pub atlas: Option<u16>,
    pub why: &'static str,
    /// The albums that have a cover that moves.
    pub moves: Vec<&'static str>,
}

/// A video of so many bytes: the three boxes that every one has.
pub fn video(of: usize) -> Vec<u8> {
    let a_box = |name: &[u8], of: usize| [&(of as u32).to_be_bytes()[..], name, &noise(of - 8, 7)].concat();
    [a_box(b"ftyp", 24), a_box(b"moov", 40), a_box(b"mdat", of - 64)].concat()
}

impl Nas {
    /// `Library::small`, album after album. The song "s-take" is long enough to come in parts.
    pub fn small() -> Nas {
        let mut library = Library::small();
        library.lyrics.insert("s-stop".into(), json!({"structuredLyrics": [{"lang": "en", "synced": true, "line": [{"start": 9000, "value": "The rain won't stop"}]}]}));
        let copies = library.songs.iter().enumerate().map(|(at, song)| {
            let (id, at) = (song["id"].as_str().unwrap().to_string(), at as u32);
            let long = if id == "s-take" { 2_000_000 } else { 0 };
            let mut copy = Copy { id, sound: String::new(), tags: format!("7a9{at}"), whole: vec![0; 9000 + long + at as usize], opus: vec![0; 3000 + long / 2 + at as usize], is_made: true, lost: None, status: None, cut: None };
            copy.sounds(&format!("50d{at}"), at * 2);
            copy
        });
        Nas { copies: copies.collect(), library, refuses: false, atlas: None, why: "", moves: vec!["al-high"] }
    }

    pub fn song(&mut self, id: &str) -> &mut Copy {
        self.copies.iter_mut().find(|song| song.id == id).unwrap()
    }

    pub fn bytes(&self, is_opus: bool) -> u64 {
        self.copies.iter().map(|song| if is_opus { song.opus.len() } else { song.whole.len() } as u64).sum()
    }

    fn turn(&self) -> String {
        let all: Vec<String> = self.copies.iter().map(|song| format!("{} {} {} {:?}", song.id, song.whole_mark(), song.is_made, song.lost)).collect();
        let mut turn = DefaultHasher::new();
        all.hash(&mut turn);
        format!("t{:x}", turn.finish())
    }

    fn list(&self, call: &Call) -> Json {
        let turn = self.turn();
        if call.param("turn") == Some(turn.as_str()) {
            return json!({"turn": turn, "same": true});
        }
        let ready = self.copies.iter().filter(|song| song.is_made).count();
        let mut told = json!({"turn": turn, "songs": self.copies.len(), "ready": ready, "making": false, "why": self.why, "whole": self.bytes(false), "opus": self.bytes(true),
            "exact": self.copies.iter().all(|song| song.is_made || song.lost.is_some()), "made": 0});
        if call.param("list") != Some("no") {
            told["list"] = self.copies.iter().map(|song| json!([song.id, song.whole.len(), song.whole_mark(), if song.lost.is_some() { 0 } else { song.opus.len() }, song.is_made.then(|| song.opus_mark())])).collect();
            told["lost"] = self.copies.iter().filter_map(|song| Some(json!([song.id, song.lost?]))).collect();
        }
        told
    }

    fn copy(&self, call: &Call, name: &str) -> Reply {
        let (id, is_opus) = name.strip_suffix(".opus").map_or((name, false), |id| (id, true));
        let says = |status: u16| Reply::page(status, "application/json", br#"{"error": "Not now."}"#);
        let Some(song) = self.copies.iter().find(|song| song.id == id) else { return says(404) };
        if let Some(status) = song.status.or((is_opus && song.lost.is_some()).then_some(410)).or((is_opus && !song.is_made).then_some(409)) {
            return says(status);
        }
        let (kind, bytes, mark) = if is_opus { ("audio/ogg", &song.opus, song.opus_mark()) } else { ("audio/flac", &song.whole, song.whole_mark()) };
        let mut reply = Reply::file(call, kind, bytes);
        reply.more.push(("ETag", format!("\"{mark}\"")));
        let from = call.range().map_or(0, |(from, _)| from as usize);
        if let Some(cut) = song.cut.filter(|cut| from + reply.body.len() > *cut) {
            reply.announced_length = Some(reply.body.len());
            reply.body.truncate(cut.saturating_sub(from));
        }
        reply
    }

    fn answer(&self, call: &Call) -> Reply {
        let id = call.param("id").unwrap_or_default();
        if self.library.down {
            return Reply::page(502, "text/plain", b"down");
        }
        if self.refuses && call.path.starts_with("/rest/") {
            return Reply::refused(40, "Wrong username or password");
        }
        if let Some(path) = call.path.strip_prefix("/atlas") {
            if let Some(status) = self.atlas {
                return Reply::page(status, "application/json", br#"{"error": "Atlas has just started."}"#);
            }
            return match path.strip_prefix("/api/copies/") {
                Some(name) => self.copy(call, name),
                None if path == "/api/copies" => Reply::json(&self.list(call).to_string()),
                None if path == "/api/lib" => {
                    let row = |album: &Json| json!([format!("a{}", album["id"].as_str().unwrap()).replace('-', ""), "", "", "ar", 2016, 3, 2, "", "", "", [], "", "album", album["id"], 0, "", "", u8::from(self.moves.iter().any(|id| album["id"] == *id))]);
                    Reply::json(&json!({"v": 2, "albums": self.library.albums.iter().map(row).collect::<Vec<_>>(), "tracks": []}).to_string())
                }
                None if path.starts_with("/live/") => {
                    let mut reply = Reply::file(call, "video/mp4", &video(5000));
                    reply.more.push(("ETag", "\"1-1\"".to_string()));
                    reply
                }
                None => Reply::page(404, "application/json", b"{}"),
            };
        }
        let list = json!({"id": "pl-1", "name": "Rain", "songCount": 1, "duration": 200, "owner": "joey", "public": false, "changed": "2026-12-30T10:00:00Z", "created": "2026-12-30T10:00:00Z", "coverArt": "pl-pl-1_0"});
        match call.path.as_str() {
            "/rest/getPlaylists" => Reply::ok(&format!(r#""playlists":{}"#, json!({"playlist": [list]}))),
            "/api/playlist/pl-1/tracks" => {
                let rows = self.library.songs.iter().filter(|song| song["id"] == "s-stop").cloned().map(|mut song| {
                    (song["id"], song["mediaFileId"]) = ("1".into(), song["id"].clone());
                    song
                });
                Reply::json(&rows.collect::<Json>().to_string())
            }
            "/rest/getStarred2" => Reply::ok(r#""starred2":{}"#),
            "/rest/getCoverArt" => Reply::page(200, "image/jpeg", format!("a picture of {id}, {}", call.param("size").unwrap_or("whole")).as_bytes()),
            _ => self.library.answer(call),
        }
    }

    pub fn starts(self) -> (FakeNavidrome, Arc<Mutex<Nas>>) {
        let nas = Arc::new(Mutex::new(self));
        let asked = nas.clone();
        (FakeNavidrome::start(move |call| held(&asked).answer(call)), nas)
    }
}

pub fn held(nas: &Mutex<Nas>) -> MutexGuard<'_, Nas> {
    nas.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the songs themselves were asked for by, in their order.
pub fn fetched(navidrome: &FakeNavidrome) -> Vec<String> {
    navidrome.calls().iter().filter_map(|call| Some(call.path.strip_prefix("/atlas/api/copies/")?.to_string())).collect()
}
