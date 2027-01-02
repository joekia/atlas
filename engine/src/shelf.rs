//! What Atlas has made for the pages of artists and albums, on this side: its list of what there is, kept in a
//! folder with the files the list names, so that all of it is there offline. `looks` keeps pictures and videos
//! this way, `stories` what there is to read.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::atlas;
use crate::subsonic::Server;

/// How long a list is believed before it is asked for again, when nothing else is said.
const LIST_GOOD: Duration = Duration::from_secs(600);
/// How long Atlas may take over an answer: the page is on show already.
/// How long a list from before is believed when Atlas could not be asked: soon it may be there again.
pub(crate) const SOON: Duration = Duration::from_secs(60);
pub(crate) const WAIT: Duration = Duration::from_secs(8);

pub(crate) struct Shelf {
    /// Where Atlas answers with the list: "/api/looks".
    asked: &'static str,
    /// The file the list is kept in: "looks.json".
    kept: &'static str,
    /// How the names of its files end: "webp".
    endings: &'static [&'static str],
    /// How its files are named, when it is not Atlas's usual way.
    names: Option<fn(&str) -> bool>,
    good: Duration,
    dir: OnceLock<PathBuf>,
    /// The list, whose it is (the server's address), and when it came.
    list: Mutex<Option<(String, Instant, Arc<Value>)>>,
    /// The files on their way: whoever else wants one waits for it.
    coming: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

pub(crate) use crate::source::lock as held;

impl Shelf {
    pub(crate) fn new(asked: &'static str, kept: &'static str, endings: &'static [&'static str]) -> Shelf {
        Shelf { asked, kept, endings, names: None, good: LIST_GOOD, dir: OnceLock::new(), list: Mutex::new(None), coming: Mutex::default() }
    }

    /// Believes its list for this long. One with nothing on it is asked for again as soon as ever.
    pub(crate) fn good_for(mut self, good: Duration) -> Shelf {
        self.good = good;
        self
    }

    /// Takes files with these names, and no others.
    pub(crate) fn with_names(mut self, names: fn(&str) -> bool) -> Shelf {
        self.names = Some(names);
        self
    }

    /// Keeps the list and its files in this folder.
    pub(crate) fn open(&self, dir: PathBuf) {
        let _ = fs::create_dir_all(&dir);
        // What was on its way when the app closed.
        for file in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if file.path().extension().is_some_and(|end| end == "part") {
                let _ = fs::remove_file(file.path());
            }
        }
        let _ = self.dir.set(dir);
    }

    pub(crate) fn dir(&self) -> Result<&Path, String> {
        self.dir.get().map(PathBuf::as_path).ok_or_else(|| "There is no folder to keep what Atlas has for this page in.".to_string())
    }

    /// Atlas names a file by twenty hex digits and one of a few endings. Nothing else is ever asked for, written,
    /// read or deleted.
    pub(crate) fn is_a_file(&self, name: &str) -> bool {
        if let Some(names) = self.names {
            return names(name);
        }
        name.split_once('.').is_some_and(|(stem, end)| stem.len() == 20 && stem.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) && self.endings.contains(&end))
    }

    /// Sees to it that a file is here, and comes back once it is. `bring` puts it at the place it is given. Of all who
    /// want the same one at once, one brings it.
    pub(crate) fn once(&self, name: &str, bring: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
        let path = self.dir()?.join(name);
        if path.is_file() {
            return Ok(());
        }
        let turn = held(&self.coming).entry(name.to_string()).or_default().clone();
        let _mine = held(&turn);
        // Someone else may have brought it while this one waited.
        let came = if path.is_file() { Ok(()) } else { bring(&path) };
        held(&self.coming).remove(name);
        came
    }

    /// Atlas's list, or the one kept from before when Atlas can't be asked. When a new one has come, the files
    /// for which `named` (given the list and a file's name) says false are deleted.
    pub(crate) fn list(&self, server: &Server, named: impl Fn(&Value, &str) -> bool) -> Result<Arc<Value>, String> {
        let dir = self.dir()?;
        if let Some((address, came, list)) = &*held(&self.list)
            && address == server.address()
            && came.elapsed() < if list["artists"].as_array().is_some_and(|all| !all.is_empty()) { self.good } else { LIST_GOOD }
        {
            return Ok(list.clone());
        }
        let kept = || -> Option<Value> {
            let kept: Value = serde_json::from_slice(&fs::read(dir.join(self.kept)).ok()?).ok()?;
            (kept["from"] == server.address()).then(|| kept["list"].clone())
        };
        let asked = if server.line().up { atlas::get_with_timeout(server, self.asked, WAIT) } else { Err("Navidrome can't be reached.".to_string()) };
        let list = match asked {
            Ok(list) if list["artists"].is_array() => {
                let _ = put(&dir.join(self.kept), json!({"from": server.address(), "list": list}).to_string().as_bytes());
                // An empty list says nothing: Atlas may only just have started.
                if list["artists"].as_array().is_some_and(|all| !all.is_empty()) {
                    for file in fs::read_dir(dir).into_iter().flatten().flatten() {
                        if file.file_name().to_str().is_some_and(|name| self.is_a_file(name) && !named(&list, name)) {
                            let _ = fs::remove_file(file.path());
                        }
                    }
                }
                list
            }
            Ok(_) => return Err("Atlas answered, but not with a list.".to_string()),
            Err(why) => kept().ok_or(why)?,
        };
        let list = Arc::new(list);
        *held(&self.list) = Some((server.address().to_string(), Instant::now(), list.clone()));
        Ok(list)
    }
}

/// The artist of a list with this name and these albums (Navidrome's ids).
///
/// The name has to be the same too: a guest's page lists other artists' albums. Failing that, an artist whose
/// albums are all here, and more than one, is the same one under another spelling.
pub(crate) fn whose<'a>(list: &'a Value, name: &str, albums: &[String]) -> Option<&'a Value> {
    let mine = |one: &Value| one["albums"].as_array().map_or(0, |ids| ids.iter().filter(|id| id.as_str().is_some_and(|id| albums.iter().any(|album| album == id))).count());
    let same = |one: &Value| one["name"].as_str().is_some_and(|other| letters(other) == letters(name));
    let artists = list["artists"].as_array().into_iter().flatten().map(|one| (one, mine(one)));
    let found = artists.filter(|(one, count)| *count > 0 && (same(one) || (*count > 1 && *count == albums.len())));
    found.max_by_key(|(one, count)| (same(one), *count)).map(|(one, _)| one)
}

/// A name with only its letters and digits, small: "alt‐J" and "alt-J" are one artist.
pub(crate) fn letters(name: &str) -> String {
    let some: String = name.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    if some.is_empty() { name.to_string() } else { some }
}

/// Writes a file under another name first, so that it is never half of it. Its folder is made if it is not there.
pub(crate) fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)?;
    let part = path.with_extension("part");
    fs::write(&part, bytes)?;
    fs::rename(&part, path)
}
