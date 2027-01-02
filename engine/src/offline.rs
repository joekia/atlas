//! Bounded, replace-on-success snapshots of library responses. Only the app's read
//! commands use this store. Search terms, credentials and mutation results stay out.
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::album::Moved;
use crate::browse::Json;
use crate::kept::{Disk, key};
use crate::subsonic::Server;

fn name_of(server: &Server, page: &str) -> String {
    serde_json::json!([server.address(), server.user(), page]).to_string()
}

#[derive(Default)]
pub struct Snapshots {
    disk: OnceLock<Mutex<Disk>>,
    /// Until when the first ask for each page is answered from the disk, and which were.
    hurry: Mutex<Option<(Instant, HashSet<String>)>>,
}

impl Snapshots {
    pub fn open(&self, dir: &Path, megabytes: u64) {
        self.disk.get_or_init(|| Mutex::new(Disk::open(dir, megabytes * 1024 * 1024)));
    }

    pub(crate) fn enabled(&self) -> bool {
        self.disk.get().is_some()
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
        let file = self.disk.get()?.lock().ok()?.get(&key(name))?;
        let bytes = file.read(0, file.total).ok()?;
        Some((file.content_type, bytes))
    }

    pub(crate) fn put(&self, name: &str, kind: &str, bytes: &[u8]) {
        self.put_at(&key(name), kind, bytes);
    }

    fn put_at(&self, key: &str, kind: &str, bytes: &[u8]) {
        // A cache failure must never hide a live response. Write outside the
        // index lock so a slow disk cannot block another cover from being read.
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

    /// Lets go of what is kept under a name.
    pub(crate) fn drop(&self, name: &str) {
        if let Some(Ok(mut disk)) = self.disk.get().map(Mutex::lock) {
            disk.remove(&key(name));
        }
    }

    /// An album has another number now, or another cover: so it has in every page that is kept, and its own page, which was just
    /// asked for, is kept under the new one.
    pub fn follow(&self, server: &Server, moved: &Moved, album: &Json) {
        let name = |id: &str| name_of(server, &format!("album/{id}"));
        if moved.before != moved.id {
            self.drop(&name(moved.before));
        }
        self.put(&name(moved.id), "application/json", album.to_string().as_bytes());
        let Some(index) = self.disk.get() else { return };
        for key in index.lock().map(|disk| disk.keys()).unwrap_or_default() {
            let Some(stored) = index.lock().ok().and_then(|disk| disk.peek(&key).cloned()) else { continue };
            if let Some(now) = stored.read(0, stored.total).ok().and_then(|text| moved.in_text(&text)) {
                self.put_at(&key, &stored.content_type, &now);
            }
        }
    }

    /// What this computer has of a page, and nothing is asked of Navidrome. None when nothing was saved of it.
    /// While pages are being put back on show it counts as the first ask: the next one goes to Navidrome.
    pub(crate) fn saved(&self, server: &Server, page: &str) -> Option<Json> {
        let name = name_of(server, page);
        self.first_ask_in_a_hurry(&name);
        self.get(&name).and_then(|(_, bytes)| serde_json::from_slice(&bytes).ok())
    }

    /// The same for a page that is opened for the first time since the start: `{mark, page}`, so that it stands there at
    /// once and Navidrome is asked behind it. `shown` makes of what was saved what the page is told, or none when that is
    /// of no use any more, such as the mix of another day. Null when there is nothing: then the page has to wait.
    pub fn at_hand(&self, server: &Server, page: &str, shown: impl FnOnce(Json) -> Option<Json>) -> Json {
        self.saved(server, page).and_then(shown).map_or(Json::Null, crate::browse::marked)
    }

    /// Store the full response before the UI's change detection. This also
    /// refreshes the snapshot when the current page already has the same data.
    pub fn page(&self, server: &Server, page: &str, fetch: impl FnOnce() -> Result<Json, String>) -> Result<Json, String> {
        let name = name_of(server, page);
        let saved = || self.get(&name).and_then(|(_, bytes)| serde_json::from_slice(&bytes).ok());
        if self.first_ask_in_a_hurry(&name)
            && let Some(page) = saved()
        {
            return Ok(page);
        }
        if server.line().up {
            match fetch() {
                Ok(value) => {
                    self.put(&name, "application/json", value.to_string().as_bytes());
                    return Ok(value);
                }
                Err(why) if server.line().up => return Err(why),
                Err(_) => {}
            }
        }
        saved().ok_or_else(|| "No saved copy on this computer. Open this while connected to save it for later.".to_string())
    }
}
