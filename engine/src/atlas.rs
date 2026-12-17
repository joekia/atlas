//! What the app asks of Atlas, Joey's web app on the same server as Navidrome: the key each song is in, which
//! Navidrome's answers do not carry.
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

fn get(server: &Server, path: &str) -> Result<Value, String> {
    let agent = subsonic::agent(server.address(), Duration::from_secs(30));
    let mut response = agent.get(format!("{}/atlas{path}", server.address())).call().map_err(|why| format!("Atlas can't be reached: {}.", subsonic::plainly(why)))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(format!("Atlas answered with HTTP {status}."));
    }
    let body = response.body_mut().with_config().limit(MOST).read_to_string().map_err(|_| "Atlas's answer could not be read.".to_string())?;
    serde_json::from_str(&body).map_err(|_| "Atlas's answer wasn't what was expected.".to_string())
}
