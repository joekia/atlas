//! A playlist for every month: which of the playlists is a month's, what a new one is called, and the songs that were
//! played most since a month began.
//!
//! The playlists are ordinary ones of Navidrome's, told by their names: Joey's is called "DECEMBER". A name without a
//! year means the month nearest to when the playlist was made. What was played comes from the listening history
//! Atlas keeps, which has the listens of every player and not only this one's.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use crate::atlas;
use crate::browse::{Json, a_song, counted, in_words};
use crate::playlists;
use crate::subsonic::{Playlist, Server, SubsonicError};

const NAMES: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
/// How many of the most played songs a page is told.
pub const SONGS: usize = 24;
/// From this day of a month on, a new playlist with the next month's name is for the month to come.
const EARLY: u32 = 20;

/// The month a playlist is for, written "2026-12", or none. The name is the month's and nothing else, with a year or
/// without ("DECEMBER", "Dec 2026", "december '26", "2026-12"). `made` is when it was made, the way Navidrome writes it.
pub fn of(name: &str, made: &str) -> Option<String> {
    let words: Vec<String> = name.split(|sign: char| !sign.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect();
    let (month, year) = match &words[..] {
        [word] => (NAMES.iter().position(|name| name == word)? as u32 + 1, None),
        [one, other] => match (a_month(one), a_month(other)) {
            (Some(month), None) => (month, Some(a_year(other)?)),
            (None, Some(month)) => (month, Some(a_year(one)?)),
            // "2026-12". The other way round it could be a day.
            (None, None) if one.len() == 4 && other.len() == 2 => (other.parse().ok().filter(|month| (1..=12).contains(month))?, Some(a_year(one)?)),
            _ => return None,
        },
        _ => return None,
    };
    let year = match year {
        Some(year) => year,
        None => {
            let (then, was) = read(made.get(..7)?)?;
            let day: u32 = made.get(8..10)?.parse().ok()?;
            if (month + 12 - was) % 12 == 1 && day >= EARLY {
                then + u32::from(was == 12)
            } else {
                then - u32::from(month > was)
            }
        }
    };
    Some(format!("{year:04}-{month:02}"))
}

/// "december" and, beside a year, "dec" and "sept".
fn a_month(word: &str) -> Option<u32> {
    let short = |name: &&str| *name == word || word.len() == 3 && name.starts_with(word) || word == "sept" && name.starts_with(word);
    NAMES.iter().position(|name| short(&name)).map(|at| at as u32 + 1)
}

/// "2026", or "26".
fn a_year(word: &str) -> Option<u32> {
    let year: u32 = word.parse().ok().filter(|_| word.bytes().all(|byte| byte.is_ascii_digit()))?;
    match word.len() {
        4 => Some(year).filter(|year| (1900..2200).contains(year)),
        2 => Some(2000 + year),
        _ => None,
    }
}

/// "2026-12" as a year and a month.
fn read(month: &str) -> Option<(u32, u32)> {
    let (year, month) = month.split_once('-').filter(|(year, month)| year.len() == 4 && month.len() == 2)?;
    Some((a_year(year)?, month.parse().ok().filter(|month| (1..=12).contains(month))?))
}

/// Marks the playlists that are a month's: `month` on each. When two have the same month, the one made first has it.
pub(crate) fn mark(lists: &[Playlist], told: &mut [Json]) {
    let mut first: HashMap<String, usize> = HashMap::new();
    for (at, list) in lists.iter().enumerate() {
        let Some(month) = of(&list.name, &list.made) else { continue };
        let has = first.entry(month).or_insert(at);
        if (&list.made, &list.id) < (&lists[*has].made, &lists[*has].id) {
            *has = at;
        }
    }
    for (month, at) in first {
        told[at]["month"] = json!(month);
    }
}

/// What a month's playlist is called: as the newest one there is, in its letters, with a year when that one has one.
/// Without one to go by it is "DECEMBER".
fn called(like: Option<&str>, year: u32, month: u32) -> String {
    let name = NAMES[month as usize - 1];
    let Some(like) = like else { return name.to_uppercase() };
    if !like.contains(char::is_alphabetic) {
        return format!("{year}-{month:02}");
    }
    let one = |word: &str| -> String {
        if word.bytes().all(|byte| byte.is_ascii_digit()) {
            return if word.len() == 2 { format!("{:02}", year % 100) } else { year.to_string() };
        }
        let short = !NAMES.contains(&word.to_lowercase().as_str());
        let name = if short { &name[..3] } else { name };
        if word.to_uppercase() == word {
            name.to_uppercase()
        } else if word.to_lowercase() == word {
            name.to_string()
        } else {
            name[..1].to_uppercase() + &name[1..]
        }
    };
    // Whatever stands between the words and around them stays.
    let mut new = String::new();
    let mut word = String::new();
    for sign in like.chars() {
        if sign.is_alphanumeric() {
            word.push(sign);
            continue;
        }
        if !word.is_empty() {
            new += &one(&std::mem::take(&mut word));
        }
        new.push(sign);
    }
    if word.is_empty() { new } else { new + &one(&word) }
}

/// Held from looking for a month's playlist until it is made: two fast presses would make two.
static MAKES: Mutex<()> = Mutex::new(());

/// Makes the playlist of a month ("2026-12"), with these songs in it: `{id, name}`. When there is one already, made
/// from somewhere else meanwhile, the songs go into that one.
pub fn make(server: &Server, month: &str, songs: &[String]) -> Result<Json, String> {
    let (year, number) = read(month).ok_or("That is not a month.")?;
    let _alone = MAKES.lock().unwrap_or_else(PoisonError::into_inner);
    let lists = server.playlists().map_err(in_words)?;
    let mut months: Vec<(String, &str, &Playlist)> = lists.iter().filter_map(|list| Some((of(&list.name, &list.made)?, list.made.as_str(), list))).collect();
    months.sort_by(|one, other| (&one.0, one.1).cmp(&(&other.0, other.1)));
    if let Some((_, _, list)) = months.iter().find(|(is, _, _)| is == month) {
        if !songs.is_empty() {
            playlists::add(server, &list.id, songs)?;
        }
        return Ok(json!({"id": list.id, "name": list.name}));
    }
    let mut name = called(months.last().map(|(_, _, list)| list.name.as_str()), year, number);
    // Last year's, whose name says no year.
    if lists.iter().any(|list| list.name == name) {
        name = format!("{name} {year}");
    }
    playlists::make(server, &name, songs)
}

/// The songs played most since `since` (seconds since 1970), the most played first, then the one heard last: each as a
/// list of songs has it, with `heard`, "6 plays". Only songs that are in the library.
pub fn played(server: &Server, since: u64) -> Result<Json, String> {
    let (tracks, listens) = history(server)?;
    let (mut when, mut heard) = (0, HashMap::<&str, (u64, u64)>::new());
    let gaps = listens["dt"].as_array().into_iter().flatten();
    for (gap, track) in gaps.zip(listens["ti"].as_array().into_iter().flatten()) {
        when += gap.as_u64().unwrap_or(0);
        // One outside the library has -1.
        if when >= since
            && let Some(key) = track.as_u64().and_then(|at| tracks["tracks"][at as usize][0].as_str())
        {
            let song = heard.entry(key).or_default();
            *song = (song.0 + 1, when);
        }
    }
    if heard.is_empty() {
        return Ok(json!([]));
    }
    let keys = atlas::get(server, "/api/songkeys?by=nd")?;
    let songs: HashMap<&str, &String> = keys["songs"].as_object().into_iter().flatten().filter_map(|(id, row)| Some((row["t"].as_str()?, id))).collect();
    let mut most: Vec<((u64, u64), &String)> = heard.into_iter().filter_map(|(key, count)| Some((count, *songs.get(key)?))).collect();
    most.sort_by(|one, other| other.cmp(one));
    let mut told = Vec::new();
    for ((times, _), id) in most.into_iter().take(SONGS) {
        match server.song(id) {
            Ok(song) => {
                let mut song = a_song(&song);
                song["heard"] = json!(counted(times, "play", "plays"));
                told.push(song);
            }
            // It is gone from the library since Atlas last looked.
            Err(SubsonicError::Refused { code: 70, .. }) => {}
            Err(why) => return Err(in_words(why)),
        }
    }
    Ok(Value::Array(told))
}

/// Atlas's songs and the listens, which name songs by their place among them, so both must be of one time.
fn history(server: &Server) -> Result<(Value, Value), String> {
    for _ in 0..2 {
        let (songs, listens) = (atlas::get(server, "/api/lib")?, atlas::get(server, "/api/listens")?);
        if songs["listensN"].as_u64() == listens["dt"].as_array().map(|all| all.len() as u64) {
            return Ok((songs, listens));
        }
    }
    Err("Atlas was putting its listening history together just now.".to_string())
}
