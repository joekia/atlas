//! How loud ATLAS was when it was last open. The next start is as loud.
//!
//! Joey, Dec 26, 2026: "I want the next update to remember the db setting set from last launch". Before that every start was
//! at full. So what is kept can only make a start quieter than it was, on any device: full is as loud as ATLAS gets, and a
//! device's own volume is never touched.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Value, json};

/// Where it is kept, and what is in there: nothing when the file is missing or says nothing that makes sense.
pub struct Loud {
    file: PathBuf,
    kept: Mutex<Option<u32>>,
}

impl Loud {
    pub fn open(file: PathBuf) -> Loud {
        let kept = fs::read_to_string(&file).ok().and_then(|text| read(&text));
        Loud { file, kept: Mutex::new(kept) }
    }

    /// In percent, as the player has it. Full when nothing is kept.
    pub fn at_start(&self) -> u32 {
        self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).unwrap_or(100)
    }

    /// Keeps it for the next start. Called every second and at the end, and writes only what is new.
    pub fn keep(&self, percent: u32) -> Result<(), String> {
        let mut kept = self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        // Nothing has to be written down of a volume that was never moved.
        if kept.unwrap_or(100) == percent {
            return Ok(());
        }
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder).map_err(|why| why.to_string())?;
        }
        // Beside it first: a computer that goes out in the middle leaves the old one whole.
        let beside = self.file.with_extension("new");
        fs::write(&beside, json!({"percent": percent}).to_string()).and_then(|()| fs::rename(&beside, &self.file)).map_err(|why| why.to_string())?;
        *kept = Some(percent);
        Ok(())
    }
}

fn read(text: &str) -> Option<u32> {
    let percent = serde_json::from_str::<Value>(text).ok()?["percent"].as_u64()?;
    u32::try_from(percent).ok().filter(|percent| *percent <= 100)
}
