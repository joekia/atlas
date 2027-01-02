//! Music videos: the files in the folder of videos on the NAS. Atlas knows which song each is of
//! (`server/atlas_videos.py` in its repo), hands them over, and keeps a still of each.
//!
//! A page is given `media://localhost/video/<file>`. A video is 40 to 110 MB, so it plays while it comes: one connection
//! reads it from where the player is, and a player that asks for a part that is not here yet is kept waiting for it. A
//! jump goes on reading there, and what was passed over comes later. Once all of it is here it is kept, and the next
//! time it plays without the line.
//!
//! One video is fetched at a time: the one asked for last, for as long as it is on show (`Videos::over`).

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::album::Moved;
use crate::asking::Asking;
use crate::atlas::{self, Who};
use crate::browse::{Json, a_song, at_once, broke_off, in_words};
use crate::looks::{a_part, asked_for, no_such_part, piece, refused};
use crate::media::{Answer, Desk, PART, Patience, RETRY_FIRST, RETRY_LONGEST, WAIT};
use crate::moving::shown;
use crate::shelf::{self, held};
use crate::subsonic::{self, Server, SubsonicError};

/// How long the list of who has one is believed: videos come in one after another while the folder is being filled.
const LIST_GOOD: Duration = Duration::from_secs(300);
/// Where what is known of them is kept.
const LIST: &str = "videos.json";
/// The folder of the stills, in the one of the videos.
const STILLS: &str = "stills";
/// The most a video may weigh: 2 GB. And a still: 8 MB.
const MOST: u64 = 2 * 1024 * 1024 * 1024;
const MOST_STILL: u64 = 8 * 1024 * 1024;
/// How much room the videos may take together: 4 GB. The one that was shown the longest ago goes first.
const ROOM: u64 = 4 * 1024 * 1024 * 1024;
/// A video comes in pieces of this size, 256 KB, and a player can have each as soon as it is here.
const PIECE: u64 = 256 * 1024;
/// A player that asks for a piece this close ahead of the one that is coming waits for it. For one further on the
/// reading goes on there.
const SOON: usize = 6;
/// How many songs are asked for at once.
const AT_ONCE: usize = 6;

/// `at` as Atlas tells it: `[[second of the song, second of the video]]`. From each pair on, the two run along together.
fn pairs(at: &Value) -> Vec<(f64, f64)> {
    at.as_array().into_iter().flatten().filter_map(|pair| Some((pair[0].as_f64()?, pair[1].as_f64()?))).collect()
}

/// The place on the other side: `pairs` have this side first. What comes before the first pair, a beginning of its own, is
/// at the start of the other; and what one of them has and the other has not is at the place where the two go on.
fn across(pairs: &[(f64, f64)], seconds: f64) -> Option<f64> {
    let next = pairs.iter().position(|(here, _)| *here > seconds).unwrap_or(pairs.len());
    let Some((here, there)) = next.checked_sub(1).map(|at| pairs[at]) else { return pairs.first().map(|(_, there)| *there) };
    let at = there + seconds - here;
    Some(pairs.get(next).map_or(at, |(_, limit)| at.min(limit.max(there))))
}

/// Where the video is when the song is at `seconds`.
pub fn video_at(at: &Value, seconds: f64) -> Option<f64> {
    across(&pairs(at), seconds)
}

/// Where the song is when the video is at `seconds`.
pub fn song_at(at: &Value, seconds: f64) -> Option<f64> {
    across(&pairs(at).into_iter().map(|(song, video)| (video, song)).collect::<Vec<_>>(), seconds)
}

#[derive(Default)]
pub struct Videos {
    dir: OnceLock<PathBuf>,
    /// The room there is and how long is waited, when it is not the usual.
    room: OnceLock<u64>,
    patience: OnceLock<Patience>,
    /// What is known, until when it is believed, and the turn the list was asked for in.
    known: Mutex<Option<(Known, Instant, u64)>>,
    atlas: Asking,
    reel: Mutex<Reel>,
    /// Told when a piece came, when the player wants another place, and when it is over.
    came: Condvar,
    /// One still is fetched at a time.
    still: Mutex<()>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
struct Known {
    /// Whose it is: the server's address.
    from: String,
    /// Atlas's mark of the list. Another one means that some song has another video.
    mark: String,
    /// The songs that have one, by Navidrome's ids.
    songs: Vec<String>,
    /// Of those that were asked about: the file.
    files: BTreeMap<String, Value>,
    /// And the song itself, with the ids of everyone it is by.
    about: BTreeMap<String, Value>,
}

#[derive(Default)]
struct Reel {
    film: Option<Film>,
    /// How many there have been: the next one's number.
    made: u64,
}

/// The video that is on its way, or that was the last to come.
struct Film {
    number: u64,
    name: String,
    /// Where it is: under another name until all of it is here.
    path: PathBuf,
    /// How long it is, and which pieces of it are here. Neither is known before Atlas has answered.
    total: u64,
    here: Vec<bool>,
    /// The piece that comes next, and the place the player has asked for instead.
    next: usize,
    jump: Option<usize>,
    /// Whether it is on show, and whether somebody is fetching it.
    wanted: bool,
    filling: bool,
    /// Why the last try failed, while it is tried again, and why it can't be had at all.
    trouble: Option<String>,
    failed: Option<String>,
}

impl Film {
    fn is_whole(&self) -> bool {
        self.total > 0 && self.here.iter().all(|here| *here)
    }

    /// The piece to go on with: where the player wants to be, or else the first that is missing from here on, or at all.
    fn take_next(&mut self) -> usize {
        let from = self.jump.take().unwrap_or(self.next);
        let missing = |from: usize| self.here.iter().skip(from).position(|here| !here).map(|at| at + from);
        self.next = missing(from).or_else(|| missing(0)).unwrap_or(0);
        self.next
    }
}

/// How an attempt at fetching went.
enum Went {
    /// Something came. There may be more to do.
    On,
    /// The line broke. It is tried again.
    Broke(String),
    /// It can't be had.
    Not(String),
}

impl Videos {
    /// Keeps what is fetched in this folder. Without one there are no videos.
    pub fn open(&self, dir: PathBuf) {
        let _ = fs::create_dir_all(dir.join(STILLS));
        // What was on its way when the app closed.
        for file in fs::read_dir(&dir).into_iter().flatten().flatten().filter(|file| file.path().extension().is_some_and(|end| end == "part")) {
            let _ = fs::remove_file(file.path());
        }
        let _ = self.dir.set(dir);
    }

    /// The same, with less room and less patience (for the tests).
    pub fn with(&self, dir: PathBuf, room: u64, patience: Patience) {
        let _ = self.room.set(room);
        let _ = self.patience.set(patience);
        self.open(dir);
    }

    fn patience(&self) -> Patience {
        *self.patience.get_or_init(|| Patience { wait: WAIT, retry_first: RETRY_FIRST, retry_longest: RETRY_LONGEST })
    }

    // ---- Which songs have one

    /// The songs that have a video: Navidrome's ids. As they were kept, when Atlas can't be asked.
    pub fn songs(&self, server: &Server) -> Result<Json, String> {
        self.with_known(server, |known| json!(known.songs))
    }

    /// The video of a song: `{name, called, seconds, width, height, at}`, or null when it has none. `at` is where the song
    /// is in it (`beside`).
    pub fn of(&self, server: &Server, song: &str) -> Result<Json, String> {
        let (has, file) = self.with_known(server, |known| (known.songs.iter().any(|one| one == song), known.files.get(song).cloned()))?;
        if !has {
            return Ok(Value::Null);
        }
        // Atlas compares a song with its video some time after the video came. Until then it is asked again.
        if let Some(file) = file.as_ref().filter(|file| file["at"].is_array()) {
            return Ok(file.clone());
        }
        let said = match Who::Atlas.asked(server, &format!("/api/video/{}", subsonic::written_out(song)), shelf::WAIT) {
            Ok((200, answer)) => return Ok(self.learn(song, &answer)),
            // It is gone from the library since.
            Ok((404, _)) => return Ok(Value::Null),
            Ok((status, answer)) => Who::Atlas.refused(status, &answer),
            Err(why) => why,
        };
        // Atlas can't say: what is known of it counts.
        file.ok_or(said)
    }

    /// Where a song's video stands when the song is at `seconds`, or with `back` where the song stands when its video is. Null
    /// when the two have not been found in each other, or when the video is over by then.
    pub fn beside(&self, server: &Server, song: &str, seconds: f64, back: bool) -> Result<Json, String> {
        let file = self.of(server, song)?;
        Ok(json!(if back { song_at(&file["at"], seconds) } else { video_at(&file["at"], seconds).filter(|at| *at < file["seconds"].as_f64().unwrap_or(0.0) - 1.0) }))
    }

    /// The videos of an artist's songs, the newest first: `[{song, video}]`. Also of the ones that have them as a guest.
    /// The same video on two albums is there once.
    pub fn of_artist(&self, server: &Server, artist: &str) -> Result<Json, String> {
        let unknown = self.with_known(server, |known| known.songs.iter().filter(|id| !known.about.contains_key(*id)).cloned().collect::<Vec<_>>())?;
        self.learn_songs(server, &unknown)?;
        let theirs = |known: &Known| -> Vec<String> {
            known.songs.iter().filter(|id| known.about.get(*id).is_some_and(|about| about["by"].as_array().is_some_and(|by| by.iter().any(|one| one == artist)))).cloned().collect()
        };
        let mine = self.with_known(server, theirs)?;
        // What they are called, and whether they are loved, may have changed since.
        if server.line().up {
            self.learn_songs(server, &mine)?;
        }
        let mut all = Vec::new();
        for id in &mine {
            let (video, about) = (self.of(server, id)?, self.with_known(server, |known| known.about.get(id).cloned())?);
            if let Some(about) = about.filter(|_| !video.is_null()) {
                all.push((about, video));
            }
        }
        let place = |about: &Value| (std::cmp::Reverse(about["year"].as_u64().unwrap_or(0)), about["song"]["album"].as_str().unwrap_or_default().to_string(), about["song"]["disc"].as_u64(), about["song"]["track"].as_u64());
        all.sort_by_key(|(about, _)| place(about));
        let mut seen: Vec<Value> = Vec::new();
        all.retain(|(_, video)| !seen.contains(&video["name"]) && {
            seen.push(video["name"].clone());
            true
        });
        Ok(all.into_iter().map(|(about, video)| json!({"song": about["song"], "video": video})).collect())
    }

    /// Says that a file is not this song's video, or takes that back. Hands back what the song has now, as `of` does.
    pub fn wrong(&self, server: &Server, song: &str, name: &str, is_wrong: bool) -> Result<Json, String> {
        let told = json!({"action": if is_wrong { "wrong" } else { "right" }, "song": song, "which": "file", "name": name});
        let answer = atlas::tell(server, "/api/video", &told)?;
        // The other copies of the song changed with it.
        self.change(|known| known.files.clear());
        self.atlas.anew();
        self.with_known(server, |_| ())?;
        Ok(self.learn(song, &answer))
    }

    /// Keeps what Atlas said of a song's video.
    fn learn(&self, song: &str, answer: &Value) -> Json {
        let file = Some(&answer["file"]).filter(|file| file["name"].as_str().is_some_and(is_a_film)).cloned();
        self.change(|known| match &file {
            Some(file) => {
                known.files.insert(song.to_string(), file.clone());
                if !known.songs.iter().any(|one| one == song) {
                    known.songs.push(song.to_string());
                }
            }
            None => {
                known.files.remove(song);
                known.songs.retain(|one| one != song);
            }
        });
        file.unwrap_or(Value::Null)
    }

    fn learn_songs(&self, server: &Server, ids: &[String]) -> Result<(), String> {
        let mut learnt = Vec::new();
        for some in ids.chunks(AT_ONCE) {
            for (song, id) in at_once(some, |id| server.song(id), broke_off).into_iter().zip(some) {
                match song {
                    Ok(song) => learnt.push((id.clone(), json!({"by": song.artist_ids, "year": song.year, "song": a_song(&song)}))),
                    // It is gone from the library since Atlas last looked.
                    Err(SubsonicError::Refused { code: 70, .. }) => {}
                    Err(why) => return Err(in_words(why)),
                }
            }
        }
        if !learnt.is_empty() {
            self.change(|known| known.about.extend(learnt));
        }
        Ok(())
    }

    /// An album has another number now, or another cover: so it has where its songs are kept beside their videos.
    pub fn follow(&self, moved: &Moved) {
        let mut known = held(&self.known);
        if let Some((known, ..)) = known.as_mut() {
            for about in known.about.values_mut() {
                moved.follow(about);
            }
            self.keep(known);
        } else if let Some(dir) = self.dir.get() {
            moved.in_file(&dir.join(LIST));
        }
    }

    /// Changes what is known, and keeps it.
    fn change(&self, how: impl FnOnce(&mut Known)) {
        if let Some((known, ..)) = held(&self.known).as_mut() {
            how(known);
            self.keep(known);
        }
    }

    fn keep(&self, known: &Known) {
        if let (Some(dir), Ok(text)) = (self.dir.get(), serde_json::to_vec(known)) {
            let _ = shelf::put(&dir.join(LIST), &text);
        }
    }

    /// What is known of this server's videos, asking Atlas first when that is old news.
    fn with_known<T>(&self, server: &Server, what: impl FnOnce(&Known) -> T) -> Result<T, String> {
        let is_good = || held(&self.known).as_ref().filter(|(known, until, turn)| known.from == server.address() && Instant::now() < *until && *turn == self.atlas.turn()).map(|_| ());
        self.atlas.once(is_good, || self.ask(server))?;
        held(&self.known).as_ref().map(|(known, ..)| what(known)).ok_or_else(|| "Nothing is known of the videos yet.".to_string())
    }

    /// Asks Atlas which songs have one. When it can't be asked what is known already counts, for a while.
    fn ask(&self, server: &Server) -> Result<(), String> {
        let turn = self.atlas.turn();
        let asked = if server.line().up { Who::Atlas.asked(server, "/api/videos", shelf::WAIT) } else { Err("Navidrome can't be reached.".to_string()) };
        let list = asked.and_then(|(status, answer)| match (status, answer["songs"].as_object()) {
            (200, Some(songs)) => Ok((answer["mark"].as_str().unwrap_or_default().to_string(), songs.keys().cloned().collect::<Vec<_>>())),
            // An Atlas from before there were videos.
            (404, _) => Ok(Default::default()),
            (200, None) => Err("Atlas answered, but not with its videos.".to_string()),
            _ => Err(Who::Atlas.refused(status, &answer)),
        });
        // Something may have been learnt of a song meanwhile.
        let mut here = held(&self.known);
        let before = here.take().map(|(known, ..)| known).filter(|known| known.from == server.address()).or_else(|| {
            let kept: Known = serde_json::from_slice(&fs::read(self.dir.get()?.join(LIST)).ok()?).ok()?;
            (kept.from == server.address()).then_some(kept)
        });
        let (known, good) = match (list, before) {
            (Ok((mark, songs)), before) => {
                let mut known = before.unwrap_or_default();
                if mark != known.mark {
                    known.files.clear();
                }
                known.about.retain(|id, _| songs.contains(id));
                known = Known { from: server.address().to_string(), mark, songs, ..known };
                self.keep(&known);
                (known, LIST_GOOD)
            }
            (Err(_), Some(before)) => (before, shelf::SOON),
            (Err(why), None) => return Err(why),
        };
        *here = Some((known, Instant::now() + good, turn));
        Ok(())
    }

    // ---- The videos themselves

    /// Answers a page's player, `/video/<file>.mp4`, the part it asks for, and a page's picture, `/video/<file>.jpg`.
    pub fn answer(self: &Arc<Videos>, server: &Arc<Server>, desk: &Arc<Desk>, path: &str, range: Option<&str>) -> Answer {
        let nothing = || refused(404, "There is no such video.");
        let name = path.strip_prefix("/video/").unwrap_or_default();
        let Some(dir) = self.dir.get() else { return nothing() };
        if let Some(stem) = name.strip_suffix(".jpg") {
            return self.still(server, stem).unwrap_or_else(nothing);
        }
        if !is_a_film(name) {
            return nothing();
        }
        let whole = dir.join(name);
        if whole.is_file() {
            shown(&whole);
            return piece(&whole, range.or(Some("bytes=0-"))).unwrap_or_else(|_| nothing());
        }
        self.coming(server, desk, name, range.unwrap_or("bytes=0-")).unwrap_or_else(|answer| answer)
    }

    /// The part of a video that is on its way, once it is here. Sees to it that it comes.
    fn coming(self: &Arc<Videos>, server: &Arc<Server>, desk: &Arc<Desk>, name: &str, range: &str) -> Result<Answer, Answer> {
        let until = Instant::now() + self.patience().wait;
        let mut reel = held(&self.reel);
        // One that was all here may have made room for others since.
        if reel.film.as_ref().is_none_or(|film| film.name != name || (film.is_whole() && !film.path.is_file())) {
            self.put_away(&mut reel);
            reel.made += 1;
            let path = self.dir.get().map(|dir| dir.join(format!("{name}.{}.part", reel.made))).unwrap_or_default();
            reel.film = Some(Film { number: reel.made, name: name.to_string(), path, total: 0, here: Vec::new(), next: 0, jump: None, wanted: true, filling: false, trouble: None, failed: None });
            self.came.notify_all();
        }
        let Some(film) = reel.film.as_mut() else { return Err(refused(404, "There is no such video.")) };
        let number = film.number;
        film.wanted = true;
        if !film.filling && !film.is_whole() {
            // One that failed is tried again when it is asked for again.
            (film.filling, film.failed) = (true, None);
            let (videos, server, desk) = (self.clone(), server.clone(), desk.clone());
            std::thread::spawn(move || videos.fill(&server, &desk, number));
        }
        loop {
            let film = reel.film.as_mut().filter(|film| film.number == number && film.wanted).ok_or_else(|| refused(503, "The video was closed."))?;
            if film.total > 0 {
                let (from, to) = asked_for(range, film.total).ok_or_else(|| no_such_part(film.total))?;
                let at = (from / PIECE) as usize;
                let here = film.here[at..].iter().take_while(|here| **here).count();
                if here > 0 {
                    let to = to.min((at + here) as u64 * PIECE - 1).min(from + PART - 1);
                    let (total, file) = (film.total, fs::File::open(&film.path));
                    drop(reel);
                    let mut body = Vec::with_capacity((to - from + 1) as usize);
                    let read = file.and_then(|mut file| {
                        file.seek(SeekFrom::Start(from))?;
                        file.take(to - from + 1).read_to_end(&mut body)
                    });
                    return match read {
                        Ok(read) if read as u64 == to - from + 1 => Ok(a_part("video/mp4", body, Some((from, total)))),
                        _ => Err(refused(500, "The video could not be read from the disk.")),
                    };
                }
                if at < film.next || at > film.next + SOON {
                    film.jump = Some(at);
                    self.came.notify_all();
                }
            }
            if let Some(why) = &film.failed {
                return Err(refused(502, why));
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(refused(504, film.trouble.as_deref().unwrap_or("The video is slow to come.")));
            }
            reel = self.came.wait_timeout(reel, left).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
        }
    }

    /// Fetches a video until all of it is here, it is over, or another one is asked for.
    fn fill(&self, server: &Server, desk: &Desk, number: u64) {
        let agent = subsonic::agent(server.address(), Duration::from_secs(30));
        let Patience { retry_first, retry_longest, .. } = self.patience();
        let mut pause = retry_first;
        loop {
            let (name, path, at) = {
                let mut reel = held(&self.reel);
                let Some(film) = reel.film.as_mut().filter(|film| film.number == number) else { return };
                if film.is_whole() {
                    let path = film.path.clone();
                    drop(reel);
                    self.finish(number, &path);
                    return;
                }
                if !film.wanted {
                    film.filling = false;
                    return;
                }
                (film.name.clone(), film.path.clone(), film.take_next())
            };
            let went = self.stretch(&agent, server, desk, number, &name, &path, at);
            let mut reel = held(&self.reel);
            let Some(film) = reel.film.as_mut().filter(|film| film.number == number) else { return };
            match went {
                Went::On => pause = retry_first,
                // Before anything is here there is nobody to keep waiting for it: the page says why, and can try again.
                Went::Broke(why) if film.total > 0 => {
                    film.trouble = Some(why);
                    let until = Instant::now() + pause;
                    pause = (pause * 2).min(retry_longest);
                    while let Some(film) = reel.film.as_ref().filter(|film| film.number == number && film.wanted && film.jump.is_none()) {
                        let left = until.saturating_duration_since(Instant::now());
                        if left.is_zero() || film.failed.is_some() {
                            break;
                        }
                        reel = self.came.wait_timeout(reel, left).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
                    }
                }
                Went::Broke(why) | Went::Not(why) => {
                    (film.failed, film.filling) = (Some(why), false);
                    self.came.notify_all();
                    return;
                }
            }
        }
    }

    /// Reads on from one piece until the player wants to be elsewhere, a piece that is here already, or the end.
    #[allow(clippy::too_many_arguments)]
    fn stretch(&self, agent: &ureq::Agent, server: &Server, desk: &Desk, number: u64, name: &str, path: &std::path::Path, mut at: usize) -> Went {
        // The song stands still while a video plays. This is the sound now, and goes before covers.
        let _sound = desk.gate().sound();
        let (total, mut from_atlas) = match atlas::from_on(agent, server, &format!("/videos/{name}"), at as u64 * PIECE) {
            Ok(Some(came)) => came,
            Ok(None) => return Went::Not("Atlas doesn't have this video any more.".to_string()),
            Err(why) => return Went::Broke(why),
        };
        if total == 0 || total > MOST {
            return Went::Not("Atlas sent something else than a video.".to_string());
        }
        let on_disk = |why: std::io::Error| Went::Not(format!("The video could not be kept: {why}."));
        let mut file = match fs::File::options().create(true).truncate(false).write(true).open(path) {
            Ok(file) => file,
            Err(why) => return on_disk(why),
        };
        let mut came = Went::Broke("The video broke off.".to_string());
        loop {
            let from = at as u64 * PIECE;
            let size = PIECE.min(total - from) as usize;
            let mut bytes = vec![0; size];
            if let Err(why) = from_atlas.read_exact(&mut bytes) {
                return if matches!(came, Went::On) { Went::On } else { Went::Broke(format!("The video broke off: {why}.")) };
            }
            if at == 0 && bytes.get(4..8) != Some(b"ftyp") {
                return Went::Not("Atlas sent something else than a video.".to_string());
            }
            if let Err(why) = file.seek(SeekFrom::Start(from)).and_then(|_| file.write_all(&bytes)) {
                return on_disk(why);
            }
            came = Went::On;
            let mut reel = held(&self.reel);
            let Some(film) = reel.film.as_mut().filter(|film| film.number == number) else { return came };
            if film.total == 0 {
                (film.total, film.here) = (total, vec![false; total.div_ceil(PIECE) as usize]);
            } else if film.total != total {
                return Went::Not("The video was changed while it came.".to_string());
            }
            film.here[at] = true;
            film.trouble = None;
            at += 1;
            film.next = at;
            self.came.notify_all();
            if !film.wanted || film.jump.is_some() || film.here.get(at).is_none_or(|here| *here) {
                return came;
            }
        }
    }

    /// All of it is here: it gets its own name, and room is made for it.
    fn finish(&self, number: u64, part: &std::path::Path) {
        // This may take the disk a while. A player reads on meanwhile.
        let _ = fs::File::options().write(true).open(part).and_then(|file| file.sync_all());
        let mut reel = held(&self.reel);
        let (Some(dir), Some(film)) = (self.dir.get(), reel.film.as_mut().filter(|film| film.number == number)) else { return };
        film.filling = false;
        let whole = dir.join(&film.name);
        if fs::rename(part, &whole).is_ok() {
            film.path = whole;
        }
        let kept = fs::read_dir(dir).into_iter().flatten().flatten().filter(|file| file.file_name().to_str().is_some_and(is_a_film));
        let mut kept: Vec<_> = kept.filter_map(|file| file.metadata().ok().map(|about| (file.path() == film.path, about.modified().ok(), about.len(), file.path()))).collect();
        kept.sort_by(|one, other| (other.0, other.1).cmp(&(one.0, one.1)));
        let mut taken = 0;
        for (is_new, _, size, path) in kept {
            taken += size;
            if taken > *self.room.get_or_init(|| ROOM) && !is_new {
                let _ = fs::remove_file(path);
            }
        }
    }

    /// Another one takes its place: what came of it so far goes, unless that is all of it.
    fn put_away(&self, reel: &mut Reel) {
        if let Some(film) = reel.film.take().filter(|film| film.path.extension().is_some_and(|end| end == "part")) {
            let _ = fs::remove_file(film.path);
        }
    }

    /// The video is not on show any more. What came of it stays, and it goes on from there when it is opened again.
    pub fn over(&self) {
        if let Some(film) = held(&self.reel).film.as_mut() {
            film.wanted = false;
        }
        self.came.notify_all();
    }

    /// Why the video on show does not come, in a sentence, or none while it does.
    pub fn trouble(&self) -> Option<String> {
        held(&self.reel).film.as_ref().and_then(|film| film.failed.clone().or_else(|| film.trouble.clone()))
    }

    /// The still of a video, from the disk, or from Atlas the first time. None when Atlas has none.
    fn still(&self, server: &Server, stem: &str) -> Option<Answer> {
        if !is_a_film(&format!("{stem}.mp4")) {
            return None;
        }
        let path = self.dir.get()?.join(STILLS).join(format!("{stem}.jpg"));
        if !path.is_file() {
            let _mine = held(&self.still);
            if !path.is_file() {
                let bytes = atlas::picture(server, Who::Atlas, &format!("/videos/{stem}.jpg"), MOST_STILL).ok()??;
                shelf::put(&path, &bytes).ok()?;
            }
        }
        piece(&path, None).ok()
    }
}

/// True for a path that is answered here.
pub fn is_video(path: &str) -> bool {
    path.starts_with("/video/")
}

/// Atlas names a video by twenty hex digits. Nothing else is ever asked for, written, read or deleted.
fn is_a_film(name: &str) -> bool {
    name.strip_suffix(".mp4").is_some_and(|stem| stem.len() == 20 && stem.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
}
