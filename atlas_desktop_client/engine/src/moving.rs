//! Covers that move. Atlas keeps Apple Music's moving covers with the albums, and makes a small copy of each, 2 MB
//! at the most (`live_small` in its server). This says which album has one, fetches the copy once, and keeps it.
//!
//! They come from Atlas and never from Navidrome, which hands a moving cover over whole, up to 79 MB of it
//! (`still`). A page is given `media://localhost/moving/<file>`, and only once all of the file is here.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::atlas::{self, Got};
use crate::media::{Answer, Desk};
use crate::shelf::{self, held};
use crate::still::{self, Seen};
use crate::subsonic::Server;

/// The most a small copy may weigh. Atlas aims for 2 MB, and keeps its smallest try whatever that weighs.
const MOST: u64 = 8 * 1024 * 1024;
/// How long the list of who has one is believed: it changes when an album is added.
const LIST_GOOD: Duration = Duration::from_secs(3600);
/// Where the list is kept.
const LIST: &str = "albums.json";
/// The places in a row of Atlas's list of albums (docs/PROJECT.md): its own key, Navidrome's id, and whether the
/// cover moves.
const KEY: usize = 0;
const NAVIDROME: usize = 13;
const MOVES: usize = 17;

/// Atlas's key of each album whose cover moves, by Navidrome's id.
type Albums = BTreeMap<String, String>;

#[derive(Default)]
pub struct Moving {
    dir: OnceLock<PathBuf>,
    /// The list, whose it is (the server's address), and when it came.
    list: Mutex<Option<(String, Instant, Arc<Albums>)>>,
    /// The albums whose copy was compared with Atlas's since the app was opened.
    current: Mutex<BTreeSet<String>>,
    /// One is fetched at a time.
    turn: Mutex<()>,
}

impl Moving {
    /// Keeps what is fetched in this folder. Without one, no cover moves.
    pub fn open(&self, dir: PathBuf) {
        let _ = fs::create_dir_all(&dir);
        let _ = self.dir.set(dir);
    }

    /// The file with the moving cover of the album with this id of Navidrome's, all of it here, or none when its
    /// cover stands still. A failure is a sentence for the record: the still cover is there.
    pub fn of(&self, server: &Server, desk: &Desk, album: &str) -> Result<Option<String>, String> {
        let dir = self.dir.get().ok_or("There is no folder to keep moving covers in.")?;
        let Some(key) = self.list(server)?.get(album).cloned() else { return Ok(None) };
        let _mine = held(&self.turn);
        let kept = self.kept().into_iter().find(|name| key_of(name) == Some(&key));
        if kept.is_some() && (!server.line().up || held(&self.current).contains(&key)) {
            return Ok(kept);
        }
        let have = kept.as_deref().and_then(tag_of);
        let got = {
            // A song goes first.
            let _pass = desk.gate().enter();
            atlas::file(server, &format!("/live/{key}.webp?s=1"), have, MOST)
        };
        let name = match got {
            Ok(Got::Same) => kept,
            Ok(Got::New(bytes, tag)) => {
                let name = format!("{key}.{tag}.webp");
                if !is_a_file(&name) || !matches!(still::look(&bytes, true), Seen::First(_)) {
                    return Err("Atlas sent something else than a moving cover.".to_string());
                }
                shelf::put(&dir.join(&name), &bytes).map_err(|why| format!("The moving cover could not be kept: {why}."))?;
                if let Some(old) = kept.filter(|old| *old != name) {
                    let _ = fs::remove_file(dir.join(old));
                }
                Some(name)
            }
            // Atlas has not made the copy yet. It is asked again the next time.
            Ok(Got::Nothing) => return Ok(None),
            // What is kept will do.
            Err(why) => return kept.map(Some).ok_or(why),
        };
        held(&self.current).insert(key);
        Ok(name)
    }

    /// Answers a page: `/moving/<file>`, from what is kept.
    pub fn answer(&self, path: &str) -> Answer {
        let name = path.strip_prefix("/moving/").filter(|name| is_a_file(name));
        let (status, kind, body) = match name.zip(self.dir.get()).and_then(|(name, dir)| fs::read(dir.join(name)).ok()) {
            Some(bytes) => (200, "image/webp", bytes),
            None => (404, "text/plain; charset=utf-8", b"There is no such moving cover.".to_vec()),
        };
        // Another picture has another name.
        let keep = if status == 200 { "private, max-age=86400" } else { "no-store" };
        Answer { status, headers: vec![("Content-Type", kind.to_string()), ("Content-Length", body.len().to_string()), ("Cache-Control", keep.to_string())], body }
    }

    fn kept(&self) -> Vec<String> {
        let files = self.dir.get().and_then(|dir| fs::read_dir(dir).ok());
        files.into_iter().flatten().flatten().filter_map(|file| file.file_name().into_string().ok()).filter(|name| is_a_file(name)).collect()
    }

    /// Who has one: from Atlas, or as it was kept when Atlas can't be asked.
    fn list(&self, server: &Server) -> Result<Arc<Albums>, String> {
        let mut known = held(&self.list);
        if let Some((address, came, list)) = &*known
            && address == server.address()
            && came.elapsed() < LIST_GOOD
        {
            return Ok(list.clone());
        }
        let file = self.dir.get().map(|dir| dir.join(LIST)).unwrap_or_default();
        let asked = if server.line().up { atlas::get_with_timeout(server, "/api/lib", shelf::WAIT) } else { Err("Navidrome can't be reached.".to_string()) };
        let list = match asked.and_then(|library| who(&library).ok_or_else(|| "Atlas answered, but not with its albums.".to_string())) {
            Ok(list) => {
                let _ = shelf::put(&file, json!({"from": server.address(), "albums": list}).to_string().as_bytes());
                // An empty list says nothing: Atlas may only just have started.
                for name in self.kept().iter().filter(|_| !list.is_empty()) {
                    if !list.values().any(|key| key_of(name) == Some(key)) {
                        let _ = fs::remove_file(file.with_file_name(name));
                    }
                }
                list
            }
            Err(why) => {
                let kept: Option<Value> = fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
                let kept = kept.filter(|kept| kept["from"] == server.address()).ok_or(why)?;
                serde_json::from_value(kept["albums"].clone()).map_err(|_| "The list of moving covers that was kept can't be read.".to_string())?
            }
        };
        let list = Arc::new(list);
        *known = Some((server.address().to_string(), Instant::now(), list.clone()));
        Ok(list)
    }
}

/// True for a path that is answered here.
pub fn is_moving(path: &str) -> bool {
    path.starts_with("/moving/")
}

fn who(library: &Value) -> Option<Albums> {
    let text = |row: &Value, at: usize| row[at].as_str().filter(|text| !text.is_empty()).map(str::to_string);
    let moves = library["albums"].as_array()?.iter().filter(|row| row[MOVES] == 1);
    Some(moves.filter_map(|row| Some((text(row, NAVIDROME)?, text(row, KEY).filter(|key| is_plain(key))?))).collect())
}

/// A file is called by Atlas's key of the album and Atlas's mark of the picture: "a437.67a1f0c2-1fe0a4.webp".
/// Nothing else is ever written, read or deleted.
fn is_a_file(name: &str) -> bool {
    key_of(name).is_some() && tag_of(name).is_some()
}

fn key_of(name: &str) -> Option<&str> {
    name.split('.').next().filter(|key| is_plain(key))
}

fn tag_of(name: &str) -> Option<&str> {
    let mut parts = name.split('.').skip(1);
    let tag = parts.next().filter(|tag| is_plain(tag))?;
    (parts.next() == Some("webp") && parts.next().is_none()).then_some(tag)
}

fn is_plain(part: &str) -> bool {
    (1..=64).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
