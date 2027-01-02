//! What came in and what is new, for the notes at the bottom left and the list behind the bell: albums that were imported, new releases
//! of the library's artists, what waits in the Inbox, what Doctor suggests, and the updates of ATLAS (Joey, Dec 31, 2026). And what was
//! done to an album because somebody asked for it (`album`).
//!
//! The list is this device's own, in a file, for 30 days. What a source tells the first time it is heard is old: it is in the list,
//! but nothing of it is new, and there is no note for it.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::album::{self, Moved};
use crate::atlas::Who;
use crate::browse::Json;
use crate::credits::Credits;
use crate::fixes::Fixes;
use crate::inbox::{self, Inbox, in_a_line, plural, songs, text, whole};
use crate::subsonic::Server;
use crate::wishes::{self, Now};

const PATIENCE: Duration = Duration::from_secs(20);
const DAY: i64 = 86_400;
/// For how long something is in the list, and how old a release may be to come into it, in days.
const KEPT: i64 = 30;
/// How long an import waits for the ones behind it and for Navidrome to have the album, so that what comes in together is one note.
const HELD: i64 = 600;
/// More things of a kind than `MANY`, each within `CLOSE` seconds of the one before, are one row.
const MANY: usize = 3;
const CLOSE: i64 = 600;
/// How often the releases and Doctor's suggestions are asked for: they change once a day.
const SELDOM: Duration = Duration::from_secs(15 * 60);
/// Of how many albums the format is looked up after one look.
const LOOKED_UP: usize = 6;

/// What a page says when it asks: the update that waits and the one that runs (`{number, words}`), and the ids on the notes that stand
/// open.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    pub ready: Option<Update>,
    pub running: Option<Update>,
    pub open: Vec<String>,
    /// Only what is kept, at once: nobody is asked.
    pub kept: bool,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct Update {
    pub number: u64,
    pub words: String,
}

/// What the sources told. None for one that was not asked, or did not answer.
#[derive(Debug, Default)]
pub struct Heard {
    /// Doctor's Inbox, with the bundles as Atlas told them.
    pub inbox: Option<(Value, Json)>,
    /// Doctor's imports, with Navidrome's newest albums.
    pub past: Option<(Value, Json)>,
    /// What `wishes::ask` came back with.
    pub wishes: Option<Json>,
    pub fixes: Option<u64>,
    /// What was done to albums (`album::Albums::jobs`).
    pub jobs: Option<Json>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Item {
    id: String,
    /// "arrived", "release", "updated" or "album".
    kind: String,
    title: String,
    artist: String,
    facts: String,
    album: Option<String>,
    /// The album's cover, when that is known better than by its number.
    cover: Option<String>,
    sleeve: Option<String>,
    /// What was done to an album, in the parts of a note: the sign, what stands before its name, the name, and what stands after it.
    says: Option<[String; 4]>,
    /// The job that Undo takes back.
    undo: Option<String>,
    /// The place of a release on the wishlist, when it was heard of.
    wanted: Option<String>,
    /// The day a release came out, as days since January 1, 1970.
    day: i64,
    time: i64,
    seen: bool,
    /// There was a note for it, or it needs none.
    said: bool,
}

/// How many wait, and since when that many: a row that is there for as long as there are any.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Count {
    count: u64,
    time: i64,
    seen: bool,
    said: bool,
    cleared: bool,
}

/// What is left to do after a look: whether an import is held back, and which new albums have no format yet, as `(id, album)`.
#[derive(Debug, Default, PartialEq)]
pub struct Left {
    pub held: bool,
    pub bare: Vec<(String, String)>,
}

impl Count {
    fn is(&mut self, count: u64, more: bool, old: bool, now: Now) {
        if count == 0 {
            *self = Count::default();
        } else if more || self.count == 0 {
            *self = Count { count, time: now.time, seen: old || !more, said: old || !more, cleared: false };
        } else {
            self.count = count;
        }
    }

    fn is_there(&self) -> bool {
        self.count > 0 && !self.cleared
    }
}

/// The list, as it is in its file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    /// Everything that was heard of, cleared or not, by its id. "in/", "out/" and "wait/" alone say that the source was heard before.
    known: BTreeSet<String>,
    items: Vec<Item>,
    waiting: Count,
    fixes: Count,
    running: u64,
    update_seen: u64,
}

impl List {
    /// The list out of its file. One that is not there or is damaged begins anew.
    #[must_use]
    pub fn read(file: &Path) -> List {
        fs::read(file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
    }

    /// Takes in what the sources told.
    pub fn hear(&mut self, heard: &Heard, now: Now) -> Left {
        let mut left = Left::default();
        let busy = heard.inbox.as_ref().is_some_and(|(inbox, _)| inbox::is_importing(inbox));
        if let Some((past, albums)) = &heard.past {
            self.came_in(past, albums, busy, now, &mut left);
        }
        if let Some(all) = &heard.wishes {
            self.came_out(all, now);
        }
        if let Some((inbox, bundles)) = &heard.inbox {
            let old = self.known.insert("wait/".to_string());
            let mut more = false;
            for key in inbox::keys_that_wait(inbox) {
                more |= self.known.insert(format!("wait/{key}"));
            }
            self.waiting.is(inbox::that_wait(inbox, bundles), more, old, now);
        }
        if let Some(count) = heard.fixes {
            let old = self.known.insert("fixes/".to_string());
            self.fixes.is(count, count > self.fixes.count, old, now);
        }
        if let Some(jobs) = &heard.jobs {
            self.was_done(jobs, now);
        }
        self.items.retain(|one| now.time - one.time < KEPT * DAY);
        left
    }

    fn came_in(&mut self, past: &Value, albums: &Json, busy: bool, now: Now, left: &mut Left) {
        let old = self.known.insert("in/".to_string());
        // What came in together is told together: one that is not in Navidrome yet holds the others back.
        let place = |one: &Value| inbox::in_navidrome(albums, &one["albums"][0], false);
        let is_held = |one: &Value| !old && now.time - whole(&one["at"]).min(now.time) < HELD;
        let imports = || past["imports"].as_array().into_iter().flatten();
        let waits = imports().any(|one| is_held(one) && one["undone"].is_null() && !self.known.contains(&format!("in/{}", text(&one["id"]))) && (busy || place(one).is_none()));
        for one in imports() {
            let id = format!("in/{}", text(&one["id"]));
            if !one["undone"].is_null() {
                self.items.retain(|item| item.id != id);
                self.known.insert(id);
                continue;
            }
            if self.known.contains(&id) {
                continue;
            }
            if waits && is_held(one) {
                left.held = true;
                continue;
            }
            let (time, album) = (whole(&one["at"]).min(now.time), place(one));
            self.known.insert(id.clone());
            let told = inbox::an_import(one, album.clone(), false, String::new(), now);
            let (words, count) = (text(&told["words"]), one["albums"].as_array().into_iter().flatten().map(|album| inbox::number(&album["tracks"])).sum());
            // What joined an album that was here already says itself how many songs that were.
            let joined = one["merged"].as_array().is_some_and(|merged| !merged.is_empty());
            let artist = text(&told["artist"]).to_string();
            let facts = in_a_line([Some(artist.clone()), (count > 0 && !joined).then(|| songs(count)), Some(words.to_string())]);
            if let Some(album) = album.clone().filter(|_| !old && words.is_empty()) {
                left.bare.push((id.clone(), album));
            }
            self.items.push(Item { id, kind: "arrived".into(), title: text(&told["title"]).into(), artist, facts, album, time, seen: old, said: old || now.time - time > DAY, ..Item::default() });
        }
    }

    fn came_out(&mut self, all: &Json, now: Now) {
        // Without the library's artists everybody's would count, also those of whoever is a guest on a song.
        if all["mine"].as_object().is_none_or(serde_json::Map::is_empty) {
            return;
        }
        let old = self.known.insert("out/".to_string());
        for (day, one) in wishes::out_lately(all, now) {
            let Some(sleeve) = one["id"].as_str() else { continue };
            let id = format!("out/{sleeve}");
            if !self.known.insert(id.clone()) || now.today() - day > KEPT {
                continue;
            }
            // It is not known at what time of its day it came out: noon.
            let time = if old { (day * DAY - now.ahead * 60 + DAY / 2).min(now.time) } else { now.time };
            self.items.push(Item {
                id, kind: "release".into(), title: text(&one["title"]).into(), artist: text(&one["artist"]).into(), facts: text(&one["kind"]).into(), sleeve: Some(sleeve.into()), day, time, seen: old, said: old,
                wanted: one["wanted"].as_str().map(str::to_string), ..Item::default()
            });
        }
    }

    /// A change to an album is told in a note where it was pressed. Everywhere else it is only in the list, and not as news: whoever
    /// listens there pressed it somewhere else.
    fn was_done(&mut self, jobs: &Json, now: Now) {
        for job in jobs["done"].as_array().into_iter().flatten() {
            let id = format!("album/{}", text(&job["job"]));
            if job["state"] == "undone" {
                self.items.retain(|one| one.id != id);
            }
            let (album, time) = (text(&job["album_id"]), whole(&job["when"]).min(now.time));
            if !self.known.insert(id.clone()) || job["state"] == "undone" || album.is_empty() {
                continue;
            }
            let (says, more) = album::in_parts(job);
            let is_mine = job["mine"] == true;
            self.items.push(Item {
                id, kind: "album".into(), title: text(&job["title"]).into(), artist: text(&job["artist"]).into(), facts: more, album: Some(album.into()), cover: job["cover"].as_str().map(str::to_string),
                undo: (job["undo"] == true && says[0] != "video").then(|| text(&job["job"]).to_string()), says: Some(says), time, seen: !is_mine, said: !is_mine || now.time - time > DAY, ..Item::default()
            });
        }
    }

    /// An album has another number now, or another cover.
    pub fn follow(&mut self, moved: &Moved) {
        for one in &mut self.items {
            for part in [&mut one.album, &mut one.cover] {
                let mut told = json!(part);
                if moved.follow(&mut told) {
                    *part = told.as_str().map(str::to_string);
                }
            }
        }
    }

    /// Another update runs than the last time. Whoever put it in knows of it.
    fn runs(&mut self, running: &Update, now: Now) {
        if self.running != 0 && self.running != running.number {
            let id = format!("updated/{}", running.number);
            self.items.retain(|one| one.id != id);
            self.items.push(Item { id, kind: "updated".into(), facts: in_a_line([Some(running.words.clone()), Some("What's new".into())]), time: now.time, seen: true, said: true, ..Item::default() });
        }
        self.running = running.number;
    }

    /// What a page draws: `{new, waits, days, notes}`. `new` is how many rows are new, `waits` the row of an update that waits, `days`
    /// the others: `[{name, rows}]`, the newest first.
    ///
    /// A row is `{ids, kind, title, more, when, new, album, sleeve}`, where `album` is Navidrome's id and `sleeve` MusicBrainz's, for
    /// its cover. `notes` is what there was no note for yet, one of each kind: `{ids, kind, label, title, more, covers, album, sleeve,
    /// wants}`. What stands open of that kind (`asked.open`) is in it, so that it takes that note's place. `wants` is a release, for the
    /// wishlist.
    ///
    /// Of the kind "album", what was done to one, both have `cover`, the number of its cover. There is a note for each, with `says`,
    /// `{sign, before, name, after}`, which is its line in its parts, and `undo`, the job `album_set_undo` takes back, or null.
    pub fn told(&mut self, asked: &Asked, now: Now) -> Json {
        if let Some(running) = &asked.running {
            self.runs(running, now);
        }
        let waits: Vec<Json> = asked.ready.iter().map(|ready| row(&[format!("update/{}", ready.number)], "update", "An update is available", &ready.words, "", ready.number > self.update_seen)).collect();
        self.items.sort_by_key(|one| Reverse(one.time));
        let mut rows: Vec<(i64, Json)> = Vec::new();
        for kind in ["arrived", "release", "updated", "album"] {
            let mut run: Vec<&Item> = Vec::new();
            for one in self.items.iter().filter(|one| one.kind == kind) {
                if run.last().is_some_and(|last| last.time - one.time > CLOSE || now.day_of(last.time) != now.day_of(one.time)) {
                    rows.extend(as_rows(&run, now));
                    run.clear();
                }
                run.push(one);
            }
            rows.extend(as_rows(&run, now));
        }
        for (count, kind) in [(&self.waiting, "waiting"), (&self.fixes, "fixes")] {
            if count.is_there() {
                rows.push((count.time, row(&[kind.to_string()], kind, &how_many(kind, count.count), place(kind), &when(count.time, now), !count.seen)));
            }
        }
        rows.sort_by_key(|(time, _)| Reverse(*time));
        let new = waits.iter().chain(rows.iter().map(|(_, row)| row)).filter(|row| row["new"] == true).count();
        let mut days: Vec<(&str, Vec<Json>)> = Vec::new();
        for (time, row) in rows {
            let name = match now.today() - now.day_of(time) {
                ..=0 => "Today",
                1 => "Yesterday",
                2..=6 => "The last 7 days",
                _ => "Earlier",
            };
            match days.last_mut() {
                Some((last, rows)) if *last == name => rows.push(row),
                _ => days.push((name, vec![row])),
            }
        }
        let days: Vec<Json> = days.into_iter().map(|(name, rows)| json!({"name": name, "rows": rows})).collect();
        json!({"new": new, "waits": waits, "days": days, "notes": self.notes(&asked.open, now)})
    }

    fn notes(&mut self, open: &[String], now: Now) -> Vec<Json> {
        let mut notes = Vec::new();
        for kind in ["arrived", "release"] {
            if self.items.iter().any(|one| one.kind == kind && !one.said) {
                let all: Vec<&Item> = self.items.iter().filter(|one| one.kind == kind && (!one.said || open.contains(&one.id))).collect();
                notes.push(a_note(kind, &all, now));
            }
        }
        for one in self.items.iter().filter(|one| one.kind == "album" && !one.said) {
            let Some([sign, before, name, after]) = &one.says else { continue };
            notes.push(json!({
                "ids": [one.id], "kind": "album", "label": "Album", "title": line_of(one), "more": one.facts, "covers": [], "album": one.album, "cover": one.cover, "sleeve": null, "wants": null,
                "undo": one.undo, "says": {"sign": sign, "before": before, "name": name, "after": after},
            }));
        }
        for one in &mut self.items {
            one.said = true;
        }
        for (count, kind) in [(&mut self.waiting, "waiting"), (&mut self.fixes, "fixes")] {
            if count.is_there() && !std::mem::replace(&mut count.said, true) {
                notes.push(json!({"ids": [kind], "kind": kind, "label": place(kind), "title": how_many(kind, count.count), "more": "", "covers": [], "album": null, "sleeve": null, "wants": null}));
            }
        }
        notes
    }

    /// These were seen, by the ids of their rows.
    pub fn seen(&mut self, ids: &[String]) {
        for one in &mut self.items {
            one.seen |= ids.contains(&one.id);
        }
        self.waiting.seen |= ids.iter().any(|id| id == "waiting");
        self.fixes.seen |= ids.iter().any(|id| id == "fixes");
        let update = ids.iter().filter_map(|id| id.strip_prefix("update/")?.parse().ok()).max();
        self.update_seen = self.update_seen.max(update.unwrap_or(0));
    }

    /// Empties the list. An update that waits goes on waiting, and what is in the Inbox comes back into the list when there is more.
    pub fn clear(&mut self) {
        self.items.clear();
        self.waiting.cleared = true;
        self.fixes.cleared = true;
    }
}

/// Things of one kind that came close together, the newest first: a row each, or one for all when they are many.
fn as_rows(run: &[&Item], now: Now) -> Vec<(i64, Json)> {
    let one = |one: &&Item| {
        let title = match one.kind.as_str() {
            "arrived" => format!("{} came in", one.title),
            "release" => format!("New from {}", one.artist),
            "album" => line_of(one),
            _ => "ATLAS was updated".to_string(),
        };
        let mut row = row(std::slice::from_ref(&one.id), &one.kind, &title, &more_of(one, now), &when(one.time, now), !one.seen);
        pictures(&mut row, one);
        (one.time, row)
    };
    if run.len() <= MANY {
        return run.iter().map(one).collect();
    }
    let ids: Vec<String> = run.iter().map(|one| one.id.clone()).collect();
    let mut row = row(&ids, &run[0].kind, &how_many(&run[0].kind, run.len() as u64), &names(run), &when(run[0].time, now), run.iter().any(|one| !one.seen));
    pictures(&mut row, run[0]);
    vec![(run[0].time, row)]
}

fn row(ids: &[String], kind: &str, title: &str, more: &str, when: &str, new: bool) -> Json {
    json!({"ids": ids, "kind": kind, "title": title, "more": more, "when": when, "new": new, "album": null, "sleeve": null})
}

/// Whose picture stands before a row.
fn pictures(row: &mut Json, one: &Item) {
    (row["album"], row["sleeve"]) = (one.album.clone().into(), one.sleeve.clone().into());
    if one.cover.is_some() {
        row["cover"] = one.cover.clone().into();
    }
}

/// "Weezer has a new cover".
fn line_of(one: &Item) -> String {
    let parts = one.says.iter().flat_map(|says| says.iter().skip(1)).map(String::as_str);
    parts.filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

fn a_note(kind: &str, all: &[&Item], now: Now) -> Json {
    let covers: Vec<&String> = all.iter().filter_map(|one| if kind == "arrived" { one.album.as_ref() } else { one.sleeve.as_ref() }).take(MANY).collect();
    let mut note = json!({
        "ids": all.iter().map(|one| &one.id).collect::<Vec<_>>(), "kind": kind, "label": place(kind), "title": how_many(kind, all.len() as u64), "more": names(all), "covers": covers, "album": null, "sleeve": null, "wants": null,
    });
    if let [one] = all {
        note["title"] = if kind == "arrived" { one.title.clone() } else { format!("New from {}", one.artist) }.into();
        note["more"] = more_of(one, now).into();
        (note["album"], note["sleeve"]) = (one.album.clone().into(), one.sleeve.clone().into());
        if kind == "release" {
            note["wants"] = json!({"id": one.sleeve, "title": one.title, "artist": one.artist, "wanted": one.wanted});
        }
    }
    note
}

/// "The Slow Rush · album · out today". The day is told for the day it is.
fn more_of(one: &Item, now: Now) -> String {
    if one.kind == "album" {
        return in_a_line([Some(one.artist.clone()), Some(one.facts.clone())]);
    }
    if one.kind != "release" {
        return one.facts.clone();
    }
    let is_word = one.facts.chars().nth(1).is_some_and(char::is_lowercase);
    let kind = if is_word { one.facts.to_lowercase() } else { one.facts.clone() };
    in_a_line([Some(one.title.clone()), Some(kind), Some(format!("out {}", wishes::on_the_day(one.day, now.today())))])
}

fn names(all: &[&Item]) -> String {
    let mut names: Vec<&str> = all.iter().map(|one| if one.kind == "release" { &*one.artist } else { &*one.title }).collect();
    names.dedup();
    names.truncate(6);
    names.join(", ")
}

fn how_many(kind: &str, count: u64) -> String {
    match kind {
        "arrived" => format!("{} came in", plural(count, "album", "albums")),
        "album" => plural(count, "change to an album", "changes to albums"),
        "release" => plural(count, "new release", "new releases"),
        "waiting" => plural(count, "album waits to be imported", "albums wait to be imported"),
        _ => plural(count, "fix is suggested", "fixes are suggested"),
    }
}

/// Where in the Inbox a kind stands.
fn place(kind: &str) -> &'static str {
    match kind {
        "arrived" => "Inbox · Just came in",
        "release" => "Inbox · Releases",
        "waiting" => "Inbox · Waiting",
        _ => "Inbox · Fixes",
    }
}

/// How long ago something was, as short as it can be said: "now", "2 min", "9 h", "Wed", "Dec 3".
fn when(time: i64, now: Now) -> String {
    let minutes = (now.time - time).max(0) / 60;
    match now.today() - now.day_of(time) {
        ..=0 if minutes < 1 => "now".to_string(),
        ..=0 if minutes < 60 => format!("{minutes} min"),
        ..=0 => format!("{} h", minutes / 60),
        1..=6 => crate::when::DAYS[crate::days::weekday(now.day_of(time)) as usize][..3].to_string(),
        _ => {
            let (_, month, day) = crate::days::date(now.day_of(time));
            format!("{} {day}", &crate::when::MONTHS[month as usize][..3])
        }
    }
}

/// The list of this device, and what it was heard of last.
#[derive(Default)]
pub struct Notices {
    file: Mutex<Option<PathBuf>>,
    list: Mutex<List>,
    turn: Mutex<Turns>,
}

/// When what seldom changes was asked for, and how Doctor's Inbox stood when its imports were.
#[derive(Default)]
struct Turns {
    seldom: Option<Instant>,
    past: Option<Instant>,
    mark: String,
    /// An import waits for the ones behind it.
    held: bool,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Notices {
    /// Reads the list that is kept in this file, and keeps it there.
    pub fn open(&self, file: PathBuf) {
        *held(&self.list) = List::read(&file);
        *held(&self.file) = Some(file);
    }

    /// Asks the sources that are due, and tells what `List::told` does, with `waiting`: how many albums wait in the Inbox, or null when
    /// Doctor did not say. What does not answer is left out: the list is there without a connection too.
    /// `jobs` is what was done to albums, when Doctor said.
    pub fn ask(&self, server: &Server, inbox: &Inbox, credits: &Credits, fixes: &Fixes, jobs: Option<Json>, asked: &Asked, now: Now) -> Json {
        if asked.kept {
            let mut told = self.change(|list| list.told(asked, now));
            told["waiting"] = Json::Null;
            return told;
        }
        // Two pages that ask at once ask one after the other.
        let mut turn = held(&self.turn);
        let heard = Heard { jobs, ..turn.hear(server, inbox, credits, fixes) };
        let left = self.change(|list| list.hear(&heard, now));
        // Without an answer about the imports, one that was held still is.
        if heard.past.is_some() {
            turn.held = left.held;
        }
        self.look_up(server, left.bare);
        let mut told = self.change(|list| list.told(asked, now));
        told["waiting"] = heard.inbox.map(|(inbox, bundles)| inbox::that_wait(&inbox, &bundles)).into();
        told
    }

    /// An album has another number now, or another cover.
    pub fn follow(&self, moved: &Moved) {
        self.change(|list| list.follow(moved));
    }

    /// `{act: "seen", ids}` or `{act: "clear"}`.
    pub fn tell(&self, act: &str, ids: &[String]) -> Result<Json, String> {
        match act {
            "seen" => self.change(|list| list.seen(ids)),
            "clear" => self.change(List::clear),
            _ => return Err("The notifications do not know how to do that.".to_string()),
        }
        Ok(Json::Null)
    }

    /// The format of the albums that just came in: "FLAC 24/44.1".
    fn look_up(&self, server: &Server, bare: Vec<(String, String)>) {
        for (id, album) in bare.into_iter().take(LOOKED_UP) {
            let Some(format) = server.album(&album).ok().and_then(|(_, songs)| songs.first().map(crate::subsonic::Song::readout)).filter(|format| !format.is_empty()) else { continue };
            self.change(|list| {
                if let Some(one) = list.items.iter_mut().find(|one| one.id == id) {
                    one.facts = in_a_line([Some(one.facts.clone()), Some(format)]);
                }
            });
        }
    }

    fn change<T>(&self, what: impl FnOnce(&mut List) -> T) -> T {
        let mut list = held(&self.list);
        let was = list.clone();
        let done = what(&mut list);
        if *list != was
            && let Some(file) = &*held(&self.file)
            && let Err(why) = file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| crate::shelf::put(file, &serde_json::to_vec(&*list).unwrap_or_default()))
        {
            eprintln!("The notifications could not be kept for next time: {why}");
        }
        done
    }
}

impl Turns {
    fn hear(&mut self, server: &Server, inbox: &Inbox, credits: &Credits, fixes: &Fixes) -> Heard {
        let is_due = |last: Option<Instant>| last.is_none_or(|last| last.elapsed() > SELDOM);
        let mut heard = Heard { inbox: inbox.short(server).ok(), ..Heard::default() };
        // The imports are asked for when Doctor did something, and for as long as one is held back.
        let mark = heard.inbox.as_ref().map(|(inbox, _)| inbox::mark_of(inbox));
        if let Some(mark) = mark
            && (self.held || mark != self.mark || is_due(self.past))
            && let Ok((200, past)) = Who::Doctor.asked(server, "/api/inbox/history", PATIENCE)
        {
            // One that joined an older album, or took its place, is not among the newest. The others may be as old as they are.
            let mut albums = inbox::newest_albums(server);
            if let (Some(albums), Json::Array(all)) = (albums.as_array_mut(), fixes.albums(server, SELDOM)) {
                albums.extend(all);
            }
            heard.past = Some((past, albums));
            (self.mark, self.past) = (mark, Some(Instant::now()));
        }
        if is_due(self.seldom) {
            heard.wishes = wishes::ask(server, credits).ok();
            heard.fixes = fixes.count(server).ok().and_then(|told| told["count"].as_u64());
            if heard.wishes.is_some() || heard.fixes.is_some() {
                self.seldom = Some(Instant::now());
            }
        }
        heard
    }
}
