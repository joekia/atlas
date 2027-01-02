//! Bounded, replace-on-success snapshots of library responses. Only the app's read
//! commands use this store. Search terms, credentials and mutation results stay out.
//!
//! What belongs to a download lies in a folder of its own beside the songs (`stay`): it does not go to make room, and not
//! when the system empties the folder for what can be fetched again.
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::album::Moved;
use crate::browse::Json;
use crate::kept::{Disk, key};
use crate::subsonic::Server;

pub(crate) fn name_of(server: &Server, page: &str) -> String {
    serde_json::json!([server.address(), server.user(), page]).to_string()
}

#[derive(Default)]
pub struct Snapshots {
    disk: OnceLock<Mutex<Disk>>,
    /// Until when the first ask for each page is answered from the disk, and which were.
    hurry: Mutex<Option<(Instant, HashSet<String>)>>,
    good: Mutex<Option<Good>>,
}

/// What stays for as long as it is asked to.
struct Good {
    disk: Disk,
    /// The names of what belongs here, also of what has not come yet.
    names: HashSet<String>,
    /// Whether one of them came with something else in it than before.
    news: bool,
}

impl Snapshots {
    pub fn open(&self, dir: &Path, megabytes: u64) {
        self.disk.get_or_init(|| Mutex::new(Disk::open(dir, megabytes * 1024 * 1024)));
    }

    pub(crate) fn enabled(&self) -> bool {
        self.disk.get().is_some() || self.good().is_some()
    }

    fn good(&self) -> MutexGuard<'_, Option<Good>> {
        self.good.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Has a folder for what stays (`stay`).
    pub(crate) fn open_for_good(&self, dir: &Path) {
        *self.good() = Some(Good { disk: Disk::open(dir, u64::MAX), names: HashSet::new(), news: false });
    }

    /// Has these stay from now on: what is here of them already, and what comes.
    pub(crate) fn stay(&self, names: impl Iterator<Item = String>) {
        for name in names {
            let is_new = self.good().as_mut().is_some_and(|good| good.names.insert(key(&name)) && !good.disk.has(&key(&name)));
            if is_new && let Some((kind, bytes)) = self.get(&name) {
                self.put(&name, &kind, &bytes);
            }
        }
    }

    /// These are as any other again: kept as long as there is room.
    pub(crate) fn let_go(&self, names: impl Iterator<Item = String>) {
        for name in names {
            let was = self.good().as_mut().is_some_and(|good| good.names.remove(&key(&name)));
            let here = self.get(&name).filter(|_| was);
            if let Some(good) = self.good().as_mut() {
                good.disk.remove(&key(&name));
            }
            if let Some((kind, bytes)) = here {
                self.put(&name, &kind, &bytes);
            }
        }
    }

    /// The same, and nothing is kept of them: what made them is taken off to have its room back.
    pub(crate) fn forget(&self, names: impl Iterator<Item = String>) {
        if let Some(good) = self.good().as_mut() {
            names.map(|name| key(&name)).for_each(|key| {
                good.names.remove(&key);
                good.disk.remove(&key);
            });
        }
    }

    /// How much room what stays takes, in bytes.
    pub(crate) fn good_takes(&self) -> u64 {
        self.good().as_ref().map_or(0, |good| good.disk.used().1)
    }

    /// True when it is in the folder for what stays.
    pub(crate) fn stays(&self, name: &str) -> bool {
        self.good().as_ref().is_some_and(|good| good.disk.has(&key(name)))
    }

    /// Whether something that stays came with something else in it than before, since this was asked with `heard`.
    pub(crate) fn has_news(&self, heard: bool) -> bool {
        self.good().as_mut().is_some_and(|good| if heard { std::mem::take(&mut good.news) } else { good.news })
    }

    /// The window is being loaded again while the app runs, to show new pages. For so long, the first ask for
    /// each page gets what was saved, at once, though Navidrome can be reached: what was on show is back on
    /// show without a wait. The next ask goes to Navidrome as always, and finds what has changed.
    pub fn saved_first(&self, time: Duration) {
        if let Ok(mut hurry) = self.hurry.lock() {
            *hurry = Some((Instant::now() + time, HashSet::new()));
        }
    }

    /// True while pages are being put back on show that way.
    pub fn in_a_hurry(&self) -> bool {
        self.hurry.lock().is_ok_and(|hurry| hurry.as_ref().is_some_and(|(until, _)| Instant::now() < *until))
    }

    fn first_ask_in_a_hurry(&self, name: &str) -> bool {
        self.in_a_hurry() && self.hurry.lock().is_ok_and(|mut hurry| hurry.as_mut().is_some_and(|(_, asked)| asked.insert(name.to_string())))
    }

    pub(crate) fn get(&self, name: &str) -> Option<(String, Vec<u8>)> {
        let stays = self.good().as_mut().and_then(|good| good.disk.get(&key(name)));
        let file = stays.or_else(|| self.disk.get()?.lock().ok()?.get(&key(name)))?;
        let bytes = file.read(0, file.total).ok()?;
        Some((file.content_type, bytes))
    }

    /// The bytes of something, and the order in which the others go stays as it is.
    fn peek(&self, name: &str) -> Option<Vec<u8>> {
        let key = key(name);
        let stays = self.good().as_ref().and_then(|good| good.disk.peek(&key).cloned());
        let file = stays.or_else(|| self.disk.get()?.lock().ok()?.peek(&key).cloned())?;
        file.read(0, file.total).ok()
    }

    pub(crate) fn put(&self, name: &str, kind: &str, bytes: &[u8]) {
        self.put_at(&key(name), kind, bytes);
    }

    fn put_at(&self, key: &str, kind: &str, bytes: &[u8]) {
        // A cache failure must never hide a live response. Write outside the
        // index lock so a slow disk cannot block another cover from being read.
        let before = self.good().as_mut().filter(|good| good.names.contains(key)).map(|good| (good.disk.dir().to_owned(), good.disk.next_number(), good.disk.peek(key).cloned()));
        if let Some((dir, number, before)) = before {
            if before.as_ref().is_some_and(|old| old.total == bytes.len() as u64 && old.read(0, old.total).is_ok_and(|had| had == bytes)) {
                return;
            }
            if let Ok(file) = Disk::write(&dir, number, kind, bytes)
                && let Some(good) = self.good().as_mut()
                && good.disk.adopt(key, &file).is_ok()
            {
                good.news |= before.is_some();
                // Once is enough.
                if let Some(mut disk) = self.disk.get().and_then(|disk| disk.lock().ok()) {
                    disk.remove(key);
                }
                return;
            }
        }
        let Some(index) = self.disk.get() else { return };
        let (dir, number) = {
            let Ok(mut disk) = index.lock() else { return };
            (disk.dir().to_owned(), disk.next_number())
        };
        if let Ok(file) = Disk::write(&dir, number, kind, bytes)
            && let Ok(mut disk) = index.lock()
        {
            let _ = disk.adopt(key, &file);
        }
    }

    /// Lets go of what is kept under a name. Whether it stays is asked by name too, and holds for what comes there next.
    pub(crate) fn drop(&self, name: &str) {
        if let Some(good) = self.good().as_mut() {
            good.disk.remove(&key(name));
        }
        if let Some(Ok(mut disk)) = self.disk.get().map(Mutex::lock) {
            disk.remove(&key(name));
        }
    }

    /// An album has another number now, or another cover: so it has in every page that is kept, and its own page, which was just
    /// asked for, is kept under the new one.
    pub fn follow(&self, server: &Server, moved: &Moved, album: &Json) {
        let name = |id: &str| name_of(server, &format!("album/{id}"));
        if moved.before != moved.id {
            if let Some(good) = self.good().as_mut()
                && good.names.remove(&key(&name(moved.before)))
            {
                good.names.insert(key(&name(moved.id)));
            }
            self.drop(&name(moved.before));
        }
        self.put(&name(moved.id), "application/json", album.to_string().as_bytes());
        let stay = self.good().as_ref().map(|good| good.disk.keys()).unwrap_or_default();
        let others = self.disk.get().and_then(|disk| Some(disk.lock().ok()?.keys())).unwrap_or_default();
        for key in stay.into_iter().chain(others) {
            let stays = self.good().as_ref().and_then(|good| good.disk.peek(&key).cloned());
            let Some(stored) = stays.or_else(|| self.disk.get()?.lock().ok()?.peek(&key).cloned()) else { continue };
            if let Some(now) = stored.read(0, stored.total).ok().and_then(|text| moved.in_text(&text)) {
                self.put_at(&key, &stored.content_type, &now);
            }
        }
    }

    /// What this computer has of a page, and nothing is asked of Navidrome. None when nothing was saved of it.
    /// While pages are being put back on show it counts as the first ask: the next one goes to Navidrome.
    pub(crate) fn saved(&self, server: &Server, page: &str) -> Option<Json> {
        self.first_ask_in_a_hurry(&name_of(server, page));
        self.last(server, page)
    }

    fn last(&self, server: &Server, page: &str) -> Option<Json> {
        serde_json::from_slice(&self.get(&name_of(server, page))?.1).ok()
    }

    /// What is kept of a page, for the app's own use: it counts as no ask, and thousands of them can be looked through.
    pub(crate) fn kept(&self, server: &Server, page: &str) -> Option<Json> {
        serde_json::from_slice(&self.peek(&name_of(server, page))?).ok()
    }

    /// The same for a page that is opened for the first time since the start: `{mark, page}`, so that it stands there at
    /// once and Navidrome is asked behind it. `shown` makes of what was saved what the page is told, or none when that is
    /// of no use any more, such as the mix of another day. Null when there is nothing: then the page has to wait.
    pub fn at_hand(&self, server: &Server, page: &str, shown: impl FnOnce(Json) -> Option<Json>) -> Json {
        self.saved(server, page).and_then(shown).map_or(Json::Null, crate::browse::marked)
    }

    /// A part of a page that somebody else on the server is asked for (`fetch`). While he can't be asked it is what he said
    /// last, and a failure only when nothing was ever kept of it.
    pub(crate) fn last_known(&self, server: &Server, part: &str, fetch: impl FnOnce() -> Result<Json, String>) -> Result<Json, String> {
        match fetch() {
            Ok(value) => {
                self.put(&name_of(server, part), "application/json", value.to_string().as_bytes());
                Ok(value)
            }
            Err(why) => self.saved(server, part).ok_or(why),
        }
    }

    /// Store the full response before the UI's change detection. This also
    /// refreshes the snapshot when the current page already has the same data.
    pub fn page(&self, server: &Server, page: &str, fetch: impl FnOnce() -> Result<Json, String>) -> Result<Json, String> {
        self.page_or_kept(server, page, fetch).map(|(page, _)| page)
    }

    /// The same for a page that must not take an old copy for how things are now: without a connection it has `offline`, as what
    /// a search finds then has (`catalogue::finding`).
    pub fn page_that_says(&self, server: &Server, page: &str, fetch: impl FnOnce() -> Result<Json, String>) -> Result<Json, String> {
        let (mut page, kept) = self.page_or_kept(server, page, fetch)?;
        if kept {
            page["offline"] = true.into();
        }
        Ok(page)
    }

    /// And whether it is the copy that was kept, because there is no connection.
    fn page_or_kept(&self, server: &Server, page: &str, fetch: impl FnOnce() -> Result<Json, String>) -> Result<(Json, bool), String> {
        let name = name_of(server, page);
        let saved = || self.last(server, page);
        if self.first_ask_in_a_hurry(&name)
            && let Some(page) = saved()
        {
            return Ok((page, false));
        }
        if server.line().up {
            match fetch() {
                Ok(value) => {
                    self.put(&name, "application/json", value.to_string().as_bytes());
                    return Ok((value, false));
                }
                Err(why) if server.line().up => return Err(why),
                Err(_) => {}
            }
        }
        saved().map(|page| (page, true)).ok_or_else(|| "No saved copy on this computer. Open this while connected to save it for later.".to_string())
    }
}
