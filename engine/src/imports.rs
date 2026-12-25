//! The playlists from Apple Music that are not in Navidrome yet: brought in or deleted one by one, or all at once.
//!
//! Atlas has them, out of Apple's own export (`playlists_view` in its `server/atlas.py`). Bringing one in has Library
//! Doctor make it in Navidrome, with the songs that are here, within a minute or so. The songs that are not here stand
//! greyed in it then (`absent`): nothing goes on the wishlist by itself. Deleting one only takes it off Atlas's list, and
//! it can be put back.

use std::cmp::Reverse;
use std::time::Duration;

use serde_json::{Value, json};

use crate::atlas;
use crate::browse::{Json, counted};
use crate::subsonic::{Server, written_out};
use crate::when::MONTHS;

/// Where the playlists on this list come from, by Atlas's name for it.
const FROM: &str = "Apple Music";
/// For how long the page of all playlists waits to hear how many there are.
const PATIENCE: Duration = Duration::from_secs(4);

fn is_one(list: &Value) -> bool {
    list["source"] == FROM && list["id"].is_string() && (list["nd"]["on"] != true || being_made(list))
}

/// Brought in, but not in Navidrome yet.
fn being_made(list: &Value) -> bool {
    let copy = &list["nd"];
    copy["on"] == true && copy["id"].is_null() && copy["gone"].is_null()
}

fn all(answer: &Value) -> Result<impl Iterator<Item = &Value>, String> {
    Ok(answer["playlists"].as_array().ok_or("Atlas answered, but not with playlists.")?.iter().filter(|list| is_one(list)))
}

/// How many there are, for the tab, or none when Atlas can't be asked.
pub(crate) fn how_many(server: &Server) -> Option<usize> {
    let answer = atlas::get_with_timeout(server, "/api/playlists", PATIENCE).ok()?;
    Some(all(&answer).ok()?.count())
}

/// All of them: `{lists, left, copies}`. `left` is how many nothing was decided about, `copies` the ids of those whose
/// songs are all in another one by the same name too.
///
/// By name, and of the same name the ones that are no copies first, then the one changed last. Each is
/// `{id, name, here, line, art, faces, copy, stands, said}`: `here` is how many of its songs are in the library, `art` is the path of its own cover, `faces` are the covers of up to
/// four of its albums for when it has none. `stands` is "" while nothing was decided, "moving" while it is made in
/// Navidrome and "wrong" when that did not go, and `said` says so.
pub fn waiting(server: &Server) -> Result<Json, String> {
    let answer = atlas::get(server, "/api/playlists")?;
    let mut lists: Vec<&Value> = all(&answer)?.collect();
    let copy = |list: &Value| list["within"].is_string();
    lists.sort_by_cached_key(|list| (words(&list["name"]).to_lowercase(), copy(list), Reverse((words(&list["modified"]), words(&list["id"])))));
    let undecided = |list: &&&Value| list["nd"]["on"] != true;
    Ok(json!({
        "left": lists.iter().filter(undecided).count(),
        "copies": lists.iter().filter(undecided).filter(|list| copy(list)).map(|list| &list["id"]).collect::<Vec<_>>(),
        "lists": lists.iter().map(|list| told(list)).collect::<Vec<_>>(),
    }))
}

/// One of them with its songs in order, each `{title, artist, album, here}`.
pub fn one(server: &Server, id: &str) -> Result<Json, String> {
    let list = atlas::get(server, &format!("/api/playlists/{}", written_out(id)))?;
    let songs = list["items"].as_array().ok_or("Atlas answered, but not with a playlist.")?;
    let mut page = told(&list);
    page["songs"] = songs.iter().map(|song| json!({"title": song["title"], "artist": song["artist"], "album": song["album"], "here": song["state"] == "have"})).collect();
    Ok(page)
}

fn told(list: &Value) -> Json {
    let (songs, here) = (list["n"].as_u64().unwrap_or(0) as usize, list["have"].as_u64().unwrap_or(0) as usize);
    let found = match here {
        0 => "None here yet".to_string(),
        here if here >= songs => "All here".to_string(),
        here => format!("{here} here"),
    };
    let mut line = vec![counted(songs as u64, "song", "songs"), found];
    line.extend(day(&words(&list["modified"])).map(|day| format!("Changed {day}")));
    let (stands, said) = if !being_made(list) {
        ("", String::new())
    } else if list["nd"]["off"] == true {
        ("wrong", "Library Doctor has no sign-in for Navidrome, so it can't make it".to_string())
    } else if let Some(why) = list["nd"]["error"].as_str() {
        ("wrong", format!("Not made yet. {why}. Library Doctor tries again in a few minutes"))
    } else {
        ("moving", "On its way to your playlists".to_string())
    };
    json!({
        "id": list["id"], "name": list["name"], "here": here, "line": line, "copy": list["within"].is_string(), "stands": stands, "said": said,
        "art": list["art"].as_str().and_then(art),
        "faces": list["faces"].as_array().into_iter().flatten().filter_map(Value::as_str).take(4).map(|song| format!("mf-{song}")).collect::<Vec<_>>(),
    })
}

/// "plcovers/am2.jpg?v=67a1" is "/sleeve/am2/v67a1" for a page (`wishes::Sleeves`).
fn art(asked: &str) -> Option<String> {
    let (id, turn) = asked.strip_prefix("plcovers/")?.split_once(".jpg?v=")?;
    Some(format!("/sleeve/{id}/v{turn}"))
}

fn words(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

/// "2024-10-17" is "Oct 17, 2024".
fn day(date: &str) -> Option<String> {
    let mut parts = date.splitn(3, '-').map(|part| part.parse::<usize>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    Some(format!("{} {day}, {year}", &MONTHS.get(month.checked_sub(1)?)?[..3]))
}

/// Has these made in Navidrome. What is missing in them stays off the wishlist.
pub fn bring(server: &Server, ids: &[String]) -> Result<Json, String> {
    some(server, "import", ids)
}

/// Deletes these from the list: `{ids}`, the ones that went, for `put_back`.
pub fn delete(server: &Server, ids: &[String]) -> Result<Json, String> {
    some(server, "remove", ids)
}

pub fn put_back(server: &Server, ids: &[String]) -> Result<Json, String> {
    atlas::tell(server, "/api/playlists", &json!({"action": "restore", "ids": ids})).map(|_| Json::Null)
}

fn some(server: &Server, action: &str, ids: &[String]) -> Result<Json, String> {
    let answer = atlas::tell(server, "/api/playlists", &json!({"action": action, "ids": ids}))?;
    Ok(json!({"ids": answer["ids"].as_array().ok_or("Atlas did not say what became of it.")?}))
}
