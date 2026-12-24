//! Covers that move. Atlas keeps a video of each of Apple Music's moving covers, Apple's own at the best quality it
//! has: up to 2160 px, 10 to 80 MB (`live_video` in its server). And the same small, 600 px and 1 to 3 MB
//! (`live_clip`), for wherever a cover is not drawn large. This says which album has one, fetches the video once, and
//! keeps it.
//!
//! They come from Atlas and never from Navidrome, which has them as moving pictures that can't be held still
//! (`still`). A page is given `media://localhost/moving/<file>`, or `/moving/small/<file>`, and only once all of the
//! file is here. The files are fetched a part at a time, so a song goes first, and a large one that nobody waits for any
//! more is let go.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};

use crate::atlas::{self, Got};
use crate::looks;
use crate::media::{Answer, Desk};
use crate::shelf::{self, held};
use crate::subsonic::Server;

/// The most a video may weigh: 200 MB, which is also Atlas's limit.
const MOST: u64 = 200 * 1024 * 1024;
/// How much room they may take together: 2 GB. The one that was shown the longest ago goes first.
const ROOM: u64 = 2 * 1024 * 1024 * 1024;
/// How long the list of who has one is believed: it changes when an album is added.
const LIST_GOOD: Duration = Duration::from_secs(3600);
/// Where the list is kept.
const LIST: &str = "albums.json";
/// Where the small ones are kept, in the folder of the large ones.
const SMALL: &str = "small";
/// The places in a row of Atlas's list of albums (docs/PROJECT.md): its own key, Navidrome's id, and whether the
/// cover moves.
const KEY: usize = 0;
const NAVIDROME: usize = 13;
const MOVES: usize = 17;

/// Atlas's key of each album whose cover moves, by Navidrome's id.
type Albums = BTreeMap<String, String>;

#[derive(Default)]
pub struct Moving {
    dir: OnceLock<PathBuf>,
    /// The list, whose it is (the server's address), and when it came.
    list: Mutex<Option<(String, Instant, Arc<Albums>)>>,
    /// The album whose large one was asked for last.
    newest: Mutex<String>,
    large: Size,
    small: Size,
    /// The room there is, when it is not `ROOM`.
    room: OnceLock<u64>,
}

/// What is known of the videos of one size.
#[derive(Default)]
struct Size {
    /// The albums whose video was compared with Atlas's since the app was opened.
    current: Mutex<BTreeSet<String>>,
    /// One is fetched at a time.
    turn: Mutex<()>,
}

impl Moving {
    /// Keeps what is fetched in this folder. Without one, no cover moves.
    pub fn open(&self, dir: PathBuf) {
        let _ = fs::create_dir_all(dir.join(SMALL));
        let _ = self.dir.set(dir);
    }

    /// The same, with less room (for the tests).
    pub fn with_room(&self, dir: PathBuf, room: u64) {
        let _ = self.room.set(room);
        self.open(dir);
    }

    /// The file with the moving cover of the album with this id of Navidrome's, all of it here, or none when its
    /// cover stands still. A failure is a sentence for the record: the still cover is there.
    pub fn of(&self, server: &Server, desk: &Desk, album: &str) -> Result<Option<String>, String> {
        let Some(key) = self.list(server)?.get(album).cloned() else { return Ok(None) };
        held(&self.newest).clone_from(&key);
        self.fetched(server, desk, &key, false)
    }

    /// The same, small: `small/<file>`. All that are asked for come, one after the other.
    pub fn small(&self, server: &Server, desk: &Desk, album: &str) -> Result<Option<String>, String> {
        let Some(key) = self.list(server)?.get(album).cloned() else { return Ok(None) };
        Ok(self.fetched(server, desk, &key, true)?.map(|name| format!("{SMALL}/{name}")))
    }

    /// The albums whose covers move: Navidrome's ids.
    pub fn albums(&self, server: &Server) -> Result<Value, String> {
        Ok(self.list(server)?.keys().map(String::as_str).collect())
    }

    /// The folder with the videos of one size.
    fn folder(&self, small: bool) -> Option<PathBuf> {
        self.dir.get().map(|dir| if small { dir.join(SMALL) } else { dir.clone() })
    }

    fn fetched(&self, server: &Server, desk: &Desk, key: &str, small: bool) -> Result<Option<String>, String> {
        let dir = self.folder(small).ok_or("There is no folder to keep moving covers in.")?;
        let size = if small { &self.small } else { &self.large };
        let key = key.to_string();
        let _mine = held(&size.turn);
        let kept = self.kept(small).into_iter().find(|name| key_of(name) == Some(&key));
        if let Some(name) = kept.as_ref().filter(|_| !server.line().up || held(&size.current).contains(&key)) {
            shown(&dir.join(name));
            return Ok(kept);
        }
        let part = dir.join("coming.part");
        let wanted = || small || *held(&self.newest) == key;
        let name = match atlas::bring(server, desk, &format!("/live/{key}.mp4{}", if small { "?s=1" } else { "" }), kept.as_deref().and_then(tag_of), &part, MOST, &wanted) {
            Ok(Got::Same) => kept,
            Ok(Got::New(tag)) => {
                let name = format!("{key}.{tag}.mp4");
                if !is_a_file(&name) || !is_a_video(&part) {
                    let _ = fs::remove_file(&part);
                    return Err("Atlas sent something else than a moving cover.".to_string());
                }
                fs::rename(&part, dir.join(&name)).map_err(|why| format!("The moving cover could not be kept: {why}."))?;
                if let Some(old) = kept.filter(|old| *old != name) {
                    let _ = fs::remove_file(dir.join(old));
                }
                self.make_room(&name, small);
                Some(name)
            }
            // Atlas has not made it yet. It is asked again the next time.
            Ok(Got::Nothing) => return Ok(None),
            // What is kept will do.
            Err(why) => return kept.map(Some).ok_or(why),
        };
        if let Some(name) = &name {
            shown(&dir.join(name));
        }
        held(&size.current).insert(key);
        Ok(name)
    }

    /// Answers a page's player: `/moving/<file>` or `/moving/small/<file>`, the part it asks for, from what is kept.
    pub fn answer(&self, path: &str, range: Option<&str>) -> Answer {
        let name = path.strip_prefix("/moving/");
        let small = name.and_then(|name| name.strip_prefix("small/"));
        let kept = small.or(name).filter(|name| is_a_file(name)).zip(self.folder(small.is_some())).and_then(|(name, dir)| looks::piece(&dir.join(name), range).ok());
        kept.unwrap_or_else(|| looks::refused(404, "There is no such moving cover."))
    }

    /// Lets go of the ones that were shown the longest ago until the others fit. The one just fetched stays.
    fn make_room(&self, new: &str, small: bool) {
        let Some(dir) = self.folder(small) else { return };
        let mut files: Vec<_> = self.kept(small).into_iter().filter_map(|name| fs::metadata(dir.join(&name)).ok().map(|about| (name == new, about.modified().ok(), about.len(), name))).collect();
        files.sort_by(|one, other| (other.0, other.1).cmp(&(one.0, one.1)));
        let mut taken = 0;
        for (is_new, _, size, name) in files {
            taken += size;
            if taken > *self.room.get_or_init(|| ROOM) && !is_new {
                let _ = fs::remove_file(dir.join(name));
            }
        }
    }

    fn kept(&self, small: bool) -> Vec<String> {
        let files = self.folder(small).and_then(|dir| fs::read_dir(dir).ok());
        files.into_iter().flatten().flatten().filter_map(|file| file.file_name().into_string().ok()).filter(|name| is_a_file(name)).collect()
    }

    /// Who has one: from Atlas, or as it was kept when Atlas can't be asked.
    fn list(&self, server: &Server) -> Result<Arc<Albums>, String> {
        let mut known = held(&self.list);
        if let Some((address, came, list)) = &*known
            && address == server.address()
            && came.elapsed() < LIST_GOOD
        {
            return Ok(list.clone());
        }
        let file = self.dir.get().map(|dir| dir.join(LIST)).unwrap_or_default();
        let asked = if server.line().up { atlas::get_with_timeout(server, "/api/lib", shelf::WAIT) } else { Err("Navidrome can't be reached.".to_string()) };
        let list = match asked.and_then(|library| who(&library).ok_or_else(|| "Atlas answered, but not with its albums.".to_string())) {
            Ok(list) => {
                let _ = shelf::put(&file, json!({"from": server.address(), "albums": list}).to_string().as_bytes());
                // An empty list says nothing: Atlas may only just have started.
                for small in [false, true].into_iter().filter(|_| !list.is_empty()) {
                    for name in self.kept(small).iter().filter(|name| !list.values().any(|key| key_of(name) == Some(key))) {
                        let _ = fs::remove_file(self.folder(small).unwrap_or_default().join(name));
                    }
                }
                list
            }
            Err(why) => {
                let kept: Option<Value> = fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
                let kept = kept.filter(|kept| kept["from"] == server.address()).ok_or(why)?;
                serde_json::from_value(kept["albums"].clone()).map_err(|_| "The list of moving covers that was kept can't be read.".to_string())?
            }
        };
        let list = Arc::new(list);
        *known = Some((server.address().to_string(), Instant::now(), list.clone()));
        Ok(list)
    }
}

/// True for a path that is answered here.
pub fn is_moving(path: &str) -> bool {
    path.starts_with("/moving/")
}

fn who(library: &Value) -> Option<Albums> {
    let text = |row: &Value, at: usize| row[at].as_str().filter(|text| !text.is_empty()).map(str::to_string);
    let moves = library["albums"].as_array()?.iter().filter(|row| row[MOVES] == 1);
    Some(moves.filter_map(|row| Some((text(row, NAVIDROME)?, text(row, KEY).filter(|key| is_plain(key))?))).collect())
}

/// A file is called by Atlas's key of the album and Atlas's mark of the picture: "a437.67a1f0c2-1fe0a4.mp4".
/// Nothing else is ever written, read or deleted.
fn is_a_file(name: &str) -> bool {
    key_of(name).is_some() && tag_of(name).is_some()
}

fn key_of(name: &str) -> Option<&str> {
    name.split('.').next().filter(|key| is_plain(key))
}

fn tag_of(name: &str) -> Option<&str> {
    let mut parts = name.split('.').skip(1);
    let tag = parts.next().filter(|tag| is_plain(tag))?;
    (parts.next() == Some("mp4") && parts.next().is_none()).then_some(tag)
}

/// Marks a file as shown now.
pub(crate) fn shown(path: &Path) {
    if let Ok(file) = fs::File::options().append(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

/// An MP4 says what it is in its first box.
fn is_a_video(path: &Path) -> bool {
    let mut first = [0; 8];
    fs::File::open(path).and_then(|mut file| file.read_exact(&mut first)).is_ok() && first[4..] == *b"ftyp"
}

fn is_plain(part: &str) -> bool {
    (1..=64).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
