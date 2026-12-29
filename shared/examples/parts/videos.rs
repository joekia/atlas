//! Music videos, as Atlas gives them. No song has one unless `PRETEND_VIDEOS` names it, with how it is:
//! "s-1 s-2:late s-3:gone s-4:broken s-5:another s-6:bare s-7:narrow s-8:long s-9:cut s-10:soon". Late takes a second and a half to begin, gone
//! is on the list and not in the folder, broken can't be played, another has a second one when the first is said to be
//! wrong, bare has no still, narrow is 4:3, long is a large file, cut is another cut of its song, and
//! soon is compared with its song only by the time it is asked for the third time.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use serde_json::{Value as Json, json};

use crate::common::{Call, Reply};

static WHICH: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
    let told = std::env::var("PRETEND_VIDEOS").unwrap_or_default();
    told.split_whitespace().map(|one| one.split_once(':').unwrap_or((one, ""))).map(|(song, how)| (song.to_string(), how.to_string())).collect()
});

/// The songs whose first video was said to be wrong.
pub struct Videos(Mutex<BTreeSet<String>>, Mutex<u32>);

impl Videos {
    pub fn new() -> Videos {
        Videos(Mutex::new(BTreeSet::new()), Mutex::new(0))
    }

    /// What Atlas says of a song's video, or null.
    fn of(&self, song: &str) -> Json {
        let Some(at) = WHICH.iter().position(|one| one.0 == song) else { return Json::Null };
        let (how, wrong) = (&WHICH[at].1, self.0.lock().unwrap().contains(song));
        if wrong && how != "another" {
            return Json::Null;
        }
        let (width, height) = if how == "narrow" { (960, 720) } else { (1280, 720) };
        json!({"name": format!("{}{:019}.mp4", if wrong { 'b' } else { 'a' }, at + 1), "called": format!("{song}.mp4"), "seconds": if how == "long" { 60.0 } else { 12.0 }, "width": width, "height": height,
            "at": if how == "cut" { json!([]) } else if how == "soon" && *self.1.lock().unwrap() < 3 { Json::Null } else { json!([[0.0, 0.0]]) }})
    }

    pub fn answer(&self, call: &Call, files: &BTreeMap<String, Vec<u8>>) -> Option<Reply> {
        let nothing = || Reply::page(404, "application/json", br#"{"error":"not found"}"#);
        let told = |file: Json| Reply::json(&json!({"file": file, "tube": null}).to_string());
        if call.path == "/atlas/api/videos" {
            let songs: BTreeMap<&str, &str> = WHICH.iter().filter(|one| !self.of(&one.0).is_null()).map(|one| (one.0.as_str(), "file")).collect();
            return Some(Reply::json(&json!({"mark": format!("v-{:?}", self.0.lock().unwrap()), "songs": songs, "left": []}).to_string()));
        }
        if let Some(song) = call.path.strip_prefix("/atlas/api/video/") {
            *self.1.lock().unwrap() += 1;
            return Some(told(self.of(song)));
        }
        if call.path == "/atlas/api/video" {
            let asked: Json = serde_json::from_slice(&call.body).unwrap_or_default();
            let song = asked["song"].as_str().unwrap_or_default().to_string();
            if asked["action"] == "wrong" { self.0.lock().unwrap().insert(song.clone()) } else { self.0.lock().unwrap().remove(&song) };
            return Some(told(self.of(&song)));
        }
        let name = call.path.strip_prefix("/atlas/videos/")?;
        let (stem, ending) = name.split_once('.')?;
        let Some((_, how)) = stem[1..].parse::<usize>().ok().and_then(|at| WHICH.get(at.checked_sub(1)?)) else { return Some(nothing()) };
        let second = stem.starts_with('b');
        if ending == "jpg" {
            return Some(if how == "bare" { nothing() } else { Reply::page(200, "image/jpeg", &files[if how == "narrow" { "video-narrow.jpg" } else { "video-wide.jpg" }]) });
        }
        let film = &files[match how.as_str() { "narrow" => "video-narrow.mp4", "long" => "video-long.mp4", _ => "video-wide.mp4" }];
        Some(match how.as_str() {
            "gone" => nothing(),
            "broken" => Reply::file(call, "video/mp4", &crate::moves::damaged(film)),
            "late" if !second => {
                std::thread::sleep(Duration::from_millis(1500));
                Reply::file(call, "video/mp4", film)
            }
            _ => Reply::file(call, "video/mp4", film),
        })
    }
}
