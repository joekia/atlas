//! What the listener wants kept on this device: songs, albums, artists and playlists, made small (`Server::small`).
//!
//! The songs lie in the store's folder for downloads (`Desk::keep_downloads`), which throws nothing out by itself. Here
//! is the list of what was asked for, and the fetching: one song at a time, behind the song that plays, taken up again
//! after a line that dropped and after the app was closed.
//!
//! Nothing of this happens until an app asks for it once (`open`).

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::album::Moved;
use crate::browse::{self, Json};
use crate::kept::key;
use crate::media::Desk;
use crate::offline::Snapshots;
use crate::playlists;
use crate::shelf::put;
use crate::subsonic::{self, Server, SubsonicError};

/// How long is waited before a song that did not come is tried again: at first, and at the most.
const RETRY_FIRST: Duration = Duration::from_secs(4);
const RETRY_LONGEST: Duration = Duration::from_secs(60);
/// How often a download looks whether the song that plays is here.
const LOOK: Duration = Duration::from_millis(300);
/// The covers that are fetched with an album: for the lists, and for its page.
const COVERS: [&str; 2] = ["400", "whole"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Song,
    Album,
    Artist,
    Playlist,
}

/// Songs that belong together, and the album they are when they are one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Part {
    album: Option<String>,
    cover: Option<String>,
    songs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Want {
    kind: Kind,
    id: String,
    name: String,
    parts: Vec<Part>,
}

impl Want {
    fn songs(&self) -> impl Iterator<Item = &String> {
        self.parts.iter().flat_map(|part| &part.songs)
    }
}

/// What is written down.
#[derive(Default, Serialize, Deserialize)]
struct List {
    wants: Vec<Want>,
}

#[derive(Default)]
struct Book {
    /// Where the list is, and whose it is. None until it was opened.
    file: Option<PathBuf>,
    list: List,
    /// Whether songs may be fetched over the line there is now.
    fetches: bool,
    trouble: Option<String>,
    /// The songs that can't be had, whatever the line is. They are tried again when the app is opened again.
    lost: HashSet<String>,
    /// Whether the playlists and artists were read again since the app was opened.
    looked: bool,
}

#[derive(Default)]
pub struct Downloads {
    book: Mutex<Book>,
    works: AtomicBool,
}

impl Downloads {
    fn book(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Reads the list of whoever is signed in, once. `dir` is a folder that stays.
    pub fn open(&self, dir: &Path, desk: &Desk, server: &Server) {
        let file = dir.join(format!("{}.json", key(&format!("{}\n{}", server.address(), server.user()))));
        let mut book = self.book();
        if book.file.as_ref() == Some(&file) {
            return;
        }
        if book.file.is_none() {
            desk.keep_downloads(&dir.join("songs"));
        }
        let list = fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        *book = Book { file: Some(file), list, fetches: book.fetches, ..Book::default() };
    }

    /// `{wants: [{kind, id, name, songs, here}], songs, albums, bytes, trouble}`: what was asked for, with how many songs it
    /// has and how many are here; every song and every whole album that is here; and why it does not go on.
    pub fn told(&self, desk: &Desk, server: &Server) -> Json {
        let book = self.book();
        let here: BTreeSet<&String> = book.list.wants.iter().flat_map(Want::songs).filter(|id| desk.downloaded(server, id)).collect();
        let wants: Vec<Json> = book
            .list
            .wants
            .iter()
            .map(|want| {
                let songs: BTreeSet<&String> = want.songs().collect();
                json!({"kind": want.kind, "id": want.id, "name": want.name, "songs": songs.len(), "here": songs.intersection(&here).count()})
            })
            .collect();
        let whole = |part: &&Part| !part.songs.is_empty() && part.songs.iter().all(|id| here.contains(id));
        let albums: BTreeSet<&String> = book.list.wants.iter().flat_map(|want| &want.parts).filter(whole).filter_map(|part| part.album.as_ref()).collect();
        json!({"wants": wants, "songs": here, "albums": albums, "bytes": desk.downloads_take(), "trouble": book.trouble})
    }

    /// Has something kept from now on. Its pages are read on the way, so they open without a line too.
    pub fn add(&self, server: &Server, pages: &Snapshots, kind: Kind, id: &str, name: &str) -> Result<(), String> {
        let parts = parts(server, pages, kind, id)?;
        if parts.iter().all(|part| part.songs.is_empty()) {
            return Err("There is no song in it to download.".to_string());
        }
        let mut book = self.book();
        book.list.wants.retain(|want| (want.kind, want.id.as_str()) != (kind, id));
        book.list.wants.push(Want { kind, id: id.to_string(), name: name.to_string(), parts });
        book.trouble = None;
        book.lost.clear();
        write(&book)
    }

    /// Something is no longer wanted. Its songs go, but for those that belong to something else that is.
    pub fn remove(&self, desk: &Desk, server: &Server, kind: Kind, id: &str) -> Result<(), String> {
        let mut book = self.book();
        let before = std::mem::take(&mut book.list.wants);
        let (gone, stays): (Vec<Want>, Vec<Want>) = before.into_iter().partition(|want| (want.kind, want.id.as_str()) == (kind, id));
        book.list.wants = stays;
        write(&book)?;
        leaves(&book, desk, server, gone.iter().flat_map(Want::songs));
        Ok(())
    }

    /// An album has another number now, or another cover: so it has in the list.
    pub fn follow(&self, moved: &Moved, name: &str) {
        let mut book = self.book();
        let mut wants = json!(book.list.wants);
        if !moved.follow(&mut wants) {
            return;
        }
        let Ok(now) = serde_json::from_value(wants) else { return };
        book.list.wants = now;
        for want in book.list.wants.iter_mut().filter(|want| want.kind == Kind::Album && want.id == moved.id) {
            want.name = name.to_string();
        }
        if let Err(why) = write(&book) {
            eprintln!("{why}");
        }
    }

    /// Whether songs may be fetched over the line there is now.
    pub fn may_fetch(&self, may: bool) {
        self.book().fetches = may;
    }

    /// Goes to work, unless it is at it: whatever is wanted and not here is fetched. `server` says who is signed in.
    pub fn go(self: &Arc<Self>, desk: Arc<Desk>, pages: Arc<Snapshots>, server: impl Fn() -> Option<Arc<Server>> + Send + 'static) {
        if !self.book().fetches || self.works.swap(true, Ordering::SeqCst) {
            return;
        }
        let all = self.clone();
        std::thread::spawn(move || {
            let mut pause = RETRY_FIRST;
            while let Some(server) = server() {
                all.look_again(&desk, &server, &pages);
                let Some((id, covers)) = all.next(&desk, &server) else { break };
                let goes = || all.wanted(&id);
                // The song that plays, and the one after it, have the line first.
                while desk.is_busy() && goes() {
                    std::thread::sleep(LOOK);
                }
                if !goes() {
                    continue;
                }
                for cover in covers {
                    let _ = desk.answer(&server, &cover, None);
                }
                match desk.download(&server, &id, goes) {
                    Ok(()) => {
                        // It may have been taken off the list just as it came.
                        if !all.is_listed(&id) {
                            desk.undownload(&server, &id);
                        }
                        all.book().trouble = None;
                        pause = RETRY_FIRST;
                    }
                    Err(_) if !goes() => {}
                    Err(why @ (SubsonicError::Unreachable(_) | SubsonicError::Http(500..=599))) => {
                        all.book().trouble = Some(why.to_string());
                        let until = std::time::Instant::now() + pause;
                        while std::time::Instant::now() < until && goes() {
                            std::thread::sleep(LOOK);
                        }
                        pause = (pause * 2).min(RETRY_LONGEST);
                    }
                    Err(why) => {
                        let mut book = all.book();
                        book.trouble = Some(why.to_string());
                        book.lost.insert(id);
                    }
                }
            }
            all.works.store(false, Ordering::SeqCst);
        });
    }

    /// The next song to fetch, with the covers of its album when it is the first of it.
    fn next(&self, desk: &Desk, server: &Server) -> Option<(String, Vec<String>)> {
        let book = self.book();
        if !book.fetches {
            return None;
        }
        for part in book.list.wants.iter().flat_map(|want| &want.parts) {
            let missing = |id: &&String| !book.lost.contains(*id) && !desk.downloaded(server, id);
            if let Some(id) = part.songs.iter().find(missing) {
                let covers = part.cover.iter().filter(|_| part.songs.first() == Some(id)).flat_map(|cover| COVERS.map(|size| format!("/cover/{}/{size}", subsonic::written_out(cover)))).collect();
                return Some((id.clone(), covers));
            }
        }
        None
    }

    fn is_listed(&self, id: &str) -> bool {
        self.book().list.wants.iter().flat_map(Want::songs).any(|song| song == id)
    }

    fn wanted(&self, id: &str) -> bool {
        let book = self.book();
        book.fetches && book.list.wants.iter().flat_map(Want::songs).any(|song| song == id)
    }

    /// Once after the app was opened: a playlist may have other songs by now, and an artist another album.
    fn look_again(&self, desk: &Desk, server: &Server, pages: &Snapshots) {
        let wants: Vec<Want> = {
            let mut book = self.book();
            if std::mem::replace(&mut book.looked, true) {
                return;
            }
            book.list.wants.iter().filter(|want| matches!(want.kind, Kind::Artist | Kind::Playlist)).cloned().collect()
        };
        for want in wants {
            // What can't be read now stays as it was.
            let Ok(now) = parts(server, pages, want.kind, &want.id) else { continue };
            if now == want.parts || !server.line().up || now.iter().all(|part| part.songs.is_empty()) {
                continue;
            }
            let mut book = self.book();
            let Some(one) = book.list.wants.iter_mut().find(|one| (one.kind, &one.id) == (want.kind, &want.id)) else { continue };
            one.parts = now;
            let _ = write(&book);
            leaves(&book, desk, server, want.songs());
        }
    }
}

/// Takes these songs off the device that nothing on the list has any more.
fn leaves<'a>(book: &Book, desk: &Desk, server: &Server, songs: impl Iterator<Item = &'a String>) {
    let stay: HashSet<&String> = book.list.wants.iter().flat_map(Want::songs).collect();
    songs.filter(|id| !stay.contains(id)).for_each(|id| desk.undownload(server, id));
}

/// The songs of what is wanted, album by album.
fn parts(server: &Server, pages: &Snapshots, kind: Kind, id: &str) -> Result<Vec<Part>, String> {
    let text = |of: &Json| of.as_str().map(str::to_string);
    let ids = |of: &Json| of.as_array().into_iter().flatten().filter_map(|one| text(&one["id"])).collect::<Vec<_>>();
    let album = |id: &str| {
        let page = pages.page(server, &format!("album/{id}"), || browse::album(server, id))?;
        Ok::<Part, String>(Part { album: Some(id.to_string()), cover: text(&page["cover"]), songs: ids(&page["tracks"]) })
    };
    match kind {
        Kind::Song => {
            let song = browse::song(server, id)?;
            Ok(vec![Part { album: None, cover: text(&song["cover"]), songs: vec![id.to_string()] }])
        }
        Kind::Album => Ok(vec![album(id)?]),
        Kind::Artist => ids(&pages.page(server, &format!("artist/{id}"), || browse::artist(server, id))?["albums"]).iter().map(|id| album(id)).collect(),
        Kind::Playlist => {
            let page = pages.page(server, &format!("playlist/{id}"), || playlists::one(server, id))?;
            Ok(vec![Part { album: None, cover: text(&page["cover"]), songs: ids(&page["tracks"]) }])
        }
    }
}

fn write(book: &Book) -> Result<(), String> {
    let Some(file) = &book.file else { return Err("The list of downloads was not opened.".to_string()) };
    serde_json::to_vec(&book.list).map_err(Into::into).and_then(|bytes| put(file, &bytes)).map_err(|why| format!("The list of downloads could not be kept: {why}."))
}
