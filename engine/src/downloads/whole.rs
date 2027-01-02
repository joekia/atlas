//! All of the library on this device, as Opus or as the files are. Atlas has the list of it (`/api/copies`), with how long each
//! file is and its mark, and makes the Opus copies ahead.
//!
//! - One song comes after the other, behind the song that plays, and each goes on where it broke off. An app may have its system
//!   fetch some instead, which goes on while ATLAS is closed: `give`, `take`, `missed`. These ask nobody anything.
//! - **A mark is two words.** The first goes by the sound: where it is the same, what is here is right, whatever became of the
//!   names and the tags. The second goes by the bytes, and half a file goes on only with the same two.
//! - What belongs to a song comes along: the page of its album and of its artist, the covers, the small moving cover, its lyrics.
//!   And the playlists. All of it lies beside the songs, where the system throws nothing out.
//! - 2 GB stay free on the device.
//! - What the listener downloaded by itself stays in the form it has. Everything else has the form that was chosen.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::atlas::{self, File, Got, NoFile};
use crate::catalogue::{About, Known};
use crate::media::cover_path;
use crate::subsonic::written_out;
use crate::{library, loved, lyrics};

/// How much stays free on the device.
const STAYS_FREE: u64 = 2_000_000_000;
/// How long it is believed what the system said is free (`room`). After that the disk is asked, which on an iPhone says less.
const FREE_GOOD: Duration = Duration::from_secs(600);
/// How often Atlas is asked whether its list is another one, how often while it still makes copies, and how soon again when it
/// could not be asked.
const ASK: Duration = Duration::from_secs(3600);
const ASK_SOON: Duration = Duration::from_secs(300);
const ASK_AGAIN: Duration = Duration::from_secs(60);
/// How long Atlas may take over its list.
const LIST_WITHIN: Duration = Duration::from_secs(60);
/// How often it is looked whether there is room again.
const ROOM_AGAIN: Duration = Duration::from_secs(20);
/// What was fetched is written down this often at the most: after a crash the rest is taken for what it is.
const WRITTEN: Duration = Duration::from_secs(30);
/// The most a song may weigh.
const MOST: u64 = 8_000_000_000;
/// About how much comes along, measured on 445 albums: the covers of one, one that moves, and the lyrics of a song with its pages.
const COVERS_OF_ALBUM: u64 = 1_350_000;
const ONE_THAT_MOVES: u64 = 1_670_000;
const WORDS_OF_SONG: u64 = 5_000;
/// Where a song lies while it comes, by its mark.
const COMING: &str = "coming";
/// What a song is called that nobody knows the name of.
const A_SONG: &str = "A song";
/// The sign of what was tried and did not come.
const NOT_YET: &str = "?";

/// The songs that were asked for by themselves.
type Wanted<'a> = HashSet<&'a str>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Opus,
    Whole,
}

/// A song on Atlas's list: its number, how long its file is and its mark, and the same of its Opus copy. Without a mark the copy
/// is not made yet.
#[derive(Debug, Clone, Deserialize)]
struct Row(String, u64, String, u64, Option<String>);

impl Row {
    fn bytes(&self, form: Form) -> u64 {
        if form == Form::Opus { self.3 } else { self.1 }
    }

    fn mark(&self, form: Form) -> Option<&str> {
        if form == Form::Opus { self.4.as_deref() } else { Some(&self.2) }
    }

    fn sound(&self) -> &str {
        sound_of(&self.2)
    }
}

fn sound_of(mark: &str) -> &str {
    mark.split_once('.').map_or(mark, |(sound, _)| sound)
}

fn is_a_mark(mark: &str) -> bool {
    (1..=64).contains(&mark.len()) && !mark.starts_with('.') && mark.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'.')
}

/// Atlas's answer.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Copies {
    turn: String,
    same: bool,
    songs: u64,
    ready: u64,
    why: String,
    whole: u64,
    opus: u64,
    exact: bool,
    list: Vec<Row>,
    lost: Vec<(String, String)>,
}

/// A song that the system of the device fetches.
#[derive(Clone, Serialize, Deserialize)]
struct Given {
    mark: String,
    bytes: u64,
    form: Form,
}

/// A song that can't be had, for as long as it has this mark.
#[derive(Serialize, Deserialize)]
struct Missed {
    mark: String,
    why: String,
}

/// What is written down.
#[derive(Serialize, Deserialize)]
struct Note {
    form: Form,
    paused: bool,
    /// Whether it follows the library once it is here.
    keep: bool,
    /// When it was up to date the last time, in seconds since 1970.
    since: Option<u64>,
    /// The sound each song here was made from.
    have: HashMap<String, String>,
    given: BTreeMap<String, Given>,
    lost: BTreeMap<String, Missed>,
    /// What came along, by its name (`Along`), with the sign it had then.
    along: HashMap<String, String>,
}

/// Something that comes along: the page "album/…", "artist/…", "playlist/…", "lyrics/…", "playlists", "favorites" or "library", the
/// cover "/cover/…", or "moving/…" with an album's number. `sign` is another one when it has changed.
struct Along {
    /// The song it comes with, by its place on the list.
    with: usize,
    name: String,
    sign: String,
}

pub(super) struct Library {
    file: PathBuf,
    note: Note,
    list: Copies,
    /// What is downloaded of it: whether it is small, and how long its file is.
    here: HashMap<String, (bool, u64)>,
    /// For each song of the list the first one that is on its album.
    album: Vec<usize>,
    /// What comes along and is not here, or not as it is by now.
    due: Vec<Along>,
    /// When the list was asked for the last time, in seconds since 1970, and when it is again.
    asked: u64,
    asks: Option<Instant>,
    /// Whether it was known by then what the library has, for what comes along.
    knows: bool,
    /// Until when there is nothing to do.
    rests: Option<Instant>,
    /// These can't be had just now, since when.
    later: HashMap<String, Instant>,
    tries: HashMap<String, u32>,
    /// The song that comes, how much of it is here, and how much there is.
    coming: Option<(String, u64, u64)>,
    trouble: Option<String>,
    written: Option<Instant>,
}

/// What is to be done next.
enum Step {
    Ask,
    Along(Along),
    Fetch(Song),
    Rest(Duration),
}

struct Song {
    id: String,
    form: Form,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Whether what came with this sign still is what there is. Where there was nothing it is looked again in another week.
fn is_still(was: Option<&String>, sign: &str) -> bool {
    was.and_then(|was| was.strip_prefix(sign)).is_some_and(|rest| rest.is_empty() || rest == nothing_yet())
}

fn nothing_yet() -> String {
    format!("?{}", now() / (7 * 86_400))
}

fn why_lost(status: u16) -> &'static str {
    if status == 404 { "It is not in the library any more." } else { "Its Opus copy can't be made." }
}

impl Library {
    fn new(file: PathBuf, note: Note, list: Copies) -> Library {
        let (here, album) = (HashMap::new(), (0..list.list.len()).collect());
        Library { file, note, list, here, album, due: Vec::new(), asked: 0, asks: None, knows: false, rests: None, later: HashMap::new(), tries: HashMap::new(), coming: None, trouble: None, written: None }
    }

    /// As it was written down beside the list of downloads, which is `file`.
    pub(super) fn open(file: &Path, desk: &Desk, server: &Server) -> Option<Library> {
        let file = file.with_extension("library.json");
        let note = serde_json::from_slice(&fs::read(&file).ok()?).ok()?;
        let list = fs::read(file.with_extension("list.json")).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        let mut library = Library::new(file, note, list);
        library.look_here(desk, server);
        // One that was taken in just before the app was closed.
        let (here, have, rows) = (&library.here, &library.note.have, &library.list.list);
        library.note.given.retain(|id, given| !here.contains_key(id) || have.get(id).is_some_and(|had| had != sound_of(&given.mark)) || !rows.iter().any(|row| row.0 == *id));
        Some(library)
    }

    /// Writes it down, unless that was done a moment ago.
    fn write(&mut self, at_once: bool) {
        if !at_once && self.written.is_some_and(|at| at.elapsed() < WRITTEN) {
            return;
        }
        self.written = Some(Instant::now());
        let _ = serde_json::to_vec(&self.note).map_err(Into::into).and_then(|bytes| put(&self.file, &bytes));
    }

    fn is_small(&self) -> bool {
        self.note.form == Form::Opus
    }

    fn row(&self, id: &str) -> Option<&Row> {
        self.list.list.iter().find(|row| row.0 == id)
    }

    /// Looks what of it is on the device. What nobody wrote the sound of is taken for the one there is.
    fn look_here(&mut self, desk: &Desk, server: &Server) {
        self.here = self.list.list.iter().filter_map(|row| Some((row.0.clone(), desk.download_of(server, &row.0)?))).collect();
        let (here, have) = (&self.here, &mut self.note.have);
        have.retain(|id, _| here.contains_key(id));
        for row in self.list.list.iter().filter(|row| here.contains_key(&row.0)) {
            have.entry(row.0.clone()).or_insert_with(|| row.sound().to_string());
        }
    }

    /// Whether a song is on the device and has the form it should have.
    fn is_here(&self, id: &str, wanted: &Wanted) -> bool {
        self.here.get(id).is_some_and(|(is_small, _)| *is_small == self.is_small() || wanted.contains(id))
    }

    fn is_missing(&self, row: &Row, wanted: &Wanted) -> bool {
        !self.is_here(&row.0, wanted) || self.note.have.get(&row.0).is_some_and(|had| had != row.sound())
    }

    /// The songs that are missing and can be had, in their order.
    fn to_come<'a>(&'a self, desk: &'a Desk, server: &'a Server, wanted: &'a Wanted) -> impl Iterator<Item = (usize, &'a Row)> {
        let can_be_had = |id: &String| !self.note.given.contains_key(id) && !self.note.lost.contains_key(id) && self.later.get(id).is_none_or(|since| since.elapsed() > ASK_SOON);
        self.list.list.iter().enumerate().filter(move |(_, row)| {
            // One that plays is exchanged when it is over.
            self.is_missing(row, wanted) && row.mark(self.note.form).is_some() && can_be_had(&row.0) && !(self.here.contains_key(&row.0) && desk.is_on(server, &row.0))
        })
    }

    /// Whether all of it is here that can be had.
    fn is_whole(&self, wanted: &Wanted) -> bool {
        !self.list.list.is_empty() && self.note.given.is_empty() && self.list.list.iter().all(|row| self.note.lost.contains_key(&row.0) || !self.is_missing(row, wanted))
    }

    fn given_bytes(&self) -> u64 {
        self.note.given.values().map(|one| one.bytes).sum()
    }

    fn fits(&self, free: Option<u64>, bytes: u64) -> bool {
        free.is_none_or(|free| free >= STAYS_FREE + self.given_bytes() + bytes)
    }

    /// Whether the library is to fetch a song, and nobody else.
    pub(super) fn brings(&self, id: &str) -> bool {
        !self.note.paused && !self.note.lost.contains_key(id) && self.row(id).is_some_and(|row| row.mark(self.note.form).is_some())
    }

    pub(super) fn has(&self, id: &str) -> bool {
        self.here.contains_key(id) || self.row(id).is_some()
    }

    pub(super) fn has_along(&self, name: &str) -> bool {
        self.note.along.contains_key(name)
    }

    pub(super) fn is_due(&self) -> bool {
        !self.note.paused && self.rests.is_none_or(|until| Instant::now() >= until)
    }

    fn step(&mut self, desk: &Desk, server: &Server, wanted: &Wanted, free: Option<u64>) -> Step {
        if self.note.paused {
            return Step::Rest(ASK);
        }
        self.later.retain(|_, since| since.elapsed() <= ASK_SOON);
        let up = server.line().up;
        // Once it was whole it follows the library only when it is to.
        if up && self.asks.is_none_or(|at| Instant::now() >= at) && (self.note.keep || self.note.since.is_none()) {
            return Step::Ask;
        }
        // What was asked for by itself comes first, and what broke off comes after the others.
        let next = self.to_come(desk, server, wanted).min_by_key(|(_, row)| (!wanted.contains(row.0.as_str()), self.tries.get(&row.0).copied().unwrap_or(0)));
        let is_near = |along: &Along| match next {
            Some((at, row)) if wanted.contains(row.0.as_str()) => self.album.get(along.with) == self.album.get(at),
            Some((at, _)) => along.with <= at,
            None => true,
        };
        let along = up.then(|| self.due.iter().position(is_near)).flatten();
        let room_for = next.map_or(0, |(_, row)| row.bytes(self.note.form));
        if (next.is_some() || along.is_some()) && !self.fits(free, room_for) {
            return Step::Rest(ROOM_AGAIN);
        }
        if let Some(at) = along {
            return Step::Along(self.due.remove(at));
        }
        if let Some((_, row)) = next {
            return Step::Fetch(Song { id: row.0.clone(), form: self.note.form });
        }
        if self.is_whole(wanted) && self.knows && self.due.is_empty() {
            self.note.since = Some(self.asked);
        }
        // What is left comes later: Atlas has still to make it, or it plays just now.
        let most = if self.is_whole(wanted) { ASK } else { ASK_SOON };
        Step::Rest(self.asks.map_or(ASK_AGAIN, |at| at.saturating_duration_since(Instant::now())).min(most))
    }

    /// An album has another number or cover. What comes along is sorted anew when the list of the library knows it too (`look_soon`).
    pub(super) fn follows(&mut self) {
        let soon = Instant::now() + ASK_SOON;
        (self.asks, self.rests) = (self.asks.map(|at| at.min(soon)), self.rests.map(|until| until.min(soon)));
    }

    /// The songs whose copy Atlas can't make.
    fn lose(&mut self) {
        let marks: HashMap<&String, &str> = self.list.list.iter().map(|row| (&row.0, row.mark(self.note.form).unwrap_or_default())).collect();
        self.note.lost.retain(|id, lost| marks.get(id).is_some_and(|mark| *mark == lost.mark));
        if self.note.form == Form::Opus {
            self.note.lost.extend(self.list.lost.iter().filter(|(id, _)| marks.get(id) == Some(&"")).map(|(id, why)| (id.clone(), Missed { mark: String::new(), why: sentence(why) })));
        }
    }

    fn missed(&mut self, id: &str, status: u16) {
        let mark = self.row(id).and_then(|row| row.mark(self.note.form)).unwrap_or_default().to_string();
        if status == 409 {
            self.later.insert(id.to_string(), Instant::now());
            let soon = Instant::now() + ASK_AGAIN;
            self.asks = self.asks.map(|at| at.min(soon));
        } else {
            self.note.lost.insert(id.to_string(), Missed { mark, why: why_lost(status).to_string() });
        }
    }

    fn came(&mut self, id: &str, form: Form, bytes: u64, mark: &str) {
        self.here.insert(id.to_string(), (form == Form::Opus, bytes));
        self.note.have.insert(id.to_string(), sound_of(mark).to_string());
        self.note.given.remove(id);
        self.note.lost.remove(id);
        self.tries.remove(id);
        self.trouble = None;
    }

    /// Works out what comes along with the songs, and what of it is not here as it is by now. Hands back what belongs to nothing
    /// any more. `playlists` is how they stand on their page, when that is known.
    fn sort(&mut self, known: Option<&Known>, moves: &HashSet<String>, playlists: Option<Vec<Json>>, is_there: impl Fn(&str) -> bool) -> Vec<String> {
        let about: HashMap<String, About> = known.into_iter().flat_map(Known::everything).map(|song| (song.id.clone(), song)).collect();
        let today = (now() / 86_400).to_string();
        let mut all: Vec<Along> = ["playlists", "favorites", "library"].map(|name| Along { with: 0, name: name.to_string(), sign: today.clone() }).into();
        let no_lists = playlists.is_none();
        let covers = |cover: &str| COVERS_KEPT.map(|size| cover_path(&written_out(cover), size)).into_iter().filter(|_| !cover.is_empty()).collect::<Vec<_>>();
        for list in playlists.into_iter().flatten() {
            all.push(Along { with: 0, name: format!("playlist/{}", list["id"].as_str().unwrap_or_default()), sign: format!("{} {today}", browse::mark_of(&list)) });
            all.extend(covers(list["cover"].as_str().unwrap_or_default()).into_iter().map(|name| Along { with: 0, name, sign: String::new() }));
        }
        let (mut first, mut artists) = (HashMap::new(), HashSet::new());
        self.album.clear();
        for (with, row) in self.list.list.iter().enumerate() {
            let mut add = |name: String, sign: String| all.push(Along { with, name, sign });
            let song = about.get(&row.0);
            let album = song.and_then(|song| song.album_id.as_ref());
            self.album.push(album.map_or(with, |album| *first.entry(album).or_insert(with)));
            if let (Some(known), Some(song), Some(album)) = (known, song, album.filter(|_| self.album[with] == with)) {
                let sign = |page: Option<Json>| page.as_ref().map(browse::mark_of).unwrap_or_default();
                add(format!("album/{album}"), sign(known.album(album)));
                if let Some(artist) = song.album_by.as_ref().filter(|artist| artists.insert(*artist)) {
                    add(format!("artist/{artist}"), sign(known.artist(artist)));
                }
                let cover = song.cover.clone().unwrap_or_default();
                covers(&cover).into_iter().for_each(|name| add(name, String::new()));
                if moves.contains(album) {
                    add(format!("moving/{album}"), cover);
                }
            }
            add(format!("lyrics/{}", row.0), row.2.split_once('.').map_or("", |(_, bytes)| bytes).to_string());
        }
        let names: HashSet<&String> = all.iter().map(|one| &one.name).collect();
        let stays = |name: &String| known.is_none() || names.contains(name) || (no_lists && ["playlist/", "/cover/pl-"].iter().any(|start| name.starts_with(start)));
        let gone: Vec<String> = self.note.along.keys().filter(|name| !stays(name)).cloned().collect();
        drop(names);
        gone.iter().for_each(|name| drop(self.note.along.remove(name)));
        let along = &self.note.along;
        // A cover that Navidrome does not have is not there, and a page always is, also one without any lyrics.
        let is_lost = |one: &Along| (along[&one.name] == one.sign || !one.name.starts_with('/')) && !is_there(&one.name);
        all.retain(|one| !is_still(along.get(&one.name), &one.sign) || is_lost(one));
        self.due = all;
        gone
    }

    /// See `Downloads::told`.
    pub(super) fn told(&self, desk: &Desk, server: &Server, wanted: &Wanted, known: Option<&Known>, fetches: bool, free: Option<u64>) -> Json {
        let (rows, form, up) = (&self.list.list, self.note.form, server.line().up);
        let here: Vec<&Row> = rows.iter().filter(|row| self.is_here(&row.0, wanted)).collect();
        let size = |row: &&Row| self.here.get(&row.0).map_or(0, |(_, bytes)| *bytes);
        let bytes_here: u64 = here.iter().map(size).sum();
        let bytes = bytes_here + rows.iter().filter(|row| !self.is_here(&row.0, wanted)).map(|row| row.bytes(form)).sum::<u64>();
        let next = self.to_come(desk, server, wanted).next();
        let (state, why) = if self.note.paused {
            ("paused", None)
        } else if self.is_whole(wanted) {
            (if self.due.is_empty() || !up || !fetches { "here" } else { "goes" }, None)
        } else if next.is_some_and(|(_, row)| !self.fits(free, row.bytes(form))) {
            ("full", Some("There is no room for more: 2 GB stay free on this device.".to_string()))
        } else if !fetches {
            ("waits", Some("It waits for a Wi-Fi.".to_string()))
        } else if !up {
            ("waits", Some("The NAS can't be reached. It goes on by itself.".to_string()))
        } else if let Some(why) = &self.trouble {
            ("waits", Some(sentence(why)))
        } else if next.is_none() && self.note.given.is_empty() && !rows.is_empty() {
            let why = match self.list.why.as_str() {
                _ if form == Form::Whole || self.list.exact => "Some songs can't be had just now. They come by themselves.".to_string(),
                "" => format!("The NAS is making the Opus copies: {} of {} are ready.", self.list.ready, rows.len()),
                why => why.to_string(),
            };
            ("waits", Some(why))
        } else {
            ("goes", None)
        };
        let named = |id: &str| known.and_then(|known| known.about(id)).map_or_else(|| json!({"id": id, "title": A_SONG, "artist": ""}), |song| json!(song));
        // While the system fetches them it is the first of those.
        let coming = self.coming.clone().or_else(|| self.note.given.iter().next().map(|(id, one)| (id.clone(), 0, one.bytes))).filter(|_| state == "goes");
        let coming = coming.map(|(id, here, bytes)| {
            let mut song = named(&id);
            (song["bytes"], song["bytes_here"]) = (bytes.into(), here.into());
            song
        });
        let lost: Vec<Json> = self.note.lost.iter().filter(|(id, _)| !self.is_here(id, wanted)).map(|(id, lost)| {
            let mut song = named(id);
            song["why"] = lost.why.as_str().into();
            song
        }).collect();
        json!({"form": form, "songs": rows.len(), "here": here.len(), "bytes": bytes, "bytes_here": bytes_here, "keep": self.note.keep, "state": state, "why": why, "coming": coming, "lost": lost,
            "since": self.note.since, "ready": self.list.ready, "exact": form == Form::Whole || self.list.exact})
    }

    /// Every song of it that is on the device.
    pub(super) fn songs_here(&self) -> impl Iterator<Item = &String> {
        self.here.keys()
    }

    pub(super) fn is_on_device(&self, id: &str) -> bool {
        self.here.contains_key(id)
    }

    /// There may be something to do again.
    pub(super) fn wakes(&mut self) {
        self.rests = None;
    }
}

/// The pages among what comes along, and the covers.
fn apart<'a>(names: impl Iterator<Item = &'a String>) -> (Vec<&'a String>, Vec<String>) {
    let (covers, pages): (Vec<&String>, Vec<&String>) = names.filter(|name| !name.starts_with("moving/")).partition(|name| name.starts_with('/'));
    (pages, covers.into_iter().cloned().collect())
}

/// Throws out what came along, but for what something else on the list has.
fn forget<'a>(list: &List, desk: &Desk, server: &Server, pages: &Snapshots, names: impl Iterator<Item = &'a String>) {
    let stay: HashSet<String> = list.wants.iter().flat_map(Want::names).collect();
    let (own, covers) = apart(names.filter(|name| !stay.contains(*name)));
    pages.forget(own.into_iter().map(|page| name_of(server, page)));
    desk.covers_forget(server, &covers);
}

impl Book {
    /// How much is free on the device, when anybody says.
    pub(super) fn free(&self, desk: &Desk) -> Option<u64> {
        self.room.filter(|(told, _)| told.elapsed() < FREE_GOOD).map(|(_, free)| free).or_else(|| desk.room_for_downloads())
    }

    /// What the whole library has kept stays for as long as it does.
    pub(super) fn library_stays(&self, desk: &Desk, server: &Server, pages: &Snapshots) {
        let Some(library) = &self.library else { return };
        let (own, covers) = apart(library.note.along.keys());
        pages.stay(own.into_iter().map(|page| name_of(server, page)));
        desk.covers_stay(server, &covers);
    }
}

pub(super) fn wanted(list: &List) -> Wanted<'_> {
    list.wants.iter().flat_map(Want::songs).map(String::as_str).collect()
}

impl Downloads {
    /// Who knows what the library has, and who has the covers that move and the pages: without them less comes along.
    pub fn with(&self, catalogue: Arc<Catalogue>, moving: Arc<Moving>, pages: Arc<Snapshots>) {
        let _ = (self.catalogue.set(catalogue), self.moving.set(moving), self.pages.set(pages));
    }

    pub(super) fn known(&self, server: &Server) -> Option<Arc<Known>> {
        self.catalogue.get()?.known(server)
    }

    /// `{songs, albums, whole: {bytes}, opus: {bytes, exact, ready}, covers}`: how much all of it is, as Atlas has measured it.
    pub fn library_sizes(&self, server: &Server) -> Result<Json, String> {
        let asked = atlas::get_with_timeout(server, "/api/copies?list=no", LIST_WITHIN).and_then(|told| serde_json::from_value::<Copies>(told).map_err(|_| "Atlas's answer wasn't what was expected.".to_string()));
        let albums = self.known(server).map_or(0, |known| known.albums_count());
        let moves = self.moving.get().and_then(|moving| moving.albums(server).ok()?.as_array().map(Vec::len)).unwrap_or(0);
        let told = |sizes: &Copies| {
            let covers = albums as u64 * COVERS_OF_ALBUM + moves as u64 * ONE_THAT_MOVES + sizes.songs * WORDS_OF_SONG;
            json!({"songs": sizes.songs, "albums": albums, "whole": {"bytes": sizes.whole}, "opus": {"bytes": sizes.opus, "exact": sizes.exact, "ready": sizes.ready}, "covers": covers})
        };
        match asked {
            Ok(sizes) => Ok(told(&sizes)),
            // What it said the last time.
            Err(why) => self.book().library.as_ref().filter(|library| library.list.songs > 0).map(|library| told(&library.list)).ok_or(why),
        }
    }

    /// Has all of the library come in this form, and go on coming.
    pub fn library_download(&self, desk: &Desk, server: &Server, pages: &Snapshots, form: Form) -> Result<(), String> {
        let is_new = {
            let mut book = self.book();
            let file = book.file.clone().ok_or("The list of downloads was not opened.")?;
            let is_new = book.library.is_none();
            let note = || Note { form, paused: false, keep: true, since: None, have: HashMap::new(), given: BTreeMap::new(), lost: BTreeMap::new(), along: HashMap::new() };
            let library = book.library.get_or_insert_with(|| Library::new(file.with_extension("library.json"), note(), Copies::default()));
            if library.note.form != form {
                (library.note.form, library.note.since) = (form, None);
                library.note.given.clear();
                library.note.lost.clear();
                library.lose();
            }
            library.note.paused = false;
            (library.rests, library.asks) = (None, None);
            if !is_new {
                library.write(true);
            }
            is_new
        };
        if is_new && let Err(why) = self.ask(desk, server, pages) {
            self.book().library = None;
            return Err(why);
        }
        self.book().turn += 1;
        Ok(())
    }

    /// Changes something, for there to be something to do again. Nothing happens when the library is not being downloaded.
    fn change(&self, what: impl FnOnce(&mut Library)) {
        let mut book = self.book();
        if let Some(library) = &mut book.library {
            what(library);
            library.wakes();
            library.write(true);
            book.turn += 1;
        }
    }

    pub fn library_pause(&self, on: bool) {
        self.change(|library| library.note.paused = on);
    }

    /// "Keep it whole": whether it follows the library.
    pub fn library_keep(&self, on: bool) {
        self.change(|library| (library.note.keep, library.asks) = (on, None));
    }

    /// Tries again what could not be had.
    pub fn library_retry(&self) {
        self.change(|library| {
            library.note.lost.clear();
            library.later.clear();
            library.tries.clear();
            library.asks = None;
            library.lose();
        });
    }

    /// Ends it. With `keep` the songs that came stay as downloads of their own, album by album. Without it all of it goes that
    /// was not asked for by itself, and its room is there again at once.
    pub fn library_stop(&self, desk: &Desk, server: &Server, pages: &Snapshots, keep: bool) -> Result<(), String> {
        let known = self.known(server);
        let mut book = self.book();
        let Some(library) = book.library.take() else { return Ok(()) };
        book.turn += 1;
        let _ = (fs::remove_file(&library.file), fs::remove_file(library.file.with_extension("list.json")));
        if let Some(dir) = desk.downloads_dir() {
            let _ = fs::remove_dir_all(dir.join(COMING));
        }
        if keep {
            let mut about: HashMap<String, About> = known.iter().flat_map(|known| known.everything()).map(|song| (song.id.clone(), song)).collect();
            let whole: HashSet<&str> = known.iter().flat_map(|known| known.whole(|id| library.is_on_device(id))).collect();
            let had: HashSet<String> = book.list.wants.iter().flat_map(Want::songs).cloned().collect();
            let mut new: Vec<Want> = Vec::new();
            for id in library.list.list.iter().map(|row| &row.0).filter(|id| library.is_on_device(id)) {
                let song = about.remove(id);
                let part = Part { album: None, cover: song.as_ref().and_then(|song| song.cover.clone()), songs: vec![id.clone()] };
                let album = song.as_ref().and_then(|song| song.album_id.clone()).filter(|album| whole.contains(album.as_str()));
                match album.map(|album| (new.iter().position(|want| want.kind == Kind::Album && want.id == album), album)) {
                    Some((Some(at), _)) => new[at].parts[0].songs.extend(part.songs),
                    Some((None, album)) => new.push(Want { kind: Kind::Album, name: song.and_then(|song| song.album).unwrap_or_default(), parts: vec![Part { album: Some(album.clone()), ..part }], id: album }),
                    None if had.contains(id) => {}
                    None => new.push(Want { kind: Kind::Song, id: id.clone(), name: song.map_or_else(|| A_SONG.to_string(), |song| song.title), parts: vec![part] }),
                }
            }
            new.retain(|want| !book.list.wants.iter().any(|one| (one.kind, &one.id) == (want.kind, &want.id)));
            new.iter().for_each(|want| stays(want, desk, server, pages));
            book.list.wants.extend(new);
        }
        let songs = wanted(&book.list);
        library.here.keys().filter(|id| !songs.contains(id.as_str())).for_each(|id| desk.undownload(server, id));
        forget(&book.list, desk, server, pages, library.note.along.keys().chain(library.due.iter().map(|one| &one.name)));
        self.moving_stays(&book, server);
        write(&book)
    }

    /// Of the small covers that move only those of what is wanted stay.
    pub(super) fn moving_stays(&self, book: &Book, server: &Server) {
        if let Some(moving) = self.moving.get().filter(|_| book.library.is_none()) {
            moving.only(server, &book.list.wants.iter().flat_map(|want| &want.parts).filter_map(|part| part.album.as_deref()).collect());
        }
    }

    /// `free` is what the system of the device says is free.
    pub fn room(&self, free: u64) {
        let mut book = self.book();
        (book.room, book.turn) = (Some((Instant::now(), free)), book.turn + 1);
        book.library.iter_mut().for_each(Library::wakes);
    }

    // ---- For the system of the device, which fetches while ATLAS is closed

    /// Hands out as many of the next songs: `[{id, mark, address, bytes}]`. They are left to whoever took them from then on.
    pub fn give(&self, desk: &Desk, server: &Server, most: usize) -> Json {
        let mut book = self.book();
        let free = book.free(desk);
        let Book { library: Some(library), list, .. } = &mut *book else { return json!([]) };
        let wanted = wanted(list);
        let (form, mut bytes) = (library.note.form, 0);
        let is_coming = |id: &String| library.coming.as_ref().is_some_and(|(coming, ..)| coming == id);
        let next = library.to_come(desk, server, &wanted).filter(|(_, row)| !library.note.paused && !is_coming(&row.0)).map(|(_, row)| row).take(most).take_while(|row| {
            bytes += row.bytes(form);
            library.fits(free, bytes)
        });
        let given: Vec<(String, Given)> = next.filter_map(|row| Some((row.0.clone(), Given { mark: row.mark(form)?.to_string(), bytes: row.bytes(form), form }))).collect();
        let end = if form == Form::Opus { ".opus" } else { "" };
        let told = given.iter().map(|(id, one)| json!({"id": id, "mark": one.mark, "address": format!("{}/atlas{}{end}", server.address(), address(id)), "bytes": one.bytes})).collect();
        if !given.is_empty() {
            library.note.given.extend(given);
            library.write(true);
        }
        told
    }

    /// What was handed out and has not come: `[{id, mark}]`.
    pub fn given(&self) -> Json {
        self.book().library.iter().flat_map(|library| &library.note.given).map(|(id, one)| json!({"id": id, "mark": one.mark})).collect()
    }

    /// Nobody fetches these any more.
    pub fn give_back(&self, ids: &[String]) {
        self.change(|library| library.note.given.retain(|id, _| !ids.contains(id)));
    }

    /// A song has come, and lies at `path`. It is moved from there when it is the one that was asked for: `{taken, why}`. What is
    /// not taken is handed out again.
    pub fn take(&self, desk: &Desk, server: &Server, id: &str, mark: &str, path: &Path) -> Json {
        let mut book = self.book();
        let Book { library: Some(library), room, .. } = &mut *book else {
            return json!({"taken": false, "why": "The library is not being downloaded."});
        };
        let given = library.note.given.get(id).filter(|given| given.mark == mark).cloned();
        if given.is_some() {
            library.note.given.remove(id);
        }
        let form = library.note.form;
        let row = library.row(id);
        let asked = given.or_else(|| row.filter(|row| row.mark(form) == Some(mark)).map(|row| Given { mark: mark.to_string(), bytes: row.bytes(form), form }));
        let is_as_long = |given: &Given| fs::metadata(path).is_ok_and(|about| about.len() == given.bytes);
        let refused = match (&asked, row) {
            (_, None) => Some("It is not in the library any more."),
            (None, _) => Some("It is not the one that was asked for."),
            (Some(given), Some(row)) if given.form != form || row.sound() != sound_of(mark) => Some("The library has another one by now."),
            (Some(given), _) if !is_as_long(given) => Some("It is not as long as it should be."),
            _ if library.here.contains_key(id) && desk.is_on(server, id) => Some("It plays right now."),
            _ => None,
        };
        let refused = refused.map(str::to_string).or_else(|| desk.take_download(server, id, form == Form::Opus, path).err().map(|why| match why.kind() {
            ErrorKind::InvalidData => "It is no song.".to_string(),
            _ => format!("It could not be moved: {why}."),
        }));
        if let (None, Some(given)) = (&refused, asked) {
            library.came(id, form, given.bytes, mark);
            takes(room, given.bytes);
        }
        library.wakes();
        library.write(refused.is_some());
        json!({"taken": refused.is_none(), "why": refused})
    }

    /// A song did not come. `status` is what the answer said, none when there was none.
    pub fn missed(&self, id: &str, mark: &str, status: Option<u16>) {
        self.change(|library| {
            let was_given = library.note.given.get(id).is_some_and(|given| given.mark == mark);
            if was_given {
                library.note.given.remove(id);
            }
            if let Some(status @ (404 | 409 | 410)) = status.filter(|_| was_given) {
                library.missed(id, status);
            }
        });
    }

    // ---- The work

    /// Does the next thing, and says whether there was one. `pause` grows while nothing comes at all.
    pub(super) fn library_goes_on(&self, desk: &Desk, server: &Server, pages: &Snapshots, pause: &mut Duration) -> bool {
        let step = {
            let mut book = self.book();
            let free = book.free(desk);
            let Book { library: Some(library), list, fetches: true, .. } = &mut *book else { return false };
            library.coming = None;
            let step = library.step(desk, server, &wanted(list), free);
            match &step {
                Step::Rest(time) => {
                    library.rests = Some(Instant::now() + *time);
                    library.write(true);
                }
                // From here on it is given to nobody else.
                Step::Fetch(song) => library.coming = library.row(&song.id).map(|row| (song.id.clone(), 0, row.bytes(song.form))),
                _ => {}
            }
            step
        };
        let goes = || { let book = self.book(); book.fetches && book.library.as_ref().is_some_and(|library| !library.note.paused) };
        while desk.is_busy() && goes() {
            std::thread::sleep(super::LOOK);
        }
        match step {
            Step::Rest(_) => return false,
            Step::Ask => {
                if let Err(why) = self.ask(desk, server, pages)
                    && let Some(library) = &mut self.book().library
                {
                    (library.asks, library.trouble) = (Some(Instant::now() + ASK_AGAIN), library.list.list.is_empty().then_some(why));
                }
            }
            Step::Along(along) => {
                let came = self.comes_along(desk, server, pages, &along.name);
                let mut book = self.book();
                let Some(library) = &mut book.library else {
                    // It was ended meanwhile.
                    forget(&book.list, desk, server, pages, std::iter::once(&along.name));
                    return true;
                };
                match came.filter(|_| server.line().up) {
                    Some(is_something) => drop(library.note.along.insert(along.name, if is_something { along.sign } else { along.sign + &nothing_yet() })),
                    None => drop(library.note.along.entry(along.name).or_insert_with(|| NOT_YET.to_string())),
                }
                library.write(false);
            }
            Step::Fetch(song) => self.fetch(desk, server, &song, pause),
        }
        true
    }

    /// Fetches something that comes along, and sees to it that it stays. Whether there is something, or none when nobody can say.
    pub(super) fn comes_along(&self, desk: &Desk, server: &Server, pages: &Snapshots, name: &str) -> Option<bool> {
        if name.starts_with('/') {
            desk.covers_stay(server, &[name.to_string()]);
            desk.bring_cover(server, name);
            return Some(desk.cover_stays(server, name));
        }
        let (kind, id) = name.split_once('/').unwrap_or((name, ""));
        if kind == "moving" {
            return self.moving.get()?.stay(server, desk, id).ok().filter(|has_one| *has_one);
        }
        pages.stay(std::iter::once(name_of(server, name)));
        if kind == "lyrics" {
            let read = lyrics::kept(pages, server, id).ok()?;
            // What they mean may still be made.
            let is_known = ["no_sound", "no_english", "english_waits"].iter().all(|why| read.get(*why).is_none());
            return is_known.then(|| read["lines"].as_array().is_some_and(|lines| !lines.is_empty()));
        }
        let page = pages.page(server, name, || match kind {
            "album" => browse::album(server, id),
            "artist" => browse::artist(server, id),
            "playlist" => playlists::one(server, pages, id),
            "playlists" => playlists::shelf(server),
            "favorites" => loved::page(server),
            _ => library::page(server),
        });
        page.ok().map(|_| true)
    }

    /// Asks Atlas for its list, and works out what is missing.
    fn ask(&self, desk: &Desk, server: &Server, pages: &Snapshots) -> Result<(), String> {
        let Some((turn, file)) = self.book().library.as_ref().map(|library| (library.list.turn.clone(), library.file.with_extension("list.json"))) else { return Ok(()) };
        let nothing = || "Atlas's list of the songs wasn't what was expected.".to_string();
        let (answer, _) = atlas::packed(server, &format!("/api/copies?turn={turn}"), None, LIST_WITHIN)?.ok_or_else(nothing)?;
        let list: Copies = serde_json::from_slice(&answer).map_err(|_| nothing())?;
        if !list.same && list.list.is_empty() {
            return Err(nothing());
        }
        let moves = self.moving.get().and_then(|moving| serde_json::from_value(moving.albums(server).ok()?).ok()).unwrap_or_default();
        let playlists = self.comes_along(desk, server, pages, "playlists").and_then(|_| pages.kept(server, "playlists"));
        let playlists = playlists.and_then(|page| page["lists"].as_array().cloned());
        let known = self.known(server);

        let mut book = self.book();
        let Book { library: Some(library), list: own, .. } = &mut *book else { return Ok(()) };
        if !list.same {
            put(&file, &answer).map_err(|why| format!("The list of the songs could not be kept: {why}."))?;
            let wanted = wanted(own);
            let there: HashSet<&String> = list.list.iter().map(|row| &row.0).collect();
            library.here.keys().filter(|id| !there.contains(id) && !wanted.contains(id.as_str())).for_each(|id| desk.undownload(server, id));
            library.note.given.retain(|id, _| there.contains(id));
            library.list = list;
        }
        library.look_here(desk, server);
        library.lose();
        // Half a song is of no use any more when nobody waits for it.
        let wanted = wanted(own);
        let halfs: HashSet<String> = library.list.list.iter().filter(|row| library.is_missing(row, &wanted)).map(|row| half_of(&row.0, library.note.form)).collect();
        if let Some(dir) = desk.downloads_dir().map(|dir| dir.join(COMING)) {
            halves(&dir).iter().filter(|half| !half.split_once('.').is_some_and(|(name, _)| halfs.contains(name))).for_each(|half| drop(fs::remove_file(dir.join(half))));
        }
        let moving = self.moving.get().map(|moving| moving.staying(server)).unwrap_or_default();
        let is_there = |name: &str| match name.strip_prefix("moving/") {
            Some(album) => moving.contains(album),
            None if name.starts_with('/') => desk.cover_stays(server, name),
            None => pages.stays(&name_of(server, name)),
        };
        let gone = library.sort(known.as_deref(), &moves, playlists, is_there);
        forget(own, desk, server, pages, gone.iter());
        let is_making = library.is_small() && !library.list.exact;
        (library.asked, library.trouble, library.knows) = (now(), None, known.is_some());
        library.asks = Some(Instant::now() + if is_making || known.is_none() { ASK_SOON } else { ASK });
        library.write(true);
        Ok(())
    }

    /// Fetches one song, and goes on with what is here of it.
    fn fetch(&self, desk: &Desk, server: &Server, song: &Song, pause: &mut Duration) {
        let Some(dir) = desk.downloads_dir().map(|dir| dir.join(COMING)) else { return };
        let _ = fs::create_dir_all(&dir);
        let is_for = |library: &Library| library.note.form == song.form && !library.note.given.contains_key(&song.id);
        let goes = || { let book = self.book(); book.fetches && book.library.as_ref().is_some_and(|library| !library.note.paused && is_for(library)) };
        let name = half_of(&song.id, song.form);
        let begun = halves(&dir).into_iter().find_map(|half| Some(half.strip_prefix(&name)?.strip_prefix('.')?.to_string()));
        let place = |mark: &str| dir.join(format!("{name}.{mark}"));
        let came = atlas::try_fetch(server, desk, &File {
            path: &format!("{}{}", address(&song.id), if song.form == Form::Opus { ".opus" } else { "" }),
            most: MOST,
            have: None,
            begun: begun.as_deref(),
            to: &|mark| is_a_mark(mark).then(|| place(mark)).ok_or_else(|| "Atlas sent something else than the song.".to_string()),
            wanted: &goes,
            far: &|here, all| if let Some(library) = &mut self.book().library { library.coming = Some((song.id.clone(), here, all)) },
        });
        let why = match came {
            Ok(Got::New(mark)) => {
                let file = place(&mark);
                let bytes = fs::metadata(&file).map_or(0, |about| about.len());
                // Nobody is to hear the end of another one: the song may have begun to play meanwhile.
                while desk.downloaded(server, &song.id) && desk.is_on(server, &song.id) && goes() {
                    std::thread::sleep(super::LOOK);
                }
                let mut book = self.book();
                let Book { library, room, .. } = &mut *book;
                // It may have been given up just as it came.
                let Some(library) = library.as_mut().filter(|library| is_for(library)) else {
                    let _ = fs::remove_file(&file);
                    return;
                };
                match desk.take_download(server, &song.id, song.form == Form::Opus, &file) {
                    Ok(()) => {
                        takes(room, bytes);
                        library.came(&song.id, song.form, bytes, &mark);
                        library.write(false);
                        *pause = RETRY_FIRST;
                        return;
                    }
                    Err(why) if why.kind() == ErrorKind::InvalidData => {
                        let _ = fs::remove_file(&file);
                        NoFile::Other("Atlas sent something else than the song.".to_string())
                    }
                    Err(why) => NoFile::NotWritten(why),
                }
            }
            Ok(Got::Same | Got::Nothing) => NoFile::Said(404, String::new()),
            Err(why) => why,
        };
        if goes() {
            let wait = self.did_not_come(server, song, &why, pause);
            self.waits(desk, wait, None, goes);
        }
    }

    /// Notes why a song did not come, and says how long to wait before the next one is tried.
    fn did_not_come(&self, server: &Server, song: &Song, why: &NoFile, pause: &mut Duration) -> Duration {
        // Whether it is the line, or Atlas, or this one song.
        let is_this_one = match why {
            NoFile::Said(404 | 409 | 410, _) => true,
            NoFile::NotWritten(_) => false,
            _ => server.check_line(Duration::ZERO, Duration::ZERO).up && atlas::get(server, "/api/copies?list=no").is_ok(),
        };
        let mut book = self.book();
        let Some(library) = &mut book.library else { return Duration::ZERO };
        library.coming = None;
        if is_this_one {
            *pause = RETRY_FIRST;
            if let NoFile::Said(status @ (404 | 409 | 410), _) = why {
                library.missed(&song.id, *status);
                return Duration::ZERO;
            }
            let tries = library.tries.entry(song.id.clone()).or_default();
            *tries += 1;
            if *tries < TRIES {
                library.trouble = Some(why.to_string());
                return RETRY_FIRST;
            }
            library.tries.remove(&song.id);
            library.trouble = None;
            let mark = library.row(&song.id).and_then(|row| row.mark(song.form)).unwrap_or_default().to_string();
            library.note.lost.insert(song.id.clone(), Missed { mark, why: "Atlas does not send all of it.".to_string() });
            return Duration::ZERO;
        }
        library.trouble = Some(why.to_string());
        let wait = *pause;
        *pause = (wait * 2).min(RETRY_LONGEST);
        wait
    }
}

/// What a song is called while it comes, before its mark.
fn half_of(id: &str, form: Form) -> String {
    key(&format!("{id}\n{form:?}"))
}

fn halves(dir: &Path) -> Vec<String> {
    fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|file| file.file_name().into_string().ok()).collect()
}

/// So much less is free now.
fn takes(room: &mut Option<(Instant, u64)>, bytes: u64) {
    if let Some((_, free)) = room {
        *free = free.saturating_sub(bytes);
    }
}

fn address(id: &str) -> String {
    format!("/api/copies/{}", written_out(id))
}
