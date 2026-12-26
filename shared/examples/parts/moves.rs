//! Covers that move, as Atlas gives them. None does unless `PRETEND_MOVES` names its album, with how it comes:
//! "al-1 al-2:late al-3:refused al-4:damaged al-5:broken al-6:small". Late takes a second and a half, refused does not come
//! the first time, damaged can't be played the first time, broken never can, and of small there is no large one.

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use crate::common::{Call, Reply};

static WHICH: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    let told = std::env::var("PRETEND_MOVES").unwrap_or_default();
    told.split_whitespace().map(|one| one.split_once(':').unwrap_or((one, ""))).map(|(album, how)| (album.to_string(), how.to_string())).collect()
});

/// Whether this album's cover moves.
pub fn moves(album: &str) -> bool {
    WHICH.contains_key(album)
}

/// How often the beginning of each large one was asked for.
pub struct Moves(Mutex<BTreeMap<String, u32>>);

impl Moves {
    pub fn new() -> Moves {
        Moves(Mutex::new(BTreeMap::new()))
    }

    pub fn answer(&self, call: &Call, files: &BTreeMap<String, Vec<u8>>) -> Option<Reply> {
        let album = call.path.strip_prefix("/atlas/live/a-")?.strip_suffix(".mp4")?;
        let nothing = || Reply::page(404, "application/json", br#"{"error":"not found"}"#);
        let Some(how) = WHICH.get(album) else { return Some(nothing()) };
        let give = |bytes: &[u8]| {
            let mut reply = Reply::file(call, "video/mp4", bytes);
            reply.more.push(("ETag", "\"1-1\"".to_string()));
            Some(reply)
        };
        if call.param("s").is_some() {
            return give(&files["moves-small.mp4"]);
        }
        let begins = call.header("range").is_some_and(|range| range.starts_with("bytes=0-"));
        let times = {
            let mut asked = self.0.lock().unwrap();
            let times = asked.entry(album.to_string()).or_default();
            *times += u32::from(begins);
            *times
        };
        match how.as_str() {
            "small" => Some(nothing()),
            "late" => {
                if begins {
                    std::thread::sleep(Duration::from_millis(1500));
                }
                give(&files["moves-large.mp4"])
            }
            "refused" if times == 1 => Some(Reply::page(500, "application/json", br#"{"error":"Atlas is busy."}"#)),
            "broken" => give(&damaged(&files["moves-large.mp4"])),
            "damaged" if times == 1 => give(&damaged(&files["moves-large.mp4"])),
            _ => give(&files["moves-large.mp4"]),
        }
    }
}

/// The same boxes with nothing right in them.
pub fn damaged(whole: &[u8]) -> Vec<u8> {
    let (mut out, mut at) = (whole.to_vec(), 0);
    while at + 8 <= out.len() {
        let long = u32::from_be_bytes([out[at], out[at + 1], out[at + 2], out[at + 3]]) as usize;
        let end = if long < 8 { out.len() } else { (at + long).min(out.len()) };
        if &out[at + 4..at + 8] != b"ftyp" {
            out[at + 8..end].fill(0x5a);
        }
        at = end;
    }
    out
}
