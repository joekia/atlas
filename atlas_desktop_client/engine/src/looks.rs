//! What an artist's page is dressed in: a video or a wide photo behind the name, and the artist's own logo.
//!
//! Atlas finds them and keeps them (`server/atlas_looks.py` in its repo), and says whose each is by
//! Navidrome's ids of the artist's albums. This fetches the ones a page shows and keeps them in the app's
//! cache folder, so each is fetched once, a video loops without the line, and all of it is there offline.
//!
//! A page is given `media://localhost/look/<file>`. A video is answered only once all of it is here
//! (`Looks::bring`): a player that waits for a part gives up, and the page shows the photo until then. Files
//! are fetched a part at a time, each part taking its turn at the desk's gate, so a song goes first.
//!
//! A photo has a small copy for the Artists tab, made here the first time it is asked for (`photos::small`):
//! `<name>.jpg` is the small one of `<name>.webp`.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::atlas::{self, Got};
use crate::browse::Json;
use crate::media::{Answer, Desk, PART};
use crate::photos;
use crate::shelf::{self, Shelf, held};
use crate::subsonic::Server;

/// The most one file may weigh: 120 MB, which is also Atlas's limit.
const MOST: u64 = 120 * 1024 * 1024;

pub struct Looks {
    shelf: Shelf,
    /// Small copies are made one at a time: each takes some memory, and a page of photos asks for many at once.
    making: Mutex<()>,
}

impl Default for Looks {
    fn default() -> Looks {
        Looks { shelf: Shelf::new("/api/looks", "looks.json", &["mp4", "webp", "jpg"]), making: Mutex::default() }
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
        let list = self.list(server)?;
        Ok(shelf::whose(&list, name, albums).map_or(Value::Null, |look| {
            let part = |which: &str| Some(&look[which]).filter(|part| part["f"].as_str().is_some_and(|name| self.shelf.is_a_file(name))).cloned().unwrap_or(Value::Null);
            json!({"video": part("video"), "still": part("still"), "logo": part("logo")})
        }))
    }

    /// All of Atlas's list, for the photos of everyone.
    pub(crate) fn list(&self, server: &Server) -> Result<Arc<Value>, String> {
        self.shelf.list(server, named)
    }

    /// The name of the small copy of a photo, when a list names one.
    pub(crate) fn small_of(&self, photo: &Value) -> Option<String> {
        let name = photo["f"].as_str().filter(|name| self.shelf.is_a_file(name))?;
        Some(format!("{}.jpg", name.strip_suffix(".webp")?))
    }

    /// Sees to it that all of a file is here, and comes back once it is.
    pub fn bring(&self, server: &Server, desk: &Desk, name: &str) -> Result<(), String> {
        if !self.shelf.is_a_file(name) {
            return Err("That is not the name of an artist's picture.".to_string());
        }
        self.shelf.once(name, |path| match name.strip_suffix(".jpg") {
            Some(stem) => self.shrink(server, desk, &format!("{stem}.webp"), path),
            None => fetch(server, desk, name, path),
        })
    }

    /// Makes the small copy of a photo, which is fetched first when it is not here.
    fn shrink(&self, server: &Server, desk: &Desk, large: &str, path: &std::path::Path) -> Result<(), String> {
        self.bring(server, desk, large)?;
        let bytes = fs::read(self.shelf.dir()?.join(large)).map_err(|why| format!("The photo could not be read: {why}."))?;
        let _mine = held(&self.making);
        shelf::put(path, &photos::small(&bytes)?).map_err(|why| format!("The small photo could not be kept: {why}."))
    }

    /// Answers a page or its player: `/look/<file>`. A picture that is not here is fetched first. Any part of a
    /// file is answered, 1 MB of it at most.
    pub fn answer(&self, server: &Server, desk: &Desk, path: &str, range: Option<&str>) -> Answer {
        let name = path.strip_prefix("/look/").unwrap_or_default();
        let Some(dir) = self.shelf.dir().ok().filter(|_| self.shelf.is_a_file(name)) else { return refused(404, "There is nothing at that address.") };
        if !name.ends_with(".mp4")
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

/// Whether a list has a video, a photo or a logo in the file of this name, or in the one it is the small copy of.
fn named(list: &Value, name: &str) -> bool {
    let large = name.strip_suffix(".jpg").map(|stem| format!("{stem}.webp"));
    let name = large.as_deref().unwrap_or(name);
    list["artists"].as_array().is_some_and(|looks| looks.iter().any(|look| ["video", "still", "photo", "logo"].iter().any(|which| look[which]["f"] == name)))
}

fn fetch(server: &Server, desk: &Desk, name: &str, path: &std::path::Path) -> Result<(), String> {
    let part = path.with_extension("part");
    match atlas::bring(server, desk, &format!("/looks/{name}"), None, &part, MOST, &|| true)? {
        Got::New(_) => fs::rename(&part, path).map_err(|why| format!("The file could not be kept: {why}.")),
        _ => Err("Atlas does not have that file.".to_string()),
    }
}

/// The first and the last byte a Range header asks for of a file this long, `PART` of them at the most. None when it has no
/// such part.
pub(crate) fn asked_for(range: &str, total: u64) -> Option<(u64, u64)> {
    let (from, to) = range.trim().strip_prefix("bytes=")?.split_once('-')?;
    let end = total.saturating_sub(1);
    let (from, to) = match (from.parse::<u64>().ok(), to.parse::<u64>().ok()) {
        (Some(from), to) => (from, to.unwrap_or(u64::MAX).min(end).min(from.saturating_add(PART - 1))),
        (None, Some(last)) => (total.saturating_sub(last.min(PART)), end),
        (None, None) => return None,
    };
    (from < total && to >= from).then_some((from, to))
}

/// The part of a file a Range header asks for, or all of it when it asks for none.
pub(crate) fn piece(path: &std::path::Path, range: Option<&str>) -> std::io::Result<Answer> {
    let mut file = fs::File::open(path)?;
    let total = file.metadata()?.len();
    let kind = match path.extension().and_then(|end| end.to_str()) {
        Some("mp4") => "video/mp4",
        Some("jpg") => "image/jpeg",
        _ => "image/webp",
    };
    let Some((from, to)) = range.map_or(Some((0, total.saturating_sub(1))), |range| asked_for(range, total)).filter(|_| total > 0) else {
        return Ok(no_such_part(total));
    };
    file.seek(SeekFrom::Start(from))?;
    let mut body = Vec::with_capacity((to - from + 1) as usize);
    file.take(to - from + 1).read_to_end(&mut body)?;
    Ok(a_part(kind, body, range.map(|_| (from, total))))
}

pub(crate) fn no_such_part(total: u64) -> Answer {
    let mut refusal = refused(416, "The file has no such part.");
    refusal.headers.push(("Content-Range", format!("bytes */{total}")));
    refusal
}

/// An answer with a file, or with a part of one: where that begins, and how long the whole file is.
pub(crate) fn a_part(kind: &str, body: Vec<u8>, part: Option<(u64, u64)>) -> Answer {
    let mut headers = vec![
        ("Content-Type", kind.to_string()),
        ("Content-Length", body.len().to_string()),
        ("Accept-Ranges", "bytes".to_string()),
        // A file never changes under its name.
        ("Cache-Control", "private, max-age=86400".to_string()),
    ];
    if let Some((from, total)) = part {
        headers.push(("Content-Range", format!("bytes {from}-{}/{total}", from + body.len() as u64 - 1)));
    }
    Answer { status: if part.is_some() { 206 } else { 200 }, headers, body }
}

pub(crate) fn refused(status: u16, why: &str) -> Answer {
    Answer { status, headers: vec![("Content-Type", "text/plain; charset=utf-8".to_string())], body: why.as_bytes().to_vec() }
}
