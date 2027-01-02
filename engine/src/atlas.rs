//! What the app asks of Atlas, Joey's web app on the same server as Navidrome: the key each song is in, which
//! Navidrome's answers do not carry, the folders of playlists (`folders`), which Navidrome does not have, what
//! artists' pages are dressed in (`looks`), the covers that move (`moving`), what there is to read about albums and artists
//! (`stories`), who made each song (`credits`), the wishlist with the new releases (`wishes`), everything that was
//! listened to (`history`), music videos (`videos`), what is found on Soulseek and waits in the Inbox (`inbox`), and a playlist out of a few words
//! (`vibe`).
//!
//! Atlas stands at `/atlas/` on Navidrome's own address and has no sign-in, so none is sent. Library Doctor, which has
//! the Inbox and looks after the files (`fixes`), stands beside it at `/doctor/`.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::media::Desk;
use crate::smart::Key;
use crate::subsonic::{self, Server};

/// The most an answer may weigh: 32 MB. The keys of 4,300 songs are about half a million bytes.
const MOST: u64 = 32 * 1024 * 1024;

/// The key of each song Atlas knows one for, by Navidrome's id for the song, worded for the screen: "F#m 11A"
/// (its name, then its place on the DJ's wheel). Empty when Atlas has not worked any out yet.
pub fn keys(server: &Server) -> Result<BTreeMap<String, String>, String> {
    let answer = get(server, "/api/songkeys?by=nd")?;
    let songs = answer.get("songs").and_then(Value::as_object).ok_or("Atlas answered, but with no song keys.")?;
    Ok(songs.iter().filter_map(|(id, row)| Some((id.clone(), worded(row.get("use")?.as_str()?)?))).collect())
}

fn worded(name: &str) -> Option<String> {
    let key = Key::read(name)?;
    Some(format!("{} {}{}", name.trim(), key.number, if key.minor { 'A' } else { 'B' }))
}

/// What became of something Atlas was asked to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Saved {
    Kept,
    /// It was made from an older one than Atlas has by now. Nothing was kept.
    Older,
}

pub(crate) fn get(server: &Server, path: &str) -> Result<Value, String> {
    get_with_timeout(server, path, Duration::from_secs(30))
}

pub(crate) fn get_with_timeout(server: &Server, path: &str, timeout: Duration) -> Result<Value, String> {
    Who::Atlas.asked(server, path, timeout).and_then(|(status, answer)| if status == 200 { Ok(answer) } else { Err(refused(status, &answer)) })
}

pub(crate) fn post(server: &Server, path: &str, what: &Value) -> Result<Saved, String> {
    match send(server, path, what)? {
        (200, _) => Ok(Saved::Kept),
        (409, _) => Ok(Saved::Older),
        (status, answer) => Err(refused(status, &answer)),
    }
}

/// Who is asked: each has its own place on Navidrome's address, and its own way to say why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Who {
    Atlas,
    Doctor,
}

impl Who {
    fn place(self) -> &'static str {
        if self == Who::Atlas { "atlas" } else { "doctor" }
    }

    fn name(self) -> &'static str {
        if self == Who::Atlas { "Atlas" } else { "Library Doctor" }
    }

    /// Its own sentence for why not, when it gives one.
    pub(crate) fn refused(self, status: u16, answer: &Value) -> String {
        let why = answer.get(if self == Who::Atlas { "error" } else { "msg" }).and_then(Value::as_str);
        why.map_or_else(|| format!("{} answered with HTTP {status}.", self.name()), |why| format!("{} says: {why}", self.name()))
    }

    /// The status and the answer, whatever it is.
    pub(crate) fn asked(self, server: &Server, path: &str, patience: Duration) -> Result<(u16, Value), String> {
        let agent = subsonic::agent(server.address(), patience);
        read(self, agent.get(format!("{}/{}{path}", server.address(), self.place())).call())
    }

    pub(crate) fn sent(self, server: &Server, path: &str, what: &Value, patience: Duration) -> Result<(u16, Value), String> {
        let agent = subsonic::agent(server.address(), patience);
        read(self, agent.post(format!("{}/{}{path}", server.address(), self.place())).header("Content-Type", "application/json").send(what.to_string().as_bytes()))
    }
}

/// Has Atlas do something, and comes back with what it says of it.
pub(crate) fn tell(server: &Server, path: &str, what: &Value) -> Result<Value, String> {
    let (status, answer) = send(server, path, what)?;
    if matches!(status, 200 | 202) { Ok(answer) } else { Err(refused(status, &answer)) }
}

/// A large answer, packed on its way, unless it is still the one with this mark. The mark it carries comes with it. It is
/// handed on as it came, for whoever keeps it.
pub(crate) fn packed(server: &Server, path: &str, have: Option<&str>, timeout: Duration) -> Result<Option<(Vec<u8>, String)>, String> {
    let agent = subsonic::agent(server.address(), timeout);
    let mut asked = agent.get(format!("{}/atlas{path}", server.address())).header("Accept-Encoding", "gzip");
    if let Some(mark) = have.filter(|mark| !mark.is_empty()) {
        asked = asked.header("If-None-Match", mark);
    }
    let mut response = asked.call().map_err(|why| format!("Atlas can't be reached: {}.", subsonic::plainly(why)))?;
    match response.status().as_u16() {
        200 => {}
        304 => return Ok(None),
        status => {
            let body = response.body_mut().with_config().limit(MOST).read_to_vec().unwrap_or_default();
            return Err(refused(status, &serde_json::from_slice(&body).unwrap_or_default()));
        }
    }
    let said = |name: &str| response.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or_default().to_string();
    let (mark, is_packed) = (said("ETag"), said("Content-Encoding") == "gzip");
    let cut = |_| "Atlas's answer could not be read.".to_string();
    let came = response.body_mut().with_config().limit(MOST).read_to_vec().map_err(|_| cut(()))?;
    if !is_packed {
        return Ok(Some((came, mark)));
    }
    let mut body = Vec::new();
    // A little may unpack to very much.
    flate2::read::GzDecoder::new(&came[..]).take(MOST).read_to_end(&mut body).map_err(|_| cut(()))?;
    Ok(Some((body, mark)))
}

fn send(server: &Server, path: &str, what: &Value) -> Result<(u16, Value), String> {
    Who::Atlas.sent(server, path, what, Duration::from_secs(30))
}

/// A picture that one of them may have to ask for elsewhere first, or nothing when there is none.
pub(crate) fn picture(server: &Server, who: Who, path: &str, most: u64) -> Result<Option<Vec<u8>>, String> {
    let agent = subsonic::agent(server.address(), Duration::from_secs(40));
    let mut response = agent.get(format!("{}/{}{path}", server.address(), who.place())).call().map_err(|why| format!("{} can't be reached: {}.", who.name(), subsonic::plainly(why)))?;
    match response.status().as_u16() {
        200 => {}
        404 => return Ok(None),
        status => return Err(who.refused(status, &Value::Null)),
    }
    if !response.headers().get("Content-Type").and_then(|kind| kind.to_str().ok()).is_some_and(|kind| kind.starts_with("image/")) {
        return Err(format!("{} sent something else than a picture.", who.name()));
    }
    response.body_mut().with_config().limit(most).read_to_vec().map(Some).map_err(|_| format!("{}'s answer could not be read.", who.name()))
}

/// What became of asking for a file, by the mark (its ETag) of the one that is here.
pub(crate) enum Got {
    /// All of it is here now. The mark it carries, empty when it carries none.
    New(String),
    /// The one that is here is still the one.
    Same,
    Nothing,
}

/// How much of a file is asked for first: 512 KB. After that, as much as comes in a quarter of a second, and 8 MB at the
/// most: so a song that wants the line has it that soon, and a fast line isn't kept waiting.
pub(crate) const STEP: u64 = 512 * 1024;
const LARGEST: u64 = 8 * 1024 * 1024;
const BEAT: Duration = Duration::from_millis(250);

/// How much to ask for next, when so many bytes took this long.
pub(crate) fn next_step(bytes: u64, took: Duration) -> u64 {
    let fits = bytes as f64 * BEAT.as_secs_f64() / took.as_secs_f64().max(0.001);
    (fits as u64).min(bytes * 4).clamp(STEP, LARGEST)
}

/// A file of Atlas's to be fetched.
pub(crate) struct File<'a> {
    pub path: &'a str,
    /// The most it may weigh.
    pub most: u64,
    /// The mark of the one that is here.
    pub have: Option<&'a str>,
    /// The mark of the one that a part is here of. It goes on from there.
    pub begun: Option<&'a str>,
    /// Where it is put as it comes, by its mark.
    pub to: &'a dyn Fn(&str) -> Result<PathBuf, String>,
    /// Whether somebody waits for it. It ends early once nobody does.
    pub wanted: &'a dyn Fn() -> bool,
    /// Told after each part how much of it is here, and how much there is.
    pub far: &'a dyn Fn(u64, u64),
}

/// Fetches a file of Atlas's, a `what`, and gives it its name once all of it is here.
pub(crate) fn bring_whole(server: &Server, desk: &Desk, address: &str, path: &Path, most: u64, what: &str) -> Result<(), String> {
    let part = path.with_extension("part");
    match bring(server, desk, address, &part, most)? {
        Got::New(_) => fs::rename(&part, path).map_err(|why| format!("The {what} could not be kept: {why}.")),
        _ => Err(format!("Atlas does not have that {what}.")),
    }
}

/// Fetches a file of Atlas's to this place. When it comes to nothing, nothing is left there.
pub(crate) fn bring(server: &Server, desk: &Desk, path: &str, to: &Path, most: u64) -> Result<Got, String> {
    let came = fetch(server, desk, &File { path, most, have: None, begun: None, to: &|_| Ok(to.to_path_buf()), wanted: &|| true, far: &|_, _| () });
    if came.is_err() {
        let _ = fs::remove_file(to);
    }
    came
}

/// Why a file did not come.
#[derive(Debug)]
pub(crate) enum NoFile {
    /// What Atlas answered with, and why in words.
    Said(u16, String),
    /// It came, and this computer did not take it.
    NotWritten(std::io::Error),
    Other(String),
}

impl From<String> for NoFile {
    fn from(why: String) -> NoFile {
        NoFile::Other(why)
    }
}

impl std::fmt::Display for NoFile {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoFile::Said(_, why) | NoFile::Other(why) => to.write_str(why),
            NoFile::NotWritten(why) => write!(to, "The file could not be kept: {why}."),
        }
    }
}

/// Fetches a file of Atlas's a part at a time, over one line, each part taking its turn at the desk's gate, so that songs
/// and covers go first. What came of it stays when it ends early, to go on from, unless it was no such file.
pub(crate) fn fetch(server: &Server, desk: &Desk, file: &File) -> Result<Got, String> {
    try_fetch(server, desk, file).map_err(|why| why.to_string())
}

/// The same, for whoever has to tell one failure from another.
pub(crate) fn try_fetch(server: &Server, desk: &Desk, file: &File) -> Result<Got, NoFile> {
    let on_disk = NoFile::NotWritten;
    let (agent, place) = (subsonic::agent(server.address(), Duration::from_secs(30)), desk.gate().long());
    let mut mark = file.begun.unwrap_or_default().to_string();
    let mut here = file.begun.and_then(|mark| fs::metadata((file.to)(mark).ok()?).ok()).map_or(0, |about| about.len());
    let (mut out, mut whole, mut step) = (None, None, STEP);
    while whole.is_none_or(|total| here < total) {
        if !(file.wanted)() {
            return Err("Another one was asked for before all of it was here.".to_string().into());
        }
        let (part, took) = {
            let _turn = desk.gate().enter_for(&place);
            let asked = Instant::now();
            (part(&agent, server, file.path, file.have.filter(|_| here == 0), here, here + step - 1)?, asked.elapsed())
        };
        let (bytes, total, its) = match part {
            Part::Of(bytes, total, its) => (bytes, total, its),
            Part::Same => return Ok(Got::Same),
            Part::Nothing if here == 0 => return Ok(Got::Nothing),
            Part::Nothing => return Err("The file went away part way.".to_string().into()),
            Part::Past => (Vec::new(), 0, String::new()),
        };
        // What was here is the beginning of another file, or all of one: it starts over.
        if whole.is_none() && here > 0 && (its != mark || bytes.is_empty()) {
            let _ = fs::remove_file((file.to)(&mark)?);
            here = 0;
            continue;
        }
        if total > file.most || bytes.is_empty() || whole.is_some_and(|all| (all, &mark) != (total, &its)) || here + bytes.len() as u64 > total {
            if out.is_some() {
                let _ = fs::remove_file((file.to)(&mark)?);
            }
            return Err("Atlas sent something else than the file.".to_string().into());
        }
        if out.is_none() {
            let to = (file.to)(&its)?;
            out = Some(if here == 0 { fs::File::create(to) } else { fs::File::options().append(true).open(to) }.map_err(on_disk)?);
        }
        out.as_mut().map_or(Ok(()), |out| out.write_all(&bytes)).map_err(on_disk)?;
        here += bytes.len() as u64;
        (whole, mark, step) = (Some(total), its, next_step(bytes.len() as u64, took));
        (file.far)(here, total);
    }
    out.as_ref().map_or(Ok(()), |out| out.sync_all()).map_err(on_disk)?;
    // Two apps that are open at once, as while an update takes over, may both have written to it.
    if out.and_then(|out| out.metadata().ok()).is_some_and(|about| about.len() != here) {
        let _ = fs::remove_file((file.to)(&mark)?);
        return Err("Something else wrote to the file while it came.".to_string().into());
    }
    Ok(Got::New(mark))
}

/// What came of asking for a part of a file.
pub(crate) enum Part {
    /// The bytes, how long the whole file is, and its mark.
    Of(Vec<u8>, u64, String),
    Same,
    Nothing,
    /// The file ends before it.
    Past,
}

/// A file of Atlas's from one place on, to be read as it comes, with how long all of it is. None when Atlas has no such
/// file. `agent` keeps its line open from one call to the next.
pub(crate) fn from_on(agent: &ureq::Agent, server: &Server, path: &str, from: u64) -> Result<Option<(u64, impl Read + use<>)>, String> {
    let mut response = agent.get(format!("{}/atlas{path}", server.address())).header("Range", format!("bytes={from}-")).call().map_err(|why| format!("Atlas can't be reached: {}.", subsonic::plainly(why)))?;
    match response.status().as_u16() {
        206 => {}
        404 => return Ok(None),
        status => {
            let body = response.body_mut().with_config().limit(64 * 1024).read_to_vec().unwrap_or_default();
            return Err(refused(status, &serde_json::from_slice(&body).unwrap_or_default()));
        }
    }
    let range = response.headers().get("Content-Range").and_then(|value| value.to_str().ok()).unwrap_or_default();
    let total = total_of(range, from);
    Ok(Some((total.ok_or("Atlas sent another part than the one asked for.")?, response.into_body().into_reader())))
}

/// How long the whole file is, from the Content-Range of a part that begins at `from`. None when it is another part.
fn total_of(range: &str, from: u64) -> Option<u64> {
    range.strip_prefix(&format!("bytes {from}-")).and_then(|rest| rest.split_once('/')).and_then(|(_, total)| total.parse().ok())
}

/// The bytes of a file from one place to another, both included, when that is another file than `have`.
pub(crate) fn part(agent: &ureq::Agent, server: &Server, path: &str, have: Option<&str>, from: u64, to: u64) -> Result<Part, NoFile> {
    let mut asked = agent.get(format!("{}/atlas{path}", server.address())).header("Range", format!("bytes={from}-{to}"));
    if let Some(mark) = have {
        asked = asked.header("If-None-Match", format!("\"{mark}\""));
    }
    let mut response = asked.call().map_err(|why| format!("Atlas can't be reached: {}.", subsonic::plainly(why)))?;
    match response.status().as_u16() {
        206 => {}
        304 => return Ok(Part::Same),
        404 => return Ok(Part::Nothing),
        416 => return Ok(Part::Past),
        status => {
            let body = response.body_mut().with_config().limit(64 * 1024).read_to_vec().unwrap_or_default();
            return Err(NoFile::Said(status, refused(status, &serde_json::from_slice(&body).unwrap_or_default())));
        }
    }
    let said = |name: &str| response.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or_default().to_string();
    let (range, mark) = (said("Content-Range"), said("ETag").trim_matches('"').to_string());
    let total = total_of(&range, from);
    let total = total.ok_or_else(|| "Atlas sent another part than the one asked for.".to_string())?;
    // (one more than there can be, so that the end is read too: only then is the line free for the next part)
    let bytes = response.body_mut().with_config().limit(to - from + 2).read_to_vec().map_err(|_| "Atlas's answer could not be read.".to_string())?;
    Ok(Part::Of(bytes, total, mark))
}

/// The status and the JSON of an answer. A page that is no JSON, with a status that is no success, is no
/// JSON at all: the status says enough.
fn read(who: Who, answered: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<(u16, Value), String> {
    let name = who.name();
    let mut response = answered.map_err(|why| format!("{name} can't be reached: {}.", subsonic::plainly(why)))?;
    let status = response.status().as_u16();
    let body = response.body_mut().with_config().limit(MOST).read_to_string().map_err(|_| format!("{name}'s answer could not be read."))?;
    match serde_json::from_str(&body) {
        Ok(answer) => Ok((status, answer)),
        Err(_) if status != 200 => Ok((status, Value::Null)),
        Err(_) => Err(format!("{name}'s answer wasn't what was expected.")),
    }
}

/// Atlas's own sentence for why not, when it gives one.
fn refused(status: u16, answer: &Value) -> String {
    Who::Atlas.refused(status, answer)
}
