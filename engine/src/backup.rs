//! ATLAS Backup: a copy of everything on this device or on a drive of its own (Joey, Dec 28, 2026: "Safety Copies first.",
//! "Backup all"). Atlas says what there is and hands it out (`server/atlas_backup.py` there); all else is here, for Windows and
//! the Mac the same.
//!
//! What a page is told (`told`), the same for every answer:
//!
//! ```text
//! {"folder": null, or {"path": the one that was chosen, "place": the folder "ATLAS Backup" in it, "name": the drive's name,
//!            "here": whether the backup can be reached now, "free": bytes that are free there, or null},
//!  "last": null, or {"at": when it was through (seconds), "new", "changed": files it brought, "files", "bytes": how much of the
//!          library is in it, "older", "older_bytes": what is in it and no longer in the library, "checked": when every copy was
//!          last read again, or 0, "missing": how many did not come, "failed": the first 20 of them, [{"what", "why"}]},
//!  "parts": [{"id": "music", "count": songs, "bytes", "stands"},
//!            {"id": "videos", "count", "bytes", "stands"}, only when they are copied too,
//!            {"id": "playlists", "count", "stands"}, {"id": "hearts", "count": songs, "albums", "artists", "stands"},
//!            {"id": "history", "count": plays, "stands"}, {"id": "atlas", "bytes": its file of this month, "stands"}]
//!           "stands" is "none" (never copied), "waits", "copying", "checked" or "failed". A number nobody knows yet is null.
//!  "runs": null, or {"what": "looks" | "data" | "copies" | "checks", "name": the file, or "", "done", "of": files that are to
//!          be copied, or read, "bytes_done", "bytes_of", "seconds_left": or null},
//!  "wrong": why it does not go on, or why it ended, or what did not come, in a sentence, or null,
//!  "videos", "remind": the two switches, "due": whether it is time to be reminded}
//! ```
//!
//! What a page may ask: `choose` a folder, or none; `start`, with every copy read again or without; `stop`; `with_videos`;
//! `remind`; `later`, for a week without the reminder. Nothing is told by itself: a page that shows a run asks again.
//!
//! The rules:
//!
//! - **It only adds and updates.** Nothing is ever taken out of a backup. What went from the library stays in it, and is counted.
//!   A file the backup did not make is never written over: the copy gets another name beside it.
//! - **Every copy is checked.** Its sum is taken as it comes, and again from the file it was written to. Only then does it get its
//!   name, in one step, so there is never half a copy.
//! - **A drive that isn't there is never made up for.** The folder has to be there, and so does the backup that was in it: a folder
//!   of the same name on another disk would be filled without anybody knowing.
//! - It takes up where it stopped. Music that plays has the line first.
//!
//! In the folder: `Music` and `Music videos` as they lie in the library, `Data` with a file for each month (playlists, hearts,
//! plays and what Atlas knows), and `atlas-backup.json`, the list of what is there with the sum of each. Without that list the
//! copies are found again by themselves.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, FileTimes};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use aws_lc_rs::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::atlas::{self, Part, Who};
use crate::days;
use crate::media::Desk;
use crate::subsonic::{self, Server};

/// The name of the backup's folder, in the one that was chosen.
pub const NAME: &str = "ATLAS Backup";
const BOOK: &str = "atlas-backup.json";
const BOOK_BEFORE: &str = "atlas-backup.before.json";
/// What comes is written here first.
const COMING: &str = "atlas-backup.part";
const READ_ME: &str = "READ ME.txt";
const DAY: u64 = 86400;
/// After so many days without one it is time to be reminded, and "later" is so many.
const MONTH: u64 = 30 * DAY;
const WEEK: u64 = 7 * DAY;
/// The list is written after so many copies, or so long.
const EVERY: usize = 25;
const AT_LEAST: Duration = Duration::from_secs(30);
/// How long is waited before something is tried again: at first, and at the most.
const RETRY_FIRST: Duration = Duration::from_secs(4);
const RETRY_LONGEST: Duration = Duration::from_secs(120);
const LOOK: Duration = Duration::from_millis(200);
/// So many files in a row that can't be written are the drive's fault, not theirs.
const IN_A_ROW: u32 = 10;
/// Two times that are this near are the same: some drives only count every second one.
const NEAR: i64 = 2000;

const WORDS: &str = "ATLAS Backup

Music          your music library, as it lies on the NAS
Music videos   the music videos, if you chose them
Data           one file for each month: playlists, hearts, ratings, plays, and what Atlas knows about your music.
               README.txt inside it says what is what.
atlas-backup.json   the list of what is here, with the sum of each file

ATLAS only adds to this folder and updates it. It never deletes anything here.
The music are plain files: any player opens them. To put them back, copy what is in Music into the library's folder on the NAS.
";

/// So many of the files that did not come are named.
const NAMED: usize = 20;
const SOUNDS: [&str; 8] = [".flac", ".mp3", ".m4a", ".ogg", ".opus", ".wav", ".aac", ".aiff"];
const DATA: &str = "The playlists, hearts and plays";

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Last {
    at: u64,
    new: u64,
    changed: u64,
    files: u64,
    bytes: u64,
    older: u64,
    older_bytes: u64,
    checked: u64,
    missing: u64,
    failed: Vec<Failed>,
    #[serde(skip_serializing_if = "Holds::is_unknown")]
    holds: Holds,
}

impl Last {
    fn what_is_missing(&self) -> Option<String> {
        let one = self.failed.first()?;
        let why = format!("{} did not come. {}", one.what, one.why);
        Some(if self.missing == 1 { why } else { format!("{} files did not come. The first of them: {why}", self.missing) })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
struct Failed {
    what: String,
    why: String,
}

/// How much there is of each thing. None is not known.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Holds {
    songs: Option<u64>,
    bytes: Option<u64>,
    videos: Option<(u64, u64)>,
    playlists: Option<u64>,
    /// Songs, albums and artists.
    loved: Option<(u64, u64, u64)>,
    plays: Option<u64>,
    data: Option<u64>,
}

impl Holds {
    fn is_unknown(&self) -> bool {
        *self == Holds::default()
    }
}

/// What this device remembers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    folder: Option<PathBuf>,
    videos: bool,
    last: Option<Last>,
    /// The switch for the reminder is off.
    silent: bool,
    /// No reminder before this time.
    quiet: u64,
}

/// A copy: its name in the backup, and its size, when the library's file was changed (in milliseconds) and its sum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Copy(String, u64, i64, String);

/// The list in the backup itself, so that any device can go on with it.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    v: u32,
    last: Option<Last>,
    music: BTreeMap<String, Copy>,
    videos: BTreeMap<String, Copy>,
}

#[derive(Debug, Clone, Default, Serialize)]
struct Doing {
    what: &'static str,
    name: String,
    done: u64,
    of: u64,
    #[serde(rename = "bytes_done")]
    bytes: u64,
    #[serde(rename = "bytes_of")]
    of_bytes: u64,
    #[serde(skip)]
    since: Option<Instant>,
}

impl Doing {
    /// As long as the rest takes when it goes on as it went so far. Not in the first seconds, when nobody can know.
    fn seconds_left(&self) -> Option<u64> {
        let took = self.since?.elapsed();
        (took > Duration::from_secs(8) && self.bytes > 0).then(|| (took.as_secs_f64() * self.of_bytes.saturating_sub(self.bytes) as f64 / self.bytes as f64) as u64)
    }
}

#[derive(Default)]
struct State {
    file: Option<PathBuf>,
    kept: Kept,
    doing: Option<Doing>,
    /// What there is now, while it runs, and whether the data came.
    holds: Holds,
    data_came: Option<bool>,
    trouble: Option<String>,
}

#[derive(Default)]
pub struct Backup {
    state: Mutex<State>,
    works: AtomicBool,
    stops: AtomicBool,
}

/// Why a run ends before it is through.
enum End {
    Stopped,
    Trouble(String),
}

/// Why one file did not come.
enum Not {
    End(End),
    /// Nothing answers. It is tried again.
    Line(String),
    /// It went from the library since the list was made.
    Gone,
    /// Only this one, as far as anybody knows.
    This(String),
}

impl From<End> for Not {
    fn from(end: End) -> Not {
        Not::End(end)
    }
}

impl Backup {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// Reads what this device remembers, once. `dir` is a folder that stays.
    pub fn open(&self, dir: &Path) {
        let file = dir.join("backup.json");
        let mut state = self.state();
        if state.file.is_none() {
            state.kept = fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
            state.file = Some(file);
        }
    }

    pub fn told(&self) -> Json {
        let state = self.state();
        let (kept, runs) = (&state.kept, state.doing.as_ref().filter(|_| self.works()));
        let last = kept.last.as_ref();
        let due = !kept.silent && runs.is_none() && kept.folder.is_some() && now() > kept.quiet && last.is_none_or(|last| now().saturating_sub(last.at) > MONTH);
        let folder = kept.folder.as_deref().map(|folder| {
            let root = place(folder);
            json!({"path": folder, "place": root, "name": drive::name(folder), "here": root.is_dir() && (last.is_none() || has_book(&root)), "free": drive::free(folder)})
        });
        let mut told = json!({"folder": folder, "last": last, "parts": parts(&state, runs), "runs": runs, "wrong": state.trouble.clone().or_else(|| last.filter(|_| runs.is_none())?.what_is_missing()),
                              "videos": kept.videos, "remind": !kept.silent, "due": due});
        if let Some(runs) = runs {
            told["runs"]["seconds_left"] = json!(runs.seconds_left());
        }
        if let Some(last) = told["last"].as_object_mut() {
            last.remove("holds");
        }
        told
    }

    pub fn works(&self) -> bool {
        self.works.load(Ordering::SeqCst)
    }

    /// Takes this folder for the backup from now on, or none. One that has a backup in it already goes on with that.
    pub fn choose(&self, folder: Option<&Path>) -> Result<(), String> {
        if self.works() {
            return Err("Stop the backup first.".to_string());
        }
        let mut last = None;
        if let Some(folder) = folder {
            if !folder.is_absolute() || !folder.is_dir() {
                return Err("That folder isn't there.".to_string());
            }
            if is_the_library(folder) {
                return Err("That is the music library itself. Choose a folder on another drive.".to_string());
            }
            let root = place(folder);
            let tried = root.join(COMING);
            fs::create_dir_all(&root).and_then(|()| fs::write(&tried, b"ATLAS")).and_then(|()| fs::remove_file(&tried)).map_err(|why| format!("ATLAS can't write in that folder: {why}."))?;
            last = read_book(&root).last;
        }
        let mut state = self.state();
        state.kept = Kept { folder: folder.map(Path::to_path_buf), last, quiet: now() + DAY, ..state.kept.clone() };
        state.trouble = None;
        write(&state)
    }

    pub fn with_videos(&self, too: bool) -> Result<(), String> {
        let mut state = self.state();
        state.kept.videos = too;
        write(&state)
    }

    /// Whether to be reminded at all.
    pub fn remind(&self, on: bool) -> Result<(), String> {
        let mut state = self.state();
        state.kept.silent = !on;
        write(&state)
    }

    /// No reminder for a week.
    pub fn later(&self) -> Result<(), String> {
        let mut state = self.state();
        state.kept.quiet = now() + WEEK;
        write(&state)
    }

    /// Ends the run after what it is at. What was copied stays, and the next run goes on from there.
    pub fn stop(&self) {
        self.stops.store(true, Ordering::SeqCst);
    }

    /// Goes to work, unless it is at it. `server` says who is signed in. With `checks` every copy that is there is read again.
    pub fn start(self: &Arc<Self>, desk: Arc<Desk>, server: impl Fn() -> Option<Arc<Server>> + Send + 'static, checks: bool) -> Result<(), String> {
        if self.state().kept.folder.is_none() {
            return Err("Choose a folder for the backup first.".to_string());
        }
        if self.works.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        self.stops.store(false, Ordering::SeqCst);
        {
            let mut state = self.state();
            (state.trouble, state.data_came, state.doing) = (None, None, Some(Doing { what: "looks", ..Doing::default() }));
            state.holds = state.kept.last.as_ref().map(|last| last.holds.clone()).unwrap_or_default();
        }
        let all = self.clone();
        std::thread::spawn(move || {
            let ended = all.run(&desk, &server, checks);
            let mut state = all.state();
            match ended {
                Ok(last) => {
                    state.kept.last = Some(last);
                    state.trouble = write(&state).err();
                }
                Err(End::Stopped) => state.trouble = None,
                Err(End::Trouble(why)) => state.trouble = Some(why),
            }
            state.doing = None;
            all.works.store(false, Ordering::SeqCst);
        });
        Ok(())
    }

    fn doing(&self, change: impl FnOnce(&mut Doing)) {
        change(self.state().doing.get_or_insert_default());
    }

    fn goes(&self) -> Result<(), End> {
        if self.stops.load(Ordering::SeqCst) { Err(End::Stopped) } else { Ok(()) }
    }

    /// Waits, unless it is told to stop.
    fn wait(&self, long: Duration) -> Result<(), End> {
        let until = Instant::now() + long;
        while Instant::now() < until {
            self.goes()?;
            std::thread::sleep(LOOK.min(long));
        }
        self.goes()
    }

    fn run(&self, desk: &Desk, server: &impl Fn() -> Option<Arc<Server>>, checks: bool) -> Result<Last, End> {
        let (folder, videos, had) = {
            let state = self.state();
            (state.kept.folder.clone().unwrap_or_default(), state.kept.videos, state.kept.last.is_some())
        };
        let root = place(&folder);
        let is_there = || root.is_dir() && (!had || has_book(&root));
        if !folder.is_dir() {
            return Err(End::Trouble("The backup's folder isn't there. Is the drive plugged in?".to_string()));
        }
        if !is_there() {
            return Err(End::Trouble("The backup isn't in its folder any more. Choose the folder again to begin a new one.".to_string()));
        }
        let on_drive = |why: io::Error| End::Trouble(on_drive(&why));
        for name in ["Music", "Data"] {
            fs::create_dir_all(root.join(name)).map_err(on_drive)?;
        }
        if !root.join(READ_ME).exists() {
            fs::write(root.join(READ_ME), WORDS).map_err(on_drive)?;
        }
        let _ = fs::remove_file(root.join(COMING));
        let mut run = Run { all: self, desk, root: &root, book: read_book(&root), last: Last::default(), saved: Instant::now(), since: 0 };

        let list = self.asked(server, |server| {
            match Who::Atlas.asked(server, "/api/backup", Duration::from_secs(60)) {
                Ok((200, list)) => Ok(list),
                Ok((404, _)) => Err(Not::This("Atlas on the NAS has no part in the backup yet. It needs its update first.".to_string())),
                Ok((status, answer)) if status < 500 || answer.get("error").is_some() => Err(Not::This(Who::Atlas.refused(status, &answer))),
                Ok((status, answer)) => Err(Not::Line(Who::Atlas.refused(status, &answer))),
                Err(why) => Err(Not::Line(why)),
            }
        })?;
        let list = match list {
            Ok(list) => list,
            Err(why) => return Err(End::Trouble(why)),
        };
        let music = listed(&list["music"]).ok_or_else(|| End::Trouble("Atlas's list of the library can't be read.".to_string()))?;
        if music.is_empty() {
            return Err(End::Trouble("Atlas's list of the library is empty, so nothing was copied.".to_string()));
        }
        let videos = if videos { listed(&list["videos"]).ok_or_else(|| End::Trouble("Atlas's list of the videos can't be read.".to_string()))? } else { Vec::new() };

        {
            let count = |of: &Json| of.as_u64();
            let holds = &list["holds"];
            let mut state = self.state();
            let sum = |rows: &[Row]| rows.iter().map(|row| row.size).sum::<u64>();
            state.holds = Holds {
                songs: Some(music.iter().filter(|row| SOUNDS.iter().any(|end| row.path.to_ascii_lowercase().ends_with(end))).count() as u64),
                bytes: Some(sum(&music)),
                videos: Some((videos.len() as u64, sum(&videos))),
                playlists: count(&holds["playlists"]),
                loved: count(&holds["loved"][0]).zip(count(&holds["loved"][1])).zip(count(&holds["loved"][2])).map(|((songs, albums), artists)| (songs, albums, artists)),
                plays: count(&holds["plays"]),
                data: state.holds.data,
            };
        }

        // What there is once first: the playlists and hearts are nowhere else, and small.
        self.doing(|doing| doing.what = "data");
        let came = self.asked(server, |server| run.data(server))?;
        self.state().data_came = Some(came.is_ok());
        if let Err(why) = came {
            run.fails(DATA, why);
        }

        let checked = if checks { now() } else { run.book.last.as_ref().map_or(0, |last| last.checked) };
        if checks {
            run.check(&[(Kind::Music, &music), (Kind::Videos, &videos)])?;
        }
        let mut todo = Vec::new();
        for (kind, rows) in [(Kind::Music, &music), (Kind::Videos, &videos)] {
            todo.extend(rows.iter().filter(|row| !run.has(kind, row)).map(|row| (kind, row)));
        }
        let of_bytes = todo.iter().map(|(_, row)| row.size).sum();
        self.doing(|doing| *doing = Doing { what: "copies", of: todo.len() as u64, of_bytes, since: Some(Instant::now()), ..Doing::default() });
        let (mut in_a_row, mut before) = (0, 0);
        for (kind, row) in todo {
            self.doing(|doing| doing.name = row.path.clone());
            match self.asked(server, |server| run.copy(server, kind, row, before))? {
                Ok(()) => in_a_row = 0,
                Err(why) => {
                    if !is_there() {
                        return Err(End::Trouble("The backup's folder went away. Is the drive still plugged in?".to_string()));
                    }
                    in_a_row += 1;
                    if in_a_row == IN_A_ROW {
                        return Err(End::Trouble(why));
                    }
                    run.fails(&row.path, why);
                }
            }
            before += row.size;
            self.doing(|doing| (doing.done, doing.bytes) = (doing.done + 1, before));
            run.saves(false)?;
        }

        let mut last = Last { at: now(), checked, holds: self.state().holds.clone(), ..std::mem::take(&mut run.last) };
        for (copies, rows, whole) in [(&run.book.music, &music, true), (&run.book.videos, &videos, !videos.is_empty())] {
            let there: HashSet<&str> = rows.iter().map(|row| row.path.as_str()).collect();
            for (path, copy) in copies {
                let (files, bytes) = if there.contains(path.as_str()) || !whole { (&mut last.files, &mut last.bytes) } else { (&mut last.older, &mut last.older_bytes) };
                (*files, *bytes) = (*files + 1, *bytes + copy.1);
            }
        }
        run.book.last = Some(last.clone());
        run.saves(true)?;
        Ok(last)
    }

    /// Asks until something answers. What is wrong with only this one comes back in words.
    fn asked<T>(&self, server: &impl Fn() -> Option<Arc<Server>>, mut what: impl FnMut(&Server) -> Result<T, Not>) -> Result<Result<T, String>, End>
    where
        T: Default,
    {
        let mut pause = RETRY_FIRST;
        loop {
            self.goes()?;
            let Some(server) = server() else { return Err(End::Trouble("ATLAS isn't signed in.".to_string())) };
            match what(&server) {
                Ok(it) => {
                    self.state().trouble = None;
                    return Ok(Ok(it));
                }
                Err(Not::Gone) => return Ok(Ok(T::default())),
                Err(Not::This(why)) => return Ok(Err(why)),
                Err(Not::End(end)) => return Err(end),
                Err(Not::Line(why)) => {
                    self.state().trouble = Some(why);
                    self.wait(pause)?;
                    pause = (pause * 2).min(RETRY_LONGEST);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Music,
    Videos,
}

impl Kind {
    fn folder(self) -> &'static str {
        if self == Kind::Music { "Music" } else { "Music videos" }
    }

    fn part(self) -> &'static str {
        if self == Kind::Music { "music" } else { "videos" }
    }
}

/// A file on Atlas's list.
struct Row {
    path: String,
    size: u64,
    changed: i64,
}

/// None when it is no list. A path that leads anywhere else is none of the library's.
fn listed(rows: &Json) -> Option<Vec<Row>> {
    let row = |row: &Json| Some(Row { path: row.get(0)?.as_str()?.to_string(), size: row.get(1)?.as_u64()?, changed: row.get(2)?.as_i64()? });
    let rows: Vec<Row> = rows.as_array()?.iter().map(row).collect::<Option<_>>()?;
    rows.iter().all(|row| row.path.split('/').all(|part| !matches!(part, "" | "." | "..") && !part.contains('\0'))).then_some(rows)
}

/// One run: the list as it grows, and what went wrong.
struct Run<'a> {
    all: &'a Backup,
    desk: &'a Desk,
    root: &'a Path,
    book: Book,
    last: Last,
    saved: Instant,
    since: usize,
}

impl Run<'_> {
    fn copies(&mut self, kind: Kind) -> &mut BTreeMap<String, Copy> {
        if kind == Kind::Music { &mut self.book.music } else { &mut self.book.videos }
    }

    fn fails(&mut self, what: &str, why: String) {
        self.last.missing += 1;
        if self.last.failed.len() < NAMED {
            self.last.failed.push(Failed { what: what.to_string(), why });
        }
    }

    fn saves(&mut self, at_once: bool) -> Result<(), End> {
        self.since += 1;
        if at_once || self.since >= EVERY || self.saved.elapsed() > AT_LEAST {
            write_book(self.root, &mut self.book).map_err(|why| End::Trouble(on_drive(&why)))?;
            (self.since, self.saved) = (0, Instant::now());
        }
        Ok(())
    }

    fn at(&self, kind: Kind, name: &str) -> PathBuf {
        name.split('/').fold(self.root.join(kind.folder()), |at, part| at.join(part))
    }

    /// Whether this file is in the backup as it is now.
    fn has(&self, kind: Kind, row: &Row) -> bool {
        let copies = if kind == Kind::Music { &self.book.music } else { &self.book.videos };
        let is = |copy: &&Copy| (copy.1, copy.2) == (row.size, row.changed) && fs::metadata(self.at(kind, &copy.0)).is_ok_and(|about| about.is_file() && about.len() == copy.1);
        copies.get(&row.path).filter(is).is_some()
    }

    /// Reads every copy again. One that is not as it was written comes anew, when the library still has it.
    fn check(&mut self, lists: &[(Kind, &Vec<Row>)]) -> Result<(), End> {
        let there: HashSet<(Kind, &str)> = lists.iter().flat_map(|(kind, rows)| rows.iter().map(|row| (*kind, row.path.as_str()))).collect();
        let all: Vec<(Kind, String, Copy)> = [(Kind::Music, &self.book.music), (Kind::Videos, &self.book.videos)]
            .into_iter()
            .flat_map(|(kind, copies)| copies.iter().map(move |(path, copy)| (kind, path.clone(), copy.clone())))
            .collect();
        let of_bytes = all.iter().map(|(_, _, copy)| copy.1).sum();
        self.all.doing(|doing| *doing = Doing { what: "checks", of: all.len() as u64, of_bytes, since: Some(Instant::now()), ..Doing::default() });
        for (kind, path, copy) in all {
            self.all.doing(|doing| doing.name = path.clone());
            let sum = sum_of(&self.at(kind, &copy.0), || self.all.goes()).map_err(|end| end.unwrap_or(End::Stopped));
            match sum {
                Ok(Some(sum)) if sum == copy.3 => {}
                Ok(_) if there.contains(&(kind, path.as_str())) => {
                    if let Some(copy) = self.copies(kind).get_mut(&path) {
                        copy.2 = -1;
                    }
                }
                Ok(_) => self.fails(&path, "The copy is damaged, and it is not in the library any more.".to_string()),
                Err(end) => return Err(end),
            }
            self.all.doing(|doing| (doing.done, doing.bytes) = (doing.done + 1, doing.bytes + copy.1));
        }
        Ok(())
    }

    /// The playlists, hearts, plays and Atlas's own data: this month's file.
    fn data(&mut self, server: &Server) -> Result<(), Not> {
        let agent = subsonic::agent(server.address(), Duration::from_secs(180));
        let (total, mut comes) = match atlas::from_on(&agent, server, "/api/backup/data", 0) {
            Ok(Some(it)) => it,
            Ok(None) => return Err(Not::This("Atlas had no playlists and hearts to hand out.".to_string())),
            Err(why) if why.starts_with("Atlas says") => return Err(Not::This(why)),
            Err(why) => return Err(Not::Line(why)),
        };
        let mut out = Coming::new(self.root)?;
        let mut held = vec![0; 256 * 1024];
        loop {
            self.all.goes()?;
            match comes.read(&mut held) {
                Ok(0) => break,
                Ok(n) => out.takes(&held[..n])?,
                Err(why) if why.kind() == ErrorKind::Interrupted => {}
                Err(_) => return Err(Not::Line("Atlas's answer could not be read.".to_string())),
            }
        }
        if out.size != total {
            return Err(Not::Line("Atlas's data did not come whole.".to_string()));
        }
        let (year, month, _) = days::date((now() / DAY) as i64);
        let name = format!("ATLAS data {year}-{:02}.zip", month + 1);
        out.is_whole(|| self.all.goes(), None)?;
        self.all.state().holds.data = Some(total);
        fs::rename(self.root.join(COMING), self.root.join("Data").join(name)).map_err(|why| Not::This(on_drive(&why)))
    }

    /// Brings one file. `before` is how much was copied before it.
    fn copy(&mut self, server: &Server, kind: Kind, row: &Row, before: u64) -> Result<(), Not> {
        let known = self.copies(kind).get(&row.path).map(|copy| copy.0.clone());
        let (names, is_new) = (names(&row.path), known.is_none());
        // The list may be lost, or an earlier run cut off before it was written: then the copy is there already.
        if known.is_none() {
            let first = self.at(kind, &names(0));
            let is_it = fs::metadata(&first).is_ok_and(|about| about.is_file() && about.len() == row.size && time_of(&about).abs_diff(row.changed) <= NEAR as u64);
            if is_it && !self.is_taken(kind, &names(0)) {
                if let Some(sum) = sum_of(&first, || self.all.goes()).map_err(|end| Not::End(end.unwrap_or(End::Stopped)))? {
                    self.copies(kind).insert(row.path.clone(), Copy(names(0), row.size, row.changed, sum));
                    return Ok(());
                }
            }
        }
        while self.desk.is_busy() {
            self.all.wait(LOOK)?;
        }
        let (size, changed, sum) = self.comes(server, kind, row, before)?;
        let name = match known {
            Some(name) => name,
            None => {
                let mut free = None;
                for n in 0..100 {
                    let name = names(n);
                    if self.is_taken(kind, &name) {
                        continue;
                    }
                    let at = self.at(kind, &name);
                    if !at.exists() {
                        free = Some(name);
                        break;
                    }
                    // Something the list doesn't know. The same file is the copy; any other one stays as it is.
                    if fs::metadata(&at).is_ok_and(|about| about.len() == size) && sum_of(&at, || self.all.goes()).ok().flatten().as_ref() == Some(&sum) {
                        let _ = fs::remove_file(self.root.join(COMING));
                        self.copies(kind).insert(row.path.clone(), Copy(name, size, changed, sum));
                        return Ok(());
                    }
                }
                free.ok_or_else(|| Not::This("There is no name left for it in the backup.".to_string()))?
            }
        };
        let to = self.at(kind, &name);
        let done = to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::rename(self.root.join(COMING), &to));
        done.map_err(|why| self.not_kept(&why))?;
        *(if is_new { &mut self.last.new } else { &mut self.last.changed }) += 1;
        self.copies(kind).insert(row.path.clone(), Copy(name, size, changed, sum));
        Ok(())
    }

    /// Whether another file of the library has this name in the backup, on a disk that doesn't tell large letters from small ones.
    fn is_taken(&self, kind: Kind, name: &str) -> bool {
        let (small, copies) = (name.to_lowercase(), if kind == Kind::Music { &self.book.music } else { &self.book.videos });
        // Most copies have the name the library has, so most are found without looking through all of them.
        copies.get(name).is_some_and(|copy| copy.0 == name) || copies.values().any(|copy| copy.0.len() == name.len() && copy.0.to_lowercase() == small)
    }

    fn not_kept(&self, why: &io::Error) -> Not {
        if matches!(why.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::ReadOnlyFilesystem) {
            return Not::End(End::Trouble(on_drive(why)));
        }
        Not::This(on_drive(why))
    }

    /// Fetches one file a part at a time, each part taking its turn at the desk's gate, so that songs and covers go first. It is
    /// whole when this comes back, and read again from the drive: how large it is, when it was changed, and its sum.
    fn comes(&mut self, server: &Server, kind: Kind, row: &Row, before: u64) -> Result<(u64, i64, String), Not> {
        let path = format!("/api/backup/file?part={}&name={}", kind.part(), encoded(&row.path));
        let (agent, turn) = (subsonic::agent(server.address(), Duration::from_secs(30)), self.desk.gate().long());
        let (mut out, mut mark, mut step) = (Coming::new(self.root)?, None::<String>, atlas::STEP);
        let mut whole = None::<u64>;
        while row.size > 0 && whole.is_none_or(|total| out.size < total) {
            self.all.goes()?;
            let (part, took) = {
                let _turn = self.desk.gate().enter_for(&turn);
                let asked = Instant::now();
                (atlas::part(&agent, server, &path, None, out.size, out.size + step - 1), asked.elapsed())
            };
            let (bytes, total, its) = match part {
                Ok(Part::Of(bytes, total, its)) => (bytes, total, its),
                Ok(Part::Nothing) => return Err(Not::Gone),
                Ok(Part::Same | Part::Past) => return Err(Not::Line("The file changed while it came.".to_string())),
                Err(why) if why.starts_with("Atlas says") => return Err(Not::This(why)),
                Err(why) => return Err(Not::Line(why)),
            };
            if bytes.is_empty() || whole.is_some_and(|all| all != total) || mark.as_ref().is_some_and(|mark| *mark != its) {
                return Err(Not::Line("The file changed while it came.".to_string()));
            }
            out.takes(&bytes)?;
            step = atlas::next_step(bytes.len() as u64, took);
            (whole, mark) = (Some(total), Some(its));
            self.all.doing(|doing| doing.bytes = before + out.size);
        }
        // When it was changed stands in its mark, "1700000000000-20000": it may be another one than the list has by now.
        let changed = mark.as_deref().and_then(|mark| mark.split_once('-')?.0.parse().ok()).unwrap_or(row.changed);
        let size = out.size;
        Ok((size, changed, out.is_whole(|| self.all.goes(), Some(changed))?))
    }
}

/// A file as it comes, with its sum.
struct Coming {
    path: PathBuf,
    file: File,
    sum: Context,
    size: u64,
}

impl Coming {
    fn new(root: &Path) -> Result<Coming, Not> {
        let path = root.join(COMING);
        let file = File::create(&path).map_err(|why| Not::End(End::Trouble(on_drive(&why))))?;
        Ok(Coming { path, file, sum: Context::new(&SHA256), size: 0 })
    }

    fn takes(&mut self, bytes: &[u8]) -> Result<(), Not> {
        self.file.write_all(bytes).map_err(|why| {
            let words = on_drive(&why);
            // A drive for all systems takes no file over 4 GB. Everything else is the drive's.
            if why.kind() == ErrorKind::FileTooLarge { Not::This(words) } else { Not::End(End::Trouble(words)) }
        })?;
        self.sum.update(bytes);
        self.size += bytes.len() as u64;
        Ok(())
    }

    /// Reads it again from the drive. Its sum when it is what came.
    fn is_whole(self, goes: impl Fn() -> Result<(), End>, changed: Option<i64>) -> Result<String, Not> {
        if let Some(changed) = changed.and_then(|changed| u64::try_from(changed).ok()) {
            let _ = self.file.set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_millis(changed)));
        }
        self.file.sync_all().map_err(|why| Not::End(End::Trouble(on_drive(&why))))?;
        drop(self.file);
        let came = hex(self.sum.finish().as_ref());
        let kept = sum_of(&self.path, goes).map_err(|end| Not::End(end.unwrap_or(End::Stopped)))?;
        if kept.as_ref() != Some(&came) {
            return Err(Not::This("What was written to the drive is not what it gives back.".to_string()));
        }
        Ok(came)
    }
}

/// The sum of a file, or None when it can't be read. An error only when it was told to stop.
fn sum_of(path: &Path, goes: impl Fn() -> Result<(), End>) -> Result<Option<String>, Option<End>> {
    let Ok(mut file) = File::open(path) else { return Ok(None) };
    let (mut sum, mut held) = (Context::new(&SHA256), vec![0; 1024 * 1024]);
    loop {
        goes().map_err(Some)?;
        match file.read(&mut held) {
            Ok(0) => return Ok(Some(hex(sum.finish().as_ref()))),
            Ok(n) => sum.update(&held[..n]),
            Err(why) if why.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Ok(None),
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Each thing there is, how much of it, and how it stands.
fn parts(state: &State, runs: Option<&Doing>) -> Vec<Json> {
    let last = state.kept.last.as_ref();
    let holds = if runs.is_some() { &state.holds } else { last.map_or(&state.holds, |last| &last.holds) };
    let failed = |is: &dyn Fn(&str) -> bool| last.is_some_and(|last| last.failed.iter().any(|one| is(&one.what)));
    let rest = |is_failed: bool| if last.is_none() { "none" } else if is_failed { "failed" } else { "checked" };
    let files = match runs.map(|runs| runs.what) {
        Some("copies" | "checks") => "copying",
        Some(_) => "waits",
        None => rest(failed(&|what| what != DATA)),
    };
    let data = match (runs.map(|runs| runs.what), state.data_came) {
        (Some("looks"), _) => "waits",
        (Some("data"), _) => "copying",
        (Some(_), Some(came)) => if came { "checked" } else { "failed" },
        _ => rest(failed(&|what| what == DATA)),
    };
    let mut told = vec![json!({"id": "music", "count": holds.songs, "bytes": holds.bytes, "stands": files})];
    if state.kept.videos {
        told.push(json!({"id": "videos", "count": holds.videos.map(|it| it.0), "bytes": holds.videos.map(|it| it.1), "stands": files}));
    }
    let loved = holds.loved;
    told.push(json!({"id": "playlists", "count": holds.playlists, "stands": data}));
    told.push(json!({"id": "hearts", "count": loved.map(|it| it.0), "albums": loved.map(|it| it.1), "artists": loved.map(|it| it.2), "stands": data}));
    told.push(json!({"id": "history", "count": holds.plays, "stands": data}));
    told.push(json!({"id": "atlas", "bytes": holds.data, "stands": data}));
    told
}

/// The drive a folder is on.
mod drive {
    use std::path::Path;

    #[cfg(unix)]
    pub fn free(folder: &Path) -> Option<u64> {
        use std::os::unix::ffi::OsStrExt;
        let path = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
        let mut told = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        // Safety: the path ends in a zero, and `told` is only read when the call says that it filled it.
        let told = unsafe { (libc::statvfs(path.as_ptr(), told.as_mut_ptr()) == 0).then(|| told.assume_init()) }?;
        #[allow(clippy::unnecessary_cast)] // (they are of other sizes on other systems)
        Some(told.f_bavail as u64 * told.f_frsize as u64)
    }

    /// A drive's own name on a Mac, else that it is this computer's.
    #[cfg(unix)]
    pub fn name(folder: &Path) -> String {
        let mut parts = folder.iter().skip(1).filter_map(|part| part.to_str());
        match (parts.next(), parts.next()) {
            (Some("Volumes"), Some(name)) => name.to_string(),
            _ => "This Mac".to_string(),
        }
    }

    #[cfg(windows)]
    fn wide(words: &std::ffi::OsStr) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        words.encode_wide().chain([0]).collect()
    }

    #[cfg(windows)]
    pub fn free(folder: &Path) -> Option<u64> {
        use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::PCWSTR};
        let (path, mut free) = (wide(folder.as_os_str()), 0);
        // Safety: the path ends in a zero and outlives the call.
        unsafe { GetDiskFreeSpaceExW(PCWSTR(path.as_ptr()), Some(&mut free), None, None) }.ok()?;
        Some(free)
    }

    /// "Samsung T7 (E:)", or the folder that is shared when it is another computer's.
    #[cfg(windows)]
    pub fn name(folder: &Path) -> String {
        use std::path::{Component, Prefix};
        use windows::{Win32::Storage::FileSystem::GetVolumeInformationW, core::PCWSTR};
        let Some(Component::Prefix(prefix)) = folder.components().next() else { return "This PC".to_string() };
        let letter = match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => char::from(letter).to_ascii_uppercase(),
            Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => return format!("{} on {}", share.to_string_lossy(), server.to_string_lossy()),
            _ => return "This PC".to_string(),
        };
        let (root, mut held) = (wide(std::ffi::OsStr::new(&format!("{letter}:\\"))), [0u16; 64]);
        // Safety: the path ends in a zero and outlives the call, and the name is written into `held`, whose length goes with it.
        let known = unsafe { GetVolumeInformationW(PCWSTR(root.as_ptr()), Some(&mut held), None, None, None, None) }.is_ok();
        let label = String::from_utf16_lossy(&held[..held.iter().position(|one| *one == 0).unwrap_or(0)]);
        match (known && !label.trim().is_empty(), letter) {
            (true, _) => format!("{} ({letter}:)", label.trim()),
            (false, 'C') => "This PC (C:)".to_string(),
            (false, _) => format!("Drive {letter}:"),
        }
    }

    #[cfg(not(any(unix, windows)))]
    pub fn free(_: &Path) -> Option<u64> {
        None
    }

    #[cfg(not(any(unix, windows)))]
    pub fn name(_: &Path) -> String {
        String::new()
    }
}

/// The backup's own folder in the one that was chosen, which may be that folder itself.
fn place(folder: &Path) -> PathBuf {
    if folder.file_name().is_some_and(|name| name == NAME) || has_book(folder) { folder.to_path_buf() } else { folder.join(NAME) }
}

fn has_book(root: &Path) -> bool {
    root.join(BOOK).is_file() || root.join(BOOK_BEFORE).is_file()
}

/// The library on the NAS, seen as a drive: Doctor's trash is only there. ATLAS never writes in it.
fn is_the_library(folder: &Path) -> bool {
    folder.ancestors().any(|at| at.join(".doctor-trash").exists() || at.join("library").join(".doctor-trash").exists())
}

/// The names a file may get in the backup: the one it has in the library, made so that every system takes it, and then the same
/// with a number.
fn names(path: &str) -> impl Fn(usize) -> String {
    let whole = path.split('/').map(plain).collect::<Vec<_>>().join("/");
    move |n| {
        if n == 0 {
            return whole.clone();
        }
        let from = whole.rfind('/').map_or(0, |at| at + 1);
        let end = whole[from..].rfind('.').filter(|at| *at > 0).map_or(whole.len(), |at| from + at);
        format!("{} ({}){}", &whole[..end], n + 1, &whole[end..])
    }
}

/// A name that Windows takes as well: without the signs it keeps for itself, no point or space at the end, and not one of its own.
fn plain(name: &str) -> String {
    let mut plain: String = name.chars().map(|one| if one.is_control() || "<>:\"/\\|?*".contains(one) { '_' } else { one }).collect();
    if plain.ends_with(['.', ' ']) {
        plain.pop();
        plain.push('_');
    }
    let stem = plain.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered = |of: &str| stem.strip_prefix(of).is_some_and(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit() && rest != "0");
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT") { format!("_{plain}") } else { plain }
}

/// A path as it stands in an address.
fn encoded(path: &str) -> String {
    path.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~/".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

/// Why something could not be written, for people.
fn on_drive(why: &io::Error) -> String {
    match why.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "The drive is full.".to_string(),
        ErrorKind::ReadOnlyFilesystem => "The drive can only be read.".to_string(),
        ErrorKind::PermissionDenied => "ATLAS may not write in the backup's folder.".to_string(),
        ErrorKind::FileTooLarge => "The drive takes no file this large.".to_string(),
        _ => format!("The drive did not take it: {why}."),
    }
}

fn time_of(about: &fs::Metadata) -> i64 {
    about.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map_or(0, |since| since.as_millis() as i64)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// The list in the backup, or the one before it, or an empty one: then the copies are found again one by one. A name in it that
/// leads out of the backup is no copy.
fn read_book(root: &Path) -> Book {
    let read = |name: &str| fs::read(root.join(name)).ok().and_then(|text| serde_json::from_slice::<Book>(&text).ok());
    let mut book = read(BOOK).or_else(|| read(BOOK_BEFORE)).unwrap_or_default();
    let inside = |copy: &Copy| Path::new(&copy.0).components().all(|part| matches!(part, Component::Normal(_)));
    book.music.retain(|_, copy| inside(copy));
    book.videos.retain(|_, copy| inside(copy));
    book
}

fn write_book(root: &Path, book: &mut Book) -> io::Result<()> {
    book.v = 1;
    let (part, to) = (root.join("atlas-backup.new.json"), root.join(BOOK));
    let mut file = File::create(&part)?;
    file.write_all(&serde_json::to_vec(book)?)?;
    file.sync_all()?;
    drop(file);
    if to.is_file() {
        fs::rename(&to, root.join(BOOK_BEFORE))?;
    }
    fs::rename(&part, &to)
}

/// Under another name first, so that it is never half of it.
fn write(state: &State) -> Result<(), String> {
    let Some(file) = &state.file else { return Err("What is known of the backup was not opened.".to_string()) };
    let part = file.with_extension("part");
    let done = file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&part, serde_json::to_vec(&state.kept)?)).and_then(|()| fs::rename(&part, file));
    done.map_err(|why| format!("What is known of the backup could not be kept: {why}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_that_every_system_takes() {
        for (name, is) in [
            ("01 Lanterns.flac", "01 Lanterns.flac"),
            ("What?: \"Yes\" <1/2>|*", "What__ _Yes_ _1_2___"),
            ("Godspeed.", "Godspeed_"),
            ("Trail ", "Trail_"),
            ("con", "_con"),
            ("Aux.flac", "_Aux.flac"),
            ("com1.txt", "_com1.txt"),
            ("com0.txt", "com0.txt"),
            ("Console.flac", "Console.flac"),
            ("草東沒有派對", "草東沒有派對"),
            ("...And Justice", "...And Justice"),
        ] {
            assert_eq!(plain(name), is);
        }
    }

    #[test]
    fn a_second_one_of_a_name_gets_a_number_before_its_ending() {
        let of = |path, n| names(path)(n);
        assert_eq!(of("A/B.C/01 x.flac", 0), "A/B.C/01 x.flac");
        assert_eq!(of("A/B.C/01 x.flac", 1), "A/B.C/01 x (2).flac");
        assert_eq!(of("A/B.C/cover", 1), "A/B.C/cover (2)");
        assert_eq!(of("A/.hidden", 2), "A/.hidden (3)");
    }

    #[test]
    fn a_list_that_leads_elsewhere_is_no_list() {
        assert!(listed(&json!([["a/b.flac", 3, 4]])).is_some_and(|rows| rows.len() == 1));
        for bad in [json!([["../b", 3, 4]]), json!([["a//b", 3, 4]]), json!([["/a", 3, 4]]), json!([["a/./b", 3, 4]]), json!([["a", -3, 4]]), json!([["a"]]), json!({"a": 1}), json!(null)] {
            assert!(listed(&bad).is_none(), "{bad}");
        }
    }
}
