//! Playlists: what the app's pages are told about them, and the changes a page asks for.
//!
//! The playlists are Navidrome's own, so every other player sees the same ones. A page names a song in a
//! playlist by its place and its id together. The list may have been changed from somewhere else since the
//! page was drawn (the phone, or Doctor adding new songs), so before a song is moved or taken out, Navidrome
//! is asked whether it is still at that place. When it is not, nothing is changed and the page is told.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::json;

use crate::absent;
use crate::browse::{Json, a_song, counted, in_words};
use crate::folders;
use crate::imports;
use crate::months;
use crate::offline::Snapshots;
use crate::rules;
use crate::shelf::held;
use crate::subsonic::{Playlist, Server, SubsonicError};

/// The most letters a name may have.
pub const LONGEST_NAME: usize = 200;
/// The most a cover may weigh: 10 MB. The page sends one of about 300,000 bytes.
pub const BIGGEST_COVER: usize = 10 * 1024 * 1024;

/// What Doctor writes with each of AudioMuse's playlists when it gives it a readable name, and the words that name
/// begins with (`MOOD_NOTE`, `MOOD_TEMPO` and `MOOD_FEEL` in `doctor/library_doctor.py`).
const AUDIOMUSE_NOTE: &str = "AudioMuse mood mix";
const AUDIOMUSE_WORDS: [&str; 8] = ["Slow", "Fast", "Danceable", "Aggressive", "Happy", "Party", "Relaxed", "Sad"];

/// Whether AudioMuse made this playlist. It makes a set of them every week, and Doctor names them like "Relaxed &
/// Happy · Rock, Indie". One that was given another name is somebody's own, as it is for Doctor. When in doubt it
/// is not AudioMuse's, so nothing of anybody's is hidden.
fn by_audiomuse(list: &Playlist) -> bool {
    // The name AudioMuse gives, before Doctor has seen it: "Rock_Indie_Medium_Relaxed_Happy_automatic", or with " (2)".
    let bare = list.name.strip_suffix(')').and_then(|name| name.rsplit_once(" (")).filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map_or(list.name.as_str(), |(name, _)| name);
    if bare.ends_with("_automatic") {
        return true;
    }
    let feel = list.name.split_once(" · ").map_or("", |(feel, _)| feel);
    let mut words = feel.split([' ', ',', '&']).filter(|word| !word.is_empty()).peekable();
    list.note.starts_with(AUDIOMUSE_NOTE) && words.peek().is_some() && words.all(|word| AUDIOMUSE_WORDS.contains(&word))
}

fn a_playlist(list: &Playlist) -> Json {
    json!({
        "id": list.id,
        "name": list.name,
        "songs": list.song_count,
        "counted": counted(list.song_count, "song", "songs"),
        "seconds": list.duration,
        "cover": list.cover_art,
        // Goes in the cover's address, so that a changed cover is another address.
        "turn": list.changed.chars().filter(char::is_ascii_alphanumeric).take(40).collect::<String>(),
        "fixed": list.readonly,
        "audiomuse": by_audiomuse(list),
        "month": months::of(&list.name, &list.made),
    })
}

/// Every playlist: `[{id, name, songs, counted, seconds, cover, turn, fixed, audiomuse, month}]`. `fixed` is true when
/// its songs can't be changed: a smart playlist, or another user's. `audiomuse` is true for one AudioMuse made. `month`
/// is the month it is for, "2026-12", or null (`months`).
pub fn all(server: &Server) -> Result<Json, String> {
    Ok(server.playlists().map_err(in_words)?.iter().map(a_playlist).collect())
}

/// Every playlist and the folders they are in: `{lists, folders, without, why, imports}`. `lists` is as `all` gives it,
/// each with `folder`, the id of the folder it is in, or null. Of two for the same month only the older has `month`. `folders` is as `Folders::told` gives it, and
/// `without` is the same with AudioMuse's playlists left out. When Atlas can't be asked for the folders, every
/// playlist stands at the top and `why` says so. `imports` is how many wait to be brought in from Apple Music (`imports`),
/// null when that is not known. `shown` makes of this what a page is told.
pub fn shelf(server: &Server) -> Result<Json, String> {
    let lists = server.playlists().map_err(in_words)?;
    let (read, imports) = thread::scope(|both| {
        let imports = both.spawn(|| imports::how_many(server));
        (folders::read(server), imports.join().unwrap_or(None))
    });
    let (folders, why) = match read {
        Ok(folders) => (folders, None),
        Err(why) => (folders::Folders::default(), Some(format!("The folders are not here. {why}"))),
    };
    let ids: Vec<&str> = lists.iter().map(|list| list.id.as_str()).collect();
    let own: Vec<&str> = lists.iter().filter(|list| !by_audiomuse(list)).map(|list| list.id.as_str()).collect();
    let mut told: Vec<Json> = lists
        .iter()
        .map(|list| {
            let mut told = a_playlist(list);
            told["month"] = Json::Null;
            told["folder"] = json!(folders.held.get(&list.id).filter(|folder| folders.folders.iter().any(|one| one.id == **folder)));
            told
        })
        .collect();
    months::mark(&lists, &mut told);
    Ok(json!({"lists": told, "folders": folders.told(&ids), "without": folders.told(&own), "why": why, "imports": imports}))
}

/// The playlists as a page is told them: `{lists, folders, pinned, why}`, with AudioMuse's or without. `pinned` are the
/// ids of the pinned ones that can be seen, in the order of `pins`. What is kept for when there is no connection is
/// the whole of `shelf`, so they can be hidden and shown again then too.
pub fn shown(mut shelf: Json, audiomuse: bool, pins: &[String]) -> Json {
    if let Some(all) = shelf.as_object_mut() {
        // One kept by an app from before this has neither the word on each playlist nor `without`.
        let without = all.remove("without");
        if !audiomuse {
            if let Some(lists) = all.get_mut("lists").and_then(Json::as_array_mut) {
                lists.retain(|list| list["audiomuse"] != true);
            }
            if let Some(without) = without {
                all.insert("folders".into(), without);
            }
        }
        let seen = |id: &&String| all.get("lists").and_then(Json::as_array).is_some_and(|lists| lists.iter().any(|list| list["id"] == **id));
        let pinned: Vec<&String> = pins.iter().filter(seen).collect();
        let pinned = json!(pinned);
        all.insert("pinned".into(), pinned);
    }
    shelf
}

/// One playlist: its fields, and `tracks`: each song as on an album's page, with `at`, its place from 1. One that is
/// filled by rules has them in words as `rules` (`rules::told`). One that was imported and misses songs still has them as
/// `absent` (`absent::told`), or, when that is not known, why as `absent_why`. The copy a page is told without a connection has
/// `offline` too (`Snapshots::page_that_says`).
pub fn one(server: &Server, pages: &Snapshots, id: &str) -> Result<Json, String> {
    let lists = server.playlists().map_err(in_words)?;
    let list = lists.iter().find(|list| list.id == id).ok_or("That playlist isn't there any more.")?;
    let (songs, behind) = thread::scope(|both| {
        let behind = both.spawn(|| if list.readonly { Ok(None) } else { absent::behind(server, pages, id) });
        (server.playlist_songs(id).map_err(in_words), behind.join().unwrap_or(Ok(None)))
    });
    let songs = songs?;
    let mut page = a_playlist(list);
    if let Err(why) = &behind {
        page["absent_why"] = format!("Whether songs are missing from it is not known right now. {why}").into();
    }
    if let Ok(Some(all)) = behind {
        let there: Vec<(usize, &str)> = songs.iter().map(|(at, song)| (*at, song.id.as_str())).collect();
        let absent = absent::told(&all, &there, absent::seconds_now());
        if absent["songs"].as_array().is_some_and(|songs| !songs.is_empty()) {
            page["absent"] = absent;
        }
    }
    let ruled = if list.readonly { rules::on_page(server, id, &lists) } else { Ok(None) };
    if let Err(why) = &ruled {
        page["rules_why"] = why.as_str().into();
    }
    if let Ok(Some(told)) = ruled {
        page["rules"] = told;
        // Navidrome filled it when its songs were asked for just now. What it said of the playlist is from before.
        let seconds: u64 = songs.iter().filter_map(|(_, song)| song.duration).sum();
        page["songs"] = json!(songs.len());
        page["counted"] = json!(counted(songs.len() as u64, "song", "songs"));
        page["seconds"] = json!(seconds);
    }
    page["tracks"] = songs
        .iter()
        .map(|(at, song)| {
            let mut song = a_song(song);
            song["at"] = json!(at);
            song
        })
        .collect();
    Ok(page)
}

/// A name as it is kept: no space at either end, one space between words.
pub(crate) fn named(name: &str) -> Result<String, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Give it a name first.".to_string());
    }
    if name.chars().count() > LONGEST_NAME {
        return Err(format!("That name is too long. Use {LONGEST_NAME} letters or fewer."));
    }
    Ok(name)
}

/// Makes a playlist, with `songs` (ids) in it when there are any: `{id, name}`.
pub fn make(server: &Server, name: &str, songs: &[String]) -> Result<Json, String> {
    let made = server.new_playlist(&named(name)?).map_err(in_words)?;
    if !songs.is_empty() {
        is_made(server, &made.id, server.playlist_add(&made.id, songs), songs).map_err(|why| format!("The playlist was made, but the songs did not get into it. {why}"))?;
    }
    Ok(json!({"id": made.id, "name": made.name}))
}

/// Puts one that was just made into this folder. When that fails it stands at the top, and `why` is added to what is told of it.
pub fn into_folder(server: &Server, mut made: Json, folder: Option<&str>) -> Json {
    if let Some(folder) = folder
        && let Err(why) = folders::put(server, made["id"].as_str().unwrap_or_default(), Some(folder))
    {
        made["why"] = format!("It is made, but it is not in the folder. {why}").into();
    }
    made
}

pub fn rename(server: &Server, id: &str, name: &str) -> Result<Json, String> {
    server.rename_playlist(id, &named(name)?).map_err(in_words)?;
    Ok(Json::Null)
}

pub fn delete(server: &Server, id: &str) -> Result<Json, String> {
    server.delete_playlist(id).map_err(in_words)?;
    // Its place in a folder goes with it. When Atlas can't be told, what is left there shows nowhere.
    let _ = folders::put(server, id, None);
    Ok(Json::Null)
}

/// Of each playlist, held from looking at what is in it until it is changed: songs are moved and taken out by their places, and
/// the second of two fast presses would go by places that are old by then, and take out the song that moved up. In it are the
/// last moves that stopped halfway, for when they are asked for again.
static CHANGES: LazyLock<Mutex<HashMap<String, Arc<Turn>>>> = LazyLock::new(Mutex::default);

type Turn = Mutex<Option<Stopped>>;

/// Moves of which some were made: all of them, and the songs of the playlist as they were before the first.
struct Stopped {
    moves: Vec<(usize, usize)>,
    was: Vec<String>,
}

fn turn(server: &Server, id: &str) -> Arc<Turn> {
    held(&CHANGES).entry(format!("{}\n{id}", server.address())).or_default().clone()
}

/// When Navidrome is asked what became of a change whose answer was lost, each after the one before: it may be at it still.
const LOOKS: [Duration; 2] = [Duration::ZERO, Duration::from_millis(700)];

/// What came of a change. When its answer was lost it may be made all the same, and Navidrome is asked: it is made when these
/// are the songs of the playlist now (`after`, by their places).
fn is_made(server: &Server, id: &str, done: Result<(), SubsonicError>, after: &[String]) -> Result<(), String> {
    let Err(why) = done else { return Ok(()) };
    let is_lost = matches!(why, SubsonicError::Unreachable(_) | SubsonicError::Http(500..));
    let why = in_words(why);
    if !is_lost {
        return Err(why);
    }
    let mut is_known = false;
    for wait in LOOKS {
        thread::sleep(wait);
        // Asked first in the way that gives up soon.
        if server.check_line(Duration::ZERO, Duration::ZERO).up
            && let Ok(now) = server.playlist_ids(id)
        {
            if now == after {
                return Ok(());
            }
            is_known = true;
        }
    }
    Err(if is_known { why } else { format!("{why} Whether it was done shows once Navidrome answers again.") })
}

/// Adds songs at the end. One that is in the playlist already is not put in twice: `{added, had}` says how
/// many went in and how many were there.
pub fn add(server: &Server, id: &str, songs: &[String]) -> Result<Json, String> {
    let turn = turn(server, id);
    let _mine = held(&turn);
    let mut all = server.playlist_ids(id).map_err(in_words)?;
    let mut seen: HashSet<String> = all.iter().cloned().collect();
    let new: Vec<String> = songs.iter().filter(|song| seen.insert(song.to_string())).cloned().collect();
    if !new.is_empty() {
        all.extend_from_slice(&new);
        is_made(server, id, server.playlist_add(id, &new), &all)?;
    }
    Ok(json!({"added": new.len(), "had": songs.len() - new.len()}))
}

/// A song in a playlist: its place, from 1, as `one` tells it, and its id.
#[derive(serde::Deserialize)]
pub struct Placed {
    pub at: usize,
    pub song: String,
}

const CHANGED: &str = "The playlist was changed from somewhere else meanwhile. Nothing was done. Try again.";

/// Whether each of `all` is at its place. `there` are the ids of the songs by their places.
fn at_their_places<'a>(there: &[String], all: impl IntoIterator<Item = &'a Placed>) -> bool {
    all.into_iter().all(|one| one.at > 0 && there.get(one.at - 1) == Some(&one.song))
}

/// Takes these songs out, all of them or none: `{left}`, how many places there are without them, for `back`.
pub fn take(server: &Server, id: &str, songs: &[Placed]) -> Result<Json, String> {
    if songs.is_empty() {
        return Ok(Json::Null);
    }
    let turn = turn(server, id);
    let _mine = held(&turn);
    let there = server.playlist_ids(id).map_err(in_words)?;
    if !at_their_places(&there, songs) {
        return Err(CHANGED.to_string());
    }
    let places: Vec<usize> = songs.iter().map(|one| one.at).collect();
    let after: Vec<String> = (1..).zip(there).filter(|(place, _)| !places.contains(place)).map(|(_, song)| song).collect();
    is_made(server, id, server.playlist_remove(id, &places), &after)?;
    Ok(json!({"left": after.len()}))
}

/// Puts songs that `take` took out back at the places they had: at the end first, and from there each to its place. `left` is
/// what `take` said. With it one that stopped halfway goes on from there when it is asked for again.
pub fn back(server: &Server, id: &str, songs: &[Placed], left: Option<usize>) -> Result<Json, String> {
    if songs.is_empty() {
        return Ok(Json::Null);
    }
    let turn = turn(server, id);
    let mut stopped = held(&turn);
    let mut there = server.playlist_ids(id).map_err(in_words)?;
    let from = |end: usize| moves(end + songs.len(), &songs.iter().enumerate().map(|(nth, one)| (end + nth + 1, one.at)).collect::<Vec<_>>());
    if let Some(left) = left.filter(|left| there.len() == left + songs.len()) {
        // There are as many as there are to be. Are they the same ones, at the end or on their way from there?
        let at_the_end = |there: &[String]| there[left..].iter().eq(songs.iter().map(|one| &one.song));
        let all = from(left);
        if let Some((was, made)) = so_far(stopped.take(), &there, &all, at_the_end) {
            return go_on(server, id, &mut stopped, Stopped { moves: all, was }, made);
        }
    }
    let (end, back): (usize, Vec<String>) = (there.len(), songs.iter().map(|one| one.song.clone()).collect());
    there.extend_from_slice(&back);
    is_made(server, id, server.playlist_add(id, &back), &there)?;
    go_on(server, id, &mut stopped, Stopped { moves: from(end), was: there }, 0)
}

/// A song in a playlist, and the place it is to have.
#[derive(serde::Deserialize)]
pub struct Moved {
    #[serde(flatten)]
    pub from: Placed,
    pub to: usize,
}

/// Gives these songs other places, all of them or none. The others stay in their order round them. The same songs with
/// `at` and `to` the other way round take it back. One that stopped halfway goes on from there when it is asked for again.
pub fn places(server: &Server, id: &str, songs: &[Moved]) -> Result<Json, String> {
    let turn = turn(server, id);
    let mut stopped = held(&turn);
    let there = server.playlist_ids(id).map_err(in_words)?;
    let all = moves(there.len(), &songs.iter().map(|one| (one.from.at, one.to)).collect::<Vec<_>>());
    let (was, made) = so_far(stopped.take(), &there, &all, |there| at_their_places(there, songs.iter().map(|one| &one.from))).ok_or(CHANGED)?;
    go_on(server, id, &mut stopped, Stopped { moves: all, was }, made)
}

fn shifted(songs: &mut Vec<String>, (from, to): (usize, usize)) {
    let song = songs.remove(from - 1);
    songs.insert(to - 1, song);
}

/// Navidrome makes one move at a time, and the line can go in between. How the playlist was before the first of `all`, and how
/// many of them are made: none yet, all, or some. `is_before` tells whether it can have been like this before them. With a song in
/// it twice that can hold halfway too, so what stopped here is gone by first.
fn so_far(stopped: Option<Stopped>, there: &[String], all: &[(usize, usize)], is_before: impl Fn(&[String]) -> bool) -> Option<(Vec<String>, usize)> {
    if let Some(one) = stopped.filter(|one| one.moves == all && is_before(&one.was)) {
        let mut now = one.was.clone();
        for made in 0..=all.len() {
            if now == there {
                return Some((one.was, made));
            }
            all.get(made).into_iter().for_each(|&next| shifted(&mut now, next));
        }
    }
    (0..=all.len()).find_map(|made| {
        let mut was = there.to_vec();
        all[..made].iter().rev().for_each(|&(from, to)| shifted(&mut was, (to, from)));
        is_before(&was).then_some((was, made))
    })
}

/// Makes the moves that are still to be made, and keeps in mind (`stopped`) where that stops.
fn go_on(server: &Server, id: &str, stopped: &mut Option<Stopped>, all: Stopped, made: usize) -> Result<Json, String> {
    let mut now = all.was.clone();
    for (nth, &(from, to)) in all.moves.iter().enumerate() {
        shifted(&mut now, (from, to));
        if nth >= made
            && let Err(why) = is_made(server, id, server.playlist_move(id, from, to), &now)
        {
            *stopped = Some(all);
            return Err(why);
        }
    }
    Ok(Json::Null)
}

/// The single moves, one after the other, that bring each of `ways` from its place to the one it is to have, in a list of
/// `last` songs. Navidrome moves one at a time, so there are no more than songs. Each goes right behind the one it will stand
/// behind in the end, the first one first.
fn moves(last: usize, ways: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut ways = ways.to_vec();
    ways.sort_by_key(|&(_, to)| to);
    let mut now: Vec<usize> = (1..=last).collect();
    let mut end: Vec<usize> = now.iter().copied().filter(|place| !ways.iter().any(|(from, _)| from == place)).collect();
    for &(from, to) in &ways {
        end.insert((to.max(1) - 1).min(end.len()), from);
    }
    let mut all = Vec::new();
    for (one, _) in ways {
        let before = end.iter().position(|&place| place == one).and_then(|at| at.checked_sub(1)).map(|at| end[at]);
        let Some(from) = now.iter().position(|&place| place == one) else { continue };
        now.remove(from);
        let to = before.and_then(|before| now.iter().position(|&place| place == before)).map_or(0, |at| at + 1);
        now.insert(to, one);
        if from != to {
            all.push((from + 1, to + 1));
        }
    }
    all
}

/// Moves the song at the place `at` to the place `to`.
pub fn shift(server: &Server, id: &str, at: usize, song: &str, to: usize) -> Result<Json, String> {
    places(server, id, &[Moved { from: Placed { at, song: song.to_string() }, to }])
}

/// Gives the playlist this picture as its cover, or with none takes its own cover off.
pub fn cover(server: &Server, id: &str, picture: Option<&[u8]>) -> Result<Json, String> {
    let done = match picture {
        None => server.playlist_cover_off(id),
        Some(bytes) if bytes.len() > BIGGEST_COVER => return Err("That picture is too big.".to_string()),
        Some(bytes) if bytes.starts_with(&[0xff, 0xd8, 0xff]) => server.playlist_cover(id, "image/jpeg", bytes),
        Some(bytes) if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => server.playlist_cover(id, "image/png", bytes),
        Some(_) => return Err("That is not a picture Navidrome takes.".to_string()),
    };
    done.map_err(in_words)?;
    Ok(Json::Null)
}
