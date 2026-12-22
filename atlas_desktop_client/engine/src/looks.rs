//! What an artist's page is dressed in: a video or a wide photo behind the name, and the artist's own logo.
//!
//! Atlas finds them and keeps them (`server/atlas_looks.py` in its repo), and says whose each is by
//! Navidrome's ids of the artist's albums. This fetches the ones a page shows and keeps them in the app's
//! cache folder, so each is fetched once, a video loops without the line, and all of it is there offline.
//!
//! A page is given `media://localhost/look/<file>`. A video is answered only once all of it is here
//! (`Looks::bring`): a player that waits for a part gives up, and the page shows the photo until then. Files
//! are fetched a part at a time, each part taking its turn at the desk's gate, so a song goes first.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::atlas;
use crate::browse::Json;
use crate::media::{Answer, Desk, PART};
use crate::subsonic::Server;

/// How long Atlas's list is believed before it is asked for again.
const LIST_GOOD: Duration = Duration::from_secs(600);
/// How long Atlas may take over the list: the page is on show already, in the colours of the covers.
const LIST_WAIT: Duration = Duration::from_secs(8);
/// The most one file may weigh: 120 MB, which is also Atlas's limit.
const MOST: u64 = 120 * 1024 * 1024;
/// How much of a file is asked for at a time: 512 KB.
const STEP: u64 = 512 * 1024;
const LIST: &str = "looks.json";

#[derive(Default)]
pub struct Looks {
    dir: OnceLock<PathBuf>,
    /// Atlas's list, whose it is (the server's address), and when it came.
    list: Mutex<Option<(String, Instant, Arc<Value>)>>,
    /// The files on their way: whoever else wants one waits for it.
    coming: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Looks {
    /// Keeps what is fetched in this folder. Without one, artists have no looks.
    pub fn open(&self, dir: PathBuf) {
        let _ = fs::create_dir_all(&dir);
        // What was on its way when the app closed.
        for file in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if file.path().extension().is_some_and(|end| end == "part") {
                let _ = fs::remove_file(file.path());
            }
        }
        let _ = self.dir.set(dir);
    }

    /// The look of the artist with this name and these albums (Navidrome's ids): `{video, still, logo}`, each
    /// `{f, w, h, ..}` when there is one, or null. A failure is a sentence for the record: the page is fine
    /// without.
    pub fn of(&self, server: &Server, name: &str, albums: &[String]) -> Result<Json, String> {
        let list = self.list(server)?;
        let mine = |look: &&Value| look["albums"].as_array().map_or(0, |ids| ids.iter().filter(|id| id.as_str().is_some_and(|id| albums.iter().any(|one| one == id))).count());
        let looks = list["artists"].as_array().into_iter().flatten();
        // The name has to be the same too: a guest's page lists other artists' albums. Failing that, an
        // artist whose albums are all here, and more than one, is the same one under another spelling.
        let same = |look: &&Value| look["name"].as_str().is_some_and(|other| letters(other) == letters(name));
        let found = looks.map(|look| (look, mine(&look))).filter(|(look, count)| *count > 0 && (same(look) || (*count > 1 && *count == albums.len()))).max_by_key(|(look, count)| (same(look), *count));
        Ok(found.map_or(Value::Null, |(look, _)| {
            let part = |which: &str| Some(&look[which]).filter(|part| part["f"].as_str().is_some_and(is_a_file)).cloned().unwrap_or(Value::Null);
            json!({"video": part("video"), "still": part("still"), "logo": part("logo")})
        }))
    }

    fn list(&self, server: &Server) -> Result<Arc<Value>, String> {
        let dir = self.dir.get().ok_or("There is no folder to keep artists' pictures in.")?;
        if let Some((address, came, list)) = &*held(&self.list)
            && address == server.address()
            && came.elapsed() < LIST_GOOD
        {
            return Ok(list.clone());
        }
        let kept = || -> Option<Value> {
            let kept: Value = serde_json::from_slice(&fs::read(dir.join(LIST)).ok()?).ok()?;
            (kept["from"] == server.address()).then(|| kept["list"].clone())
        };
        let asked = if server.line().up { atlas::get_with_timeout(server, "/api/looks", LIST_WAIT) } else { Err("Navidrome can't be reached.".to_string()) };
        let list = match asked {
            Ok(list) if list["artists"].is_array() => {
                let _ = put(&dir.join(LIST), json!({"from": server.address(), "list": list}).to_string().as_bytes());
                self.tidy(&list);
                list
            }
            Ok(_) => return Err("Atlas answered, but with no looks.".to_string()),
            Err(why) => kept().ok_or(why)?,
        };
        let list = Arc::new(list);
        *held(&self.list) = Some((server.address().to_string(), Instant::now(), list.clone()));
        Ok(list)
    }

    /// Deletes the files Atlas has replaced. An empty list says nothing: Atlas may only just have started.
    fn tidy(&self, list: &Value) {
        let looks = list["artists"].as_array().map(Vec::as_slice).unwrap_or_default();
        let Some(dir) = self.dir.get().filter(|_| !looks.is_empty()) else { return };
        let used = |name: &str| looks.iter().any(|look| ["video", "still", "logo"].iter().any(|which| look[which]["f"] == name));
        for file in fs::read_dir(dir).into_iter().flatten().flatten() {
            if file.file_name().to_str().is_some_and(|name| is_a_file(name) && !used(name)) {
                let _ = fs::remove_file(file.path());
            }
        }
    }

    /// Sees to it that all of a file is here, and comes back once it is.
    pub fn bring(&self, server: &Server, desk: &Desk, name: &str) -> Result<(), String> {
        let dir = self.dir.get().ok_or("There is no folder to keep artists' pictures in.")?;
        if !is_a_file(name) {
            return Err("That is not the name of an artist's picture.".to_string());
        }
        let path = dir.join(name);
        if path.is_file() {
            return Ok(());
        }
        let turn = held(&self.coming).entry(name.to_string()).or_default().clone();
        let _mine = held(&turn);
        // Someone else may have brought it while this one waited.
        let came = if path.is_file() { Ok(()) } else { fetch(server, desk, name, &path) };
        held(&self.coming).remove(name);
        came
    }

    /// Answers a page or its player: `/look/<file>`. A picture that is not here is fetched first. Any part of a
    /// file is answered, 1 MB of it at most.
    pub fn answer(&self, server: &Server, desk: &Desk, path: &str, range: Option<&str>) -> Answer {
        let name = path.strip_prefix("/look/").unwrap_or_default();
        let Some(dir) = self.dir.get().filter(|_| is_a_file(name)) else { return refused(404, "There is nothing at that address.") };
        if name.ends_with(".webp")
            && let Err(why) = self.bring(server, desk, name)
        {
            return refused(502, &why);
        }
        piece(&dir.join(name), range).unwrap_or_else(|_| refused(404, "That file is not here yet."))
    }
}

/// True for a path that is answered here.
pub fn is_look(path: &str) -> bool {
    path.starts_with("/look/")
}

/// Atlas names a file by twenty hex digits. Nothing else is ever asked for, written or read.
fn is_a_file(name: &str) -> bool {
    name.split_once('.').is_some_and(|(stem, end)| stem.len() == 20 && stem.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) && matches!(end, "mp4" | "webp"))
}

/// A name with only its letters and digits, small: "alt‐J" and "alt-J" are one artist.
fn letters(name: &str) -> String {
    let some: String = name.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    if some.is_empty() { name.to_string() } else { some }
}

fn put(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let part = path.with_extension("part");
    fs::write(&part, bytes)?;
    fs::rename(&part, path)
}

fn fetch(server: &Server, desk: &Desk, name: &str, path: &std::path::Path) -> Result<(), String> {
    let part = path.with_extension("part");
    let written = (|| {
        let on_disk = |why: std::io::Error| format!("The picture could not be kept: {why}.");
        let mut file = fs::File::create(&part).map_err(on_disk)?;
        let (mut here, mut total) = (0, None);
        while total.is_none_or(|total| here < total) {
            let (bytes, of) = {
                let _turn = desk.gate().enter();
                atlas::part(server, &format!("/looks/{name}"), here, here + STEP - 1)?
            };
            if of > MOST || bytes.is_empty() || total.is_some_and(|total| total != of) {
                return Err("Atlas sent something else than the picture.".to_string());
            }
            file.write_all(&bytes).map_err(on_disk)?;
            here += bytes.len() as u64;
            total = Some(of);
        }
        if total != Some(here) {
            return Err("The picture came with too much in it.".to_string());
        }
        file.sync_all().map_err(on_disk)?;
        fs::rename(&part, path).map_err(on_disk)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&part);
    }
    written
}

/// The part of a file a Range header asks for, or all of it when it asks for none.
fn piece(path: &std::path::Path, range: Option<&str>) -> std::io::Result<Answer> {
    let mut file = fs::File::open(path)?;
    let total = file.metadata()?.len();
    let kind = if path.extension().is_some_and(|end| end == "mp4") { "video/mp4" } else { "image/webp" };
    let asked = range.and_then(|range| range.trim().strip_prefix("bytes=")?.split_once('-'));
    let (from, to) = match asked.map(|(from, to)| (from.parse::<u64>().ok(), to.parse::<u64>().ok())) {
        Some((Some(from), to)) => (from, to.unwrap_or(u64::MAX).min(total.saturating_sub(1)).min(from.saturating_add(PART - 1))),
        Some((None, Some(last))) => (total.saturating_sub(last.min(PART)), total.saturating_sub(1)),
        _ => (0, total.saturating_sub(1)),
    };
    if from >= total || to < from {
        let mut refusal = refused(416, "The file has no such part.");
        refusal.headers.push(("Content-Range", format!("bytes */{total}")));
        return Ok(refusal);
    }
    file.seek(SeekFrom::Start(from))?;
    let mut body = Vec::with_capacity((to - from + 1) as usize);
    file.take(to - from + 1).read_to_end(&mut body)?;
    let mut headers = vec![
        ("Content-Type", kind.to_string()),
        ("Content-Length", body.len().to_string()),
        ("Accept-Ranges", "bytes".to_string()),
        // A file never changes under its name.
        ("Cache-Control", "private, max-age=86400".to_string()),
    ];
    if asked.is_some() {
        headers.push(("Content-Range", format!("bytes {from}-{}/{total}", from + body.len() as u64 - 1)));
    }
    Ok(Answer { status: if asked.is_some() { 206 } else { 200 }, headers, body })
}

fn refused(status: u16, why: &str) -> Answer {
    Answer { status, headers: vec![("Content-Type", "text/plain; charset=utf-8".to_string())], body: why.as_bytes().to_vec() }
}
