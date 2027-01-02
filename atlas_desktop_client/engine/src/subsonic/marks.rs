//! Which picture an album has, as far as Navidrome's numbers of its covers tell.
//!
//! An album's cover is called "al-<album>_<mark>", and with another picture it has another mark: another address, so that
//! nothing that was kept of the old one is shown again, on any device. A song's cover, "dc-<album>:1", has none, and nor have
//! the covers in Navidrome's own lists, "al-<album>". From when an album is seen with another mark than before, theirs
//! have it too. Navidrome takes it, and reads nothing in it.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::shelf;
use crate::source::lock;

/// How many discs of an album are looked after (`covers`).
const DISCS: usize = 12;

#[derive(Default)]
pub struct Marks {
    file: OnceLock<PathBuf>,
    /// The mark of each album, and whether it had another one before.
    known: Mutex<BTreeMap<String, (String, bool)>>,
    /// Something was learnt that is not written down yet.
    new: AtomicBool,
}

impl Marks {
    /// Reads what is kept in this file, and keeps it there.
    pub fn open(&self, file: PathBuf) {
        *lock(&self.known) = fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        let _ = self.file.set(file);
    }

    /// Writes down what was learnt since the last time.
    pub fn keep(&self) {
        let Some(file) = self.file.get().filter(|_| self.new.swap(false, Ordering::SeqCst)) else { return };
        // One that can't be written is tried again with the next one that is learnt.
        if let Err(why) = serde_json::to_vec(&*lock(&self.known)).map_err(Into::into).and_then(|text| shelf::put(file, &text)) {
            eprintln!("The marks of the covers could not be kept for next time: {why}");
        }
    }

    /// Learns an album's mark from its cover.
    pub(super) fn hear(&self, cover: &str) {
        let Some((album, mark)) = cover.strip_prefix("al-").and_then(|rest| rest.rsplit_once('_')) else { return };
        let mut known = lock(&self.known);
        match known.get_mut(album) {
            Some((was, _)) if was == mark => return,
            Some(one) => *one = (mark.to_string(), true),
            None => drop(known.insert(album.to_string(), (mark.to_string(), false))),
        }
        self.new.store(true, Ordering::SeqCst);
    }

    /// A cover's number, with its album's mark when it has none and needs one.
    pub(crate) fn on(&self, cover: String) -> String {
        let album = cover.strip_prefix("al-").or_else(|| cover.strip_prefix("dc-")).filter(|rest| !rest.contains('_')).map(|rest| rest.split(':').next().unwrap_or(rest));
        match album.and_then(|album| lock(&self.known).get(album).cloned()) {
            Some((mark, true)) => format!("{cover}_{mark}"),
            _ => cover,
        }
    }

    /// The numbers an album's covers go by now, as far as they are known: its own and its discs'.
    pub fn covers(&self, album: &str) -> Vec<String> {
        let own = self.of(album).map(|mark| format!("al-{album}_{mark}"));
        own.into_iter().chain([format!("al-{album}")]).chain((1..=DISCS).map(|disc| self.on(format!("dc-{album}:{disc}")))).collect()
    }

    /// No album has this number any more.
    pub fn forget(&self, album: &str) {
        if lock(&self.known).remove(album).is_some() {
            self.new.store(true, Ordering::SeqCst);
        }
    }

    /// The album's mark, when it is known.
    pub(crate) fn of(&self, album: &str) -> Option<String> {
        lock(&self.known).get(album).map(|(mark, _)| mark.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_songs_cover_gets_the_mark_once_its_album_has_another_picture() {
        let marks = Marks::default();
        let on = |cover: &str| marks.on(cover.to_string());
        marks.hear("al-A_1");
        assert_eq!(["dc-A:1", "al-A", "al-A_1", "dc-B:1", "pl-A", "c-3"].map(on), ["dc-A:1", "al-A", "al-A_1", "dc-B:1", "pl-A", "c-3"], "nothing changed");
        marks.hear("al-A_2");
        marks.hear("al-A_2");
        assert_eq!(["dc-A:1", "dc-A:2", "al-A", "al-A_2", "dc-B:1"].map(on), ["dc-A:1_2", "dc-A:2_2", "al-A_2", "al-A_2", "dc-B:1"]);
        // The old picture again: never the plain name, under which the new one may have been kept.
        marks.hear("al-A_1");
        assert_eq!(on("dc-A:1"), "dc-A:1_1");
        assert_eq!((marks.of("A").as_deref(), marks.of("B")), (Some("1"), None));
    }

    #[test]
    fn they_are_there_the_next_time() {
        let dir = std::env::temp_dir().join(format!("atlas-marks-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let open = || {
            let marks = Marks::default();
            marks.open(dir.join("covers.json"));
            marks
        };
        let marks = open();
        ["al-A_1", "al-A_2", "al-B_1"].iter().for_each(|cover| marks.hear(cover));
        marks.keep();
        let again = open();
        assert_eq!([again.on("dc-A:1".into()), again.on("dc-B:1".into())], ["dc-A:1_2", "dc-B:1"]);
        fs::remove_dir_all(dir).unwrap();
    }
}
