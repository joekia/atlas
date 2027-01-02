//! Updates from GitHub: the app's pages while it runs, and the app itself for the next time it opens.
//!
//! The repository has a branch `updates` with one file that says what is newest, `update.json`, and the page
//! files it names. That file is signed on the NAS (`tools/publish.py`). The app holds the public half of the
//! key, so what is on GitHub is taken only when the NAS published it: a merge or a push there changes nothing.
//!
//! - **Pages** fit the Rust side they were written for, and no other. An update names it (`native`, worked out
//!   by `tools/native-id.py`). Pages for this app are fetched and wait until the page on show takes them
//!   (`show`). New pages must then say that they work (`alive`). When they don't, the ones before come back
//!   and that update is not shown again (`overdue`).
//! - **The app** is fetched as one file and waits until the app is closed. There is one for the Mac and one for Windows,
//!   and each takes its own. The part that knows the two systems is in `app/src/update.rs`. Putting one app in
//!   another's place is here (`exchange`), and so is going back to the app before when a new one does not get as far
//!   as its first page (`first_runs`).
//!
//! Nothing here opens a window or decides when a page is changed: the page does, at a quiet moment.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use aws_lc_rs::{digest, signature};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::browse::Json;
use crate::days;
use crate::subsonic;

/// The two apps that stand side by side: ATLAS, and ATLAS Canary, which gets what is new first, for Joey to try (Dec 27, 2026).
/// Each has a branch of its own, and takes only updates that name it. So neither can ever become the other. The two for the
/// Mac that are made in Swift (`swift/`) have no pages: what is new for them is always a whole app, and its Rust side goes by the
/// commit the app was built from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Release,
    Canary,
    Mac,
    MacCanary,
}

impl Channel {
    /// The one an app with this identifier takes. Whatever is not Canary is ATLAS.
    pub fn of(identifier: &str) -> Channel {
        [Channel::Canary, Channel::Mac, Channel::MacCanary].into_iter().find(|channel| identifier == channel.app()).unwrap_or(Channel::Release)
    }

    /// The app its updates name.
    pub fn app(self) -> &'static str {
        match self {
            Channel::Release => "local.atlas.desktop",
            Channel::Canary => "local.atlas.canary",
            Channel::Mac => "local.atlas.swift",
            Channel::MacCanary => "local.atlas.swift.canary",
        }
    }

    fn has_pages(self) -> bool {
        matches!(self, Channel::Release | Channel::Canary)
    }

    /// The branch on GitHub its updates are on.
    pub fn branch(self) -> &'static str {
        match self {
            Channel::Release => "updates",
            Channel::Canary => "canary",
            Channel::Mac => "mac",
            Channel::MacCanary => "mac-canary",
        }
    }
}

/// The way `update.json` is written. An app that meets a later one says that it can't read it.
const FORMAT: u64 = 1;
/// How long new pages have to say that they work.
pub const PATIENCE: Duration = Duration::from_secs(20);
/// How many times a new app may start without a page that works before the one before it comes back.
const STARTS: u32 = 2;

const MOST_WORDS: u64 = 1024 * 1024;
const MOST_FILE: u64 = 8 * 1024 * 1024;
const MOST_APP: u64 = 100 * 1024 * 1024;

/// What an update says of itself, once its signature has been checked.
#[derive(Debug, Clone, Deserialize)]
pub struct Update {
    app: String,
    /// Counts up by one with each update. One lower than the last one seen is an old one put back.
    pub number: u64,
    /// When it was published, as "2026-12-21T20:15:00-05:00".
    pub made: String,
    pub commit: String,
    /// What changed, in a line.
    pub title: String,
    /// The app's version, as "0.4.0". Updates from before Dec 29, 2026 don't say it.
    #[serde(default)]
    pub version: Option<String>,
    /// The Rust side its pages are for.
    pub native: String,
    /// The pages: each file's name, and the SHA-256 of what is in it.
    pages: BTreeMap<String, String>,
    /// The app with that Rust side, for the Mac and for Windows. Each is not there until it has been built.
    mac: Option<Build>,
    #[serde(default)]
    windows: Option<Build>,
}

/// The computer an app is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Computer {
    Mac,
    Windows,
}

impl Computer {
    /// The one this was built for. The NAS, where the tests run, counts as a Mac.
    pub const THIS: Computer = if cfg!(target_os = "windows") { Computer::Windows } else { Computer::Mac };
}

#[derive(Debug, Clone, Deserialize)]
struct Build {
    branch: String,
    path: String,
    sha256: String,
}

/// `update.json` as it stands on GitHub: the update's own words, and the signature over exactly those bytes.
#[derive(Deserialize)]
struct Envelope {
    update: String,
    signature: String,
}

/// Reads the `update.json` of this channel. An error is a sentence for the settings.
pub fn read(envelope: &[u8], key: &[u8], channel: Channel) -> Result<Update, String> {
    let not_one = |_| "What GitHub holds is not an update.".to_string();
    let envelope: Envelope = serde_json::from_slice(envelope).map_err(not_one)?;
    let signed = unhex(&envelope.signature)
        .is_some_and(|signature| signature::UnparsedPublicKey::new(&signature::ED25519, key).verify(envelope.update.as_bytes(), &signature).is_ok());
    if !signed {
        return Err("The update on GitHub is not signed by the NAS, so it was left alone.".to_string());
    }
    // Which way it is written is looked at first: a later way may have other parts.
    let words: Json = serde_json::from_str(&envelope.update).map_err(not_one)?;
    if words.get("format").and_then(Json::as_u64) != Some(FORMAT) {
        return Err("The update on GitHub is written in a way this app does not know. Install the newest app by hand.".to_string());
    }
    let update: Update = serde_json::from_value(words).map_err(not_one)?;
    if update.app != channel.app() {
        return Err("The update on GitHub is for another app.".to_string());
    }
    let sums = update.pages.values().chain([&update.mac, &update.windows].into_iter().flatten().map(|app| &app.sha256));
    if !update.pages.keys().all(|name| plain(name)) || !sums.into_iter().all(|sum| is_sum(sum)) || update.pages.contains_key("index.html") != channel.has_pages() {
        return Err("The update on GitHub is not whole.".to_string());
    }
    Ok(update)
}

/// True for a file's name that stays inside the folder of pages: "app.js", "fonts/plex.woff2".
fn plain(name: &str) -> bool {
    !name.is_empty() && name.split('/').all(|part| !part.is_empty() && !part.starts_with('.') && part.chars().all(|c| c.is_ascii_alphanumeric() || "._- ".contains(c)))
}

fn is_sum(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = text.trim().chars().map(|c| c.to_digit(16).map(|digit| digit as u8)).collect();
    let digits = digits.filter(|digits| digits.len().is_multiple_of(2))?;
    Some(digits.chunks(2).map(|pair| pair[0] << 4 | pair[1]).collect())
}

/// The public key as it is kept in the app: 64 hexadecimal digits.
pub fn public_key(text: &str) -> Option<Vec<u8>> {
    unhex(text).filter(|key| key.len() == 32)
}

/// The SHA-256 of some bytes, in hexadecimal.
pub fn sum(bytes: &[u8]) -> String {
    digest::digest(&digest::SHA256, bytes).as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Why looking for an update came to nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// GitHub can't be reached. Nothing is wrong: it is tried again.
    Offline,
    /// The key was refused.
    Refused,
    /// The key does not reach the repository, or nothing has been published yet. GitHub does not say which.
    Missing,
    /// GitHub wants to be left alone for so many seconds.
    Busy(u64),
    /// Anything else, as a sentence.
    Wrong(String),
}

impl Trouble {
    pub fn said(&self) -> String {
        match self {
            Trouble::Offline => "GitHub can't be reached. It is asked again in a moment.".to_string(),
            Trouble::Refused => "GitHub refused the key. It may have run out or been taken back. Make a new one and put it here.".to_string(),
            Trouble::Missing => "GitHub shows no updates to this key. Check that it may read the repository joekia/atlas.".to_string(),
            Trouble::Busy(seconds) => format!("GitHub asks to wait {} before the next look.", if *seconds < 90 { format!("{seconds} seconds") } else { format!("{} minutes", seconds.div_ceil(60)) }),
            Trouble::Wrong(why) => why.clone(),
        }
    }
}

/// The repository on GitHub, read with a key that can read it and nothing else.
pub struct Feed {
    agent: ureq::Agent,
    base: String,
    repo: String,
    key: String,
}

impl Feed {
    /// `base` is "https://api.github.com", `repo` is "joekia/atlas". None when the key has a character no key has.
    pub fn new(base: &str, repo: &str, key: &str) -> Option<Feed> {
        let key = key.trim();
        if key.is_empty() || !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return None;
        }
        Some(Feed { agent: subsonic::agent(base, Duration::from_secs(20)), base: base.to_string(), repo: repo.to_string(), key: key.to_string() })
    }

    /// One file of a branch. None when it is still the one `mark` was given for. With the file comes its own mark.
    fn file(&self, branch: &str, path: &str, mark: Option<&str>, most: u64) -> Result<Option<(Vec<u8>, Option<String>)>, Trouble> {
        let mut request = self
            .agent
            .get(format!("{}/repos/{}/contents/{path}?ref={branch}", self.base, self.repo))
            .header("Accept", "application/vnd.github.raw+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", format!("Bearer {}", self.key));
        if let Some(mark) = mark {
            request = request.header("If-None-Match", mark);
        }
        let mut response = request.call().map_err(|_| Trouble::Offline)?;
        let header = |name: &str| response.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_string);
        match response.status().as_u16() {
            200 => {}
            304 => return Ok(None),
            401 => return Err(Trouble::Refused),
            404 => return Err(Trouble::Missing),
            403 | 429 => {
                // Too many calls. A key that may not read this is a 403 too, and then nothing says how long to wait.
                let wait = header("retry-after").and_then(|text| text.parse().ok());
                let spent = header("x-ratelimit-remaining").as_deref() == Some("0");
                return Err(wait.map(Trouble::Busy).unwrap_or(if spent { Trouble::Busy(900) } else { Trouble::Refused }));
            }
            500.. => return Err(Trouble::Offline),
            status => return Err(Trouble::Wrong(format!("GitHub answered with HTTP {status}."))),
        }
        let mark = header("etag");
        // A line that drops in the middle is a line that dropped, and is tried again like any other.
        let bytes = response.body_mut().with_config().limit(most).read_to_vec().map_err(|_| Trouble::Offline)?;
        Ok(Some((bytes, mark)))
    }

    /// A file that must be exactly the one the update names.
    fn exact(&self, branch: &str, path: &str, sha256: &str, most: u64) -> Result<Vec<u8>, Trouble> {
        let (bytes, _) = self.file(branch, path, None, most)?.ok_or(Trouble::Offline)?;
        if sum(&bytes) == sha256 { Ok(bytes) } else { Err(Trouble::Wrong(format!("A part of the update did not arrive as it was published ({path}). Nothing was changed."))) }
    }
}

/// How long to wait before the next look. While the window is on show it is short: an update should be there
/// about as soon as it is published. A look that finds nothing new costs GitHub nothing.
pub fn rest(on_show: bool, trouble: Option<&Trouble>) -> Duration {
    Duration::from_secs(match trouble {
        None if on_show => 10,
        None => 60,
        Some(Trouble::Offline) => 30,
        Some(Trouble::Busy(seconds)) => (*seconds).clamp(30, 3600),
        // Someone has to do something first. A new key is tried at once, whatever this says.
        Some(_) => 300,
    })
}

/// What a press on "Check now" rings, while the thread that looks has its rest.
#[derive(Default)]
pub struct Bell {
    rung: Mutex<bool>,
    rings: Condvar,
}

impl Bell {
    pub fn ring(&self) {
        *self.rung.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        self.rings.notify_all();
    }

    /// Rests this long, or until somebody rings: then it is true. GitHub may have asked to be left alone. Then the rest is not
    /// cut short, and each ring is answered with `busy`, which says that.
    pub fn rest(&self, time: Duration, busy: Option<&dyn Fn()>) -> bool {
        let until = Instant::now() + time;
        loop {
            let rung = self.rung.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut rung = self.rings.wait_timeout_while(rung, until.saturating_duration_since(Instant::now()), |rung| !*rung).map_or_else(|poisoned| poisoned.into_inner().0, |woken| woken.0);
            let was = std::mem::take(&mut *rung);
            drop(rung);
            match busy {
                Some(answer) if was => answer(),
                _ => return was,
            }
        }
    }
}

/// One set of pages, whole and checked.
#[derive(Clone)]
struct Pages {
    number: u64,
    title: String,
    made: String,
    /// `update.json` as it was signed, to check again when the app is opened the next time.
    envelope: Vec<u8>,
    files: Arc<HashMap<String, Arc<Vec<u8>>>>,
}

/// What is kept between runs, besides the pages.
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    /// The highest number seen.
    #[serde(default)]
    seen: u64,
    /// What did not work: "pages 17", "app 3f2a...".
    #[serde(default)]
    bad: BTreeSet<String>,
    /// Which number and version each Rust side went out with last, for the few newest: this app's own is among them.
    #[serde(default)]
    went: Vec<(String, u64, Option<String>)>,
}

struct Trial {
    since: Instant,
    /// What comes back when they don't. None: the ones that came with the app.
    before: Option<Pages>,
    /// True for pages that have worked before.
    known: bool,
}

/// A new app that has arrived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrived {
    pub zip: PathBuf,
    pub native: String,
}

#[derive(Default)]
struct Inner {
    kept: Kept,
    /// The pages on show. None: the ones that came with the app.
    on_show: Option<Pages>,
    /// New pages that wait to be shown.
    next: Option<Pages>,
    /// While pages on show have yet to say that they work.
    trying: Option<Trial>,
    /// The mark of the last `update.json` that was dealt with to the end.
    mark: Option<String>,
    /// The new app: fetched, and then unpacked and ready to take this one's place.
    arrived: Option<Arrived>,
    ready: Option<PathBuf>,
    /// The newest update's number, title and time, whatever became of it.
    newest: Option<(u64, String, String)>,
    /// Why the new app could not take the old one's place when this app was closed the last time.
    last_time: Option<String>,
    /// True while the newest update needs an app that has not been built yet.
    building: bool,
    fetching: bool,
    looked: Option<Instant>,
    trouble: Option<Trouble>,
}

/// The app's own files, by name: what came with it.
pub type Own = Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

pub struct Updates {
    /// The Rust side this app was built from. None for a run from the source code, which takes no updates.
    native: Option<String>,
    channel: Channel,
    computer: Computer,
    key: Vec<u8>,
    dir: PathBuf,
    own: Own,
    /// When what this app was built from was written, in milliseconds since 1970, where it is known.
    written: Option<u64>,
    inner: Mutex<Inner>,
}

impl Updates {
    /// Says when what this app was built from was written. An app that was published before that is left alone: this one was put
    /// in place by hand since, and is newer.
    pub fn written_at(mut self, time: Option<u64>) -> Updates {
        self.written = time;
        self
    }

    /// `dir` is a folder of its own. The newest pages in it are read, and checked as they were when they came:
    /// the ones that arrived last time and were not shown yet, or else the ones that were.
    pub fn open(channel: Channel, native: Option<&str>, key: &[u8], dir: &Path, own: Own) -> Updates {
        Updates::open_on(Computer::THIS, channel, native, key, dir, own)
    }

    /// As `open`, on a computer of that kind.
    pub fn open_on(computer: Computer, channel: Channel, native: Option<&str>, key: &[u8], dir: &Path, own: Own) -> Updates {
        let updates = Updates { native: native.map(str::to_string), channel, computer, key: key.to_vec(), dir: dir.to_path_buf(), own, written: None, inner: Mutex::default() };
        if updates.native.is_none() {
            return updates;
        }
        let kept: Kept = fs::read(dir.join("state.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        let read = |name: &str| fs::read(dir.join(name)).ok().and_then(|envelope| updates.from_disk(envelope));
        let shown = read("pages.json");
        let waiting = read("waiting.json")
            .filter(|waiting| shown.as_ref().is_none_or(|shown| waiting.number > shown.number) && !kept.bad.contains(&format!("pages {}", waiting.number)));
        let mut inner = updates.inner();
        inner.trying = match (&waiting, &shown) {
            (Some(_), _) => Some(Trial { since: Instant::now(), before: shown.clone(), known: false }),
            (None, Some(_)) => Some(Trial { since: Instant::now(), before: None, known: true }),
            (None, None) => None,
        };
        inner.on_show = waiting.or(shown);
        inner.kept = kept;
        let said = dir.join("app").join("failed.txt");
        inner.last_time = fs::read_to_string(&said).ok();
        let _ = fs::remove_file(said);
        drop(inner);
        updates
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn takes_updates(&self) -> bool {
        self.native.is_some()
    }

    /// Pages kept from an earlier run: still for this app, still signed, and every file as it should be.
    fn from_disk(&self, envelope: Vec<u8>) -> Option<Pages> {
        let update = read(&envelope, &self.key, self.channel).ok()?;
        if Some(&update.native) != self.native.as_ref() {
            return None;
        }
        let files: Option<HashMap<_, _>> = update.pages.iter().map(|(name, sha256)| Some((name.clone(), Arc::new(self.at_hand(name, sha256, None)?)))).collect();
        Some(Pages { number: update.number, title: update.title, made: update.made, envelope, files: Arc::new(files?) })
    }

    /// A page file that needs no fetching: the app has it, or it is on show, or it was fetched before.
    fn at_hand(&self, name: &str, sha256: &str, on_show: Option<&Pages>) -> Option<Vec<u8>> {
        let same = |bytes: &Vec<u8>| sum(bytes) == sha256;
        let shown = || on_show.and_then(|pages| pages.files.get(name)).map(|bytes| bytes.to_vec()).filter(same);
        shown().or_else(|| (self.own)(name).filter(same)).or_else(|| fs::read(self.dir.join("files").join(sha256)).ok().filter(same))
    }

    /// A file of the pages on show. None when the app's own is to be given.
    ///
    /// The windows' pages name the scripts and stylesheets with the update's number after them ("app.js?17"). To
    /// the web view they are other files than the ones before, so it can't show one it still had.
    pub fn page(&self, name: &str) -> Option<Vec<u8>> {
        let inner = self.inner();
        let pages = inner.on_show.as_ref()?;
        let bytes = pages.files.get(name.trim_start_matches('/'))?;
        match std::str::from_utf8(bytes) {
            Ok(text) if name.ends_with(".html") => {
                Some(text.replace(".js\"", &format!(".js?{}\"", pages.number)).replace(".css\"", &format!(".css?{}\"", pages.number)).into_bytes())
            }
            _ => Some(bytes.to_vec()),
        }
    }

    /// Looks for an update, and fetches what this app can use of it. True when there is something new to tell
    /// the page. Called from one thread. What it finds is taken up only when all of it has arrived, so a line
    /// that drops leaves everything as it was, and the next look starts over with what did arrive.
    pub fn look(&self, feed: &Feed, tell: &dyn Fn()) -> Result<bool, Trouble> {
        let found = self.found(feed, tell);
        let mut inner = self.inner();
        inner.fetching = false;
        inner.looked = Some(Instant::now());
        let before = std::mem::replace(&mut inner.trouble, found.as_ref().err().cloned());
        // Trouble that is over is told too. A look that finds something new is told by whoever asked for it.
        if inner.trouble != before {
            drop(inner);
            tell();
        }
        found
    }

    fn found(&self, feed: &Feed, tell: &dyn Fn()) -> Result<bool, Trouble> {
        let Some(native) = &self.native else { return Ok(false) };
        let (mark, on_show, seen) = {
            let inner = self.inner();
            (inner.mark.clone(), inner.on_show.clone(), inner.kept.seen)
        };
        let Some((envelope, mark)) = feed.file(self.channel.branch(), "update.json", mark.as_deref(), MOST_WORDS)? else { return Ok(false) };
        let update = read(&envelope, &self.key, self.channel).map_err(Trouble::Wrong)?;
        if update.number < seen {
            return Err(Trouble::Wrong(format!("GitHub holds update {}, older than update {seen}, which this app has seen. It was left alone.", update.number)));
        }
        let mut next = None;
        let mut arrived = None;
        let mut building = false;
        if &update.native == native {
            if !self.inner().kept.bad.contains(&format!("pages {}", update.number)) {
                next = self.pages(feed, &update, envelope, on_show.as_ref(), tell)?;
            }
        } else if self.written.zip(days::moment(&update.made)).is_some_and(|(written, made)| written > made) {
            // Newer than what is published.
        } else if !self.inner().kept.bad.contains(&format!("app {}", update.native)) {
            let built = match self.computer {
                Computer::Mac => &update.mac,
                Computer::Windows => &update.windows,
            };
            match built {
                Some(built) => arrived = Some(self.app(feed, built, &update.native, tell)?),
                None => building = true,
            }
        }
        let mut inner = self.inner();
        inner.mark = mark;
        // Kept too, for when the app is closed before the page takes them.
        if let Some(next) = &next {
            self.write(Path::new("waiting.json"), &next.envelope);
        }
        inner.next = next;
        // A new app that has arrived is still good to have while a newer one is being built.
        if !building && inner.arrived != arrived {
            inner.arrived = arrived;
            inner.ready = None;
        }
        inner.building = building;
        inner.kept.went.retain(|(native, ..)| *native != update.native);
        inner.kept.went.push((update.native, update.number, update.version));
        let old = inner.kept.went.len().saturating_sub(6);
        inner.kept.went.drain(..old);
        inner.newest = Some((update.number, update.title, update.made));
        inner.kept.seen = update.number;
        self.keep(&inner.kept);
        Ok(true)
    }

    /// The update's pages, whole. None when they are what is on show already.
    fn pages(&self, feed: &Feed, update: &Update, envelope: Vec<u8>, on_show: Option<&Pages>, tell: &dyn Fn()) -> Result<Option<Pages>, Trouble> {
        let mut files = HashMap::new();
        for (name, sha256) in &update.pages {
            let bytes = match self.at_hand(name, sha256, on_show) {
                Some(bytes) => bytes,
                None => {
                    self.fetching(tell);
                    let bytes = feed.exact(self.channel.branch(), &format!("files/{sha256}"), sha256, MOST_FILE)?;
                    self.write(&Path::new("files").join(sha256), &bytes);
                    bytes
                }
            };
            files.insert(name.clone(), Arc::new(bytes));
        }
        let pages = Pages { number: update.number, title: update.title.clone(), made: update.made.clone(), envelope, files: Arc::new(files) };
        Ok((!self.changed(on_show, &pages).is_empty()).then_some(pages))
    }

    /// The names of the files that are not the same in `next` as they are on show now.
    fn changed(&self, on_show: Option<&Pages>, next: &Pages) -> Vec<String> {
        let now = |name: &str| on_show.and_then(|pages| pages.files.get(name)).map(|bytes| bytes.to_vec()).or_else(|| (self.own)(name));
        let mut names: Vec<String> = next.files.iter().filter(|(name, bytes)| now(name).as_ref() != Some(bytes)).map(|(name, _)| name.clone()).collect();
        names.sort();
        names
    }

    fn app(&self, feed: &Feed, built: &Build, native: &str, tell: &dyn Fn()) -> Result<Arrived, Trouble> {
        let name = Path::new("app").join(format!("{}.zip", built.sha256));
        let zip = self.dir.join(&name);
        if !fs::read(&zip).is_ok_and(|bytes| sum(&bytes) == built.sha256) {
            self.fetching(tell);
            let bytes = feed.exact(&built.branch, &built.path, &built.sha256, MOST_APP)?;
            // One app at a time is enough. These are 6 MB each.
            for old in fs::read_dir(self.dir.join("app")).into_iter().flatten().flatten().map(|entry| entry.path()) {
                if old.extension().is_some_and(|kind| kind == "zip") {
                    let _ = fs::remove_file(old);
                }
            }
            if !self.write(&name, &bytes) {
                return Err(Trouble::Wrong("The new app arrived, but could not be written to this computer's disk.".to_string()));
            }
        }
        Ok(Arrived { zip, native: native.to_string() })
    }

    fn fetching(&self, tell: &dyn Fn()) {
        if !std::mem::replace(&mut self.inner().fetching, true) {
            tell();
        }
    }

    /// Writes a file of its own folder, whole or not at all.
    fn write(&self, name: &Path, bytes: &[u8]) -> bool {
        write_whole(&self.dir.join(name), bytes)
    }

    fn keep(&self, kept: &Kept) {
        if let Ok(bytes) = serde_json::to_vec(kept) {
            self.write(Path::new("state.json"), &bytes);
        }
    }

    /// The page takes the new pages, now. Answers `{reload, sheets}`: with `reload` it loads itself again, and
    /// otherwise only the stylesheets named have changed, which can be put in place under what is on show.
    /// Null when nothing waits.
    pub fn show(&self) -> Json {
        let mut inner = self.inner();
        let Some(next) = inner.next.take() else { return Json::Null };
        let changed = self.changed(inner.on_show.as_ref(), &next);
        let reload = !changed.iter().all(|name| name.ends_with(".css"));
        let before = inner.on_show.replace(next);
        if reload {
            // Pages that never got to say they work are not what to go back to.
            let before = match inner.trying.take() {
                Some(trial) if !trial.known => trial.before,
                _ => before,
            };
            inner.trying = Some(Trial { since: Instant::now(), before, known: false });
        } else if inner.trying.is_none() {
            self.proven(&inner);
        }
        json!({"reload": reload, "sheets": if reload { Vec::new() } else { changed }})
    }

    /// The pages on show work. They are the ones to start with the next time.
    pub fn alive(&self) {
        let mut inner = self.inner();
        inner.trying = None;
        self.proven(&inner);
        drop(inner);
        let _ = fs::remove_file(self.dir.join("app").join("first-runs.json"));
    }

    fn proven(&self, inner: &Inner) {
        let Some(pages) = &inner.on_show else { return };
        self.write(Path::new("pages.json"), &pages.envelope);
        if inner.next.is_none() {
            let _ = fs::remove_file(self.dir.join("waiting.json"));
        }
        // Files of older pages are not needed any more, except the ones that are about to be shown.
        let sums: BTreeSet<String> = [Some(pages), inner.next.as_ref()].into_iter().flatten().flat_map(|pages| pages.files.values()).map(|bytes| sum(bytes)).collect();
        for old in fs::read_dir(self.dir.join("files")).into_iter().flatten().flatten() {
            if !sums.contains(old.file_name().to_string_lossy().as_ref()) {
                let _ = fs::remove_file(old.path());
            }
        }
    }

    /// True when the pages on show were given up, because `patience` went by and they never said that they
    /// work. What was there before is on show again, and the page has to be loaded again to see it.
    pub fn overdue(&self, patience: Duration) -> bool {
        let mut inner = self.inner();
        let Some(trial) = inner.trying.take_if(|trial| trial.since.elapsed() >= patience) else { return false };
        let gone = std::mem::replace(&mut inner.on_show, trial.before);
        // Pages that have worked before may only have been slow this once. They get one more go: the next look
        // finds them as if they were new.
        if let Some(gone) = gone.filter(|_| !trial.known) {
            inner.kept.bad.insert(format!("pages {}", gone.number));
            self.keep(&inner.kept);
            let _ = fs::remove_file(self.dir.join("waiting.json"));
        }
        inner.mark = None;
        if inner.on_show.is_none() {
            let _ = fs::remove_file(self.dir.join("pages.json"));
        }
        true
    }

    /// The new app that has arrived and is still to be unpacked.
    pub fn arrived(&self) -> Option<Arrived> {
        let inner = self.inner();
        inner.arrived.clone().filter(|_| inner.ready.is_none())
    }

    /// The new app stands unpacked at `at`, ready to take this one's place. Or it can't, and why.
    pub fn unpacked(&self, done: Result<PathBuf, String>) {
        let mut inner = self.inner();
        match done {
            Ok(at) => inner.ready = Some(at),
            Err(why) => {
                inner.arrived = None;
                inner.trouble = Some(Trouble::Wrong(why));
            }
        }
    }

    /// Has the next look ask for all there is, though nothing was published since: what came of the last one is to be tried
    /// again. What has arrived is not fetched again.
    pub fn ask_anew(&self) {
        self.inner().mark = None;
    }

    /// The new app to put in this one's place when the app closes, and the Rust side it has.
    pub fn ready(&self) -> Option<(PathBuf, String)> {
        let inner = self.inner();
        Some((inner.ready.clone()?, inner.arrived.as_ref()?.native.clone()))
    }

    /// An app that did not get as far as its first page is not fetched again.
    pub fn give_up_app(dir: &Path, native: &str) {
        let at = dir.join("state.json");
        let mut kept: Kept = fs::read(&at).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        kept.bad.insert(format!("app {native}"));
        if let Ok(bytes) = serde_json::to_vec(&kept) {
            write_whole(&at, &bytes);
        }
    }

    /// For the settings. `state` is "source" (a run from the source code), "key" (no key yet), "current",
    /// "fetching", "pages" (new pages wait), "building" (a new app is needed and is still being made), "app"
    /// (a new app is ready for when this one closes) or "trouble", with `why`.
    pub fn told(&self, has_key: bool) -> Json {
        let inner = self.inner();
        let state = match () {
            () if self.native.is_none() => "source",
            () if !has_key => "key",
            () if inner.fetching => "fetching",
            () if inner.ready.is_some() => "app",
            () if inner.trouble.is_some() => "trouble",
            () if inner.next.is_some() => "pages",
            () if inner.building => "building",
            () if inner.arrived.is_some() => "fetching",
            () => "current",
        };
        let went = |native: &str| inner.kept.went.iter().find(|(theirs, ..)| theirs == native);
        let ready = inner.ready.as_ref().and(inner.arrived.as_ref()).and_then(|arrived| went(&arrived.native));
        json!({
            "state": state,
            "canary": matches!(self.channel, Channel::Canary | Channel::MacCanary),
            // The number of this app, once a look has found it. And the new app that can take its place now.
            "running": self.native.as_deref().and_then(went).map(|(_, number, _)| number),
            "ready": ready.map(|(_, number, version)| json!({"number": number, "version": version})),
            "why": inner.trouble.as_ref().map(Trouble::said),
            "last_time": inner.last_time,
            // What is on show: the last update taken in, or null for the pages the app came with.
            "on_show": inner.on_show.as_ref().map(|pages| json!({"number": pages.number, "title": pages.title, "made": pages.made})),
            "newest": inner.newest.as_ref().map(|(number, title, made)| json!({"number": number, "title": title, "made": made})),
            "looked": inner.looked.map(|at| at.elapsed().as_secs()),
        })
    }
}

fn write_whole(at: &Path, bytes: &[u8]) -> bool {
    let Some(folder) = at.parent() else { return false };
    let mut part = at.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let done = fs::create_dir_all(folder).and_then(|()| fs::write(&part, bytes)).and_then(|()| fs::rename(&part, at));
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done.is_ok()
}

/// An app that is kept beside the one in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spare {
    /// The one that was in use before: the way back.
    Before,
    /// The one that is to be put in place.
    New,
    /// One that never got as far as a page that works.
    Broken,
}

/// Where a spare app is kept. It is not to be opened by hand, as an old one would be: the Mac's search leaves out a folder
/// whose name ends in ".noindex", and takes nothing for an app that does not end in ".app".
pub fn spare(dir: &Path, which: Spare) -> PathBuf {
    dir.join("app").join("spare.noindex").join(match which {
        Spare::Before => "before",
        Spare::New => "new",
        Spare::Broken => "broken",
    })
}

/// Until update 63 the spare apps were kept as ATLAS.app, and the Mac's search offered the old one beside the one in use.
/// Called first thing when the app starts: the version before may just have left one there, and it is the way back.
pub fn hide_spares(dir: &Path) {
    let seen = |name: &str| dir.join("app").join(name);
    let (was, to) = (seen("before").join("ATLAS.app"), spare(dir, Spare::Before));
    // It is newer than one that is hidden already: only a version that does not know of that puts it there.
    if was.is_dir() && to.parent().is_some_and(|folder| fs::create_dir_all(folder).is_ok()) {
        let _ = fs::remove_dir_all(&to);
        if let Err(why) = fs::rename(&was, &to) {
            eprintln!("update: the app before this one could not be hidden: {why}");
        }
    }
    // Only when it is empty.
    let _ = fs::remove_dir(seen("before"));
    // Nothing is ever read from these again.
    for name in ["new", "broken"] {
        let _ = fs::remove_dir_all(seen(name));
    }
}

/// The app to go back to. It is where it was when it could not be hidden.
pub fn way_back(dir: &Path) -> PathBuf {
    let was = dir.join("app").join("before").join("ATLAS.app");
    if was.is_dir() { was } else { spare(dir, Spare::Before) }
}

/// Removes an app: on the Mac it is a folder, on Windows one file.
fn remove(app: &Path) -> std::io::Result<()> {
    if app.is_dir() { fs::remove_dir_all(app) } else { fs::remove_file(app) }
}

/// Puts the app at `new` where the app at `old` is, and the old one at `aside`. When the second step fails the
/// first is undone, so there is always an app at `old`. Windows lets a program that runs be moved, but not removed.
pub fn exchange(old: &Path, new: &Path, aside: &Path) -> Result<(), String> {
    let failed = |what: &str, why: std::io::Error| format!("The new app could not be put in place: {what} ({}).", why.kind());
    // What takes a folder's place is a folder, and a file's a file.
    if !(if old.is_file() { new.is_file() } else { new.is_dir() }) {
        return Err("The new app could not be put in place: it is not there any more.".to_string());
    }
    if let Some(folder) = aside.parent() {
        fs::create_dir_all(folder).map_err(|why| failed("there is no room to keep the old one", why))?;
    }
    if aside.exists() {
        remove(aside).map_err(|why| failed("the one kept from last time could not be removed", why))?;
    }
    fs::rename(old, aside).map_err(|why| failed("the old one could not be moved", why))?;
    fs::rename(new, old).map_err(|why| {
        let back = fs::rename(aside, old);
        failed(if back.is_ok() { "the old one was left where it was" } else { "the old one is in the app's updates folder" }, why)
    })
}

/// Keeps why the new app could not take this one's place, to be said when the app is open again.
pub fn note_failure(dir: &Path, why: &str) {
    write_whole(&dir.join("app").join("failed.txt"), why.as_bytes());
}

/// Notes that a new app stands in place and has yet to show that it works.
pub fn watch_first_runs(dir: &Path, native: &str) {
    let words = json!({"native": native, "starts": 0}).to_string();
    write_whole(&dir.join("app").join("first-runs.json"), words.as_bytes());
}

/// Called first thing when the app starts. True when this app is a new one that has now started more than
/// twice without getting as far as a page that works: the app before it should come back.
pub fn first_runs(dir: &Path, native: &str) -> bool {
    let at = dir.join("app").join("first-runs.json");
    let Some(noted) = fs::read(&at).ok().and_then(|bytes| serde_json::from_slice::<Json>(&bytes).ok()) else { return false };
    if noted.get("native").and_then(Json::as_str) != Some(native) {
        // Another app than the one that was put in place: installed by hand since, or put back.
        let _ = fs::remove_file(&at);
        return false;
    }
    let starts = noted.get("starts").and_then(Json::as_u64).unwrap_or(0) as u32 + 1;
    write_whole(&at, json!({"native": native, "starts": starts}).to_string().as_bytes());
    starts > STARTS
}
