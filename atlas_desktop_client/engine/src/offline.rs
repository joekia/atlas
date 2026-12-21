//! Bounded, replace-on-success snapshots of library responses. Only the app's read
//! commands use this store. Search terms, credentials and mutation results stay out.
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use crate::browse::Json;
use crate::kept::{Disk, key};
use crate::subsonic::Server;

#[derive(Default)]
pub struct Snapshots(OnceLock<Mutex<Disk>>);

impl Snapshots {
    pub fn open(&self, dir: &Path, megabytes: u64) {
        self.0.get_or_init(|| Mutex::new(Disk::open(dir, megabytes * 1024 * 1024)));
    }

    pub(crate) fn enabled(&self) -> bool {
        self.0.get().is_some()
    }

    pub(crate) fn get(&self, name: &str) -> Option<(String, Vec<u8>)> {
        let file = self.0.get()?.lock().ok()?.get(&key(name))?;
        let bytes = file.read(0, file.total).ok()?;
        Some((file.content_type, bytes))
    }

    pub(crate) fn put(&self, name: &str, kind: &str, bytes: &[u8]) {
        // A cache failure must never hide a live response. Write outside the
        // index lock so a slow disk cannot block another cover from being read.
        let Some(index) = self.0.get() else { return };
        let (dir, number) = {
            let Ok(mut disk) = index.lock() else { return };
            (disk.dir().to_owned(), disk.next_number())
        };
        if let Ok(file) = Disk::write(&dir, number, kind, bytes)
            && let Ok(mut disk) = index.lock()
        {
            let _ = disk.adopt(&key(name), &file);
        }
    }

    /// Store the full response before the UI's change detection. This also
    /// refreshes the snapshot when the current page already has the same data.
    pub fn page(&self, server: &Server, page: &str, fetch: impl FnOnce() -> Result<Json, String>) -> Result<Json, String> {
        let name = serde_json::json!([server.address(), server.user(), page]).to_string();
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
        self.get(&name)
            .and_then(|(_, bytes)| serde_json::from_slice(&bytes).ok())
            .ok_or_else(|| "No saved copy on this computer. Open this while connected to save it for later.".to_string())
    }
}
