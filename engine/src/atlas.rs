//! What the app asks of Atlas, Joey's web app on the same server as Navidrome: the key each song is in, which
//! Navidrome's answers do not carry, and the folders of playlists (`folders`), which Navidrome does not have.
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
