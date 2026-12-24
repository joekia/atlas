//! One queue per server and user. The original queue.json is only ever read.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{Queue, restore};

/// Select the account and its queue together. The writer takes this same lock before reading the
/// queue, so it cannot put one person's songs in another person's file.
#[derive(Default)]
pub struct SavedQueue(Mutex<Option<QueueFile>>);

impl SavedQueue {
    pub fn sign_in(&self, folder: &Path, who: String, queue: &Mutex<Queue>) {
        let mut current = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if current.as_ref().is_some_and(|file| file.who == who) {
            return; // A page reload must not undo a change made since the last write.
        }
        let (file, mut back) = QueueFile::open(folder, who);
        let mut queue = queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        // What was set for the app holds, whoever signs in.
        back.set_fit(queue.fit());
        back.set_mixed(queue.is_mixed());
        *queue = back;
        *current = Some(file);
    }

    /// Write queue edits on every tick, but avoid serializing thousands of songs
    /// every second solely because the playhead moved.
    pub fn tick(&self, queue: &Mutex<Queue>) -> io::Result<()> {
        self.write(queue, false)
    }

    pub fn save(&self, queue: &Mutex<Queue>) -> io::Result<()> {
        self.write(queue, true)
    }

    fn write(&self, queue: &Mutex<Queue>, flush: bool) -> io::Result<()> {
        let mut current = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match current.as_mut() {
            Some(file) => file.save(queue, flush),
            None => Ok(()),
        }
    }
}

struct QueueFile {
    who: String,
    path: PathBuf,
    written: u64,
    position: u64,
    damaged: bool,
}

impl QueueFile {
    /// A missing file may mean the old app wrote the queue. A cleared or damaged file takes precedence
    /// over the old one, so a queue the listener cleared cannot come back from queue.json.
    fn open(folder: &Path, who: String) -> (Self, Queue) {
        let path = folder.join("queues").join(format!("{}.json", crate::kept::key(&who)));
        let (back, damaged) = match fs::read_to_string(&path) {
            Ok(text) => {
                let queue = restore(&text, &who);
                let damaged = queue.is_none();
                (queue, damaged)
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let old = fs::read_to_string(folder.join("queue.json")).ok();
                (old.and_then(|text| restore(&text, &who)), false)
            }
            Err(_) => (None, true),
        };
        let queue = back.unwrap_or_default();
        // The initial state, even an empty queue after a failed read, is not a change.
        let written = queue.standing();
        (Self { who, path, written, position: queue.position, damaged }, queue)
    }

    /// Release the player's lock before touching the disk. A failed write stays due for the next tick.
    fn save(&mut self, queue: &Mutex<Queue>, flush: bool) -> io::Result<()> {
        let (standing, position, text) = {
            let queue = queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let standing = queue.standing();
            let moved = queue.position != self.position;
            let due = flush || queue.position == 0 || queue.position.abs_diff(self.position) >= 30;
            if self.written == standing && !(moved && due) {
                return Ok(());
            }
            (standing, queue.position, queue.keep(&self.who))
        };
        fs::create_dir_all(self.path.parent().unwrap())?;
        let beside = self.path.with_extension("json.new");
        fs::write(&beside, text)?;
        if self.damaged {
            // Preserve the original bytes before replacing the name. Never overwrite a previous backup.
            for n in 1.. {
                match fs::hard_link(&self.path, self.path.with_extension(format!("json.damaged-{n}"))) {
                    Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                    result => result?,
                }
                break;
            }
            self.damaged = false;
        }
        fs::rename(beside, &self.path)?;
        self.written = standing;
        self.position = position;
        Ok(())
    }
}
