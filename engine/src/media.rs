//! What the app's pages ask for by address: a cover, and a song's sound.
//!
//! A page needs an address to put in a picture or a player. Navidrome's own addresses carry the sign-in, so
//! a page is never given one. It is given an address only the app understands instead, such as
//! `media://localhost/song/<id>`, and the app's Rust side answers it from here by asking Navidrome itself.
//!
//! - `/cover/<id>` and `/cover/<id>/<size>`: a cover, whole. `size` is the most its longer side may measure. Without
//!   one, or with "whole", it is the picture as it is in the library.
//!   A cover that moves is the one kind that is not sent whole: a page gets its first picture (`still`).
//! - `/song/<id>`: a song's file as it is on the server, never transcoded.
//!
//! An id is whatever Navidrome gave, with any mark that means something in an address written as `%` and two
//! hex digits (what JavaScript's `encodeURIComponent` does). It is handed to Navidrome as a value in a call,
//! never as part of the call's address, so no mark in it can change the call that is made.
//!
//! A player asks for a song in parts ("bytes 0 to 1", then "from byte 0 on", and from somewhere else when the
//! listener jumps). Each answer here holds 1 MB at most, however much was asked for, and says which bytes it
//! holds. The player then asks for what follows. So a song starts before all of it has arrived, and no answer
//! is ever big. The answer that holds a song's start is smaller still, 256 KB, because a player gets nothing
//! of an answer until all of it is there, and the start is what a listener waits for.
//!
//! **A slow line** (found on Joey's Mac, Dec 11, on 6.7 Mbit/s): a grid of albums asks for dozens of covers,
//! and each one that is on its way takes a share of the line from the song. `Desk` answers for the app with
//! that in mind: sound goes first, the covers asked for last go before older ones, and a cover that was
//! fetched is kept.
//!
//! **A line that drops** (Joey, Dec 12: "the app drops the song instantly and doesn't do any caching of the
//! song file"). Answering each part by asking Navidrome at that moment means the first part asked for after
//! the line drops fails, and a player gives a song up on one failed part. So `Desk::answer_ahead` fetches a
//! song ahead of the player and keeps it:
//!
//! - The first time a player asks for a song, a fetch of the whole file starts, a part at a time, from where
//!   the player is. A player's parts are answered from what has arrived, without asking Navidrome.
//! - When Navidrome can't be reached, the fetch waits a little and tries again, for as long as the song is
//!   the one asked for last. A player that asks for a part that is not here yet is kept waiting for it, up
//!   to a limit, in place of being told the song failed.
//! - Songs stay kept, up to so many bytes, the ones asked for longest ago going first. A song that is all
//!   here plays, jumps and plays again with no line at all.
//! - Only the song asked for last is fetched ahead, and once all of it is here, the one that plays after it
//!   (`Desk::then`). Skipping through ten songs does not fetch ten files.
//!
//! - With a folder to keep songs in (`Desk::keeping_on_disk`), a song that is all here is written there and
//!   leaves the memory. It is answered from the folder from then on, also after the app has been closed
//!   and opened again. The first time such a song is asked for after the app is opened, Navidrome is asked
//!   how long the file is now: a kept song of another length is deleted, since the file was changed.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::account::sentence;
use crate::ahead::Held;
use crate::kept::{self, Disk, Stored};
use crate::reader::{Follower, SongReader};
use crate::repair;
use crate::subsonic::{Part, Server, SubsonicError, written_out};

/// The most of a song that one answer holds: 1 MB.
pub const PART: u64 = 1024 * 1024;
/// How often a reader's flag is looked at while the reader waits for a part: ten times a second.
const STOP_LOOK: Duration = Duration::from_millis(100);
/// The most that the answer with a song's first byte holds: 256 KB. About a second of a 24-bit FLAC.
pub const FIRST: u64 = 256 * 1024;
/// How many bytes of covers are kept at most: 128 MB. A cover at the size a grid asks for is about 50,000, one as it
/// is in the library half a million to 12 million.
pub const KEPT: usize = 128 * 1024 * 1024;
/// A cover bigger than this is not kept: 16 MB.
const TOO_BIG_TO_KEEP: usize = 16 * 1024 * 1024;
/// The biggest song that is sent whole, to a caller that did not ask for a part: 256 MB.
const WHOLE: u64 = 256 * 1024 * 1024;
/// How many bytes of songs are kept at most: 512 MB. A CD-quality album is about 300 MB, one song at 24/192
/// can be 200 MB. A song bigger than this is not kept: it is answered a part at a time, as it is asked for.
pub const SONGS_KEPT: u64 = 512 * 1024 * 1024;
/// How many bytes of songs are kept on disk at most, when the app does not say: 4 GB. About three albums
/// at 24/96, or thirteen at CD quality.
pub const SONGS_ON_DISK: u64 = 4 * 1024 * 1024 * 1024;
/// How long a player is kept waiting for a part of a song that has not arrived, before it is told so.
pub const WAIT: Duration = Duration::from_secs(30);
/// How long the fetch of a song waits before it tries again, the first time Navidrome can't be reached. It
/// waits twice as long each time after, up to `RETRY_LONGEST`.
pub const RETRY_FIRST: Duration = Duration::from_secs(1);
pub const RETRY_LONGEST: Duration = Duration::from_secs(8);
/// The sizes of covers that are kept with a download: for the lists, and for its page.
pub(crate) const COVERS_KEPT: [&str; 2] = ["400", "whole"];
/// The header on a cover that is the first picture of one that moves.
pub const FIRST_OF_MOVING: &str = "Atlas-First-Of-Moving";
/// The longest id that is passed on. Real ones are about 22 characters.
const MAX_ID: usize = 200;

/// An answer for a page: an HTTP status, headers, and the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    /// The value of a header, such as "Content-Range".
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }
}

/// Answers what a page asked for. `path` is the address's path, such as "/song/abc". `range` is the request's
/// Range header, when it has one. A failure is an answer too: a status that says what kind, and a sentence.
pub fn answer(server: &Server, path: &str, range: Option<&str>) -> Answer {
    let mut parts = path.strip_prefix('/').unwrap_or(path).split('/');
    let (kind, id, more, rest, over) = (parts.next(), parts.next(), parts.next(), parts.next(), parts.next());
    if !matches!(kind, Some("cover" | "song")) {
        return refuse(404, "there is nothing at that address");
    }
    let Some(id) = id.and_then(plain).filter(|id| is_an_id(id)) else {
        return refuse(400, "that address does not name a cover or a song the way it should");
    };
    let id = id.as_str();
    // A playlist's cover keeps its id when it changes. So a page may put a mark of the change at the end,
    // such as "v20261217T0206", which makes it another address. It says nothing else.
    let rest = rest.filter(|turn| over.is_some() || kind != Some("cover") || !is_a_turn(turn));
    match (kind, more, rest) {
        (Some("cover"), None | Some("whole"), None) => cover(server, id, None),
        (Some("cover"), Some(size), None) => match size.parse::<u32>() {
            Ok(size) if (1..=4096).contains(&size) => cover(server, id, Some(size)),
            _ => refuse(400, "that is not a size a cover can have"),
        },
        (Some("song"), None, None) => song(server, id, range),
        _ => refuse(404, "there is nothing at that address"),
    }
}

fn is_a_turn(text: &str) -> bool {
    text.strip_prefix('v').is_some_and(|turn| turn.len() <= 40 && turn.bytes().all(|byte| byte.is_ascii_alphanumeric()))
}

/// Decides which covers are asked of Navidrome, and when.
///
/// - Only so many at a time. A page full of albums asks for all its covers at once. Navidrome works on a few
///   at a time, lines up to a hundred more, and answers the ones after that "too many".
/// - The one asked for last goes first. It is the one the person is looking at now. The ones asked for
///   earlier may belong to a page that was left.
/// - While a part of a song is on its way, one at a time. Every cover on its way takes a share of the line
///   from the song.
pub struct Gate {
    at_once: usize,
    line: Mutex<Line>,
    turn: Condvar,
}

#[derive(Default)]
struct Line {
    /// How many covers are being fetched.
    inside: usize,
    /// How many parts of songs are being fetched.
    sound: usize,
    /// Who is waiting. The highest place goes first.
    waiting: Vec<Place>,
    /// How many have ever come: the next one's number.
    came: u64,
}

/// A place in the line: whether it is a cover's, and its number.
type Place = (bool, u64);

/// The place of a file that comes in many parts, such as a moving cover. It is behind every cover, and before the files
/// that began before it. All its parts have it, so that a file asked for later goes first from then on.
pub struct Long(Place);

/// A turn at a gate. Someone waiting goes when this is dropped.
pub struct Pass<'a>(&'a Gate);

/// A part of a song on its way. While one is held, covers go one at a time.
pub struct Sound<'a>(&'a Gate);

impl Gate {
    /// A gate that lets `at_once` covers through at a time, and never fewer than one.
    pub fn new(at_once: usize) -> Gate {
        Gate { at_once: at_once.max(1), line: Mutex::default(), turn: Condvar::new() }
    }

    fn line(&self) -> std::sync::MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Waits for a turn to fetch a cover.
    pub fn enter(&self) -> Pass<'_> {
        self.wait_at((true, self.number()))
    }

    /// Takes a place for a file that comes in many parts.
    pub fn long(&self) -> Long {
        Long((false, self.number()))
    }

    /// Waits for a turn to fetch a part of it.
    pub fn enter_for(&self, file: &Long) -> Pass<'_> {
        self.wait_at(file.0)
    }

    fn number(&self) -> u64 {
        let mut line = self.line();
        line.came += 1;
        line.came
    }

    fn wait_at(&self, mine: Place) -> Pass<'_> {
        let mut line = self.line();
        line.waiting.push(mine);
        loop {
            let room = if line.sound > 0 { 1 } else { self.at_once };
            if line.inside < room && line.waiting.iter().max() == Some(&mine) {
                break;
            }
            line = self.turn.wait(line).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        line.waiting.retain(|one| *one != mine);
        line.inside += 1;
        drop(line);
        // There may be room for the one who came before this one, too.
        self.turn.notify_all();
        Pass(self)
    }

    /// Says that a part of a song is being fetched, until what is handed back is dropped. Sound never waits.
    pub fn sound(&self) -> Sound<'_> {
        self.line().sound += 1;
        Sound(self)
    }

    /// How many are waiting for a turn.
    pub fn waiting(&self) -> usize {
        self.line().waiting.len()
    }

    /// How busy it is: parts of songs on their way, covers on their way, covers waiting.
    fn busy(&self) -> (usize, usize, usize) {
        let line = self.line();
        (line.sound, line.inside, line.waiting.len())
    }
}

impl Drop for Pass<'_> {
    fn drop(&mut self) {
        self.0.line().inside -= 1;
        self.0.turn.notify_all();
    }
}

impl Drop for Sound<'_> {
    fn drop(&mut self) {
        self.0.line().sound -= 1;
        self.0.turn.notify_all();
    }
}

/// Answers for the app: what `answer` answers, with a gate for covers, and covers kept once fetched.
///
/// A kept cover is handed out again without asking Navidrome, until the app closes or room is needed for
/// newer ones. Most cover ids change when the cover does. The id of a disc's cover does not, so a changed
/// disc cover shows after the app is started again.
pub struct Desk {
    gate: Gate,
    room: usize,
    kept: Mutex<Kept>,
    covers: crate::offline::Snapshots,
    /// When the desk was set up: the record counts its seconds from here.
    since: Instant,
    /// Where a line goes for each thing asked of Navidrome, when someone wants to read them.
    record: Option<Box<dyn Fn(String) + Send + Sync>>,
    /// The songs fetched ahead and kept, and how many bytes of them there may be.
    shelf: Mutex<Shelf>,
    song_room: u64,
    patience: Patience,
    /// Told whenever something about a song on the shelf changes: a part came, it failed, it was put away.
    came: Condvar,
    /// The cover of the album a song is on, for a song with a cover of its own, by their numbers (`covers_by`).
    sleeve_of: OnceLock<SleeveOf>,
}

type SleeveOf = Box<dyn Fn(&Server, &str) -> Option<String> + Send + Sync>;

/// Why a song was not downloaded.
#[derive(Debug)]
pub enum NoDownload {
    /// It came, `bytes` of it, and this device did not take it.
    NotWritten { why: std::io::Error, bytes: u64 },
    DidNotCome(SubsonicError),
}

/// What the store hands a reader that asked for a song's bytes from one place on (`Desk::take`).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Taken {
    /// Bytes of the song, the first of them the byte asked for. And the file's length, when it is known.
    Part { bytes: Vec<u8>, total: Option<u64> },
    /// The song has no byte there: the place is its end, or past it. With the file's length, when known.
    End(Option<u64>),
    /// The bytes have not come: Navidrome can't be reached, or is slow. The store goes on fetching, and
    /// asking again waits for them again.
    NotYet,
    /// The song can't be had. Why, in a sentence.
    Failed(String),
}

/// How long the desk waits for a song: a player for a part, and the fetch before it tries again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patience {
    /// See `WAIT`.
    pub wait: Duration,
    /// See `RETRY_FIRST`.
    pub retry_first: Duration,
    /// See `RETRY_LONGEST`.
    pub retry_longest: Duration,
}

#[derive(Default)]
struct Shelf {
    /// Each song, under who is signed in, where, and the song's id.
    songs: HashMap<String, Ahead>,
    /// The song asked for last: the one that is fetched ahead.
    current: Option<String>,
    /// The song that plays after it, as its name here and its id. It is fetched once the current one needs
    /// no more fetching.
    next: Option<(String, String)>,
    clock: u64,
    /// How many songs have ever been put here: the next one's number.
    made: u64,
    /// The songs kept on disk, when there is a folder for them.
    disk: Option<Disk>,
    /// The kept songs that are known to be what Navidrome has now: fetched, or compared, since the app
    /// was opened.
    checked: HashSet<String>,
    /// The songs the listener wants kept on this device, made small or as they are. Nothing of these goes to make room.
    downloads: Option<Disk>,
    /// Whether songs come made small (`Server::small`). None until somebody chose: then a song is always the file as it is,
    /// and nothing below counts.
    small: Option<bool>,
    /// Which way a song goes that plays, or plays next, by its name as a whole file: true for small. It holds until the
    /// song is over, whatever becomes of the line, so that nobody reads one half of the one file and one of the other.
    ways: HashMap<String, bool>,
}

/// What a song's name ends in that is kept made small. So the two are two songs here, and never mixed up.
const SMALL: &str = "\nopus 320";

fn is_small(name: &str) -> bool {
    name.ends_with(SMALL)
}

impl Shelf {
    /// True when a song is kept on disk, in either folder.
    fn keeps(&self, name: &str) -> bool {
        let key = kept::key(name);
        self.disk.as_ref().is_some_and(|disk| disk.has(&key)) || self.downloads.as_ref().is_some_and(|disk| disk.has(&key))
    }

    /// A kept song, to read from.
    fn get(&mut self, name: &str) -> Option<Stored> {
        let key = kept::key(name);
        self.disk.as_mut().and_then(|disk| disk.get(&key)).or_else(|| self.downloads.as_mut().and_then(|disk| disk.get(&key)))
    }

    fn peek(&self, name: &str) -> Option<&Stored> {
        let key = kept::key(name);
        self.disk.as_ref().and_then(|disk| disk.peek(&key)).or_else(|| self.downloads.as_ref().and_then(|disk| disk.peek(&key)))
    }

    /// Deletes a kept song.
    fn drop_kept(&mut self, name: &str) {
        let key = kept::key(name);
        for disk in [&mut self.disk, &mut self.downloads].into_iter().flatten() {
            disk.remove(&key);
        }
    }

    /// The name a song has here, by which way it goes. A whole file that is here already is as good as it gets and costs
    /// nothing. Without a line it is what there is.
    fn named(&self, server: &Server, id: &str) -> String {
        let whole = song_name(server, id);
        let Some(wants_small) = self.small.filter(|_| !repair::is_a_guest(id)) else { return whole };
        let small = format!("{whole}{SMALL}");
        let goes_small = self.ways.get(&whole).copied().unwrap_or_else(|| {
            let whole_is_here = self.keeps(&whole) || self.songs.get(&whole).and_then(|song| song.held.as_ref()).is_some_and(Held::whole);
            !whole_is_here && (wants_small || (!server.line().up && self.keeps(&small)))
        });
        if goes_small { small } else { whole }
    }

    /// The same, for a song that plays now or next: from here on it goes that way.
    fn settle(&mut self, server: &Server, id: &str) -> String {
        let name = self.named(server, id);
        if self.small.is_some() {
            self.ways.insert(song_name(server, id), is_small(&name));
        }
        name
    }

    /// Songs that are over may go another way the next time.
    fn forget_ways(&mut self) {
        let mut keep = HashSet::new();
        keep.extend(self.current.as_deref().map(|name| name.trim_end_matches(SMALL).to_string()));
        keep.extend(self.next.as_ref().map(|(name, _)| name.trim_end_matches(SMALL).to_string()));
        keep.extend(self.songs.iter().filter(|(_, song)| song.readers > 0).map(|(name, _)| name.trim_end_matches(SMALL).to_string()));
        self.ways.retain(|name, _| keep.contains(name));
    }
}

/// One song on the shelf.
struct Ahead {
    /// Which song on the shelf this is. A fetch that finds another number under its name was left behind.
    number: u64,
    /// The file as far as it has arrived. None until the first part has come and said how long the file is.
    held: Option<Held>,
    content_type: Option<String>,
    /// Where the player last asked for something that was not here: the fetch goes on from there.
    wanted: u64,
    /// Where a player last asked for anything of it.
    at: u64,
    /// When it was last asked for, by the shelf's clock.
    asked: u64,
    /// True while a fetch of it is running.
    filling: bool,
    /// How many players are waiting for a part of it, and how many of them are readers of the engine, which stop
    /// waiting as soon as they are not wanted any more.
    waiting: usize,
    readers: usize,
    /// Why the last try at fetching failed, while it is being tried again.
    trouble: Option<String>,
    /// What to answer, once fetching it has failed in a way that trying again does not mend.
    failed: Option<Answer>,
    /// True for a song that can't be kept: too big, or of a length Navidrome does not say.
    plain: bool,
}

impl Ahead {
    fn new(number: u64) -> Ahead {
        Ahead { number, held: None, content_type: None, wanted: 0, at: 0, asked: 0, filling: false, waiting: 0, readers: 0, trouble: None, failed: None, plain: false }
    }

    /// True when no more of it will be fetched: all of it is here, it is not kept, or it failed.
    fn settled(&self) -> bool {
        self.plain || self.failed.is_some() || self.held.as_ref().is_some_and(Held::whole)
    }
}

#[derive(Default)]
struct Kept {
    /// Each cover, with when it was last asked for.
    covers: HashMap<String, (Answer, u64)>,
    bytes: usize,
    clock: u64,
}

impl Desk {
    /// A desk that asks Navidrome for `covers_at_once` covers at a time and keeps `KEPT` bytes of them.
    pub fn new(covers_at_once: usize) -> Desk {
        Desk::with_room(covers_at_once, KEPT)
    }

    /// The same, keeping `room` bytes of covers at most.
    pub fn with_room(covers_at_once: usize, room: usize) -> Desk {
        Desk {
            gate: Gate::new(covers_at_once),
            room,
            kept: Mutex::default(),
            covers: Default::default(),
            since: Instant::now(),
            record: None,
            shelf: Mutex::default(),
            song_room: SONGS_KEPT,
            patience: Patience { wait: WAIT, retry_first: RETRY_FIRST, retry_longest: RETRY_LONGEST },
            came: Condvar::new(),
            sleeve_of: OnceLock::new(),
        }
    }

    /// The same desk, keeping `room` bytes of songs at most.
    pub fn keeping_songs(mut self, room: u64) -> Desk {
        self.song_room = room;
        self
    }

    /// The same desk, keeping songs that have arrived whole in the folder `dir`, `room` bytes of them at the
    /// most. What is in the folder already is kept on. A folder that can't be used keeps nothing.
    pub fn keeping_on_disk(self, dir: &Path, room: u64) -> Desk {
        self.keep_on_disk(dir, room);
        self
    }

    /// Has a desk that is already answering keep songs on disk from now on, as `keeping_on_disk` does. The
    /// record gets a line that says what is in the folder.
    pub fn keep_on_disk(&self, dir: &Path, room: u64) {
        let disk = Disk::open(dir, room);
        let (count, bytes) = disk.used();
        self.shelf().disk = Some(disk);
        self.say(format!("songs on disk: {count} kept, {:.1} MB, room for {:.0} MB", bytes as f64 / 1_000_000.0, room as f64 / 1_000_000.0));
    }

    /// The same desk, waiting for songs as `patience` says.
    pub fn patient(mut self, patience: Patience) -> Desk {
        self.patience = patience;
        self
    }

    /// Has the desk write a line for each thing it asks of Navidrome: what, how long it waited for its
    /// turn, how long Navidrome took, and what came back. A cover handed out from what is kept gets no line.
    /// The lines hold ids and no sign-in.
    pub fn recording(mut self, record: impl Fn(String) + Send + Sync + 'static) -> Desk {
        self.record = Some(Box::new(record));
        self
    }

    /// Cache rendered stills by server, user, cover id, revision and size.
    pub fn keep_covers(&self, dir: &Path) {
        self.covers.open(dir, 512);
    }

    /// An album has another cover now: what is kept of the old one goes. `covers` are the numbers it had.
    pub fn let_go(&self, server: &Server, covers: &[String]) {
        let paths = || covers.iter().flat_map(|cover| [cover.clone(), written_out(cover)]).flat_map(|cover| ["whole", "400", "1200"].map(|size| format!("/cover/{cover}/{size}")));
        for path in paths() {
            self.covers.drop(&cover_name(server, &path));
        }
        let mut kept = self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        for path in paths() {
            if let Some((gone, _)) = kept.covers.remove(&cover_name(server, &path)) {
                kept.bytes -= gone.body.len();
            }
        }
    }

    /// Has somebody say which album a song is on. Navidrome gives each song a cover of its own ("mf-…"), and what is kept with
    /// a download is the album's: without a line it stands in for the song's.
    pub fn covers_by(&self, sleeve_of: impl Fn(&Server, &str) -> Option<String> + Send + Sync + 'static) {
        let _ = self.sleeve_of.set(Box::new(sleeve_of));
    }

    /// A cover without a line. One that is here in another size, or as it was before it changed, is better than none.
    fn offline_cover(&self, server: &Server, path: &str) -> Answer {
        let whose = |path: &str| cover_name(server, path);
        let id = path.split('/').nth(2).unwrap_or_default();
        let others = |id: &str| COVERS_KEPT.map(|size| whose(&cover_path(id, size)));
        let own = || std::iter::once(whose(path)).chain(others(id)).find_map(|name| self.covers.get(&name));
        let albums = || {
            let song = plain(id).filter(|id| id.starts_with("mf-"))?;
            let cover = self.sleeve_of.get()?(server, song[3..].rsplit_once('_').map_or(&song[3..], |(song, _)| song))?;
            others(&written_out(&cover)).iter().find_map(|name| self.covers.get(name))
        };
        let Some((kind, body)) = own().or_else(albums) else {
            return refuse(404, "This cover has not been saved on this computer.");
        };
        Answer {
            status: 200,
            headers: vec![("Content-Type", kind), ("Content-Length", body.len().to_string()), ("Cache-Control", "no-store".into())],
            body,
        }
    }

    /// The gate its covers go through.
    pub fn gate(&self) -> &Gate {
        &self.gate
    }

    /// Answers what a page asked for, as `answer` does.
    pub fn answer(&self, server: &Server, path: &str, range: Option<&str>) -> Answer {
        let asked = Instant::now();
        if !path.starts_with("/cover/") {
            let _sound = self.gate.sound();
            let others = self.gate.busy();
            let sent = answer(server, path, range);
            self.note(asked, path, range, Duration::ZERO, &sent, (others.0 - 1, others.1, others.2));
            return sent;
        }
        // A cover belongs to whoever is signed in, on that server.
        let name = cover_name(server, path);
        if let Some(kept) = self.kept(&name) {
            return kept;
        }
        let _turn = self.gate.enter();
        // The same cover may have been fetched for someone else while this one waited.
        if let Some(kept) = self.kept(&name) {
            return kept;
        }
        if !server.line().up && self.covers.enabled() {
            return self.offline_cover(server, path);
        }
        let (waited, others) = (asked.elapsed(), self.gate.busy());
        let fetched = answer(server, path, None);
        self.note(asked, path, None, waited, &fetched, (others.0, others.1 - 1, others.2));
        if fetched.status == 200 && fetched.body.len() <= TOO_BIG_TO_KEEP.min(self.room) {
            self.covers.put(&name, fetched.header("Content-Type").unwrap_or("application/octet-stream"), &fetched.body);
            self.keep(name, &fetched);
        } else if fetched.status != 200 && !server.line().up && self.covers.enabled() {
            return self.offline_cover(server, path);
        }
        fetched
    }

    /// The bytes of a cover, for a page to work out its colours from: a page may show what a `media:` address
    /// answers with, but not read it. `path` is the cover's address as the page shows it, "/cover/al-1/400",
    /// so one that is on show already is not fetched again. A failure is the sentence that says why.
    pub fn cover_bytes(&self, server: &Server, path: &str) -> Result<Vec<u8>, String> {
        if !path.starts_with("/cover/") {
            return Err("That is not the address of a cover.".to_string());
        }
        let answer = self.answer(server, path, None);
        if answer.status == 200 { Ok(answer.body) } else { Err(String::from_utf8_lossy(&answer.body).into_owned()) }
    }

    /// Answers what a page asked for, as `answer` does, with one difference: a part of a song comes from the
    /// song as it is fetched ahead and kept (see the top of this file). The first one to ask for a song
    /// starts the fetching.
    pub fn answer_ahead(self: &Arc<Desk>, server: &Arc<Server>, path: &str, range: Option<&str>) -> Answer {
        if let (Some(id), Some(range)) = (song_id(path), range)
            && let Some(answer) = self.part_ahead(server, path, &id, range, None)
        {
            return answer;
        }
        self.answer(server, path, range)
    }

    /// Asks for a song's first four bytes the way a player does, and says what came of it: whether they
    /// arrived, and a line about it. The line describes what arrived ("206, audio/flac, 4 bytes, the start
    /// of a FLAC file"), or is the sentence that says why nothing did.
    ///
    /// A player that fails to load a song says only "not supported", whatever went wrong: a song that could
    /// not be fetched reads the same as a file it can't play. This tells the two apart.
    pub fn look_at_song(self: &Arc<Desk>, server: &Arc<Server>, id: &str) -> (bool, String) {
        if !is_an_id(id) {
            return (false, "That is not the id of a song.".to_string());
        }
        let range = "bytes=0-3";
        let answer = match self.part_ahead(server, &format!("/song/{id}"), id, range, None) {
            Some(answer) => answer,
            // A song that is not kept: Navidrome is asked for the part.
            None => song(server, id, Some(range)),
        };
        if answer.status == 206 { (true, describe(&answer)) } else { (false, String::from_utf8_lossy(&answer.body).into_owned()) }
    }

    /// A song's bytes from the byte `from` on, for the engine's reader (`reader.rs`). They come from the
    /// same store a page's player is answered from: fetched ahead, kept in memory, then on disk. So the
    /// engine fetches nothing a second time, and its asking counts as a player's: the song becomes the one
    /// asked for last, and the fetching goes on from where the reader is.
    ///
    /// One call hands over one part at the most (`PART`, or `FIRST` for the song's start). A song that is
    /// not kept is asked of Navidrome a part at a time, as it is for a player.
    ///
    /// `stop` is the reader's flag: a wait for a part that has not come ends soon after it is set.
    pub(crate) fn take(self: &Arc<Desk>, server: &Arc<Server>, id: &str, from: u64, stop: &AtomicBool) -> Taken {
        if !is_an_id(id) {
            return Taken::Failed("That is not the id of a song.".to_string());
        }
        let range = format!("bytes={from}-");
        let answer = match self.part_ahead(server, &format!("/song/{id}"), id, &range, Some(stop)) {
            Some(answer) => answer,
            None => song(server, id, Some(&range)),
        };
        let total = total_of(&answer);
        match answer.status {
            206 => Taken::Part { bytes: answer.body, total },
            416 => Taken::End(total),
            504 => Taken::NotYet,
            _ => Taken::Failed(String::from_utf8_lossy(&answer.body).into_owned()),
        }
    }

    /// How much of a song is here: how many of its bytes, and how many it has in all. None for a song that
    /// is not kept, or whose first part has not come yet.
    pub fn song_here(&self, server: &Server, id: &str) -> Option<(u64, u64)> {
        let shelf = self.shelf();
        let name = shelf.named(server, id);
        if let Some(held) = shelf.songs.get(&name).and_then(|song| song.held.as_ref()) {
            return Some((held.here(), held.total()));
        }
        shelf.peek(&name).map(|stored| (stored.total, stored.total))
    }

    /// True when nothing more of a song has to come for it to be played on to its end from where it is. What was jumped
    /// over may be missing.
    pub fn rest_here(&self, server: &Server, id: &str) -> bool {
        let shelf = self.shelf();
        let name = shelf.named(server, id);
        match shelf.songs.get(&name) {
            Some(song) => song.held.as_ref().is_some_and(|held| held.rest(song.at)),
            None => shelf.keeps(&name),
        }
    }

    /// A song to read beside whoever plays it, as far as it has arrived and on as it arrives: see
    /// `reader::Follower`. `total` is how long its file is (`song_here`).
    pub fn follow(self: &Arc<Desk>, server: &Server, id: &str, total: u64, stop: impl Fn(bool) -> bool + Send + 'static) -> Follower {
        Follower::new(self.clone(), self.shelf().named(server, id), total, Box::new(stop))
    }

    /// How long a song's file is, and the bytes of it that are here in a row from `from`, `most` of them at
    /// the most. No bytes when the one at `from` has not come. None for a song that is not kept. This is no
    /// player's asking: which song is fetched next, and from where, stays as it is.
    pub(crate) fn peek(&self, name: &str, from: u64, most: u64) -> Option<(u64, Vec<u8>)> {
        let shelf = self.shelf();
        if let Some(held) = shelf.songs.get(name).and_then(|song| song.held.as_ref()) {
            return Some((held.total(), held.read(from, most).to_vec()));
        }
        let stored = shelf.peek(name)?.clone();
        // A file that is read takes a moment, and whoever plays needs the shelf.
        drop(shelf);
        Some((stored.total, stored.read(from, most).ok()?))
    }

    /// True when a song is kept on disk.
    pub fn song_on_disk(&self, server: &Server, id: &str) -> bool {
        let shelf = self.shelf();
        let whole = song_name(server, id);
        shelf.keeps(&whole) || (shelf.small.is_some() && shelf.keeps(&format!("{whole}{SMALL}")))
    }

    /// A reader of one song, for a decoder: see `reader::SongReader`. Setting `stop` makes it give up.
    pub fn reader(self: &Arc<Desk>, server: &Arc<Server>, id: &str, stop: Arc<AtomicBool>) -> SongReader {
        SongReader::new(self.clone(), server.clone(), id, stop)
    }

    /// Says which song plays after the one asked for last, by its id. It is fetched ahead too, once the
    /// one asked for last is all here, so that a line that drops does not stop the sound at a song's end.
    /// None when nothing follows. Only one song is ever "the next": naming another stops the fetch of the
    /// one named before, and what came of it stays kept.
    pub fn then(self: &Arc<Desk>, server: &Arc<Server>, id: Option<&str>) {
        let mut shelf = self.shelf();
        shelf.next = id.filter(|id| is_an_id(id)).map(|id| (shelf.settle(server, id), id.to_string()));
        shelf.forget_ways();
        self.start_next(server, &mut shelf);
        drop(shelf);
        self.came.notify_all();
    }

    /// Starts fetching the song that plays next, when it is time to and it is not being fetched already.
    fn start_next(self: &Arc<Desk>, server: &Arc<Server>, shelf: &mut Shelf) {
        let Some((name, id)) = shelf.next.clone() else { return };
        if shelf.current.as_deref() == Some(name.as_str()) || !may_fill(shelf, &name) {
            return;
        }
        // Kept on disk already: nothing to fetch.
        if shelf.keeps(&name) {
            return;
        }
        shelf.clock += 1;
        let made = &mut shelf.made;
        let song = shelf.songs.entry(name.clone()).or_insert_with(|| {
            *made += 1;
            Ahead::new(*made)
        });
        // One that failed is left as it is: it is tried anew when a player asks for it.
        if song.filling || song.settled() {
            return;
        }
        song.asked = shelf.clock;
        song.filling = true;
        let number = song.number;
        let (desk, server) = (self.clone(), server.clone());
        std::thread::spawn(move || desk.fill(&server, &name, &id, number));
    }

    /// The file of this song on the server is another one now. What is kept of it goes, unless it is the song asked for last:
    /// that one plays to its end as it is, and is compared with the server's when it is asked for again.
    pub fn is_another(&self, server: &Server, id: &str) {
        let whole = song_name(server, id);
        let mut shelf = self.shelf();
        shelf.checked.remove(&whole);
        for name in [format!("{whole}{SMALL}"), whole] {
            if shelf.current.as_deref() != Some(name.as_str()) {
                shelf.songs.remove(&name);
                shelf.drop_kept(&name);
            }
        }
        drop(shelf);
        self.came.notify_all();
    }

    /// Has songs come made small from now on, or as they are. The one that plays goes on as it came.
    pub fn come_small(self: &Arc<Desk>, server: Option<&Arc<Server>>, small: bool) {
        let mut shelf = self.shelf();
        if shelf.small.replace(small) == Some(small) {
            return;
        }
        // The one that follows goes the new way, unless all of it is here.
        let next = shelf.next.take();
        shelf.forget_ways();
        drop(shelf);
        if let (Some(server), Some((_, id))) = (server, next) {
            self.then(server, Some(&id));
        }
    }

    /// Whether a song comes made small when it is played now, or came that way if it plays already. False where nobody chose.
    pub fn comes_small(&self, server: &Server, id: &str) -> bool {
        let shelf = self.shelf();
        shelf.small.is_some() && is_small(&shelf.named(server, id))
    }

    /// Has a folder for what the listener wants kept on this device. Nothing in it is thrown out to make room.
    pub fn keep_downloads(&self, dir: &Path) {
        let disk = Disk::open(dir, u64::MAX);
        let (count, bytes) = disk.used();
        self.shelf().downloads = Some(disk);
        self.covers.open_for_good(&dir.join("covers"));
        self.say(format!("downloads: {count}, {:.1} MB", bytes as f64 / 1_000_000.0));
    }

    /// How much room the downloads take with their covers, in bytes.
    pub fn downloads_take(&self) -> u64 {
        self.shelf().downloads.as_ref().map_or(0, |disk| disk.used().1) + self.covers.good_takes()
    }

    /// Whether a song is downloaded.
    pub fn downloaded(&self, server: &Server, id: &str) -> bool {
        self.download_of(server, id).is_some()
    }

    /// Whether a song that is downloaded is made small, and how long its file is. None when it is not downloaded.
    pub(crate) fn download_of(&self, server: &Server, id: &str) -> Option<(bool, u64)> {
        let whole = song_name(server, id);
        let keys = [(false, kept::key(&whole)), (true, kept::key(&format!("{whole}{SMALL}")))];
        let shelf = self.shelf();
        keys.iter().find_map(|(is_small, key)| Some((*is_small, shelf.downloads.as_ref()?.total(key)?)))
    }

    /// Where the downloads lie.
    pub(crate) fn downloads_dir(&self) -> Option<std::path::PathBuf> {
        Some(self.shelf().downloads.as_ref()?.dir().to_path_buf())
    }

    /// Has a song's file that is here already among the downloads, by moving it there. What was here of the song goes, unless it
    /// plays: nobody reads one half of the one file and one of the other.
    pub(crate) fn take_download(&self, server: &Server, id: &str, is_small: bool, file: &Path) -> std::io::Result<()> {
        let whole = song_name(server, id);
        let small = format!("{whole}{SMALL}");
        let (name, other) = if is_small { (small, whole) } else { (whole, small) };
        let is_on = self.is_on(server, id);
        let mut shelf = self.shelf();
        let downloads = shelf.downloads.as_mut().ok_or(std::io::ErrorKind::NotFound)?;
        downloads.take(&kept::key(&name), file)?;
        downloads.remove(&kept::key(&other));
        if let Some(disk) = shelf.disk.as_mut().filter(|_| !is_on) {
            disk.remove(&kept::key(&name));
        }
        Ok(())
    }

    /// True while the song that plays, or the one after it, is still being fetched: a download waits for that.
    pub fn is_busy(&self) -> bool {
        self.shelf().songs.values().any(|song| song.filling)
    }

    /// True while a song plays, or is the one that plays next: what is kept of it stays as it is until it is over.
    pub fn is_on(&self, server: &Server, id: &str) -> bool {
        let (shelf, whole) = (self.shelf(), song_name(server, id));
        let is_it = |name: &String| name.trim_end_matches(SMALL) == whole;
        shelf.ways.contains_key(&whole) || shelf.current.as_ref().is_some_and(is_it) || shelf.next.as_ref().is_some_and(|(name, _)| is_it(name))
    }

    /// How much room there is where the downloads are kept, in bytes, when the system says.
    pub(crate) fn room_for_downloads(&self) -> Option<u64> {
        crate::backup::drive::free(&self.downloads_dir()?)
    }

    /// The covers of what is downloaded are kept beside its songs, by their paths: "/cover/al-1/400".
    pub(crate) fn covers_stay(&self, server: &Server, paths: &[String]) {
        self.covers.stay(paths.iter().map(|path| cover_name(server, path)));
    }

    pub(crate) fn covers_let_go(&self, server: &Server, paths: &[String]) {
        self.covers.let_go(paths.iter().map(|path| cover_name(server, path)));
    }

    /// The same, and nothing is kept of them.
    pub(crate) fn covers_forget(&self, server: &Server, paths: &[String]) {
        self.covers.forget(paths.iter().map(|path| cover_name(server, path)));
    }

    pub(crate) fn cover_stays(&self, server: &Server, path: &str) -> bool {
        self.covers.stays(&cover_name(server, path))
    }

    /// Has a cover here that is to stay. One that was on show already was written nowhere by asking for it again.
    pub(crate) fn bring_cover(&self, server: &Server, path: &str) {
        let answer = self.answer(server, path, None);
        if answer.status == 200 && server.line().up && !self.cover_stays(server, path) {
            self.covers.put(&cover_name(server, path), answer.header("Content-Type").unwrap_or("application/octet-stream"), &answer.body);
        }
    }

    /// Fetches a song made small and keeps it for good. One that was played that way is here already, unless its file on the
    /// server is another one now (`anew`).
    pub fn download(&self, server: &Server, id: &str, anew: bool, goes: impl Fn() -> bool) -> Result<(), NoDownload> {
        let name = format!("{}{SMALL}", song_name(server, id));
        let key = kept::key(&name);
        let here = self.shelf().disk.as_ref().filter(|_| !anew).and_then(|disk| disk.peek(&key).cloned());
        let (song, kind) = match here.and_then(|stored| Some((stored.read(0, stored.total).ok()?, stored.content_type))) {
            Some(here) => here,
            None => server.small(id, goes).map_err(NoDownload::DidNotCome)?,
        };
        let failed = |why| NoDownload::NotWritten { why, bytes: song.len() as u64 };
        let Some((dir, number)) = self.shelf().downloads.as_mut().map(|disk| (disk.dir().to_path_buf(), disk.next_number())) else {
            return Err(NoDownload::DidNotCome(SubsonicError::Setup("there is no folder for downloads".into())));
        };
        let written = Disk::write(&dir, number, &kind, &song).map_err(failed)?;
        let mut shelf = self.shelf();
        if let Some(disk) = shelf.downloads.as_mut() {
            disk.adopt(&key, &written).map_err(failed)?;
        }
        // Once is enough. A song that plays from the other folder is not in the way: it is read part by part, by its name.
        if let Some(disk) = shelf.disk.as_mut() {
            disk.remove(&key);
        }
        Ok(())
    }

    /// Takes a download off this device.
    pub fn undownload(&self, server: &Server, id: &str) {
        let whole = song_name(server, id);
        if let Some(disk) = self.shelf().downloads.as_mut() {
            disk.remove(&kept::key(&format!("{whole}{SMALL}")));
            disk.remove(&kept::key(&whole));
        }
    }

    fn shelf(&self) -> MutexGuard<'_, Shelf> {
        self.shelf.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A line for the record about a song fetched ahead.
    fn say(&self, text: String) {
        if let Some(record) = &self.record {
            record(format!("{:>6.1} s  {text}", self.since.elapsed().as_secs_f64()));
        }
    }

    /// A part of a song, from what has been fetched ahead. Waits for it when it is not here yet. None for a
    /// song that can't be kept: that one is answered by asking Navidrome for the part.
    ///
    /// `stop` is a reader's flag (`reader.rs`). While it waits, the flag is looked at ten times a second, and
    /// once it is set the wait ends with "504". A player has no flag.
    fn part_ahead(self: &Arc<Desk>, server: &Arc<Server>, path: &str, id: &str, range: &str, stop: Option<&AtomicBool>) -> Option<Answer> {
        let Some(asked) = wanted(range) else { return Some(not_that_part(None)) };
        let began = Instant::now();
        let mut shelf = self.shelf();
        let on_shelf: &mut Shelf = &mut shelf;
        let name = on_shelf.settle(server, id);
        on_shelf.clock += 1;
        if on_shelf.current.as_deref() != Some(name.as_str()) {
            on_shelf.current = Some(name.clone());
            on_shelf.forget_ways();
        }
        // A song kept on disk is answered from there.
        if !on_shelf.songs.contains_key(&name) {
            if let Some(stored) = on_shelf.get(&name) {
                // What Navidrome makes of a song has no length it could be compared by.
                let first = on_shelf.checked.insert(name.clone()) && !is_small(&name);
                self.start_next(server, on_shelf);
                drop(shelf);
                if first {
                    self.say(format!("{path} from disk, {} bytes", stored.total));
                    self.check_kept(server, name.clone(), id.to_string(), stored.total);
                }
                let (from, most) = match span(asked, stored.total) {
                    Ok(span) => span,
                    Err(refusal) => return Some(refusal),
                };
                return match stored.read(from, most) {
                    Ok(bytes) => Some(a_part(Some(stored.content_type), from, bytes, Some(stored.total))),
                    // The kept file is not what it was. It is deleted, and the song is fetched.
                    Err(why) => {
                        self.shelf().drop_kept(&name);
                        self.say(format!("{path} on disk could not be read ({why}). It is fetched instead"));
                        self.part_ahead(server, path, id, range, stop)
                    }
                };
            }
        }
        // A song that failed for good is tried anew by the next one who asks for it.
        if on_shelf.songs.get(&name).is_some_and(|song| song.failed.is_some()) {
            on_shelf.songs.remove(&name);
        }
        let made = &mut on_shelf.made;
        // Where the fetch of a new one starts is set below, before the fetch can look: where this player asked.
        let song = on_shelf.songs.entry(name.clone()).or_insert_with(|| {
            *made += 1;
            Ahead::new(*made)
        });
        song.asked = on_shelf.clock;
        song.waiting += 1;
        song.readers += usize::from(stop.is_some());
        if let Wanted::Span(from, _) = asked {
            song.at = from;
        }
        let number = song.number;
        if !song.filling && !song.settled() {
            song.filling = true;
            let (desk, server, name, id) = (self.clone(), server.clone(), name.clone(), id.to_string());
            std::thread::spawn(move || desk.fill(&server, &name, &id, number));
        }
        let answer = loop {
            let Some(song) = shelf.songs.get_mut(&name) else {
                break Some(refuse(503, "the song was put away while it was being fetched. Play it again"));
            };
            if let Some(failed) = &song.failed {
                break Some(failed.clone());
            }
            if song.plain {
                break None;
            }
            match &song.held {
                Some(held) => {
                    let (from, most) = match span(asked, held.total()) {
                        Ok(span) => span,
                        Err(refusal) => break Some(refusal),
                    };
                    let bytes = held.read(from, most);
                    if !bytes.is_empty() {
                        break Some(a_part(song.content_type.clone(), from, bytes.to_vec(), Some(held.total())));
                    }
                    song.wanted = from;
                }
                None => {
                    if let Wanted::Span(from, _) = asked {
                        song.wanted = from;
                    }
                }
            }
            let Some(left) = self.patience.wait.checked_sub(began.elapsed()).filter(|left| !left.is_zero()) else {
                let why = song.trouble.clone().unwrap_or_else(|| "Navidrome is slow to hand it over".to_string());
                let why = why.trim_end_matches(['.', '!', '?']);
                break Some(refuse(504, &format!("the next part of the song has not come: {why}. It is fetched as soon as Navidrome can be reached. Press Play to go on")));
            };
            // A reader that was told to stop is not kept waiting for a part it no longer wants.
            if stop.is_some_and(|stop| stop.load(Ordering::SeqCst)) {
                break Some(refuse(504, "the reading of the song was stopped"));
            }
            let wait = if stop.is_some() { left.min(STOP_LOOK) } else { left };
            shelf = self.came.wait_timeout(shelf, wait).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
        };
        if let Some(song) = shelf.songs.get_mut(&name).filter(|song| song.number == number) {
            song.waiting = song.waiting.saturating_sub(1);
            song.readers = song.readers.saturating_sub(usize::from(stop.is_some()));
        }
        drop(shelf);
        if let Some(sent) = answer.as_ref().filter(|sent| sent.status >= 400) {
            self.say(format!("{path} {range}: {} ({}), after {:.1} s", sent.status, String::from_utf8_lossy(&sent.body), began.elapsed().as_secs_f64()));
        }
        answer
    }

    /// Fetches a song ahead of the player, part after part, until all of it is here. Stops when it is no
    /// longer the song asked for last or the one after it, when it is put away, and when it fails in a way
    /// that trying again does not mend. When it stops, the song that plays next may start.
    fn fill(self: &Arc<Desk>, server: &Arc<Server>, name: &str, id: &str, number: u64) {
        let path = format!("/song/{id}");
        let mut pause = self.patience.retry_first;
        loop {
            let (from, len, urgent) = {
                let mut shelf = self.shelf();
                let may = may_fill(&shelf, name);
                let keeps = shelf.disk.is_some() && !repair::is_a_guest(id);
                let Some(song) = shelf.songs.get_mut(name).filter(|song| song.number == number) else { return };
                // Before the first part has come, the file's length is not known: a part is asked for where
                // the player is.
                let gap = match &song.held {
                    Some(held) => held.gap(song.wanted),
                    None => Some((song.wanted, PART)),
                };
                let (Some((from, room)), true) = (gap, may) else {
                    song.filling = false;
                    let total = song.held.as_ref().map_or(0, Held::total);
                    // A song that is all here goes to disk, when songs are kept there.
                    let whole = match &song.held {
                        Some(held) if gap.is_none() && keeps => Some((held.read(0, total).to_vec(), song.content_type.clone().unwrap_or_default())),
                        _ => None,
                    };
                    self.start_next(server, &mut shelf);
                    let folder = shelf.disk.as_mut().map(|disk| (disk.dir().to_path_buf(), disk.next_number()));
                    drop(shelf);
                    if gap.is_none() {
                        self.say(format!("{path} ahead: all of it is here, {total} bytes"));
                    }
                    if let (Some((song, kind)), Some((dir, file))) = (whole, folder) {
                        self.to_disk(name, &path, number, &dir, file, &kind, &song);
                    }
                    return;
                };
                // Someone is waiting for this part when a player is waiting and the byte it asked for last
                // is not here. A player that was just served may not have left yet.
                let missing = song.held.as_ref().is_none_or(|held| held.read(song.wanted, 1).is_empty());
                (from, room.min(if from == 0 { FIRST } else { PART }), song.waiting > 0 && missing)
            };
            // A part someone is waiting for counts as sound at the gate: covers go one at a time behind it.
            let sound = urgent.then(|| self.gate.sound());
            let began = Instant::now();
            let to = from.saturating_add(len - 1);
            let got = if is_small(name) {
                // It comes whole or not at all: no part of it can be asked for.
                let goes = || {
                    let shelf = self.shelf();
                    may_fill(&shelf, name) && shelf.songs.get(name).is_some_and(|song| song.number == number)
                };
                server.small(id, goes).map(|(bytes, kind)| Part { total: Some(bytes.len() as u64), bytes, from: 0, content_type: Some(kind) })
            } else {
                server.stream_part(id, from, to)
            };
            drop(sound);
            let took = began.elapsed();

            let mut shelf = self.shelf();
            let on_shelf: &mut Shelf = &mut shelf;
            // How much room the song asked for last takes, when this is the one that plays after it.
            let beside = match &on_shelf.current {
                Some(current) if current != name => on_shelf.songs.get(current).and_then(|song| song.held.as_ref()).map_or(0, Held::total),
                _ => 0,
            };
            let Some(song) = on_shelf.songs.get_mut(name).filter(|song| song.number == number) else { return };
            let stopped = match got {
                Ok(part) if part.bytes.is_empty() => Some(not_that_part(part.total)),
                Ok(part) => {
                    if song.held.is_none() {
                        match part.total {
                            // The song that plays next never takes the room of the one that is playing.
                            Some(total) if total <= self.song_room && total.saturating_add(beside) > self.song_room => {
                                on_shelf.songs.remove(name);
                                drop(shelf);
                                self.came.notify_all();
                                self.say(format!("{path} ahead: not fetched yet, there is no room for it beside the song asked for last"));
                                return;
                            }
                            Some(total) if total <= self.song_room => {
                                song.held = Some(Held::new(total));
                                song.content_type = part.content_type.clone();
                            }
                            // Too big to keep, or of a length Navidrome does not say.
                            _ => {
                                song.plain = true;
                                song.filling = false;
                                self.start_next(server, on_shelf);
                                drop(shelf);
                                self.came.notify_all();
                                self.say(format!("{path} ahead: not kept, it is answered a part at a time"));
                                return;
                            }
                        }
                    }
                    match song.held.as_mut().filter(|held| part.total == Some(held.total())) {
                        Some(held) => {
                            held.put(part.from, &part.bytes);
                            song.trouble = None;
                            pause = self.patience.retry_first;
                            let (here, total) = (held.here(), held.total());
                            make_room(on_shelf, name, self.song_room);
                            drop(shelf);
                            self.came.notify_all();
                            let last = part.from + part.bytes.len() as u64 - 1;
                            let mut said = format!("{path} ahead: bytes {}-{last}/{total}, {:.2} s", part.from, took.as_secs_f64());
                            if part.bytes.len() >= 100_000 && took >= Duration::from_millis(50) {
                                said.push_str(&format!(", {:.1} Mbit/s", part.bytes.len() as f64 * 8.0 / 1_000_000.0 / took.as_secs_f64()));
                            }
                            self.say(format!("{said}. {} % of it is here.", here * 100 / total.max(1)));
                            continue;
                        }
                        None => Some(refuse(502, "the song's file on the server changed while it was being fetched. Play it again")),
                    }
                }
                Err(why) if passes(&why) => {
                    song.trouble = Some(why.to_string());
                    self.came.notify_all();
                    self.say(format!("{path} ahead: bytes {from}-{to} did not come ({why}). Trying again in {:.1} s.", pause.as_secs_f64()));
                    // Wait, unless the song is put away or another one is asked for meanwhile.
                    let until = Instant::now() + pause;
                    loop {
                        let left = until.saturating_duration_since(Instant::now());
                        let mine = may_fill(&shelf, name) && shelf.songs.get(name).is_some_and(|song| song.number == number);
                        if left.is_zero() || !mine {
                            break;
                        }
                        shelf = self.came.wait_timeout(shelf, left).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
                    }
                    pause = (pause * 2).min(self.patience.retry_longest);
                    continue;
                }
                Err(SubsonicError::Http(416)) => Some(not_that_part(None)),
                Err(why) => Some(failed(&why)),
            };
            if let Some(answer) = stopped {
                let said = format!("{path} ahead: stopped. {} ({})", answer.status, String::from_utf8_lossy(&answer.body));
                song.failed = Some(answer);
                song.filling = false;
                self.start_next(server, &mut shelf);
                drop(shelf);
                self.came.notify_all();
                self.say(said);
                return;
            }
        }
    }

    /// Writes a song that is all here to the folder of kept songs, and takes it out of the memory once it
    /// is there. A failure is said in the record and changes nothing: the song stays in memory.
    #[allow(clippy::too_many_arguments)]
    fn to_disk(&self, name: &str, path: &str, number: u64, dir: &Path, file: u64, kind: &str, song: &[u8]) {
        // The writing takes as long as the disk takes, so nothing is held meanwhile.
        let written = Disk::write(dir, file, kind, song);
        let mut shelf = self.shelf();
        let on_shelf: &mut Shelf = &mut shelf;
        // Put away meanwhile, by signing out or to make room: it is not kept after all.
        let still = on_shelf.songs.get(name).is_some_and(|song| song.number == number);
        let Some(disk) = on_shelf.disk.as_mut().filter(|_| still) else {
            if let Ok(written) = written {
                let _ = std::fs::remove_file(written);
            }
            return;
        };
        let kept = written.and_then(|written| disk.adopt(&kept::key(name), &written));
        let (count, bytes) = disk.used();
        let said = match kept {
            Ok(true) => {
                on_shelf.songs.remove(name);
                // It was fetched a moment ago, so it is what Navidrome has now.
                on_shelf.checked.insert(name.to_string());
                format!("{path} kept on disk. {count} {} there, {:.1} MB", if count == 1 { "song" } else { "songs" }, bytes as f64 / 1_000_000.0)
            }
            Ok(false) => format!("{path} is too big for the room on disk. It stays in memory"),
            Err(why) => format!("{path} could not be kept on disk ({why}). It stays in memory"),
        };
        drop(shelf);
        self.came.notify_all();
        self.say(said);
    }

    /// Asks Navidrome how long a song's file is now, for a song kept on disk that has not been compared
    /// since the app was opened. A kept song of another length is deleted, and so is one Navidrome no longer
    /// has. When Navidrome can't be reached, the kept song is taken as it is.
    fn check_kept(self: &Arc<Desk>, server: &Arc<Server>, name: String, id: String, total: u64) {
        let (desk, server) = (self.clone(), server.clone());
        std::thread::spawn(move || {
            let why = match server.stream_part(&id, 0, 0) {
                Ok(part) if part.total.is_some_and(|now| now != total) => "the file on the server is another one now",
                Err(SubsonicError::Refused { code: 70, .. }) => "Navidrome no longer has the song",
                _ => return,
            };
            if let Some(disk) = desk.shelf().disk.as_mut() {
                disk.remove(&kept::key(&name));
            }
            desk.say(format!("/song/{id} on disk: {why}. The kept one is deleted"));
        });
    }

    fn note(&self, asked: Instant, path: &str, range: Option<&str>, waited: Duration, sent: &Answer, others: (usize, usize, usize)) {
        if let Some(record) = &self.record {
            let at = asked.saturating_duration_since(self.since);
            record(line(at, path, range, waited, asked.elapsed().saturating_sub(waited), sent, others));
        }
    }

    fn kept(&self, name: &str) -> Option<Answer> {
        let mut kept = self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        kept.clock += 1;
        let now = kept.clock;
        kept.covers.get_mut(name).map(|(cover, asked)| {
            *asked = now;
            cover.clone()
        })
    }

    fn keep(&self, name: String, cover: &Answer) {
        let mut kept = self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        kept.clock += 1;
        let now = kept.clock;
        if let Some((old, _)) = kept.covers.insert(name, (cover.clone(), now)) {
            kept.bytes -= old.body.len();
        }
        kept.bytes += cover.body.len();
        // Make room: the one that was asked for longest ago goes first.
        while kept.bytes > self.room {
            let Some(oldest) = kept.covers.iter().min_by_key(|(_, (_, asked))| *asked).map(|(name, _)| name.clone()) else { break };
            if let Some((gone, _)) = kept.covers.remove(&oldest) {
                kept.bytes -= gone.body.len();
            }
        }
    }
}

/// Where a cover is asked for. `id` is written out.
pub(crate) fn cover_path(id: &str, size: &str) -> String {
    format!("/cover/{id}/{size}")
}

/// The name a cover is kept under: it belongs to whoever is signed in, on that server.
fn cover_name(server: &Server, path: &str) -> String {
    format!("{}\n{}\n{path}", server.address(), server.user())
}

/// The name a song is kept under: it belongs to whoever is signed in, on that server.
fn song_name(server: &Server, id: &str) -> String {
    format!("{}\n{}\n{id}", server.address(), server.user())
}

/// The id in an address that names a song, such as "/song/abc". None for any other address.
fn song_id(path: &str) -> Option<String> {
    let mut parts = path.strip_prefix('/').unwrap_or(path).split('/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("song"), Some(id), None) => plain(id).filter(|id| is_an_id(id)),
        _ => None,
    }
}

/// True for a failure that may be gone on the next try: Navidrome could not be reached, or what stands in
/// front of it said it is down.
fn passes(why: &SubsonicError) -> bool {
    matches!(why, SubsonicError::Unreachable(_) | SubsonicError::Http(500..=599))
}

/// True when a song may be fetched ahead now: it is the one asked for last, a reader waits for a part of it, or it is
/// the one that plays after the one asked for last and that one needs no more fetching. Two songs are read at once
/// while it is worked out how the one goes over into the other: neither may leave the other's reader waiting.
fn may_fill(shelf: &Shelf, name: &str) -> bool {
    if shelf.current.as_deref() == Some(name) || shelf.songs.get(name).is_some_and(|song| song.readers > 0) {
        return true;
    }
    shelf.next.as_ref().is_some_and(|(next, _)| next == name) && shelf.current.as_ref().is_some_and(|current| settled(shelf, current))
}

/// True when no more of a song will be fetched: what is on the shelf of it is settled, or it is kept on disk.
fn settled(shelf: &Shelf, name: &str) -> bool {
    shelf.songs.get(name).is_some_and(Ahead::settled) || shelf.keeps(name)
}

/// Which bytes of a song of `total` bytes an answer to a player holds: where they start, and how many at
/// the most. The refusal, when the song has no such part.
fn span(asked: Wanted, total: u64) -> Result<(u64, u64), Answer> {
    let (from, to) = match asked {
        Wanted::Span(from, to) => (from, to),
        Wanted::Last(count) => (total.saturating_sub(count), None),
    };
    if from >= total {
        return Err(not_that_part(Some(total)));
    }
    // The answer with the song's start is a small one, as it is when Navidrome is asked.
    let most = if from == 0 { FIRST } else { PART };
    Ok((from, to.map_or(most, |to| most.min((to - from).saturating_add(1)))))
}

/// Puts kept songs away until what is left fits in `room`: the one asked for longest ago goes first. The
/// one named `keep` never goes. Neither does the song asked for last: it is `keep`, or `keep` was only let
/// in because the two fit in the room together.
fn make_room(shelf: &mut Shelf, keep: &str, room: u64) {
    loop {
        let kept: u64 = shelf.songs.values().filter_map(|song| song.held.as_ref()).map(Held::total).sum();
        if kept <= room {
            return;
        }
        let oldest = shelf.songs.iter().filter(|(name, song)| name.as_str() != keep && song.held.is_some()).min_by_key(|(_, song)| song.asked).map(|(name, _)| name.clone());
        let Some(oldest) = oldest else { return };
        shelf.songs.remove(&oldest);
    }
}

/// One line of the desk's record:
/// `  12.3 s  /song/abc bytes=0-: 206, bytes 0-262143/31000000, 0.29 s, 7.1 Mbit/s. Meanwhile: 1 cover.`
///
/// `at` is when it was asked, `waited` how long it waited for its turn, `took` how long Navidrome took after
/// that, and `others` what else was going on when it went: parts of songs on their way, covers on their way,
/// covers waiting.
fn line(at: Duration, path: &str, range: Option<&str>, waited: Duration, took: Duration, sent: &Answer, others: (usize, usize, usize)) -> String {
    let mut said = format!("{:>6.1} s  {path}", at.as_secs_f64());
    if let Some(range) = range {
        said.push_str(&format!(" {range}"));
    }
    said.push_str(&format!(": {}", sent.status));
    if (200..300).contains(&sent.status) {
        match sent.header("Content-Range") {
            Some(which) => said.push_str(&format!(", {which}")),
            None => said.push_str(&format!(", {} bytes", sent.body.len())),
        }
        if sent.header(FIRST_OF_MOVING).is_some() {
            said.push_str(", the first picture of a cover that moves");
        }
    } else {
        said.push_str(&format!(" ({})", String::from_utf8_lossy(&sent.body)));
    }
    if waited >= Duration::from_millis(50) {
        said.push_str(&format!(", waited {:.2} s for its turn", waited.as_secs_f64()));
    }
    said.push_str(&format!(", {:.2} s", took.as_secs_f64()));
    // A rate means something only for an answer of some size that took some time.
    if (200..300).contains(&sent.status) && sent.body.len() >= 100_000 && took >= Duration::from_millis(50) {
        said.push_str(&format!(", {:.1} Mbit/s", sent.body.len() as f64 * 8.0 / 1_000_000.0 / took.as_secs_f64()));
    }
    let (sound, covers, waiting) = others;
    let count = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let meanwhile: Vec<String> = [
        (sound > 0).then(|| count(sound, "other part of a song", "other parts of songs")),
        (covers > 0).then(|| count(covers, "cover", "covers")),
        (waiting > 0).then(|| format!("{} waiting", count(waiting, "cover", "covers"))),
    ]
    .into_iter()
    .flatten()
    .collect();
    if meanwhile.is_empty() { said.push('.') } else { said.push_str(&format!(". Meanwhile: {}.", meanwhile.join(", "))) }
    said
}

/// Something that can be an id: not empty, not long, and nothing in it that is not a character to print.
fn is_an_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_ID && !text.chars().any(char::is_control)
}

/// Turns each `%` and two hex digits in a part of an address back into the byte it stands for. None when a
/// `%` is not followed by two hex digits, or when what comes out is not text.
pub(crate) fn plain(part: &str) -> Option<String> {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let pair = part.get(at + 1..at + 3)?;
            if !pair.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return None;
            }
            out.push(u8::from_str_radix(pair, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Says in a line what an answer is, for a record on screen: "200, image/jpeg, 34,112 bytes, a JPEG picture",
/// or "400: That is not a size a cover can have." A page can't see why a picture did not load. This can.
pub fn describe(answer: &Answer) -> String {
    if !(200..300).contains(&answer.status) {
        return format!("{}: {}", answer.status, String::from_utf8_lossy(&answer.body));
    }
    let body = &answer.body;
    let looks_like = if body.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "a JPEG picture"
    } else if body.starts_with(b"\x89PNG\r\n\x1a\n") {
        "a PNG picture"
    } else if body.len() >= 12 && &body[..4] == b"RIFF" && &body[8..12] == b"WEBP" {
        "a WebP picture"
    } else if body.starts_with(b"GIF8") {
        "a GIF picture"
    } else if body.starts_with(b"fLaC") {
        "the start of a FLAC file"
    } else if body.is_empty() {
        "nothing in it"
    } else {
        "not a kind of file this knows by its first bytes"
    };
    let kind = answer.header("Content-Type").unwrap_or("no kind given");
    let grouped = crate::grouped(body.len() as u64);
    format!("{}, {kind}, {grouped} {}, {looks_like}", answer.status, if body.len() == 1 { "byte" } else { "bytes" })
}

fn cover(server: &Server, id: &str, size: Option<u32>) -> Answer {
    match server.cover(id, size) {
        Ok(picture) => {
            let mut headers = vec![
                ("Content-Type", picture.content_type.unwrap_or_else(|| "application/octet-stream".to_string())),
                ("Content-Length", picture.bytes.len().to_string()),
                // A cover's id changes when the cover does, so one that was fetched can be kept for a while.
                ("Cache-Control", "private, max-age=3600".to_string()),
            ];
            if picture.first_of_moving {
                // For the record of what was asked for. A page has no use for it.
                headers.push((FIRST_OF_MOVING, "yes".to_string()));
            }
            Answer { status: 200, headers, body: picture.bytes }
        }
        Err(why) => failed(&why),
    }
}

/// The part of a file a Range header asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wanted {
    /// From this byte, to that one when it is named. Both counted from 0, both included.
    Span(u64, Option<u64>),
    /// The last so many bytes.
    Last(u64),
}

/// Reads "bytes=0-1", "bytes=500-" and "bytes=-200". None for anything else, more than one part included.
fn wanted(range: &str) -> Option<Wanted> {
    let (unit, span) = range.trim().split_once('=')?;
    if !unit.trim().eq_ignore_ascii_case("bytes") || span.contains(',') {
        return None;
    }
    let (from, to) = span.trim().split_once('-')?;
    let (from, to) = (from.trim(), to.trim());
    let number = |text: &str| if text.bytes().all(|byte| byte.is_ascii_digit()) { text.parse::<u64>().ok() } else { None };
    match (from.is_empty(), to.is_empty()) {
        (true, true) => None,
        (true, false) => number(to).filter(|count| *count > 0).map(Wanted::Last),
        (false, true) => number(from).map(|from| Wanted::Span(from, None)),
        (false, false) => {
            let (from, to) = (number(from)?, number(to)?);
            (from <= to).then_some(Wanted::Span(from, Some(to)))
        }
    }
}

fn song(server: &Server, id: &str, range: Option<&str>) -> Answer {
    let Some(range) = range else { return whole_song(server, id) };
    let (from, to) = match wanted(range) {
        Some(Wanted::Span(from, to)) => (from, to),
        Some(Wanted::Last(count)) => {
            // Where the last bytes start can't be known without the file's length. One byte is asked for to learn it.
            let total = match server.stream_part(id, 0, 0) {
                Ok(first) => first.total,
                Err(why) => return failed(&why),
            };
            let Some(total) = total else { return not_that_part(None) };
            (total.saturating_sub(count), None)
        }
        None => return not_that_part(None),
    };
    // The answer with the song's start is a small one, so that the song starts soon.
    let most = if from == 0 { FIRST } else { PART };
    let to = to.unwrap_or(u64::MAX).min(from.saturating_add(most - 1));
    match server.stream_part(id, from, to) {
        Ok(part) if part.bytes.is_empty() => not_that_part(part.total),
        Ok(part) => a_part(part.content_type, part.from, part.bytes, part.total),
        Err(SubsonicError::Http(416)) => not_that_part(None),
        Err(why) => failed(&why),
    }
}

/// The answer that holds a part of a song: the bytes, where in the file they sit, and how long the file is.
fn a_part(content_type: Option<String>, from: u64, bytes: Vec<u8>, total: Option<u64>) -> Answer {
    let last = from + bytes.len() as u64 - 1;
    let total = total.map_or("*".to_string(), |total| total.to_string());
    Answer {
        status: 206,
        headers: vec![
            ("Content-Type", content_type.unwrap_or_else(|| "application/octet-stream".to_string())),
            ("Content-Range", format!("bytes {from}-{last}/{total}")),
            ("Content-Length", bytes.len().to_string()),
            ("Accept-Ranges", "bytes".to_string()),
            ("Cache-Control", "no-store".to_string()),
        ],
        body: bytes,
    }
}

/// A song for a caller that asked for all of it at once. A player never does: it asks for parts.
fn whole_song(server: &Server, id: &str) -> Answer {
    let stream = match server.stream(id) {
        Ok(stream) => stream,
        Err(why) => return failed(&why),
    };
    if stream.length.is_some_and(|length| length > WHOLE) {
        return refuse(413, "that song is too big to send whole. Ask for it in parts");
    }
    let mut body = Vec::new();
    match stream.reader.take(WHOLE + 1).read_to_end(&mut body) {
        Ok(_) if body.len() as u64 > WHOLE => refuse(413, "that song is too big to send whole. Ask for it in parts"),
        Ok(_) if stream.length.is_some_and(|length| length != body.len() as u64) => refuse(502, "the connection to Navidrome dropped before the whole song arrived"),
        Ok(_) => Answer {
            status: 200,
            headers: vec![
                ("Content-Type", stream.content_type.unwrap_or_else(|| "application/octet-stream".to_string())),
                ("Content-Length", body.len().to_string()),
                ("Accept-Ranges", "bytes".to_string()),
                ("Cache-Control", "no-store".to_string()),
            ],
            body,
        },
        Err(_) => refuse(502, "the connection to Navidrome dropped before the whole song arrived"),
    }
}

/// The file's length, as an answer about a part of a song says it in its Content-Range (`a_part`,
/// `not_that_part`). None when the answer does not say.
fn total_of(answer: &Answer) -> Option<u64> {
    let (_, range) = answer.headers.iter().find(|(name, _)| *name == "Content-Range")?;
    range.rsplit_once('/')?.1.parse().ok()
}

/// "The file has no such part": the answer to a Range that can't be met. Says the file's length when it is known.
fn not_that_part(total: Option<u64>) -> Answer {
    let mut answer = refuse(416, "the song has no such part");
    answer.headers.push(("Content-Range", format!("bytes */{}", total.map_or("*".to_string(), |total| total.to_string()))));
    answer
}

/// A failure of a call to Navidrome, as an answer. The sentence never holds the password or a signed address:
/// `SubsonicError` sees to that.
fn failed(why: &SubsonicError) -> Answer {
    let status = match why {
        SubsonicError::Setup(_) => 400,
        SubsonicError::Refused { code: 70, .. } => 404,
        SubsonicError::Refused { code: 40, .. } => 401,
        SubsonicError::Unreachable(_) | SubsonicError::Http(_) | SubsonicError::Refused { .. } | SubsonicError::BadAnswer(_) => 502,
    };
    refuse(status, &why.to_string())
}

fn refuse(status: u16, why: &str) -> Answer {
    Answer {
        status,
        headers: vec![("Content-Type", "text/plain; charset=utf-8".to_string()), ("Cache-Control", "no-store".to_string())],
        body: sentence(why).into_bytes(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_header_is_read_as_a_span_or_the_last_bytes() {
        assert_eq!(wanted("bytes=0-1"), Some(Wanted::Span(0, Some(1))));
        assert_eq!(wanted("bytes=500-"), Some(Wanted::Span(500, None)));
        assert_eq!(wanted("bytes=-200"), Some(Wanted::Last(200)));
        assert_eq!(wanted(" Bytes = 7 - 7 "), Some(Wanted::Span(7, Some(7))));
        assert_eq!(wanted("bytes=18446744073709551615-"), Some(Wanted::Span(u64::MAX, None)));
        // Not a part of a file: backwards, nothing, no bytes, another unit, two parts, not numbers, too big.
        for wrong in ["bytes=5-2", "bytes=-", "bytes=-0", "items=0-1", "bytes=0-1,5-6", "bytes=a-b", "bytes=+1-2", "bytes=1", "", "bytes=18446744073709551616-"] {
            assert_eq!(wanted(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn an_id_is_anything_short_that_can_be_printed() {
        for id in ["5cP5wqqyag6qJBNCXn3yH0", "al-2Zn8mPq0_66f1a2b3", "dc-2Zn8mPq0:2_0", "a b", "a/b", "a&u=someone", "é", &"a".repeat(MAX_ID)] {
            assert!(is_an_id(id), "{id}");
        }
        for wrong in ["", "a\nb", "a\0b", "\u{7f}", &"a".repeat(MAX_ID + 1)] {
            assert!(!is_an_id(wrong), "{wrong:?}");
        }
    }

    #[test]
    fn marks_written_as_percent_and_two_digits_are_turned_back() {
        assert_eq!(plain("mf-abc_66f1").as_deref(), Some("mf-abc_66f1"));
        assert_eq!(plain("dc-abc%3A2_0").as_deref(), Some("dc-abc:2_0"));
        assert_eq!(plain("a%2Fb%20c%26d%3De%25").as_deref(), Some("a/b c&d=e%"));
        assert_eq!(plain("%C3%A9").as_deref(), Some("é"));
        assert_eq!(plain("%c3%a9").as_deref(), Some("é"));
        assert_eq!(plain("").as_deref(), Some(""));
        // A % with no two hex digits after it, or bytes that are not text.
        for wrong in ["%", "a%2", "%zz", "%2G", "%+1", "%C3", "%FF", "é%"] {
            assert_eq!(plain(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn an_answer_is_described_in_a_line() {
        let answer = |status, kind: &str, body: &[u8]| Answer { status, headers: vec![("Content-Type", kind.to_string())], body: body.to_vec() };
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpeg.resize(34_112, 0);
        assert_eq!(describe(&answer(200, "image/jpeg", &jpeg)), "200, image/jpeg, 34,112 bytes, a JPEG picture");
        assert_eq!(describe(&answer(200, "image/png", b"\x89PNG\r\n\x1a\n....")), "200, image/png, 12 bytes, a PNG picture");
        assert_eq!(describe(&answer(200, "image/webp", b"RIFF\x10\x00\x00\x00WEBPVP8 ")), "200, image/webp, 16 bytes, a WebP picture");
        assert_eq!(describe(&answer(200, "image/gif", b"GIF89a")), "200, image/gif, 6 bytes, a GIF picture");
        assert_eq!(describe(&answer(206, "audio/flac", b"fLaC\x00")), "206, audio/flac, 5 bytes, the start of a FLAC file");
        assert_eq!(describe(&answer(200, "image/jpeg", b"")), "200, image/jpeg, 0 bytes, nothing in it");
        assert_eq!(describe(&answer(200, "text/html", b"<")), "200, text/html, 1 byte, not a kind of file this knows by its first bytes");
        assert_eq!(describe(&Answer { status: 200, headers: Vec::new(), body: b"GIF8".to_vec() }), "200, no kind given, 4 bytes, a GIF picture");
        assert_eq!(describe(&refuse(400, "that is not a size a cover can have")), "400: That is not a size a cover can have.");
        // A big answer's size is grouped in threes.
        assert_eq!(describe(&answer(200, "x", &vec![1; 1_048_576])), "200, x, 1,048,576 bytes, not a kind of file this knows by its first bytes");
    }

    #[test]
    fn a_refusal_is_one_sentence() {
        let answer = refuse(404, "there is nothing at that address");
        assert_eq!((answer.status, answer.body.as_slice()), (404, &b"There is nothing at that address."[..]));
        assert_eq!(answer.header("content-type"), Some("text/plain; charset=utf-8"));
        assert_eq!(refuse(502, "it broke. Try again").body, b"It broke. Try again.");
        assert_eq!(refuse(502, "Navidrome said no!").body, b"Navidrome said no!");
        assert_eq!(not_that_part(Some(900)).header("Content-Range"), Some("bytes */900"));
        assert_eq!(not_that_part(None).header("Content-Range"), Some("bytes */*"));
    }

    #[test]
    fn a_line_of_the_record_says_what_was_asked_how_long_it_took_and_what_else_was_going_on() {
        let part = |status, range: &str, len: usize| Answer { status, headers: vec![("Content-Range", range.to_string())], body: vec![0; len] };
        let (ms, none) = (Duration::from_millis, (0, 0, 0));
        assert_eq!(
            line(ms(12_340), "/song/abc", Some("bytes=0-"), ms(0), ms(290), &part(206, "bytes 0-262143/31000000", 262_144), none),
            "  12.3 s  /song/abc bytes=0-: 206, bytes 0-262143/31000000, 0.29 s, 7.2 Mbit/s."
        );
        assert_eq!(
            line(ms(100), "/song/abc", Some("bytes=262144-"), ms(0), ms(31_000), &part(206, "bytes 262144-1310719/31000000", 1_048_576), (2, 1, 14)),
            "   0.1 s  /song/abc bytes=262144-: 206, bytes 262144-1310719/31000000, 31.00 s, 0.3 Mbit/s. Meanwhile: 2 other parts of songs, 1 cover, 14 covers waiting."
        );
        let cover = Answer { status: 200, headers: vec![("Content-Type", "image/jpeg".to_string())], body: vec![0; 48_113] };
        assert_eq!(
            line(ms(0), "/cover/dc-abc%3A1/400", None, ms(29_870), ms(1_500), &cover, (1, 0, 1)),
            "   0.0 s  /cover/dc-abc%3A1/400: 200, 48113 bytes, waited 29.87 s for its turn, 1.50 s. Meanwhile: 1 other part of a song, 1 cover waiting."
        );
        assert_eq!(line(ms(999_940), "/cover/a/400", None, ms(49), ms(20), &cover, none), " 999.9 s  /cover/a/400: 200, 48113 bytes, 0.02 s.");
        // A failure says why, and gives no rate.
        assert_eq!(
            line(ms(5_000), "/song/abc", Some("bytes=5-"), ms(0), ms(30_000), &refuse(502, "couldn't reach Navidrome: it took too long to answer"), (0, 2, 0)),
            "   5.0 s  /song/abc bytes=5-: 502 (Couldn't reach Navidrome: it took too long to answer.), 30.00 s. Meanwhile: 2 covers."
        );
    }
}
