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
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::atlas;
use crate::browse::Json;
use crate::media::{Answer, Desk, PART};
use crate::shelf::{self, Shelf, held};
use crate::subsonic::Server;

/// The most one file may weigh: 120 MB, which is also Atlas's limit.
const MOST: u64 = 120 * 1024 * 1024;
/// How much of a file is asked for at a time: 512 KB.
const STEP: u64 = 512 * 1024;

pub struct Looks {
    shelf: Shelf,
    /// The files on their way: whoever else wants one waits for it.
    coming: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl Default for Looks {
    fn default() -> Looks {
        Looks { shelf: Shelf::new("/api/looks", "looks.json", &["mp4", "webp"]), coming: Mutex::default() }
    }
}

impl Looks {
    /// Keeps what is fetched in this folder. Without one, artists have no looks.
    pub fn open(&self, dir: PathBuf) {
        self.shelf.open(dir);
    }

    /// The look of the artist with this name and these albums (Navidrome's ids): `{video, still, logo}`, each
    /// `{f, w, h, ..}` when there is one, or null. A failure is a sentence for the record: the page is fine
    /// without.
    pub fn of(&self, server: &Server, name: &str, albums: &[String]) -> Result<Json, String> {
        let list = self.shelf.list(server, named)?;
        Ok(shelf::whose(&list, name, albums).map_or(Value::Null, |look| {
            let part = |which: &str| Some(&look[which]).filter(|part| part["f"].as_str().is_some_and(|name| self.shelf.is_a_file(name))).cloned().unwrap_or(Value::Null);
            json!({"video": part("video"), "still": part("still"), "logo": part("logo")})
        }))
    }

    /// Sees to it that all of a file is here, and comes back once it is.
    pub fn bring(&self, server: &Server, desk: &Desk, name: &str) -> Result<(), String> {
        let dir = self.shelf.dir()?;
        if !self.shelf.is_a_file(name) {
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
        let Some(dir) = self.shelf.dir().ok().filter(|_| self.shelf.is_a_file(name)) else { return refused(404, "There is nothing at that address.") };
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

/// Whether a list has a video, a photo or a logo in the file of this name.
fn named(list: &Value, name: &str) -> bool {
    list["artists"].as_array().is_some_and(|looks| looks.iter().any(|look| ["video", "still", "logo"].iter().any(|which| look[which]["f"] == name)))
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
