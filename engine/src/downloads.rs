//! What the listener wants kept on this device: songs, albums, artists and playlists, made small (`Server::small`).
//!
//! The songs lie in the store's folder for downloads (`Desk::keep_downloads`), which throws nothing out by itself, and so do
//! the pages and covers that belong to them. Here is the list of what was asked for, and the fetching: one song at a time,
//! behind the song that plays, taken up again after a line that dropped and after the app was closed.
//!
//! - One song that can't be had holds up no other: after a few tries it is `lost`, which is told with its name and why.
//! - A device that is full says nothing of the song: all of it waits until there is room.
//! - The lyrics come along, and the covers: also the small ones that move.
//! - What is wanted is looked at again every few hours, when a playlist was changed here (`changed`), and when its page came
//!   with something else in it. A song whose file is another one now is fetched anew.
//!
//! All of the library is `whole`.
//!
//! Nothing of this happens until an app asks for it once (`open`).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::account::sentence;
use crate::album::Moved;
use crate::browse::{self, Json};
use crate::catalogue::Catalogue;
use crate::kept::key;
use crate::media::{COVERS_KEPT, Desk, NoDownload};
use crate::moving::Moving;
use crate::offline::{Snapshots, name_of};
use crate::playlists;
use crate::shelf::put;
use crate::subsonic::{self, Server, SubsonicError};

mod whole;
pub use whole::Form;

/// How long is waited before a song that did not come is tried again: at first, and at the most.
const RETRY_FIRST: Duration = Duration::from_secs(4);
const RETRY_LONGEST: Duration = Duration::from_secs(60);
/// How often a download looks whether the song that plays is here.
const LOOK: Duration = Duration::from_millis(300);
/// How often a song is tried that does not come whole, though Navidrome can be reached.
const TRIES: u32 = 3;
/// How long what is wanted is believed to be what it was.
const LOOK_AGAIN: Duration = Duration::from_secs(3 * 3600);
/// What is left free on a device that was full, over what the next song takes.
const TO_SPARE: u64 = 50_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Song,
    Album,
    Artist,
    Playlist,
}

/// Songs that belong together, and the album they are when they are one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Part {
    album: Option<String>,
    cover: Option<String>,
    songs: Vec<String>,
}

/// How long the file of each song is, by its id, as far as Navidrome says.
type Files = HashMap<String, u64>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Want {
    kind: Kind,
    id: String,
    name: String,
    parts: Vec<Part>,
}

impl Want {
    fn songs(&self) -> impl Iterator<Item = &String> {
        self.parts.iter().flat_map(|part| &part.songs)
    }

    /// Its pages, which open without a line for as long as it is wanted.
    fn pages(&self) -> Vec<String> {
        let own = match self.kind {
            Kind::Artist => Some(format!("artist/{}", self.id)),
            Kind::Playlist => Some(format!("playlist/{}", self.id)),
            Kind::Album | Kind::Song => None,
        };
        own.into_iter().chain(self.parts.iter().filter_map(|part| Some(format!("album/{}", part.album.as_ref()?)))).collect()
    }

    /// The same with the lyrics of its songs and its covers.
    fn names(&self) -> Vec<String> {
        self.pages().into_iter().chain(self.songs().map(|id| format!("lyrics/{id}"))).chain(self.parts.iter().flat_map(Part::covers)).collect()
    }
}

impl Part {
    fn covers(&self) -> Vec<String> {
        self.cover.iter().flat_map(|cover| COVERS_KEPT.map(|size| format!("/cover/{}/{size}", subsonic::written_out(cover)))).collect()
    }
}

/// What is written down.
#[derive(Default, Serialize, Deserialize)]
struct List {
    wants: Vec<Want>,
    /// How long the file was that each download was made from.
    #[serde(default)]
    made: Files,
}

/// A song that can't be had, whatever the line is.
struct Lost {
    name: String,
    why: String,
}

#[derive(Default)]
struct Book {
    /// Where the list is, and whose it is. None until it was opened.
    file: Option<PathBuf>,
    list: List,
    /// Whether songs may be fetched over the line there is now.
    fetches: bool,
    /// Why nothing of it goes on.
    trouble: Option<String>,
    /// How often each song was tried that did not come.
    tries: HashMap<String, u32>,
    /// These are tried again when the app is opened again, when something is asked for, and when their file is another one.
    lost: HashMap<String, Lost>,
    /// When each thing was looked at the last time.
    looked: HashMap<(Kind, String), Instant>,
    /// What Navidrome said then of the files.
    files: Files,
    /// What was asked for of what comes along. A cover that Navidrome does not have is not asked for again and again.
    asked: HashSet<String>,
    /// All of it, when that is downloaded.
    library: Option<whole::Library>,
    /// What the system of the device said is free, and when.
    room: Option<(Instant, u64)>,
    /// Goes up with what ends a wait: something was asked for, or the line is another one.
    turn: u64,
}

impl Book {
    fn is_due(&self, want: &Want) -> bool {
        self.looked.get(&(want.kind, want.id.clone())).is_none_or(|at| at.elapsed() > LOOK_AGAIN)
    }

    /// True when what is here was made from another file than the one the library has now.
    fn is_old(&self, id: &str) -> bool {
        self.list.made.get(id).zip(self.files.get(id)).is_some_and(|(was, now)| was != now)
    }

    /// Takes in what Navidrome says of the files. `here` tells whether a song is downloaded.
    fn learns(&mut self, files: Files, here: impl Fn(&str) -> bool) {
        for (id, bytes) in files {
            // One from before this was written down is taken to be made from the file there is.
            if here(&id) {
                self.list.made.entry(id.clone()).or_insert(bytes);
            }
            // One that could not be had gets another try when its file is another one.
            if self.files.insert(id.clone(), bytes).is_some_and(|was| was != bytes) {
                self.lost.remove(&id);
                self.tries.remove(&id);
            }
        }
    }
}

#[derive(Default)]
pub struct Downloads {
    book: Mutex<Book>,
    works: AtomicBool,
    catalogue: OnceLock<Arc<Catalogue>>,
    moving: OnceLock<Arc<Moving>>,
    pages: OnceLock<Arc<Snapshots>>,
}

impl Downloads {
    fn book(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Reads the list of whoever is signed in, once. `dir` is a folder that stays.
    pub fn open(&self, dir: &Path, desk: &Desk, pages: &Snapshots, server: &Server) {
        let file = dir.join(format!("{}.json", key(&format!("{}\n{}", server.address(), server.user()))));
        let mut book = self.book();
        if book.file.as_ref() == Some(&file) {
            return;
        }
        if book.file.is_none() {
            let songs = dir.join("songs");
            desk.keep_downloads(&songs);
            // With the songs, which are in no backup of the device.
            pages.open_for_good(&songs.join("pages"));
            if let Some(moving) = self.moving.get() {
                moving.keep_in(songs.join("moving"));
            }
        }
        let list: List = fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        list.wants.iter().for_each(|want| stays(want, desk, server, pages));
        let library = whole::Library::open(&file, desk, server);
        *book = Book { file: Some(file), list, library, fetches: book.fetches, ..Book::default() };
        book.library_stays(desk, server, pages);
    }

    /// `{wants: [{kind, id, name, songs, here, lost: [{id, name, why}]}], songs, albums, bytes, waits, trouble, library, turn}`: what was
    /// asked for, with how many songs it has, how many are here and which can't be had; every song and every whole album that is here;
    /// how much room all of it takes; how many songs are still to come, without the lost ones; and why none of them comes now.
    /// `library` is null, or all of it: `{form, songs, here, bytes, bytes_here, keep, state, why, coming, lost, since, ready, exact}`.
    /// `turn` is another one whenever anything of this is.
    pub fn told(&self, desk: &Desk, server: &Server) -> Json {
        let known = self.book().library.is_some().then(|| self.known(server)).flatten();
        let book = self.book();
        let here: BTreeSet<&String> = book.list.wants.iter().flat_map(Want::songs).filter(|id| desk.downloaded(server, id)).collect();
        let waits: BTreeSet<&String> = book.list.wants.iter().flat_map(Want::songs).filter(|id| !here.contains(id) && !book.lost.contains_key(*id)).collect();
        let wants: Vec<Json> = book
            .list
            .wants
            .iter()
            .map(|want| {
                let songs: BTreeSet<&String> = want.songs().collect();
                let lost: Vec<Json> = songs.iter().filter(|id| !here.contains(*id)).filter_map(|id| book.lost.get(*id).map(|one| json!({"id": id, "name": one.name, "why": one.why}))).collect();
                json!({"kind": want.kind, "id": want.id, "name": want.name, "songs": songs.len(), "here": songs.intersection(&here).count(), "lost": lost})
            })
            .collect();
        let whole = |part: &&Part| !part.songs.is_empty() && part.songs.iter().all(|id| here.contains(id));
        let mut albums: BTreeSet<&str> = book.list.wants.iter().flat_map(|want| &want.parts).filter(whole).filter_map(|part| part.album.as_deref()).collect();
        let mut songs = here;
        let library = book.library.as_ref().map(|library| {
            songs.extend(library.songs_here());
            albums.extend(known.iter().flat_map(|known| known.whole(|id| library.is_on_device(id))));
            library.told(desk, server, &whole::wanted(&book.list), known.as_deref(), book.fetches, book.free(desk))
        });
        let bytes = desk.downloads_take() + self.moving.get().map_or(0, |moving| moving.good_takes()) + self.pages.get().map_or(0, |pages| pages.good_takes());
        let mut told = json!({"wants": wants, "songs": songs, "albums": albums, "bytes": bytes, "waits": waits.len(), "trouble": book.trouble, "library": library});
        told["turn"] = browse::mark_of(&told).into();
        told
    }

    /// Has something kept from now on. Its pages are read on the way, so they open without a line too. Asked for again, what
    /// could not be had is tried again.
    pub fn add(&self, desk: &Desk, server: &Server, pages: &Snapshots, kind: Kind, id: &str, name: &str) -> Result<(), String> {
        let (parts, files) = parts(server, pages, kind, id, true)?;
        let want = Want { kind, id: id.to_string(), name: name.to_string(), parts };
        if want.songs().next().is_none() {
            return Err("There is no song in it to download.".to_string());
        }
        stays(&want, desk, server, pages);
        let mut book = self.book();
        book.looked.insert((kind, id.to_string()), Instant::now());
        book.learns(files, |id| desk.downloaded(server, id));
        let had = book.list.wants.iter_mut().find(|one| (one.kind, one.id.as_str()) == (kind, id)).map(|one| std::mem::replace(one, want.clone()));
        match had {
            Some(had) => leaves(&mut book, desk, server, pages, &had),
            None => book.list.wants.push(want),
        }
        book.trouble = None;
        book.lost.clear();
        book.tries.clear();
        book.turn += 1;
        book.library.iter_mut().for_each(whole::Library::wakes);
        write(&book)
    }

    /// Something is no longer wanted. Its songs go, but for those that belong to something else that is.
    pub fn remove(&self, desk: &Desk, server: &Server, pages: &Snapshots, kind: Kind, id: &str) -> Result<(), String> {
        let mut book = self.book();
        let before = std::mem::take(&mut book.list.wants);
        let (gone, stays): (Vec<Want>, Vec<Want>) = before.into_iter().partition(|want| (want.kind, want.id.as_str()) == (kind, id));
        book.list.wants = stays;
        // First, for a device that is so full that not even the list can be written.
        gone.iter().for_each(|want| leaves(&mut book, desk, server, pages, want));
        self.moving_stays(&book, server);
        book.library.iter_mut().for_each(whole::Library::wakes);
        write(&book)
    }

    /// An album has another number now, or another cover: so it has in the list.
    pub fn follow(&self, desk: &Desk, server: &Server, pages: &Snapshots, moved: &Moved, name: &str) {
        let mut book = self.book();
        book.library.iter_mut().for_each(whole::Library::follows);
        let mut wants = json!(book.list.wants);
        if !moved.follow(&mut wants) {
            return;
        }
        let Ok(now) = serde_json::from_value(wants) else { return };
        book.list.wants = now;
        for want in book.list.wants.iter_mut().filter(|want| want.kind == Kind::Album && want.id == moved.id) {
            want.name = name.to_string();
        }
        // Its page and its new cover stay, and what is not here yet is fetched with the next look.
        book.list.wants.iter().for_each(|want| stays(want, desk, server, pages));
        book.looked.clear();
        if let Err(why) = write(&book) {
            eprintln!("{why}");
        }
    }

    /// Whether songs may be fetched over the line there is now.
    pub fn may_fetch(&self, may: bool) {
        let mut book = self.book();
        (book.fetches, book.turn) = (may, book.turn + 1);
        book.library.iter_mut().for_each(whole::Library::wakes);
    }

    /// A playlist was changed here: its songs are looked at again.
    pub fn changed(&self, playlist: &str) {
        self.book().looked.remove(&(Kind::Playlist, playlist.to_string()));
    }

    /// Whether there is something to look at, though no screen asks for it. It costs nothing to ask this every second.
    pub fn is_due(&self, server: &Server, pages: &Snapshots) -> bool {
        let book = self.book();
        let is_due = || (!book.list.wants.is_empty() && pages.has_news(false)) || book.list.wants.iter().any(|want| book.is_due(want)) || book.library.as_ref().is_some_and(whole::Library::is_due);
        book.fetches && !self.works.load(Ordering::SeqCst) && server.line().up && is_due()
    }

    /// Goes to work, unless it is at it: whatever is wanted and not here is fetched. `server` says who is signed in.
    pub fn go(self: &Arc<Self>, desk: Arc<Desk>, pages: Arc<Snapshots>, server: impl Fn() -> Option<Arc<Server>> + Send + 'static) {
        if !self.book().fetches || self.works.swap(true, Ordering::SeqCst) {
            return;
        }
        let all = self.clone();
        std::thread::spawn(move || {
            let mut pause = RETRY_FIRST;
            while let Some(server) = server() {
                all.look_again(&desk, &server, &pages);
                let (song, along) = all.next(&desk, &server, &pages);
                if song.is_none() && along.is_empty() {
                    if all.library_goes_on(&desk, &server, &pages, &mut pause) {
                        continue;
                    }
                    break;
                }
                let goes = || song.as_ref().is_none_or(|(id, _)| all.wanted(id));
                // The song that plays, and the one after it, have the line first.
                while desk.is_busy() && goes() {
                    std::thread::sleep(LOOK);
                }
                if !goes() {
                    continue;
                }
                for name in along {
                    all.comes_along(&desk, &server, &pages, &name);
                }
                let Some((id, anew)) = &song else { continue };
                match desk.download(&server, id, *anew, goes) {
                    Ok(()) => {
                        // It may have been taken off the list just as it came.
                        if !all.is_listed(id) {
                            desk.undownload(&server, id);
                        }
                        let mut book = all.book();
                        book.trouble = None;
                        book.tries.remove(id);
                        if let Some(bytes) = book.files.get(id).copied() {
                            book.list.made.insert(id.clone(), bytes);
                        }
                        let _ = write(&book);
                        pause = RETRY_FIRST;
                    }
                    Err(_) if !goes() => {}
                    Err(why) => {
                        let (wait, needs) = all.failed(&server, &pages, id, why, &mut pause);
                        all.waits(&desk, wait, needs, goes);
                    }
                }
            }
            all.works.store(false, Ordering::SeqCst);
        });
    }

    /// Notes why a song did not come, and gives how long to wait before the next one is tried, and how much room there has to
    /// be for it when that was why. `pause` grows while nothing at all comes.
    fn failed(&self, server: &Server, pages: &Snapshots, id: &str, why: NoDownload, pause: &mut Duration) -> (Duration, Option<u64>) {
        let mut all_wait = |why: String| {
            self.book().trouble = Some(why);
            let now = *pause;
            *pause = (now * 2).min(RETRY_LONGEST);
            now
        };
        let why = match why {
            NoDownload::NotWritten { why, bytes } => {
                let full = matches!(why.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded);
                let said = if full { "there is no room left on this device".to_string() } else { format!("the songs can't be written to this device: {why}") };
                return (all_wait(said), full.then_some(bytes));
            }
            NoDownload::DidNotCome(SubsonicError::Refused { code: 40, .. }) => {
                all_wait("Navidrome does not accept the sign-in any more".to_string());
                // Each try counts as a wrong password.
                return (RETRY_LONGEST, None);
            }
            NoDownload::DidNotCome(why) => why,
        };
        let may_come = matches!(why, SubsonicError::Unreachable(_) | SubsonicError::Http(_)) || matches!(why, SubsonicError::Refused { code, .. } if code != 70);
        // Whether it is the line, or this one song.
        if may_come && !server.check_line(Duration::ZERO, Duration::ZERO).up {
            return (all_wait(why.to_string()), None);
        }
        *pause = RETRY_FIRST;
        let name = self.name_of_song(server, pages, id);
        let mut book = self.book();
        let tries = book.tries.entry(id.to_string()).or_default();
        *tries += 1;
        if may_come && *tries < TRIES {
            book.trouble = Some(why.to_string());
            return (RETRY_FIRST, None);
        }
        let why = match why {
            SubsonicError::Refused { code: 70, .. } => "It is not in the library any more.".to_string(),
            _ if may_come => "Navidrome does not send all of it.".to_string(),
            why => sentence(&why.to_string()),
        };
        book.trouble = None;
        book.lost.insert(id.to_string(), Lost { name, why });
        (Duration::ZERO, None)
    }

    /// What a song is called, from the pages that are kept with it.
    fn name_of_song(&self, server: &Server, pages: &Snapshots, id: &str) -> String {
        let book = self.book();
        let has: Vec<&Want> = book.list.wants.iter().filter(|want| want.songs().any(|song| song == id)).collect();
        if let Some(song) = has.iter().find(|want| want.kind == Kind::Song) {
            return song.name.clone();
        }
        let mut titles = has.iter().flat_map(|want| want.pages()).filter_map(|page| pages.kept(server, &page)).filter_map(|page| page["tracks"].as_array()?.iter().find(|song| song["id"] == id)?["title"].as_str().map(str::to_string));
        titles.next().unwrap_or_else(|| "A song".to_string())
    }

    /// Waits before the next try, until there is room for `needs` when that is why. It ends when the song is not wanted any
    /// more, and when something else was asked for.
    fn waits(&self, desk: &Desk, pause: Duration, needs: Option<u64>, goes: impl Fn() -> bool) {
        let (until, turn) = (Instant::now() + pause, self.book().turn);
        let room = || needs.is_none_or(|needs| desk.room_for_downloads().is_none_or(|free| free > needs + TO_SPARE));
        while goes() && self.book().turn == turn && (Instant::now() < until || !room()) {
            std::thread::sleep(LOOK);
        }
    }

    /// The next song to fetch, and whether it is here as it was before, with what comes along with it (`comes_along`). When all songs
    /// are here, what of that is not. Of the songs the one that failed the least goes first.
    fn next(&self, desk: &Desk, server: &Server, pages: &Snapshots) -> (Option<(String, bool)>, Vec<String>) {
        let mut book = self.book();
        if !book.fetches {
            return (None, Vec::new());
        }
        let parts = || book.list.wants.iter().flat_map(|want| &want.parts);
        let missing = parts().flat_map(|part| part.songs.iter().map(move |id| (id, part))).filter_map(|(id, part)| {
            let here = desk.download_of(server, id);
            // One that came as it is stays so. What comes with the library is the library's to see to.
            let is_old = here.is_some_and(|(is_small, _)| is_small) && book.is_old(id) && !book.library.as_ref().is_some_and(|library| library.has(id));
            let is_ours = !book.lost.contains_key(id) && !book.library.as_ref().is_some_and(|library| library.brings(id));
            (is_ours && (here.is_none() || (is_old && !desk.is_on(server, id)))).then_some((id, part, is_old))
        });
        let next = missing.min_by_key(|(id, _, _)| book.tries.get(*id).copied().unwrap_or(0));
        let along = |part: &Part, songs: &[String]| -> Vec<String> {
            let moving = self.moving.get().and(part.album.as_ref()).map(|album| format!("moving/{album}"));
            part.covers().into_iter().chain(moving).chain(songs.iter().map(|id| format!("lyrics/{id}"))).collect()
        };
        let along = match next {
            Some((id, part, _)) => along(part, std::slice::from_ref(id)),
            None if server.line().up => parts().flat_map(|part| along(part, &part.songs)).collect(),
            None => Vec::new(),
        };
        let is_here = |name: &String| if name.starts_with('/') { desk.cover_stays(server, name) } else { pages.stays(&name_of(server, name)) };
        let comes = |name: &String| book.library.as_ref().is_some_and(|library| library.has_along(name));
        let along: BTreeSet<String> = along.into_iter().filter(|name| !book.asked.contains(name) && !comes(name) && !is_here(name)).collect();
        let song = next.map(|(id, _, anew)| (id.clone(), anew));
        book.asked.extend(along.iter().cloned());
        (song, along.into_iter().collect())
    }

    fn is_listed(&self, id: &str) -> bool {
        self.book().list.wants.iter().flat_map(Want::songs).any(|song| song == id)
    }

    fn wanted(&self, id: &str) -> bool {
        self.book().fetches && self.is_listed(id)
    }

    /// A playlist may have other songs by now, an artist another album, and a song another file. Navidrome is asked for what
    /// was not looked at for a while. Of the rest what has come since with their pages is enough.
    fn look_again(&self, desk: &Desk, server: &Server, pages: &Snapshots) {
        let (up, news) = (server.line().up, pages.has_news(true));
        let wants: Vec<(Want, bool)> = {
            let book = self.book();
            let asks = |want: &Want| up && book.is_due(want);
            book.list.wants.iter().map(|want| (want, asks(want))).filter(|(want, asks)| *asks || (news && want.kind != Kind::Song)).map(|(want, asks)| (want.clone(), asks)).collect()
        };
        for (want, asks) in wants {
            let now = parts(server, pages, want.kind, &want.id, asks);
            let mut book = self.book();
            if asks && server.line().up {
                book.looked.insert((want.kind, want.id.clone()), Instant::now());
                for path in want.parts.iter().flat_map(Part::covers) {
                    book.asked.remove(&path);
                }
            }
            // What can't be read now stays as it was.
            let Ok((now, files)) = now else { continue };
            // A page that was kept may be older than what was learned since.
            if asks {
                book.learns(files, |id| desk.downloaded(server, id));
            }
            if now == want.parts || now.iter().all(|part| part.songs.is_empty()) {
                continue;
            }
            let Some(one) = book.list.wants.iter_mut().find(|one| (one.kind, &one.id) == (want.kind, &want.id)) else { continue };
            one.parts = now;
            stays(one, desk, server, pages);
            leaves(&mut book, desk, server, pages, &want);
            let _ = write(&book);
        }
    }
}

/// The pages and covers of what is wanted stay for as long as it is.
fn stays(want: &Want, desk: &Desk, server: &Server, pages: &Snapshots) {
    pages.stay(want.names().iter().filter(|name| !name.starts_with('/')).map(|page| name_of(server, page)));
    desk.covers_stay(server, &want.parts.iter().flat_map(Part::covers).collect::<Vec<_>>());
}

/// Takes off the device what this had that nothing on the list has any more.
fn leaves(book: &mut Book, desk: &Desk, server: &Server, pages: &Snapshots, had: &Want) {
    let wants = &book.list.wants;
    let songs: HashSet<&String> = wants.iter().flat_map(Want::songs).collect();
    let gone: Vec<&String> = had.songs().filter(|id| !songs.contains(id)).collect();
    let stay: HashSet<String> = wants.iter().flat_map(Want::names).collect();
    let comes = |name: &String| book.library.as_ref().is_some_and(|library| library.has_along(name));
    let (covers, own): (Vec<String>, Vec<String>) = had.names().into_iter().filter(|name| !stay.contains(name) && !comes(name)).partition(|name| name.starts_with('/'));
    pages.let_go(own.iter().map(|page| name_of(server, page)));
    desk.covers_let_go(server, &covers);
    for id in gone {
        if !book.library.as_ref().is_some_and(|library| library.has(id)) {
            desk.undownload(server, id);
        }
        book.list.made.remove(id);
        book.files.remove(id);
        book.lost.remove(id);
        book.tries.remove(id);
    }
}

/// The songs of what is wanted, album by album, and how long their files are. With `asks` Navidrome is asked, otherwise only
/// for what is not kept.
fn parts(server: &Server, pages: &Snapshots, kind: Kind, id: &str, asks: bool) -> Result<(Vec<Part>, Files), String> {
    let text = |of: &Json| of.as_str().map(str::to_string);
    let ids = |of: &Json| of.as_array().into_iter().flatten().filter_map(|one| text(&one["id"])).collect::<Vec<_>>();
    let read = |page: String, fetch: &dyn Fn() -> Result<Json, String>| match pages.kept(server, &page).filter(|_| !asks) {
        Some(kept) => Ok(kept),
        None => pages.page(server, &page, fetch),
    };
    let mut files = Files::new();
    let mut part = |album: Option<&str>, page: &Json, songs: &Json| {
        files.extend(songs.as_array().into_iter().flatten().filter_map(|song| Some((text(&song["id"])?, song["bytes"].as_u64()?))));
        Part { album: album.map(str::to_string), cover: text(&page["cover"]), songs: ids(songs) }
    };
    let album = |id: &str| read(format!("album/{id}"), &|| browse::album(server, id));
    let parts = match kind {
        Kind::Song => {
            let song = browse::song(server, id)?;
            vec![part(None, &song, &json!([song]))]
        }
        Kind::Album => {
            let page = album(id)?;
            vec![part(Some(id), &page, &page["tracks"])]
        }
        Kind::Artist => {
            let page = read(format!("artist/{id}"), &|| browse::artist(server, id))?;
            let all = ids(&page["albums"]).into_iter().map(|id| Ok((album(&id)?, id)));
            all.map(|one| one.map(|(page, id)| part(Some(&id), &page, &page["tracks"]))).collect::<Result<_, String>>()?
        }
        Kind::Playlist => {
            let page = read(format!("playlist/{id}"), &|| playlists::one(server, pages, id))?;
            vec![part(None, &page, &page["tracks"])]
        }
    };
    Ok((parts, files))
}

fn write(book: &Book) -> Result<(), String> {
    let Some(file) = &book.file else { return Err("The list of downloads was not opened.".to_string()) };
    serde_json::to_vec(&book.list).map_err(Into::into).and_then(|bytes| put(file, &bytes)).map_err(|why| format!("The list of downloads could not be kept: {why}."))
}
