//! Covers that move. Atlas keeps a video of each of Apple Music's moving covers, Apple's own at the best quality it
//! has: up to 2160 px, 10 to 80 MB (`live_video` in its server). And the same small, 600 px and 1 to 3 MB
//! (`live_clip`), for wherever a cover is not drawn large. This says which album has one, fetches the video once, and
//! keeps it.
//!
//! They come from Atlas and never from Navidrome, which has them as moving pictures that can't be held still
//! (`still`). A page is given `media://localhost/moving/<file>`, or `/moving/small/<file>`, and only once all of the
//! file is here. The files are fetched a part at a time, so a song goes first. A large one that nobody waits for any more
//! stops where it is, and goes on from there the next time.
//!
//! The small one of an album that is downloaded lies with the download (`stay`), so that it moves without a connection too. A
//! large one never does.
//!
//! A file that was damaged on this computer would stand still for good, since Atlas still has the same one: so each is
//! looked over once whenever the app is opened, and one that a page can't play is fetched anew (`anew`).

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use crate::album::{Done, Moved};
use crate::atlas::{self, File, Got};
use crate::looks;
use crate::media::{Answer, Desk};
use crate::shelf::{self, Lists, held};
use crate::subsonic::Server;

/// The most a video may weigh: 200 MB, which is also Atlas's limit.
const MOST: u64 = 200 * 1024 * 1024;
/// How much room they may take together: 2 GB. The one that was shown the longest ago goes first.
const ROOM: u64 = 2 * 1024 * 1024 * 1024;
/// How long the list of who has one is believed: it changes when an album is added.
const LIST_GOOD: Duration = Duration::from_secs(3600);
/// For how long after an album got another cover or another number Atlas may not know of it, in seconds: it looks through the library
/// again, and then makes the videos anew. Meanwhile it is asked this often.
const LAGS: i64 = 20 * 60;
pub const LIST_SOON: Duration = Duration::from_secs(15);
/// No longer before it is in its place than this, in seconds, a moving cover is made on the NAS.
const MAKES: i64 = 10 * 60;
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
    list: Lists<Albums>,
    /// The files that were fetched anew since the app was opened, because a page could not play them.
    renewed: Mutex<BTreeSet<String>>,
    /// The albums that have another cover or another number since a while ago, by Navidrome's id.
    turned: Mutex<BTreeMap<String, Turned>>,
    /// The album whose large one was asked for last.
    newest: Mutex<String>,
    /// How far the last large one is that was fetched: its album, how much of it is here, and how much there is.
    far: Mutex<(String, u64, u64)>,
    large: Size,
    small: Size,
    /// The room there is, when it is not `ROOM`.
    room: OnceLock<u64>,
    /// Where the small ones lie that belong to a download.
    good: OnceLock<PathBuf>,
}

/// What was done to an album that Atlas may not know of yet.
#[derive(Debug, Clone, Default)]
struct Turned {
    /// The numbers it had before.
    before: Vec<String>,
    /// Whether its cover moves now. None when it has the cover it had.
    moves: Option<bool>,
    /// When, in seconds since 1970.
    when: i64,
    /// When the cover was put in that was taken back, if that is what was done: the one from before it is there again.
    back: Option<i64>,
    /// Atlas's key of it, when its cover moved before.
    key: Option<String>,
}

impl Turned {
    /// Whether Atlas's video with this mark is of the cover the album had: of one made before, or after an Undo of the one that was made
    /// last.
    fn is_old(&self, tag: &str) -> bool {
        self.moves == Some(true) && self.back.map_or_else(|| made(tag) < self.when - MAKES, |put_in| made(tag) >= put_in - MAKES)
    }
}

/// When the cover was made that a video is of, in seconds since 1970, by Atlas's mark of it: "67a1f0c2-1fe0a4".
fn made(tag: &str) -> i64 {
    tag.split('-').next().and_then(|time| i64::from_str_radix(time, 16).ok()).unwrap_or(0)
}

fn clock() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// What is known of the videos of one size.
#[derive(Default)]
struct Size {
    /// The albums whose video was compared with Atlas's since the app was opened.
    current: Mutex<BTreeSet<String>>,
    /// The albums whose video is looked for or fetched now. One that hangs keeps no other waiting.
    busy: Mutex<BTreeSet<String>>,
    free: Condvar,
}

/// An album's turn among the videos of one size, until this is dropped.
struct Turn<'a>(&'a Size, &'a str);

impl Size {
    fn turn<'a>(&'a self, key: &'a str) -> Turn<'a> {
        let mut busy = held(&self.busy);
        while !busy.insert(key.to_string()) {
            busy = self.free.wait(busy).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        Turn(self, key)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        held(&self.0.busy).remove(self.1);
        self.0.free.notify_all();
    }
}

impl Moving {
    /// Keeps what is fetched in this folder. Without one, no cover moves.
    pub fn open(&self, dir: PathBuf) {
        let _ = fs::create_dir_all(dir.join(SMALL));
        // Where one was put as it came until Dec 25, 2026.
        for old in [dir.join("coming.part"), dir.join(SMALL).join("coming.part")] {
            let _ = fs::remove_file(old);
        }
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

    /// How much of the large one that was asked for last is here, and how much there is, while it comes. For the record.
    pub fn far(&self) -> Option<(u64, u64)> {
        let newest = held(&self.newest).clone();
        let far = held(&self.far);
        (far.0 == newest && far.1 < far.2).then_some((far.1, far.2))
    }

    /// The same, small: `small/<file>`. All that are asked for come, the last one first.
    pub fn small(&self, server: &Server, desk: &Desk, album: &str) -> Result<Option<String>, String> {
        let Some(key) = self.list(server)?.get(album).cloned() else { return Ok(None) };
        Ok(self.fetched(server, desk, &key, true)?.map(|name| format!("{SMALL}/{name}")))
    }

    /// Lets go of a file that a page could not play, and fetches it again: the file, or none when that was done already
    /// since the app was opened. Then it is not the copy.
    pub fn anew(&self, server: &Server, desk: &Desk, file: &str) -> Result<Option<String>, String> {
        let (small, name) = file.strip_prefix("small/").map_or((false, file), |name| (true, name));
        let Some(key) = key_of(name).filter(|_| is_a_file(name)) else { return Ok(None) };
        if !server.line().up {
            return Err("It is fetched anew when Navidrome can be reached.".to_string());
        }
        if !held(&self.renewed).insert(file.to_string()) {
            return Ok(None);
        }
        let size = if small { &self.small } else { &self.large };
        {
            let _mine = size.turn(key);
            held(&size.current).remove(key);
            let _ = fs::remove_file(self.place(small, name).unwrap_or_default());
        }
        if !small {
            *held(&self.newest) = key.to_string();
        }
        Ok(self.fetched(server, desk, key, small)?.map(|name| if small { format!("{SMALL}/{name}") } else { name }))
    }

    /// An album has another number now, or another cover: then `moves` says whether that one moves. The video of the old one goes, and
    /// the one Atlas still has of it is not taken for the new one.
    pub fn changed(&self, server: &Server, moved: &Moved, moves: Option<bool>, done: &Done) {
        let (before, id) = (moved.before.to_string(), moved.id.to_string());
        let key = self.list(server).ok().and_then(|list| list.get(&before).or_else(|| list.get(&id)).cloned());
        for dir in [&self.dir, &self.good].into_iter().filter_map(OnceLock::get) {
            moved.in_file(&dir.join(LIST));
        }
        let mut one = held(&self.turned).remove(&before).unwrap_or_default();
        one.before.push(before);
        if one.moves.is_none() || moves.is_some() {
            one.when = done.when;
        }
        if moves.is_some() {
            (one.moves, one.back) = (moves, done.back);
            for (key, small) in key.iter().flat_map(|key| [(key, false), (key, true)]) {
                let size = if small { &self.small } else { &self.large };
                let _mine = size.turn(key);
                // (one that is of the new cover already is found to be when Atlas is asked)
                held(&size.current).remove(key);
                for name in self.kept(small).iter().chain(&self.begun(small)).filter(|name| key_of(name) == Some(key) && clock() - done.when < LAGS) {
                    let _ = fs::remove_file(self.place(small, name).unwrap_or_default());
                }
            }
            one.key = key;
        }
        held(&self.turned).insert(id, one);
        self.list.ends(LIST_SOON);
    }

    /// Whether the moving cover that an album has now is still to come from Atlas, as far as is known.
    pub fn is_to_come(&self, id: &str) -> bool {
        held(&self.turned).get(id).is_some_and(|one| one.moves == Some(true) && clock() - one.when < LAGS)
    }

    /// Asks Atlas whether it has come.
    pub fn has_come(&self, server: &Server, id: &str) -> bool {
        let key = self.list(server).ok().and_then(|list| list.get(id).cloned());
        // (the small one is made last)
        key.is_some_and(|key| self.tag(server, &key, true).is_ok_and(|tag| tag.is_some_and(|tag| !self.is_old(&key, &tag))))
    }

    fn is_old(&self, key: &str, tag: &str) -> bool {
        held(&self.turned).values().any(|one| one.key.as_deref() == Some(key) && clock() - one.when < LAGS && one.is_old(tag))
    }

    /// The mark of the video that Atlas has now, or none when it has none.
    fn tag(&self, server: &Server, key: &str, small: bool) -> Result<Option<String>, String> {
        let agent = crate::subsonic::agent(server.address(), shelf::WAIT);
        Ok(match atlas::part(&agent, server, &address(key, small), None, 0, 0).map_err(|why| why.to_string())? {
            atlas::Part::Of(.., tag) => Some(tag),
            _ => None,
        })
    }

    /// Atlas's list as it is for the albums that were changed since it looked, and whether it knows of all of them.
    fn as_turned(&self, list: &Albums) -> (Albums, bool) {
        let mut turned = held(&self.turned);
        turned.retain(|_, one| clock() - one.when < LAGS);
        if turned.is_empty() {
            return (list.clone(), true);
        }
        let (mut list, mut knows) = (list.clone(), true);
        for (id, one) in turned.iter() {
            for key in one.before.iter().filter(|before| *before != id).filter_map(|before| list.remove(before)).collect::<Vec<_>>() {
                knows = false;
                list.entry(id.clone()).or_insert(key);
            }
            match one.moves {
                Some(false) => knows &= list.remove(id).is_none(),
                Some(true) => knows &= list.contains_key(id),
                None => {}
            }
        }
        (list, knows)
    }

    /// The albums whose covers move: Navidrome's ids.
    pub fn albums(&self, server: &Server) -> Result<Value, String> {
        Ok(self.list(server)?.keys().map(String::as_str).collect())
    }

    /// The folder with the videos of one size.
    fn folder(&self, small: bool) -> Option<PathBuf> {
        self.dir.get().map(|dir| if small { dir.join(SMALL) } else { dir.clone() })
    }

    /// Where a video is.
    fn place(&self, small: bool, name: &str) -> Option<PathBuf> {
        let good = self.good.get().filter(|_| small).map(|dir| dir.join(name));
        good.filter(|path| path.exists()).or_else(|| Some(self.folder(small)?.join(name)))
    }

    /// Has a folder for the small ones that belong to a download.
    pub(crate) fn keep_in(&self, dir: PathBuf) {
        let _ = self.good.set(dir);
    }

    /// The small one of an album comes, and lies with the downloads from now on. Whether the album has one.
    pub(crate) fn stay(&self, server: &Server, desk: &Desk, album: &str) -> Result<bool, String> {
        let Some(file) = self.small(server, desk, album)? else { return Ok(false) };
        let (name, good) = (file.strip_prefix("small/").unwrap_or(&file), self.good.get().ok_or("There is no folder for downloads.")?);
        let moved = || {
            fs::create_dir_all(good)?;
            // Who has one, for a time when nobody can be asked.
            let _ = self.dir.get().map(|dir| fs::copy(dir.join(LIST), good.join(LIST)));
            let from = self.place(true, name).ok_or(std::io::ErrorKind::NotFound)?;
            if from.starts_with(good) { Ok(()) } else { fs::rename(from, good.join(name)) }
        };
        moved().map(|()| true).map_err(|why: std::io::Error| format!("The moving cover could not be kept: {why}."))
    }

    /// Of the small ones that lie with the downloads only those of these albums are needed any longer.
    pub(crate) fn only(&self, server: &Server, albums: &HashSet<&str>) {
        let Some(good) = self.good.get() else { return };
        if albums.is_empty() {
            let _ = fs::remove_dir_all(good);
            held(&self.small.current).clear();
            return;
        }
        let Some(list) = self.known(server) else { return };
        let keys: HashSet<&str> = list.iter().filter(|(album, _)| albums.contains(album.as_str())).map(|(_, key)| key.as_str()).collect();
        for (name, key) in names_in(good).iter().filter_map(|name| Some((name, key_of(name)?))).filter(|(_, key)| !keys.contains(key)) {
            held(&self.small.current).remove(key);
            let _ = fs::remove_file(good.join(name));
        }
    }

    /// The albums whose small one lies there.
    pub(crate) fn staying(&self, server: &Server) -> HashSet<String> {
        let names = self.good.get().map(|good| names_in(good)).unwrap_or_default();
        let keys: HashSet<&str> = names.iter().filter(|name| is_a_file(name)).filter_map(|name| key_of(name)).collect();
        self.known(server).into_iter().flatten().filter(|(_, key)| keys.contains(key.as_str())).map(|(album, _)| album).collect()
    }

    /// How much room those take, in bytes.
    pub(crate) fn good_takes(&self) -> u64 {
        let files = self.good.get().and_then(|good| fs::read_dir(good).ok());
        files.into_iter().flatten().flatten().filter_map(|file| file.metadata().ok()).map(|about| about.len()).sum()
    }

    fn fetched(&self, server: &Server, desk: &Desk, key: &str, small: bool) -> Result<Option<String>, String> {
        let dir = self.folder(small).ok_or("There is no folder to keep moving covers in.")?;
        let size = if small { &self.small } else { &self.large };
        let _mine = size.turn(key);
        // (while Atlas may be making another one, it is asked each time)
        let known = held(&size.current).contains(key) && !held(&self.turned).values().any(|one| one.key.as_deref() == Some(key) && clock() - one.when < LAGS);
        // One that is not whole is as good as none.
        let place = |name: &str| self.place(small, name).unwrap_or_default();
        let kept = self.kept(small).into_iter().find(|name| key_of(name) == Some(key)).filter(|name| {
            let whole = known || is_a_video(&place(name));
            if !whole {
                let _ = fs::remove_file(place(name));
            }
            whole
        });
        if let Some(name) = kept.as_ref().filter(|_| known || !server.line().up) {
            shown(&place(name));
            return Ok(kept);
        }
        let no_video = || "Atlas sent something else than a moving cover.".to_string();
        let old = Cell::new(false);
        let begun = self.begun(small).into_iter().find(|name| key_of(name) == Some(key));
        let came = atlas::fetch(server, desk, &File {
            path: &address(key, small),
            most: MOST,
            have: kept.as_deref().and_then(tag_of),
            begun: begun.as_deref().and_then(tag_of),
            to: &|tag| {
                old.set(self.is_old(key, tag));
                Some(tag).filter(|tag| is_plain(tag) && !old.get()).map(|tag| dir.join(format!("{key}.{tag}.part"))).ok_or_else(no_video)
            },
            wanted: &|| small || *held(&self.newest) == key,
            far: &|here, total| {
                if !small {
                    *held(&self.far) = (key.to_string(), here, total);
                }
            },
        });
        let name = match came {
            Ok(Got::Same) => kept,
            Ok(Got::New(tag)) => {
                let (part, name) = (dir.join(format!("{key}.{tag}.part")), format!("{key}.{tag}.mp4"));
                if !is_a_video(&part) {
                    let _ = fs::remove_file(&part);
                    return Err(no_video());
                }
                // Where the one before was: it may belong to a download.
                let old = kept.map(|old| place(&old));
                let to = old.as_deref().and_then(Path::parent).unwrap_or(&dir).join(&name);
                fs::rename(&part, &to).map_err(|why| format!("The moving cover could not be kept: {why}."))?;
                if let Some(old) = old.filter(|old| *old != to) {
                    let _ = fs::remove_file(old);
                }
                self.make_room(&name, small);
                Some(name)
            }
            // Atlas has not made it yet. It is asked again the next time.
            Ok(Got::Nothing) => return Ok(None),
            // The album has another cover since, and the video of that one is still to come.
            Err(_) if old.get() => return Ok(None),
            // What is kept will do.
            Err(why) => return kept.map(Some).ok_or(why),
        };
        if let Some(name) = &name {
            shown(&place(name));
        }
        held(&size.current).insert(key.to_string());
        Ok(name)
    }

    /// Answers a page's player: `/moving/<file>` or `/moving/small/<file>`, the part it asks for, from what is kept.
    pub fn answer(&self, path: &str, range: Option<&str>) -> Answer {
        let name = path.strip_prefix("/moving/");
        let small = name.and_then(|name| name.strip_prefix("small/"));
        let kept = small.or(name).filter(|name| is_a_file(name)).and_then(|name| looks::piece(&self.place(small.is_some(), name)?, range).ok());
        kept.unwrap_or_else(|| looks::refused(404, "There is no such moving cover."))
    }

    /// Lets go of the ones that were shown the longest ago until the others fit, and of what has only begun as well. The
    /// one just fetched stays.
    fn make_room(&self, new: &str, small: bool) {
        let Some(dir) = self.folder(small) else { return };
        let mut files: Vec<_> = self.kept(small).into_iter().chain(self.begun(small)).filter_map(|name| fs::metadata(dir.join(&name)).ok().map(|about| (name == new, about.modified().ok(), about.len(), name))).collect();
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
        let good = self.good.get().filter(|_| small).map(|dir| names_in(dir)).unwrap_or_default();
        good.into_iter().chain(self.files(small, "mp4")).collect()
    }

    /// The ones of which a part is here.
    fn begun(&self, small: bool) -> Vec<String> {
        self.files(small, "part")
    }

    fn files(&self, small: bool, end: &str) -> Vec<String> {
        self.folder(small).map(|dir| names_in(&dir)).unwrap_or_default().into_iter().filter(|name| parts_of(name).is_some_and(|(.., its)| its == end)).collect()
    }

    /// Who has one: from Atlas, or as it was kept when Atlas can't be asked.
    fn list(&self, server: &Server) -> Result<Arc<Albums>, String> {
        let file = self.dir.get().map(|dir| dir.join(LIST)).unwrap_or_default();
        let asks = || -> Result<(Albums, Duration), String> {
            let list = who(&shelf::ask(server, "/api/lib")?).ok_or("Atlas answered, but not with its albums.")?;
            let (turned, knows) = self.as_turned(&list);
            let _ = shelf::put(&file, json!({"from": server.address(), "albums": turned}).to_string().as_bytes());
            // An empty list says nothing: Atlas may only just have started.
            for small in [false, true].into_iter().filter(|_| !list.is_empty()) {
                for name in self.kept(small).iter().chain(&self.begun(small)).filter(|name| !list.values().any(|key| key_of(name) == Some(key))) {
                    let _ = fs::remove_file(self.place(small, name).unwrap_or_default());
                }
            }
            Ok((list, if knows { LIST_GOOD } else { LIST_SOON }))
        };
        let list = self.list.of(server, asks, || self.known(server))?;
        Ok(Arc::new(self.as_turned(&list).0))
    }

    /// The list as it was kept: the one that is asked for, or the one with the downloads.
    fn known(&self, server: &Server) -> Option<Albums> {
        [&self.dir, &self.good].into_iter().filter_map(OnceLock::get).find_map(|dir| {
            let kept: Value = serde_json::from_slice(&fs::read(dir.join(LIST)).ok()?).ok()?;
            serde_json::from_value(kept["albums"].clone()).ok().filter(|_| kept["from"] == server.address())
        })
    }
}

/// The videos in a folder, and what has come of some.
fn names_in(dir: &Path) -> Vec<String> {
    fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|file| file.file_name().into_string().ok()).filter(|name| parts_of(name).is_some()).collect()
}

/// Where Atlas has the video of an album.
fn address(key: &str, small: bool) -> String {
    format!("/live/{key}.mp4{}", if small { "?s=1" } else { "" })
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

/// A file is called by Atlas's key of the album and Atlas's mark of the picture: "a437.67a1f0c2-1fe0a4.mp4", and with
/// "part" at its end while it comes. Nothing else is ever written, read or deleted.
fn is_a_file(name: &str) -> bool {
    parts_of(name).is_some_and(|(.., end)| end == "mp4")
}

fn parts_of(name: &str) -> Option<(&str, &str, &str)> {
    let (key, rest) = name.split_once('.')?;
    let (tag, end) = rest.split_once('.')?;
    (is_plain(key) && is_plain(tag)).then_some((key, tag, end))
}

fn key_of(name: &str) -> Option<&str> {
    parts_of(name).map(|(key, ..)| key)
}

fn tag_of(name: &str) -> Option<&str> {
    parts_of(name).map(|(_, tag, _)| tag)
}

/// Marks a file as shown now.
pub(crate) fn shown(path: &Path) {
    if let Ok(file) = fs::File::options().append(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

/// True for a whole MP4. It is a row of boxes, each with its length and its name: the first says what the file is, one
/// tells of the pictures and one has them, and the last ends where the file does.
fn is_a_video(path: &Path) -> bool {
    boxes(path).is_ok_and(|names| names.first().is_some_and(|name| name == b"ftyp") && [b"moov", b"mdat"].iter().all(|name| names.contains(name)))
}

/// The names of a file's boxes, when they fill it to its last byte.
fn boxes(path: &Path) -> std::io::Result<Vec<[u8; 4]>> {
    let mut file = fs::File::open(path)?;
    let (total, mut at, mut names) = (file.metadata()?.len(), 0, Vec::new());
    while at < total {
        file.seek(SeekFrom::Start(at))?;
        let (mut long, mut name) = ([0; 4], [0; 4]);
        file.read_exact(&mut long)?;
        file.read_exact(&mut name)?;
        let long = match u32::from_be_bytes(long) {
            // It goes to the end of the file.
            0 => total - at,
            // Its length did not fit.
            1 => {
                let mut long = [0; 8];
                file.read_exact(&mut long)?;
                u64::from_be_bytes(long)
            }
            long => u64::from(long),
        };
        if long < 8 || long > total - at || names.len() > 1000 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        names.push(name);
        at += long;
    }
    Ok(names)
}

fn is_plain(part: &str) -> bool {
    (1..=64).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
