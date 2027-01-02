//! An album's own settings: another cover, another name, or the album imported again as another release (Joey, Jan 1, 2027: "All
//! under a settings menu next to the album options"). Library Doctor does all of it on the NAS, one job at a time, and every change
//! can be taken back for 14 days. Here is what it tells, in words, and what a press has it do. Asking never changes anything.
//!
//! A job may give the album another number in Navidrome, and another cover. So every device asks now and then what was done,
//! whoever pressed it (`Albums::hear`), and what it keeps under the old ones follows (`Moved`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::atlas::{self, Who};
use crate::browse::{self, Json};
use crate::days::date;
use crate::inbox::{have_doctor, in_a_line, number, plural, size, songs, text, whole};
use crate::looks::refused;
use crate::media::Answer;
use crate::shelf::{self, held};
use crate::subsonic::{Server, written_out};
use crate::when::{clock, short};
use crate::wishes::Now;

const PATIENCE: Duration = Duration::from_secs(30);
/// Somebody types, or a page waits for something else meanwhile.
const QUICK: Duration = Duration::from_secs(8);
/// No picture of Doctor's weighs more: they are 600 px.
const MOST: u64 = 4 * 1024 * 1024;
/// Where the pictures of covers are that an album has or could have: on Doctor's side, and for a page.
const THEIRS: &str = "api/album/";
const OURS: &str = "/album-cover/";

/// What is kept between two askings.
#[derive(Default)]
pub struct Albums {
    token: Mutex<Option<String>>,
    file: OnceLock<PathBuf>,
    book: Mutex<Book>,
}

/// What is known of the jobs, as it is in its file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Book {
    /// The number an album has now, by each one it had before.
    moved: BTreeMap<String, String>,
    /// The jobs that were taken in here (`Albums::took`), and the ones that were pressed here.
    took: BTreeSet<String>,
    mine: BTreeSet<String>,
}

/// A job that is done, and not taken in here yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub job: String,
    /// The number the album had, and the one it has now.
    pub before: String,
    pub id: String,
    /// It has another cover now.
    pub cover: bool,
    /// When it was done, in seconds since 1970, and when the thing was done that it took back.
    pub when: i64,
    pub back: Option<i64>,
}

impl Albums {
    /// Reads what is kept in this file, and keeps it there.
    pub fn open(&self, file: PathBuf) {
        *held(&self.book) = fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        let _ = self.file.set(file);
    }

    fn change<T>(&self, what: impl FnOnce(&mut Book) -> T) -> T {
        let mut book = held(&self.book);
        let was = book.clone();
        let done = what(&mut book);
        if *book != was
            && let Some(file) = self.file.get()
            && let Err(why) = serde_json::to_vec(&*book).map_err(Into::into).and_then(|text| shelf::put(file, &text))
        {
            eprintln!("The albums' other numbers could not be kept for next time: {why}");
        }
        done
    }

    // ---- What a page asks

    /// What the album has now: `{id, title, disambig, artist, year, songs, size, format, facts, folder, cover, release, imported,
    /// how, found, undo, job}`.
    ///
    /// - `cover`: `{shown, where, facts, moving, still}`. `shown` is "moving", "still" or null, and each of the two is `{facts,
    ///   picture, side, bytes, …}` or null. `picture` is the path of a picture, as `Home::media` takes it
    /// - `release`: `{id, source, words}`, or null when none was picked. `found` is how it was imported, in words: `{name, from,
    ///   when, state}`
    /// - `undo`: `{cover, name, release}`, each the job that Undo takes back now, or null
    /// - `job`: its own, while that waits or works, or null
    pub fn told(&self, server: &Server, id: &str, now: Now) -> Result<Json, String> {
        let mut told = ask(server, &about(id, ""), PATIENCE)?;
        let jobs = self.jobs(server)?;
        let line = |all: &[Option<String>]| in_a_line(all.iter().cloned());
        let (count, words) = (songs(number(&told["songs"])), |of: &Value| Some(text(of).to_string()));
        told["disambig"] = some(&told["disambig"]);
        told["facts"] = line(&[Some(count.clone()), words(&told["format"]), Some(size(number(&told["size"])))]).into();
        told["cover"] = a_cover(&told["cover"]);

        let (release, came) = (&told["release"], whole(&told["imported"]));
        let of = line(&[words(&release["source"]), words(&release["words"])]);
        let (from, short_of) = if release.is_null() { ("As the files said · no release picked".to_string(), "as the files said".to_string()) } else { (of.clone(), of) };
        let came = (came > 0).then(|| format!("Imported {}", with_year(now.day_of(came))));
        told["found"] = json!({"name": line(&[words(&told["artist"]), words(&told["title"])]), "from": from, "when": line(&[came.clone(), Some(count)]), "state": line(&[came, Some(short_of)])});

        let last = |kind: &str| {
            let done = jobs["done"].as_array().into_iter().flatten();
            done.filter(|job| job["undo"] == true && job["kind"] == kind && self.is_now(text(&job["album_id"]), id)).map(Clone::clone).next()
        };
        told["undo"] = json!({"cover": last("cover"), "name": last("name"), "release": last("release")});
        if !told["job"].is_null() {
            told["job"] = self.a_job(server, &told["job"]);
        }
        Ok(told)
    }

    /// Whether a number an album had is the one it has now.
    fn is_now(&self, was: &str, id: &str) -> bool {
        was == id || self.now_at(was).as_deref() == Some(id)
    }

    /// What its folder would be called: `{folder, name, moves}`, where `name` is the last part of it.
    pub fn folder(&self, server: &Server, id: &str, title: &str, disambig: &str) -> Result<Json, String> {
        let mut told = ask(server, &about(id, &format!("/folder?title={}&disambig={}", written_out(title), written_out(disambig))), QUICK)?;
        told["name"] = text(&told["folder"]).rsplit('/').next().unwrap_or_default().into();
        Ok(told)
    }

    /// The covers that were found: `{looking, looked, until, says, found, why, finds}`, and each `{key, name, artist, source, year,
    /// songs, moves, side, still, film, now, from, facts}`. With `again` Doctor looks anew first. While it looks, they come in one
    /// after the other.
    pub fn covers(&self, server: &Server, id: &str, again: bool, now: Now) -> Result<Json, String> {
        if again {
            self.does(server, json!({"op": "album_set_covers", "id": id}))?;
        }
        let mut told = ask(server, &about(id, "/covers"), PATIENCE)?;
        finds_of(&mut told, again);
        told["says"] = match told["looked"].as_f64().map(|at| at as i64) {
            Some(at) => {
                let days = (whole(&told["until"]) - at + 43_200) / 86_400;
                let day = match now.today() - now.day_of(at) {
                    ..=0 => "today".to_string(),
                    1 => "yesterday".to_string(),
                    _ => short(now.day_of(at)),
                };
                in_a_line([Some(format!("Looked {day}, {}", clock((at + now.ahead * 60).div_euclid(60)))), (days > 0).then(|| format!("kept {}", plural(days as u64, "day", "days")))])
            }
            None => String::new(),
        }
        .into();
        for find in told["finds"].as_array_mut().into_iter().flatten() {
            let (moves, side) = (find["moves"] == true, number(&find["side"]));
            let px = (side > 0).then(|| format!("{side} px"));
            find["from"] = in_a_line([Some(text(&find["source"]).to_string()), a_year(&find["year"]), some_songs(&find["songs"])]).into();
            find["facts"] = in_a_line([Some(if moves { "Moves" } else { "Still" }.to_string()), px.map(|px| if moves { format!("still one {px}") } else { px })]).into();
            for picture in ["still", "film"] {
                find[picture] = ours(&find[picture]);
            }
        }
        Ok(told)
    }

    /// The releases it could be: `{looking, looked, words, found, why, finds}`, and each `{key, percent, name, artist, title, facts,
    /// songs, source, more, fewer, no, now, says}`. `says` is what the row says at its end, and `no` why it can't be used. With `again`
    /// Doctor looks anew first, by `words` when there are some: a link to one, or "Artist - Album".
    pub fn releases(&self, server: &Server, id: &str, words: Option<&str>, again: bool) -> Result<Json, String> {
        if again {
            self.does(server, json!({"op": "album_set_releases", "id": id, "words": words.unwrap_or_default().trim()}))?;
        }
        let mut told = ask(server, &about(id, "/releases"), PATIENCE)?;
        finds_of(&mut told, again);
        for find in told["finds"].as_array_mut().into_iter().flatten() {
            find["name"] = in_a_line([Some(text(&find["artist"]).to_string()), Some(text(&find["title"]).to_string())]).into();
            let more = number(&find["more"]);
            find["says"] = match text(&find["no"]) {
                "" if more > 0 => format!("{} not here", songs(more)).into(),
                "" => Json::Null,
                _ if find["fewer"] == true => "Fewer songs than here · cannot be used".into(),
                no => in_a_line([Some(no.trim_end_matches('.').to_string()), Some("cannot be used".to_string())]).into(),
            };
        }
        Ok(told)
    }

    /// What the release with this key would change: `{found, changes, more, small, stays}`, and each change `{what, song, old, new}`.
    pub fn changes(&self, server: &Server, id: &str, key: &str) -> Result<Json, String> {
        let mut told = ask(server, &about(id, &format!("/changes?key={}", written_out(key))), PATIENCE)?;
        let (folder, more) = (told["folder"].take(), number(&told["more"]));
        let moves = !folder["old"].is_null() && folder["old"] != folder["new"];
        if let Some(changes) = told["changes"].as_array_mut().filter(|_| moves) {
            changes.push(json!({"what": "Folder", "song": null, "old": folder["old"], "new": folder["new"]}));
        }
        if let Some(stays) = told["stays"].as_array_mut().filter(|stays| !moves && !stays.iter().any(|one| text(one).contains("folder"))) {
            stays.insert(stays.iter().position(|one| text(one) == "Your cover").map_or(stays.len().min(1), |at| at + 1), "The folder's name".into());
        }
        let count = told["changes"].as_array().map_or(0, Vec::len) as u64;
        told["found"] = plural(count, "thing", "things").into();
        told["small"] = (more > 0).then(|| format!("{} {} not listed.", plural(more, "smaller change", "smaller changes"), if more == 1 { "is" } else { "are" })).into();
        if let Some(told) = told.as_object_mut() {
            told.remove("folder");
        }
        Ok(told)
    }

    // ---- What a press does

    /// Has Doctor do `name`, `cover`, `release` or `undo` with what comes with it. Comes back with the job, as in `jobs`.
    pub fn press(&self, server: &Server, act: &str, mut what: Json) -> Result<Json, String> {
        what["op"] = format!("album_set_{act}").into();
        let answer = self.does(server, what)?;
        self.change(|book| book.mine.insert(text(&answer["job"]["job"]).to_string()));
        Ok(self.a_job(server, &answer["job"]))
    }

    fn does(&self, server: &Server, mut what: Json) -> Result<Value, String> {
        have_doctor(server, &self.token, &mut what)
    }

    // ---- What was done

    /// What Doctor is at with albums: `{now, next, done}`, each `{job, kind, title, artist, cover, words, state, undo, until, undoes,
    /// album_id, before, moving, when, mine}`. `kind` is "cover", "name" or "release", `state` "waits", "works", "done", "failed" or
    /// "undone". `words` can be shown as they are. `mine` says that it was pressed on this device.
    pub fn jobs(&self, server: &Server) -> Result<Json, String> {
        let told = ask(server, "/api/album/jobs", QUICK)?;
        let all = |which: &str| told[which].as_array().map(|all| all.iter().map(|job| self.a_job(server, job)).collect::<Vec<_>>());
        let (Some(next), Some(done)) = (all("next"), all("done")) else { return Err("Library Doctor answered, but not with what it is at.".to_string()) };
        Ok(json!({"now": (!told["now"].is_null()).then(|| self.a_job(server, &told["now"])), "next": next, "done": done}))
    }

    fn a_job(&self, server: &Server, job: &Value) -> Json {
        let mut job = job.clone();
        let album = text(&job["album_id"]).to_string();
        job["cover"] = server.marks().of(&album).map_or_else(|| format!("al-{album}"), |mark| format!("al-{album}_{mark}")).into();
        job["mine"] = held(&self.book).mine.contains(text(&job["job"])).into();
        job
    }

    /// The jobs of `jobs` that were done and not taken in here yet, the oldest first. Which number each album has now is known
    /// from here on (`now_at`).
    pub fn hear(&self, jobs: &Json) -> Vec<Done> {
        self.change(|book| {
            let all = || jobs["done"].as_array().into_iter().flatten().rev();
            let here: BTreeSet<&str> = all().chain(jobs["next"].as_array().into_iter().flatten()).chain([&jobs["now"]]).map(|job| text(&job["job"])).collect();
            book.took.retain(|job| here.contains(job.as_str()));
            book.mine.retain(|job| here.contains(job.as_str()));
            // (without Navidrome's numbers there is nothing to follow)
            let new = all().filter(|job| job["state"] == "done" && !book.took.contains(text(&job["job"])) && ["before", "album_id"].iter().all(|number| !text(&job[number]).is_empty()));
            let back = |job: &Json| all().find(|one| !job["undoes"].is_null() && one["job"] == job["undoes"]).map(|one| whole(&one["when"]));
            let new: Vec<Done> = new.map(|job| Done { job: text(&job["job"]).into(), before: text(&job["before"]).into(), id: text(&job["album_id"]).into(), cover: job["kind"] == "cover", when: whole(&job["when"]), back: back(job) }).collect();
            for Done { before, id, .. } in new.iter().filter(|done| done.before != done.id) {
                // An Undo gives it a number back that led elsewhere until now.
                book.moved.remove(id);
                book.moved.values_mut().filter(|now| *now == before).for_each(|now| now.clone_from(id));
                book.moved.insert(before.clone(), id.clone());
            }
            new
        })
    }

    /// All that is kept here has followed what this job did.
    pub fn took(&self, done: &Done) {
        self.change(|book| book.took.insert(done.job.clone()));
    }

    /// The number the album has now that had this one, when that is another one.
    pub fn now_at(&self, id: &str) -> Option<String> {
        held(&self.book).moved.get(id).cloned()
    }

    /// Navidrome knows an album by this number: nothing leads away from it.
    pub fn is_there(&self, id: &str) {
        if self.now_at(id).is_some() {
            self.change(|book| book.moved.remove(id));
        }
    }
}

/// Whether the album's cover moves now, as Doctor sees its folder.
pub fn moves(server: &Server, id: &str) -> Result<bool, String> {
    Ok(ask(server, &about(id, ""), PATIENCE)?["cover"]["shown"] == "moving")
}

/// Answers a page with the picture of a cover: one that the album has, or one that was found for it.
pub fn answer(server: &Server, path: &str) -> Answer {
    let Some(asked) = theirs(path) else { return refused(404, "There is no cover at that address.") };
    match atlas::picture(server, Who::Doctor, &asked, MOST) {
        Ok(Some(body)) => Answer {
            status: 200,
            // Another picture has another address.
            headers: vec![("Content-Type", "image/jpeg".to_string()), ("Content-Length", body.len().to_string()), ("Cache-Control", "private, max-age=86400".to_string())],
            body,
        },
        Ok(None) => refused(404, "That cover isn't there any more."),
        Err(why) => refused(502, &why),
    }
}

/// The picture itself, for a page to work out its colours from.
pub fn bytes(server: &Server, path: &str) -> Result<Vec<u8>, String> {
    let answer = answer(server, path);
    if answer.status == 200 { Ok(answer.body) } else { Err(String::from_utf8_lossy(&answer.body).into_owned()) }
}

/// True for a path that is answered here.
pub fn is_cover(path: &str) -> bool {
    path.starts_with(OURS)
}

/// The path of a picture for a page, of an address of Doctor's. One that is no address of its pictures is none.
fn ours(theirs_at: &Value) -> Json {
    let path = theirs_at.as_str().and_then(|at| at.strip_prefix(THEIRS)).map(|at| format!("{OURS}{}", at.replacen("?v=", "/v=", 1)));
    path.filter(|path| theirs(path).is_some()).into()
}

/// Where Doctor has the picture with this path. Nothing but plain names ever goes into the address.
fn theirs(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.strip_prefix(OURS)?.split('/').collect();
    let (turn, names) = match parts.split_last()? {
        (last, names) if last.starts_with("v=") => (last.strip_prefix("v="), names),
        _ => (None, &parts[..]),
    };
    let is_plain = |name: &str| (1..=200).contains(&name.len()) && !name.starts_with('.') && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    let is_one = (1..=4).contains(&names.len()) && names.iter().copied().chain(turn).all(is_plain);
    is_one.then(|| format!("/{THEIRS}{}{}", names.join("/"), turn.map(|turn| format!("?v={turn}")).unwrap_or_default()))
}

fn about(id: &str, more: &str) -> String {
    format!("/api/album/{}{more}", written_out(id))
}

/// Doctor's answer. Why there is none, in its own words.
fn ask(server: &Server, path: &str, patience: Duration) -> Result<Value, String> {
    let (status, answer) = Who::Doctor.asked(server, path, patience)?;
    match text(&answer["msg"]) {
        _ if status == 200 && answer["ok"] == true => Ok(answer),
        "" if matches!(status, 200 | 404) => Err("The Library Doctor on the NAS does not know albums' settings yet.".to_string()),
        "" => Err(Who::Doctor.refused(status, &answer)),
        why => Err(why.to_string()),
    }
}

/// An empty text is none.
fn some(of: &Value) -> Json {
    of.as_str().filter(|words| !words.trim().is_empty()).into()
}

fn a_year(of: &Value) -> Option<String> {
    Some(number(of)).filter(|year| *year > 0).map(|year| year.to_string())
}

fn some_songs(of: &Value) -> Option<String> {
    Some(number(of)).filter(|count| *count > 0).map(songs)
}

/// "Dec 23, 2026".
fn with_year(day: i64) -> String {
    format!("{}, {}", short(day), date(day).0)
}

fn px(of: &Value) -> Option<String> {
    Some(number(&of["side"])).filter(|side| *side > 0).map(|side| format!("{side} px"))
}

fn a_cover(cover: &Value) -> Json {
    let (moving, still, shown) = (&cover["moving"], &cover["still"], text(&cover["shown"]));
    let film = in_a_line([Some(format!("{} s", number(&moving["seconds"]))), Some(browse::a_size(number(&moving["bytes"])))]);
    let inside = still["inside"] == true;
    let place = if inside && moving.is_null() { "In the song files" } else { "In the folder" };
    let with = |one: &Value, facts: String| {
        let mut told = one.clone();
        (told["facts"], told["picture"]) = (facts.into(), ours(&one["picture"]));
        told
    };
    let mut told = json!({"shown": some(&cover["shown"]), "where": "", "facts": "", "moving": null, "still": null});
    if !moving.is_null() {
        told["moving"] = with(moving, in_a_line([Some(if shown == "moving" { "Shown" } else { "Under it" }.to_string()), Some(film.clone())]));
    }
    if !still.is_null() {
        let stands = if inside { "In the song files" } else if shown == "still" { "Shown" } else { "Under it" };
        told["still"] = with(still, in_a_line([Some(stands.to_string()), px(still)]));
    }
    if !moving.is_null() || !still.is_null() {
        told["where"] = place.into();
        told["facts"] = if shown == "moving" { in_a_line([Some("Moves".to_string()), Some(film)]) } else { in_a_line([Some("Still".to_string()), px(still)]) }.into();
    }
    told
}

/// How many were found, in words. A look that was asked for just now may not have begun: it counts as on its way.
fn finds_of(told: &mut Value, again: bool) {
    if !told["finds"].is_array() {
        told["finds"] = json!([]);
    }
    if again && told["looked"].is_null() && told["why"].is_null() {
        told["looking"] = true.into();
    }
    let (count, looking) = (told["finds"].as_array().map_or(0, Vec::len), told["looking"] == true);
    told["found"] = match (count, looking) {
        (0, true) => "none so far".to_string(),
        (0, false) if told["looked"].is_null() => String::new(),
        (0, false) => "none".to_string(),
        (count, true) => format!("{count} so far"),
        (count, false) => format!("{count} found"),
    }
    .into();
}

/// What a job did, as a note says it: the sign, what stands before the album's name, the name, what stands after it, and what
/// else there is to say. The words are Doctor's, and the name in them is found by the album's title.
pub(crate) fn in_parts(job: &Json) -> ([String; 4], String) {
    let (words, title, kind) = (text(&job["words"]), text(&job["title"]), text(&job["kind"]));
    let plain = |one: &str| one.trim().trim_end_matches('.').to_string();
    if job["state"] == "failed" {
        let not = match kind {
            "cover" => "did not get another cover",
            "name" => "was not renamed",
            _ => "was not imported again",
        };
        return (["warning".into(), String::new(), title.into(), not.into()], words.to_string());
    }
    let sign = match kind {
        "cover" if job["moving"] == true && job["undoes"].is_null() => "video",
        "cover" => "picture",
        "name" => "rename",
        _ => "albums",
    };
    // What else Doctor says comes behind the first sentence, and a title may have a full stop in it.
    let ends = words.find(title).map_or(0, |at| at + title.len());
    let (words, more) = words[ends..].find(". ").map_or((words, ""), |at| (&words[..ends + at], &words[ends + at + 2..]));
    let (before, name, after) = match (words.split_once(" is now "), words.split_once(title)) {
        (Some((was, _)), _) if kind == "name" => ("", was, &words[was.len()..]),
        (_, Some((before, after))) if !title.is_empty() => (before, title, after),
        _ => ("", "", words),
    };
    ([sign.into(), before.trim().into(), name.trim().into(), plain(after)], more.to_string())
}

/// An album that has another number in Navidrome now, or another cover: what became of the old ones, for everything that is kept here.
pub struct Moved<'a> {
    pub server: &'a Server,
    pub before: &'a str,
    pub id: &'a str,
    /// The cover Navidrome gives the album now.
    pub cover: Option<&'a str>,
}

impl Moved<'_> {
    /// What takes the place of a number of the album or of one of its covers: "al-<album>_<mark>", "dc-<album>:1". None for
    /// anything else, and for what has not changed.
    fn now(&self, text: &str) -> Option<String> {
        if text == self.before {
            return (self.before != self.id).then(|| self.id.to_string());
        }
        let kind = ["al-", "dc-"].into_iter().find(|kind| text.starts_with(kind))?;
        let rest = text[kind.len()..].strip_prefix(self.before).filter(|rest| rest.is_empty() || rest.starts_with(['_', ':']))?;
        let disc = rest.split('_').next().unwrap_or_default();
        let now = match self.cover {
            Some(cover) if kind == "al-" => cover.to_string(),
            _ => self.server.marks().on(format!("{kind}{}{disc}", self.id)),
        };
        (now != text).then_some(now)
    }

    /// Puts the new ones in the places of the old ones, wherever they are in this. True when there was one.
    pub fn follow(&self, value: &mut Json) -> bool {
        match value {
            Json::String(text) => self.now(text).map(|now| *text = now).is_some(),
            Json::Array(all) => all.iter_mut().fold(false, |any, one| self.follow(one) | any),
            Json::Object(all) => {
                let any = all.values_mut().fold(false, |any, one| self.follow(one) | any);
                let Some(one) = (self.before != self.id).then(|| all.remove(self.before)).flatten() else { return any };
                all.insert(self.id.to_string(), one);
                true
            }
            _ => false,
        }
    }

    /// The same in what is written down somewhere. None when nothing of it is of this album.
    pub(crate) fn in_text(&self, text: &[u8]) -> Option<Vec<u8>> {
        // Looking is quicker than reading, and most of what is kept is of other albums.
        let (first, rest) = self.before.as_bytes().split_first()?;
        if !text.iter().enumerate().any(|(at, byte)| byte == first && text[at + 1..].starts_with(rest)) {
            return None;
        }
        let mut value: Json = serde_json::from_slice(text).ok()?;
        self.follow(&mut value).then(|| value.to_string().into_bytes())
    }

    /// The same in a file of ours. One that is not there has nothing to follow.
    pub fn in_file(&self, file: &Path) {
        if let Some(now) = fs::read(file).ok().and_then(|text| self.in_text(&text))
            && let Err(why) = shelf::put(file, &now)
        {
            eprintln!("An album has another number, and {} could not be told: {why}", file.display());
        }
    }
}
