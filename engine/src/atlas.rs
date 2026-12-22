//! What the app asks of Atlas, Joey's web app on the same server as Navidrome: the key each song is in, which
//! Navidrome's answers do not carry, the folders of playlists (`folders`), which Navidrome does not have, what
//! artists' pages are dressed in (`looks`), and what there is to read about albums and artists (`stories`).
//!
//! Atlas stands at `/atlas/` on Navidrome's own address and has no sign-in, so none is sent.

use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::Value;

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
    let agent = subsonic::agent(server.address(), timeout);
    read(agent.get(format!("{}/atlas{path}", server.address())).call()).and_then(|(status, answer)| if status == 200 { Ok(answer) } else { Err(refused(status, &answer)) })
}

pub(crate) fn post(server: &Server, path: &str, what: &Value) -> Result<Saved, String> {
    let agent = subsonic::agent(server.address(), Duration::from_secs(30));
    let sent = agent.post(format!("{}/atlas{path}", server.address())).header("Content-Type", "application/json").send(what.to_string().as_bytes());
    match read(sent)? {
        (200, _) => Ok(Saved::Kept),
        (409, _) => Ok(Saved::Older),
        (status, answer) => Err(refused(status, &answer)),
    }
}

/// The bytes of a file of Atlas's from one place to another, both included, and how long the whole file is.
pub(crate) fn part(server: &Server, path: &str, from: u64, to: u64) -> Result<(Vec<u8>, u64), String> {
    let agent = subsonic::agent(server.address(), Duration::from_secs(30));
    let asked = agent.get(format!("{}/atlas{path}", server.address())).header("Range", format!("bytes={from}-{to}")).call();
    let mut response = asked.map_err(|why| format!("Atlas can't be reached: {}.", subsonic::plainly(why)))?;
    let status = response.status().as_u16();
    if status != 206 {
        return Err(refused(status, &Value::Null));
    }
    let said = response.headers().get("Content-Range").and_then(|value| value.to_str().ok()).unwrap_or_default().to_string();
    let total = said.strip_prefix(&format!("bytes {from}-")).and_then(|rest| rest.split_once('/')).and_then(|(_, total)| total.parse().ok());
    let total = total.ok_or("Atlas sent another part than the one asked for.")?;
    let bytes = response.body_mut().with_config().limit(to - from + 1).read_to_vec().map_err(|_| "Atlas's answer could not be read.".to_string())?;
    Ok((bytes, total))
}

/// What became of asking for a whole file, by the mark (its ETag) of the one that is here.
pub(crate) enum Got {
    New(Vec<u8>, String),
    /// The one that is here is still the one.
    Same,
    Nothing,
}

/// A whole file of Atlas's, and the mark it carries, when that is another than `have`.
pub(crate) fn file(server: &Server, path: &str, have: Option<&str>, most: u64) -> Result<Got, String> {
    let agent = subsonic::agent(server.address(), Duration::from_secs(30));
    let mut asked = agent.get(format!("{}/atlas{path}", server.address()));
    if let Some(mark) = have {
        asked = asked.header("If-None-Match", format!("\"{mark}\""));
    }
    let mut response = asked.call().map_err(|why| format!("Atlas can't be reached: {}.", subsonic::plainly(why)))?;
    match response.status().as_u16() {
        200 => {}
        304 => return Ok(Got::Same),
        404 => return Ok(Got::Nothing),
        status => return Err(refused(status, &Value::Null)),
    }
    let mark = response.headers().get("ETag").and_then(|value| value.to_str().ok()).unwrap_or_default().trim_matches('"').to_string();
    let bytes = response.body_mut().with_config().limit(most).read_to_vec().map_err(|_| "Atlas's answer could not be read.".to_string())?;
    Ok(Got::New(bytes, mark))
}

/// The status and the JSON of an answer. A page that is no JSON, with a status that is no success, is no
/// JSON at all: the status says enough.
fn read(answered: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<(u16, Value), String> {
    let mut response = answered.map_err(|why| format!("Atlas can't be reached: {}.", subsonic::plainly(why)))?;
    let status = response.status().as_u16();
    let body = response.body_mut().with_config().limit(MOST).read_to_string().map_err(|_| "Atlas's answer could not be read.".to_string())?;
    match serde_json::from_str(&body) {
        Ok(answer) => Ok((status, answer)),
        Err(_) if status != 200 => Ok((status, Value::Null)),
        Err(_) => Err("Atlas's answer wasn't what was expected.".to_string()),
    }
}

/// Atlas's own sentence for why not, when it gives one.
fn refused(status: u16, answer: &Value) -> String {
    answer.get("error").and_then(Value::as_str).map_or_else(|| format!("Atlas answered with HTTP {status}."), |why| format!("Atlas says: {why}"))
}
