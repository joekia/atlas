//! What Atlas has made for the pages of artists and albums, on this side: its list of what there is, kept in a
//! folder with the files the list names, so that all of it is there offline. `looks` keeps pictures and videos
//! this way, `stories` what there is to read.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::asking::Asking;
use crate::atlas;
use crate::subsonic::Server;

/// How long a list is believed before it is asked for again, when nothing else is said.
const LIST_GOOD: Duration = Duration::from_secs(600);
/// How long a list from before is believed when Atlas could not be asked: soon it may be there again.
pub(crate) const SOON: Duration = Duration::from_secs(60);
/// How long Atlas may take over an answer: the page is on show already.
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
    list: Lists<Value>,
    /// The files on their way: whoever else wants one waits for it.
    coming: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

pub(crate) use crate::source::lock as held;

/// A list of Atlas's: whose it is (the server's address), until when it is believed, and the list.
pub(crate) struct Lists<T> {
    here: Mutex<Option<(String, Instant, Arc<T>)>>,
    asking: Asking,
}

impl<T> Default for Lists<T> {
    fn default() -> Lists<T> {
        Lists { here: Mutex::new(None), asking: Asking::default() }
    }
}

impl<T> Lists<T> {
    /// The list that is here while it is believed, or else the one `ask` brings, with how long that is good for. When it can't be
    /// asked for, the one from before stays, or the one that was `kept` on the disk, and counts for a short while only.
    pub(crate) fn of(&self, server: &Server, ask: impl FnOnce() -> Result<(T, Duration), String>, kept: impl FnOnce() -> Option<T>) -> Result<Arc<T>, String> {
        let here = |is_good: fn(Instant) -> bool| held(&self.here).as_ref().filter(|(from, until, _)| from == server.address() && is_good(*until)).map(|(.., list)| list.clone());
        self.asking.once(|| here(|until| Instant::now() < until), || {
            let (list, good) = match ask() {
                Ok((list, good)) => (Arc::new(list), good),
                Err(why) => (here(|_| true).or_else(|| kept().map(Arc::new)).ok_or(why)?, SOON),
            };
            *held(&self.here) = Some((server.address().to_string(), Instant::now() + good, list.clone()));
            Ok(list)
        })
    }

    /// What is on the list is in doubt: it is believed for so long at the most.
    pub(crate) fn ends(&self, soon: Duration) {
        if let Some((_, until, _)) = held(&self.here).as_mut() {
            *until = (*until).min(Instant::now() + soon);
        }
    }
}

/// What Atlas answers with there, unless it is known already that nothing gets through.
pub(crate) fn ask(server: &Server, path: &str) -> Result<Value, String> {
    if server.line().up { atlas::get_with_timeout(server, path, WAIT) } else { Err("Navidrome can't be reached.".to_string()) }
}

impl Shelf {
    pub(crate) fn new(asked: &'static str, kept: &'static str, endings: &'static [&'static str]) -> Shelf {
        Shelf { asked, kept, endings, names: None, good: LIST_GOOD, dir: OnceLock::new(), list: Lists::default(), coming: Mutex::default() }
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
        let asks = || -> Result<(Value, Duration), String> {
            let list = ask(server, self.asked)?;
            let all = list["artists"].as_array().ok_or("Atlas answered, but not with a list.")?;
            let _ = put(&dir.join(self.kept), json!({"from": server.address(), "list": list}).to_string().as_bytes());
            // An empty list says nothing: Atlas may only just have started.
            if all.is_empty() {
                return Ok((list, LIST_GOOD));
            }
            for file in fs::read_dir(dir).into_iter().flatten().flatten() {
                if file.file_name().to_str().is_some_and(|name| self.is_a_file(name) && !named(&list, name)) {
                    let _ = fs::remove_file(file.path());
                }
            }
            Ok((list, self.good))
        };
        let kept = || -> Option<Value> {
            let kept: Value = serde_json::from_slice(&fs::read(dir.join(self.kept)).ok()?).ok()?;
            (kept["from"] == server.address()).then(|| kept["list"].clone())
        };
        self.list.of(server, asks, kept)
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
pub fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)?;
    let part = path.with_extension("part");
    fs::write(&part, bytes)?;
    fs::rename(&part, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opened without a line an app has the list from before. That one is not believed as long as one that has just come.
    #[test]
    fn a_list_from_before_is_believed_for_a_short_while_only() {
        let server = Server::new("http://127.0.0.1:1", "joey", "open-sesame-42").unwrap();
        let (lists, no_line) = (Lists::<u8>::default(), || Err("no line".to_string()));
        let good_for = || held(&lists.here).as_ref().map_or(0, |(_, until, _)| until.saturating_duration_since(Instant::now()).as_secs());
        assert_eq!(lists.of(&server, no_line, || None).unwrap_err(), "no line", "there is none");
        let kept = lists.of(&server, no_line, || Some(1)).unwrap();
        assert!(*kept == 1 && good_for() <= SOON.as_secs());
        // It is not asked for while it is believed, and after that it is.
        assert_eq!(*lists.of(&server, || panic!("asked"), || None).unwrap(), 1);
        let later = || held(&lists.here).as_mut().unwrap().1 = Instant::now();
        later();
        assert_eq!(*lists.of(&server, || Ok((2, LIST_GOOD)), || None).unwrap(), 2);
        assert!(good_for() > SOON.as_secs());
        // The one that came stays when the next can't be asked for. It is the same one: nothing has to be made of it again.
        later();
        let came = held(&lists.here).as_ref().unwrap().2.clone();
        let still = lists.of(&server, no_line, || Some(1)).unwrap();
        assert!(Arc::ptr_eq(&came, &still) && good_for() <= SOON.as_secs());
    }
}
