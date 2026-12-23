//! Everything that was listened to: day by day in the sittings it was heard in, and what was heard most, for any stretch
//! of time.
//!
//! Atlas keeps every listen of every player, back to the first one ListenBrainz has (`listens_by_nd` in its
//! `server/atlas.py`), and names the library's songs by Navidrome's ids. All of it comes at once, some 180,000 of them in
//! a megabyte and a half, and is kept, so that it is there at once the next time and offline. What was typed to look for
//! something is read in `when`, and every count is made here. Most of what was heard is not in the library: it counts as
//! well, and has no id.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::atlas;
use crate::browse::{Json, in_words};
use crate::days::{Zone, date, day, weekday};
use crate::shelf::{self, held, letters};
use crate::subsonic::Server;
use crate::when::{self, Asked, DAYS, MONTHS, What, clock, plain, short};

/// One song in all of it.
mod song;
pub use song::Song;
/// Today's date in other years.
mod this_day;

const KEPT: &str = "listens.json";
const PAGES: &str = "artists.json";
/// How long all of it may take to come. The first time Atlas has to put it together.
const WAIT: Duration = Duration::from_secs(60);
/// How long the list of artists with a page is believed.
const PAGES_GOOD: Duration = Duration::from_secs(600);
/// After this much silence, counted from the end of a song, another sitting begins.
const SILENCE: i64 = 30 * 60;
/// How long a song is when nobody says: in seconds.
const USUAL: i64 = 220;
/// How many of each are named among the most played.
const TOP: usize = 50;
/// How many artists are named as new.
const NEW: usize = 12;
/// How many sittings a page gets at a time.
pub const SITTINGS: usize = 12;
/// How many albums are asked for at a time, to play a sitting again.
const AT_ONCE: usize = 4;

/// What a page asks: what is typed, and where and when the page is.
#[derive(Debug, Clone)]
pub struct Question {
    pub typed: String,
    pub now: i64,
    pub zone: Zone,
    /// The year whose days are drawn, or none for the one that belongs to what is asked.
    pub year: Option<i64>,
}

#[derive(Default)]
pub struct History {
    dir: OnceLock<PathBuf>,
    past: Mutex<Option<(String, Arc<Past>)>>,
    /// One asks Atlas at a time. In it is what went wrong the last time, for whom and when.
    turn: Mutex<Option<(String, Instant, String)>>,
    /// The artists Navidrome has pages for, and since when that is known.
    pages: Mutex<Option<(String, Option<Instant>, Arc<HashMap<String, String>>)>>,
}

/// A song, in the library or not.
struct Item {
    /// Navidrome's id, or nothing.
    id: String,
    title: String,
    artist: String,
    /// Whose it is counted as, a place in `Past::who`.
    who: usize,
    /// A place in `Past::albums`.
    album: Option<usize>,
    seconds: i64,
    /// Its names, small and without accents.
    names: String,
}

struct Album {
    id: String,
    title: String,
    artist: String,
    year: i64,
    family: Option<usize>,
}

struct Past {
    /// Atlas's mark of it.
    mark: String,
    /// When each listen began, oldest first, and what it was: a place in `items`.
    at: Vec<i64>,
    of: Vec<usize>,
    items: Vec<Item>,
    albums: Vec<Album>,
    who: Vec<String>,
    /// The first listen of each artist.
    first: Vec<usize>,
    /// The first listen of each sitting.
    sittings: Vec<usize>,
    families: Vec<(String, String)>,
    /// How many of the library's songs are in each family.
    own: Vec<u64>,
}

/// How often something was heard, and the last time.
#[derive(Clone, Copy, Default)]
struct Heard {
    times: u32,
    last: usize,
}

impl History {
    /// Keeps it in this folder.
    pub fn open(&self, dir: PathBuf) {
        let _ = fs::create_dir_all(&dir);
        let _ = self.dir.set(dir);
    }

    /// What is known: from before, or from Atlas when nothing is.
    fn past(&self, server: &Server) -> Result<Arc<Past>, String> {
        if let Some(past) = self.known(server) {
            return Ok(past);
        }
        let since = Instant::now();
        let mut last = held(&self.turn);
        if let Some(past) = self.known(server) {
            return Ok(past);
        }
        // Whoever waited for a question that failed has its answer. Another one could take as long again.
        if let Some((_, _, why)) = last.as_ref().filter(|(whose, when, _)| whose == server.address() && *when > since) {
            return Err(why.clone());
        }
        let got = self.fetched(server, None).and_then(|past| past.ok_or("Atlas has nothing yet.".to_string()));
        *last = got.as_ref().err().map(|why| (server.address().to_string(), Instant::now(), why.clone()));
        got
    }

    /// What is here already, if it is this server's.
    fn known(&self, server: &Server) -> Option<Arc<Past>> {
        let mut past = held(&self.past);
        if let Some((whose, past)) = &*past
            && whose == server.address()
        {
            return Some(past.clone());
        }
        // The first line says whose it is and what mark it has. The rest is as it came.
        let bytes = fs::read(self.dir.get()?.join(KEPT)).ok()?;
        let line = bytes.iter().position(|byte| *byte == b'\n')?;
        let about: Value = serde_json::from_slice(&bytes[..line]).ok()?;
        if about["from"] != server.address() {
            return None;
        }
        let kept = Arc::new(Past::read(&bytes[line + 1..], about["mark"].as_str()?.to_string()).ok()?);
        *past = Some((server.address().to_string(), kept.clone()));
        Some(kept)
    }

    /// Asks Atlas for all of it, unless it is still the one with this mark: then it is nothing.
    fn fetched(&self, server: &Server, have: Option<&str>) -> Result<Option<Arc<Past>>, String> {
        if !server.line().up {
            return Err("What was listened to is not kept on this computer yet. Open this once while connected.".to_string());
        }
        let Some((body, mark)) = atlas::packed(server, "/api/listens?by=nd", have, WAIT)? else { return Ok(None) };
        let past = Arc::new(Past::read(&body, mark.clone())?);
        if let Some(dir) = self.dir.get() {
            let mut all = json!({"from": server.address(), "mark": mark}).to_string().into_bytes();
            all.push(b'\n');
            all.extend(body);
            let _ = shelf::put(&dir.join(KEPT), &all);
        }
        *held(&self.past) = Some((server.address().to_string(), past.clone()));
        Ok(Some(past))
    }

    /// Has Atlas look for listens it does not have yet, and gets them. `{new, running}`: whether there is more than
    /// before, and whether Atlas is still at it.
    pub fn look(&self, server: &Server) -> Result<Json, String> {
        let _mine = held(&self.turn);
        // When Atlas can't look, what it has may still be more than what is here.
        let asked = atlas::tell(server, "/api/listens", &json!({"action": "check"}));
        let had = self.known(server);
        let new = self.fetched(server, had.as_ref().map(|past| past.mark.as_str()))?;
        let running = asked.as_ref().is_ok_and(|asked| asked["running"] == true);
        Ok(json!({"new": new.is_some_and(|past| had.is_none_or(|had| had.at.len() != past.at.len() || had.mark != past.mark)), "running": running, "why": asked.err()}))
    }

    /// The artists with a page of their own, by name. An older list does when Navidrome can't be asked.
    fn pages(&self, server: &Server) -> Arc<HashMap<String, String>> {
        let mut known = held(&self.pages);
        if let Some((whose, Some(since), pages)) = &*known
            && whose == server.address()
            && since.elapsed() < PAGES_GOOD
        {
            return pages.clone();
        }
        let file = self.dir.get().map(|dir| dir.join(PAGES));
        let asked = if server.line().up { server.artists().map_err(in_words) } else { Err(String::new()) };
        let (pages, since) = match asked {
            Ok(all) => {
                let pages: HashMap<String, String> = all.into_iter().flat_map(|letter| letter.artists).map(|artist| (letters(&artist.name), artist.id)).collect();
                if let Some(file) = &file {
                    let _ = shelf::put(file, json!({"from": server.address(), "pages": pages}).to_string().as_bytes());
                }
                (Arc::new(pages), Some(Instant::now()))
            }
            Err(_) => {
                let kept = file.and_then(|file| fs::read(file).ok()).and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()).filter(|kept| kept["from"] == server.address());
                (Arc::new(kept.and_then(|kept| serde_json::from_value(kept["pages"].clone()).ok()).unwrap_or_default()), None)
            }
        };
        *known = Some((server.address().to_string(), since, pages.clone()));
        pages
    }

    /// What was heard, as a page shows it:
    ///
    /// - `read`: what was understood of what is typed, `[{label, lead, from, to, kind}]` (`when::Read`).
    /// - `listens`, `seconds`, `artists`, `songs`, `days`: how many, and how long. `before`: how many there were in as
    ///   long a stretch before this one, or null.
    /// - `top`: `{artists, albums, songs}`, most played first.
    /// - `new`: the artists who were heard for the first time then, when there is a beginning to it.
    /// - `hours`, `week`: how many in each hour of the day and on each day of the week, Sunday first.
    /// - `families`: `[{name, colour, listens, own}]`, of what is on the library's albums.
    /// - `calendar`: a year, day by day.
    /// - `sittings`: `{count, some}`, newest first, the first few.
    pub fn page(&self, server: &Server, question: &Question) -> Result<Json, String> {
        let past = self.past(server)?;
        let pages = self.pages(server);
        Ok(past.page(question, &pages))
    }

    /// The sittings after the first `from`.
    pub fn more(&self, server: &Server, question: &Question, from: usize) -> Result<Json, String> {
        let past = self.past(server)?;
        let asked = past.read_typed(question);
        let hits = past.found(&asked, question).hits;
        Ok(past.sittings(&hits, question, from))
    }

    /// The songs of a sitting, whole, as a queue takes them, in the order they were heard. Each says which of the
    /// sitting's songs it is (`nth`). Those that are not in the library are left out. `at` is when it began.
    pub fn sitting(&self, server: &Server, at: i64, album: &(dyn Fn(&str) -> Result<Json, String> + Sync)) -> Result<Json, String> {
        let past = self.past(server)?;
        let nth = past.sittings.iter().position(|first| past.at[*first] == at).ok_or("That is not there any more.")?;
        let all = past.sittings[nth]..past.sittings.get(nth + 1).copied().unwrap_or(past.at.len());
        let first = all.start;
        past.whole(all.map(|one| (one - first, past.of[one])).collect(), album)
    }

    /// The songs with these ids, whole, in this order. `nth` is their place in it.
    pub fn songs(&self, server: &Server, ids: &[String], album: &(dyn Fn(&str) -> Result<Json, String> + Sync)) -> Result<Json, String> {
        let past = self.past(server)?;
        let at: HashMap<&str, usize> = past.items.iter().enumerate().filter(|(_, item)| !item.id.is_empty()).map(|(at, item)| (item.id.as_str(), at)).collect();
        past.whole(ids.iter().enumerate().filter_map(|(nth, id)| Some((nth, *at.get(id.as_str())?))).collect(), album)
    }
}

/// "Radiohead" of "Radiohead feat. Kit".
fn without_guests(artist: &str) -> &str {
    let low = artist.to_ascii_lowercase();
    let cut = [" feat. ", " feat ", " ft. ", " ft ", " featuring ", " (feat", " (ft", " [feat"].iter().filter_map(|guest| low.find(guest)).min();
    match cut {
        Some(at) if at > 0 => artist[..at].trim_end(),
        _ => artist,
    }
}

struct Found {
    /// The listens that are asked for, oldest first.
    hits: Vec<usize>,
    /// How many there were on each day of the year that is drawn, whether that day is in the stretch or not.
    days: Vec<u32>,
    year: i64,
}

impl Past {
    fn read(body: &[u8], mark: String) -> Result<Past, String> {
        let all: Value = serde_json::from_slice(body).map_err(|_| "Atlas's list of what was listened to can't be read.".to_string())?;
        let list = |name: &str| all[name].as_array().map(Vec::as_slice).unwrap_or_default();
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let families: Vec<(String, String)> = list("families").iter().map(|one| (text(&one[0]), text(&one[1]))).collect();
        let (mut who, mut whose): (Vec<String>, HashMap<String, usize>) = Default::default();
        let mut artist = |name: &str| {
            *whose.entry(letters(name)).or_insert_with(|| {
                who.push(name.to_string());
                who.len() - 1
            })
        };
        let mut albums: Vec<Album> = Vec::new();
        let mut album_at: HashMap<(usize, String), usize> = HashMap::new();
        for one in list("albums") {
            let album = Album { id: text(&one[0]), title: text(&one[1]), artist: text(&one[2]), year: one[3].as_i64().unwrap_or(0), family: one[4].as_u64().map(|at| at as usize).filter(|at| *at < families.len()) };
            album_at.entry((artist(&album.artist), letters(&album.title))).or_insert(albums.len());
            albums.push(album);
        }
        let library = albums.len();
        let mut items = Vec::new();
        for one in list("songs") {
            let album = one[3].as_u64().map(|at| at as usize).filter(|at| *at < library);
            let credit = match one[2].as_str().unwrap_or_default() {
                "" => album.map_or_else(String::new, |at| albums[at].artist.clone()),
                credit => credit.to_string(),
            };
            let person = one[4].as_u64().and_then(|at| list("artists").get(at as usize)).cloned().unwrap_or_default();
            let name = Some(text(&person[1])).filter(|name| !name.is_empty()).unwrap_or_else(|| without_guests(&credit).to_string());
            let title = text(&one[1]);
            let of_album = album.map_or_else(String::new, |at| albums[at].title.clone());
            let english = album.map_or("", |_| one[3].as_u64().and_then(|at| list("albums")[at as usize][5].as_str()).unwrap_or_default());
            let names = [title.as_str(), &credit, &name, &of_album, one[6].as_str().unwrap_or_default(), person[2].as_str().unwrap_or_default(), english].map(plain).join("\n");
            items.push(Item { id: text(&one[0]), title, artist: credit, who: artist(&name), album, seconds: one[5].as_i64().filter(|long| *long > 0).unwrap_or(USUAL), names });
        }
        let songs = items.len();
        for one in list("outside") {
            let (title, credit, of_album) = (text(&one[0]), text(&one[1]), text(&one[2]));
            let who = artist(without_guests(&credit));
            let album = (!of_album.is_empty()).then(|| {
                *album_at.entry((who, letters(&of_album))).or_insert_with(|| {
                    albums.push(Album { id: String::new(), title: of_album.clone(), artist: without_guests(&credit).to_string(), year: 0, family: None });
                    albums.len() - 1
                })
            });
            let names = [title.as_str(), &credit, &of_album].map(plain).join("\n");
            items.push(Item { id: String::new(), title, artist: credit, who, album, seconds: USUAL, names });
        }
        let (gaps, rows) = (list("dt"), list("s"));
        if gaps.len() != rows.len() || !all["songs"].is_array() {
            return Err("Atlas sent something else than what was listened to.".to_string());
        }
        let (mut at, mut of) = (Vec::with_capacity(gaps.len()), Vec::with_capacity(gaps.len()));
        let mut time = 0;
        for (gap, row) in gaps.iter().zip(rows) {
            time += gap.as_i64().unwrap_or(0).max(0);
            let row = row.as_i64().unwrap_or(i64::MAX);
            let item = if row >= 0 { usize::try_from(row).ok().filter(|at| *at < songs) } else { usize::try_from(-1 - row).ok().map(|at| songs + at) };
            if let Some(item) = item.filter(|at| *at < items.len()) {
                at.push(time);
                of.push(item);
            }
        }
        let mut first = vec![usize::MAX; who.len()];
        let mut sittings = Vec::new();
        for (one, item) in of.iter().enumerate() {
            let its = &mut first[items[*item].who];
            *its = (*its).min(one);
            if one == 0 || at[one] - at[one - 1] > items[of[one - 1]].seconds + SILENCE {
                sittings.push(one);
            }
        }
        let own = list("own").iter().map(|many| many.as_u64().unwrap_or(0)).collect();
        Ok(Past { mark, at, of, items, albums, who, first, sittings, families, own })
    }

    fn years(&self, zone: &Zone) -> Option<(i64, i64)> {
        let year = |time: i64| date(zone.of(time).0).0;
        Some((year(*self.at.first()?), year(*self.at.last()?)))
    }

    fn read_typed(&self, question: &Question) -> Asked {
        let (first, last) = self.years(&question.zone).unwrap_or((0, 0));
        when::read(&question.typed, question.now, &question.zone, (first, last.max(date(question.zone.of(question.now).0).0)))
    }

    /// Goes through all of it once.
    fn found(&self, asked: &Asked, question: &Question) -> Found {
        let zone = &question.zone;
        // Of each song once whether it has the words.
        let named: Vec<bool> = self.items.iter().map(|item| asked.words.iter().all(|word| item.names.contains(word.as_str()))).collect();
        let is_in = |time: i64| asked.from.is_none_or(|from| time >= from) && asked.to.is_none_or(|to| time < to);
        let year_of = |time: i64| date(zone.of(time).0).0;
        let mut hits = Vec::new();
        // The days all of them are on, for the year that is drawn: which one that is may only be known at the end.
        let mut on: Vec<i64> = Vec::new();
        for (one, (time, item)) in self.at.iter().zip(&self.of).enumerate() {
            if !named[*item] {
                continue;
            }
            let (its_day, minute) = zone.of(*time);
            if !asked.is_then(its_day, minute) {
                continue;
            }
            on.push(its_day);
            if is_in(*time) {
                hits.push(one);
            }
        }
        let today = question.now;
        let year = question.year.unwrap_or_else(|| match (asked.from, asked.to, hits.last()) {
            // The year a stretch ends in, or this one.
            (_, Some(to), _) => year_of((to - 1).min(today)),
            (Some(_), None, _) => year_of(today),
            (None, None, Some(last)) if !asked.words.is_empty() || !asked.every.is_empty() || !asked.times.is_empty() => year_of(self.at[*last]),
            _ => year_of(today),
        });
        let first = day(year, 0, 1);
        let mut days = vec![0; (day(year + 1, 0, 1) - first) as usize];
        for one in on {
            if let Some(many) = usize::try_from(one - first).ok().and_then(|at| days.get_mut(at)) {
                *many += 1;
            }
        }
        Found { hits, days, year }
    }

    fn page(&self, question: &Question, pages: &HashMap<String, String>) -> Json {
        let zone = &question.zone;
        let asked = self.read_typed(question);
        let Found { hits, days, year } = self.found(&asked, question);
        let (mut songs, mut albums, mut artists) = (vec![Heard::default(); self.items.len()], vec![Heard::default(); self.albums.len()], vec![Heard::default(); self.who.len()]);
        let (mut hours, mut week, mut families) = ([0u32; 24], [0u32; 7], vec![0u64; self.families.len()]);
        let (mut seconds, mut on, mut last_day) = (0, 0u32, i64::MIN);
        // Which album of the library's each artist was heard on the most, for its cover.
        let mut covers: HashMap<usize, HashMap<usize, u32>> = HashMap::new();
        for one in &hits {
            let item = &self.items[self.of[*one]];
            let (its_day, minute) = zone.of(self.at[*one]);
            for heard in [Some(&mut songs[self.of[*one]]), item.album.map(|at| &mut albums[at]), Some(&mut artists[item.who])].into_iter().flatten() {
                heard.times += 1;
                heard.last = *one;
            }
            if let Some(at) = item.album.filter(|at| !self.albums[*at].id.is_empty()) {
                *covers.entry(item.who).or_default().entry(at).or_default() += 1;
                if let Some(family) = self.albums[at].family {
                    families[family] += 1;
                }
            }
            hours[(minute / 60) as usize] += 1;
            week[weekday(its_day) as usize] += 1;
            seconds += item.seconds;
            on += u32::from(its_day != last_day);
            last_day = its_day;
        }
        let cover = |who: usize| covers.get(&who).and_then(|all| all.iter().max_by_key(|(at, times)| (**times, Reverse(**at)))).map(|(at, _)| self.albums[*at].id.as_str());
        let page_of = |who: usize| pages.get(&letters(&self.who[who])).map(String::as_str);
        // Most first; of two heard as often, the one heard last.
        let most = |all: &[Heard], many: usize| -> Vec<(usize, u32)> {
            let mut some: Vec<_> = all.iter().enumerate().filter(|(_, heard)| heard.times > 0).collect();
            some.sort_unstable_by_key(|(_, heard)| Reverse((heard.times, heard.last)));
            some.into_iter().take(many).map(|(at, heard)| (at, heard.times)).collect()
        };
        let an_artist = |who: usize, times: u32| json!({"name": self.who[who], "id": page_of(who), "cover": cover(who), "times": times});
        let top = json!({
            "artists": most(&artists, TOP).into_iter().map(|(who, times)| an_artist(who, times)).collect::<Vec<_>>(),
            "albums": most(&albums, TOP).into_iter().map(|(at, times)| {
                let album = &self.albums[at];
                json!({"title": album.title, "artist": album.artist, "year": (album.year > 0).then_some(album.year), "id": known(&album.id), "times": times})
            }).collect::<Vec<_>>(),
            "songs": most(&songs, TOP).into_iter().map(|(at, times)| {
                let mut song = self.a_row(at);
                song["times"] = json!(times);
                song
            }).collect::<Vec<_>>(),
        });
        // Heard for the first time then. All of it is new when there is no beginning to it.
        let new: Vec<_> = if asked.from.is_some() {
            let mut fresh: Vec<(usize, Heard)> = artists.iter().copied().enumerate().filter(|(who, heard)| heard.times > 0 && Some(self.at[self.first[*who]]) >= asked.from).collect();
            fresh.sort_unstable_by_key(|(_, heard)| Reverse((heard.times, heard.last)));
            fresh
        } else {
            Vec::new()
        };
        let before = asked.from.zip(asked.to.or(Some(question.now))).filter(|_| asked.words.is_empty() && asked.every.is_empty() && asked.times.is_empty()).and_then(|(from, to)| {
            // As much of it as has gone by.
            let long = to.min(question.now) - from;
            let had = self.at.first().is_some_and(|first| *first <= from - long);
            (long > 0 && had).then(|| self.at.partition_point(|time| *time < from) - self.at.partition_point(|time| *time < from - long))
        });
        let heard = |all: &[Heard]| all.iter().filter(|heard| heard.times > 0).count();
        let own: u64 = self.own.iter().sum();
        json!({
            "mark": self.mark,
            "all": self.at.len(),
            "read": asked.read.iter().map(|one| json!({"label": one.label, "lead": one.lead, "from": one.from, "to": one.to, "kind": match one.kind {
                What::Date => "date",
                What::Weekday => "weekday",
                What::Time => "time",
            }})).collect::<Vec<_>>(),
            "is_all": asked.read.is_empty() && asked.words.is_empty(),
            "since": self.at.first().map(|time| { let (year, month, _) = date(zone.of(*time).0); format!("{} {year}", MONTHS[month as usize]) }),
            "listens": hits.len(), "seconds": seconds, "days": on, "artists": heard(&artists), "songs": heard(&songs), "before": before,
            "top": top,
            "new": {"count": new.len(), "some": new.iter().take(NEW).map(|(who, heard)| {
                let mut one = an_artist(*who, heard.times);
                one["first"] = json!(short(zone.of(self.at[self.first[*who]]).0));
                one
            }).collect::<Vec<_>>()},
            "hours": hours, "week": week,
            "families": self.families.iter().zip(&families).enumerate().map(|(at, ((name, colour), listens))| json!({"name": name, "colour": colour, "listens": listens, "own": self.own.get(at).copied().unwrap_or(0) as f64 / own.max(1) as f64})).collect::<Vec<_>>(),
            "calendar": self.calendar(&asked, question, year, &days),
            "sittings": self.sittings(&hits, question, 0),
        })
    }

    /// A song in a list: `{id, title, artist, artist_name, album, album_id, cover}`. `id` is null when it isn't in the
    /// library.
    fn a_row(&self, at: usize) -> Json {
        let item = &self.items[at];
        let album = item.album.map(|at| &self.albums[at]);
        let album_id = album.and_then(|album| known(&album.id));
        json!({"id": known(&item.id), "title": item.title, "artist": item.artist, "album": album.map_or("", |album| &album.title), "album_id": album_id})
    }

    /// A year's days: how many on each, where the shades of them change, and which of them are in the stretch asked for.
    fn calendar(&self, asked: &Asked, question: &Question, year: i64, days: &[u32]) -> Json {
        let zone = &question.zone;
        let first = day(year, 0, 1);
        let mut some: Vec<u32> = days.iter().copied().filter(|many| *many > 0).collect();
        some.sort_unstable();
        let share = |part: usize| some.get(some.len() * part / 100).copied().unwrap_or(0);
        let (from, to) = (asked.from.map_or(i64::MIN, |from| zone.of(from).0), asked.to.map_or(i64::MAX, |to| zone.of(to - 1).0));
        let inside = |one: i64| one.saturating_sub(first).clamp(0, days.len() as i64);
        let years = self.years(zone).unwrap_or((year, year));
        json!({
            "year": year, "years": [years.0, years.1.max(date(zone.of(question.now).0).0)], "first": weekday(first), "days": days,
            "shades": [share(25), share(50), share(80)],
            "from": inside(from), "to": inside(to.saturating_add(1)),
            "today": usize::try_from(zone.of(question.now).0 - first).ok().filter(|at| *at < days.len()),
            "listens": days.iter().sum::<u32>(), "on": some.len(),
        })
    }

    /// `{count, some: [{at, day, date, name, time, listens, found, seconds, songs}]}`, from the `from`th on. `date` is its
    /// day as it is typed, and `name` what a queue calls it. `songs` are all of a sitting's, in the order they were heard,
    /// with `hit` on those that were asked for.
    fn sittings(&self, hits: &[usize], question: &Question, from: usize) -> Json {
        let zone = &question.zone;
        let today = zone.of(question.now).0;
        // The hits of each sitting, newest first.
        let mut some: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
        let (mut end, mut count) = (hits.len(), 0);
        while end > 0 {
            let nth = self.sittings.partition_point(|first| *first <= hits[end - 1]) - 1;
            let start = hits[..end].partition_point(|one| *one < self.sittings[nth]);
            if count >= from && some.len() < SITTINGS {
                some.push((nth, start..end));
            }
            count += 1;
            end = start;
        }
        let some: Vec<Json> = some.into_iter().map(|(nth, found)| {
            let all = self.sittings[nth]..self.sittings.get(nth + 1).copied().unwrap_or(self.at.len());
            let mut mine = hits[found.clone()].iter().peekable();
            let last = &self.items[self.of[all.end - 1]];
            let (began, ended) = (self.at[all.start], self.at[all.end - 1] + last.seconds);
            let songs: Vec<Json> = all.clone().map(|one| {
                let mut song = self.a_row(self.of[one]);
                song["time"] = json!(clock(zone.of(self.at[one]).1));
                song["hit"] = json!(mine.next_if(|hit| **hit == one).is_some());
                song
            }).collect();
            json!({
                "at": began, "day": day_told(zone.of(began).0, today), "date": date_typed(zone.of(began).0),
                "name": format!("{}, {}, {}", short(zone.of(began).0), date(zone.of(began).0).0, clock(zone.of(began).1)),
                "time": format!("{} – {}", clock(zone.of(began).1), clock(zone.of(ended).1)),
                "listens": all.len(), "found": found.len(), "seconds": all.map(|one| self.items[self.of[one]].seconds).sum::<i64>(), "songs": songs,
            })
        }).collect();
        json!({"count": count, "some": some})
    }

    /// These songs whole, from the albums they are on.
    fn whole(&self, wanted: Vec<(usize, usize)>, album: &(dyn Fn(&str) -> Result<Json, String> + Sync)) -> Result<Json, String> {
        let mut ids: Vec<&str> = wanted.iter().filter(|(_, item)| !self.items[*item].id.is_empty()).filter_map(|(_, item)| Some(self.albums[self.items[*item].album?].id.as_str())).filter(|id| !id.is_empty()).collect();
        ids.sort_unstable();
        ids.dedup();
        let mut songs: HashMap<String, Json> = HashMap::new();
        let mut why = None;
        for some in ids.chunks(AT_ONCE) {
            let came: Vec<Result<Json, String>> = std::thread::scope(|scope| {
                let asked: Vec<_> = some.iter().map(|id| scope.spawn(move || album(id))).collect();
                asked.into_iter().map(|one| one.join().unwrap_or_else(|_| Err("Asking for an album broke off.".to_string()))).collect()
            });
            for one in came {
                match one {
                    Ok(album) => {
                        for song in album["tracks"].as_array().into_iter().flatten() {
                            let mut song = song.clone();
                            for (what, instead) in [("cover", &album["cover"]), ("album", &album["name"])] {
                                if song[what].as_str().unwrap_or_default().is_empty() {
                                    song[what] = instead.clone();
                                }
                            }
                            songs.insert(song["id"].as_str().unwrap_or_default().to_string(), song);
                        }
                    }
                    // An album that went since is no reason to play nothing.
                    Err(because) => why = Some(because),
                }
            }
        }
        let all: Vec<Json> = wanted.into_iter().filter_map(|(nth, item)| {
            let mut song = songs.get(&self.items[item].id)?.clone();
            song["nth"] = json!(nth);
            Some(song)
        }).collect();
        match why {
            Some(why) if all.is_empty() => Err(why),
            _ => Ok(json!(all)),
        }
    }
}

fn known(id: &str) -> Option<&str> {
    Some(id).filter(|id| !id.is_empty())
}

/// "Today", "Yesterday", "Tuesday, Dec 22", and with its year when that is another one.
fn day_told(one: i64, today: i64) -> String {
    let (year, now) = (date(one).0, date(today).0);
    match today - one {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        _ if year == now => format!("{}, {}", DAYS[weekday(one) as usize], short(one)),
        _ => format!("{}, {}, {year}", DAYS[weekday(one) as usize], short(one)),
    }
}

/// A day the way it is typed: "dec 9 2024".
fn date_typed(one: i64) -> String {
    format!("{} {}", short(one).to_lowercase(), date(one).0)
}
