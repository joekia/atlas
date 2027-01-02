//! The songs of a playlist that are not in the library yet, and where each of them belongs in it.
//!
//! Navidrome's playlists can only hold what it has. One that was imported from Apple Music or Spotify on Atlas's pages
//! has more to it: Atlas keeps the whole of it (`playlist_behind` in its `server/atlas.py`), and Doctor puts each song
//! into Navidrome's once it is in the library. Until then a page shows it in its place, with how it stands on the
//! wishlist. Nothing is looked for from here but what somebody presses.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::atlas;
use crate::browse::Json;
use crate::offline::Snapshots;
use crate::subsonic::{Server, written_out};
use crate::when::small;
use crate::wishes::{self, Now};

/// For how long a playlist waits for Atlas. After that it is shown with what Atlas said last.
const PATIENCE: Duration = Duration::from_secs(4);
/// For how long something that was imported may take to show in the library, in seconds. After that it was something else.
const SETTLES: i64 = 3600;

/// All of the playlist behind one of Navidrome's, as Atlas has it, or had it when it was asked last. None for one that was made
/// in Navidrome. A failure when Atlas can't be asked and never was.
pub(crate) fn behind(server: &Server, pages: &Snapshots, id: &str) -> Result<Option<Value>, String> {
    let ask = || atlas::get_with_timeout(server, &format!("/api/playlists?nd={}", written_out(id)), PATIENCE).map(|answer| answer["playlist"].clone());
    Ok(Some(pages.last_known(server, &format!("behind/{id}"), ask)?).filter(|list| list["songs"].is_array()))
}

/// What a page is told: `{id, source, songs}`, with each song that is not here yet as
/// `{after, title, artist, album, seconds, wanted, line, more, stands, far, retry, again}`.
///
/// `there` is the playlist as it is in Navidrome, each song with its place from 1. `after` is the place of the song it
/// comes behind, 0 for the very front: behind the last one before it that is there, or else in front of the first one
/// after it. Doctor goes by the same rule when the song comes in. Of several behind the same song the first is told first.
///
/// `wanted` is its own place on the wishlist, null when it is not on it or only its album is. `line` says how it stands
/// in a few words, empty when nobody looks for it, and `more` is the whole sentence when there is more to say. `stands`
/// and `far` are as in `wishes::told`. `retry` is the place on the wishlist that deepcrate can be told to look for once
/// more. `again` is what puts it on the wishlist.
pub(crate) fn told(list: &Value, there: &[(usize, &str)], now: i64) -> Json {
    let songs = list["songs"].as_array().map(Vec::as_slice).unwrap_or_default();
    let place = |song: &Value| song.as_str().and_then(|id| there.iter().find(|(_, one)| *one == id)).map(|(at, _)| *at);
    let last = there.last().map_or(0, |(at, _)| *at);
    let note = format!("From your {} playlist “{}”", list["source"].as_str().filter(|source| !source.is_empty()).unwrap_or("imported"), list["name"].as_str().unwrap_or_default());
    let mut before = None;
    let mut away = Vec::new();
    for (nth, song) in songs.iter().enumerate() {
        if song.is_string() {
            before = place(song).or(before);
            continue;
        }
        let after = before.unwrap_or_else(|| {
            let next = songs[nth..].iter().find_map(place);
            next.map_or(last, |next| there.iter().map(|(at, _)| *at).take_while(|at| *at < next).last().unwrap_or(0))
        });
        let mut one = json!({
            "after": after, "title": song["title"], "artist": song["artist"], "album": song["album"], "seconds": song["length"].as_f64().filter(|length| *length > 0.0),
            "again": {"kind": "song", "title": song["title"], "artist": song["artist"], "album": song["album"], "year": song["year"], "source": "playlists", "note": note},
        });
        let how = stands(&song["want"], list["hunting"] == true, now);
        for (name, value) in how.as_object().into_iter().flatten() {
            one[name] = value.clone();
        }
        away.push(one);
    }
    json!({"id": list["id"], "source": list["source"], "songs": away})
}

/// How a song stands on the wishlist.
fn stands(want: &Value, hunting: bool, now: i64) -> Json {
    if want.is_null() {
        return json!({"wanted": null, "line": "", "more": "", "stands": "", "far": null, "retry": null});
    }
    let (is_mine, is_album) = (want["hold"] == true, want["kind"] == "album");
    let with_them = hunting && !is_mine;
    let download = &want["dl"];
    let state = download["state"].as_str().unwrap_or_default();
    let (mut stands, more) = wishes::how_it_stands(download, with_them, Now { time: now, ahead: 0 });
    let long = more.clone().unwrap_or_default();
    let line = match state {
        "inbox" => "Waits in your Inbox",
        "dropped" => "You deleted its download",
        "imported" if now - download["at"].as_f64().unwrap_or(0.0) as i64 <= SETTLES => "Imported. Here in a few minutes",
        "imported" => {
            stands = "wrong";
            "What came in was another song"
        }
        _ if !with_them => if is_mine { "On your wishlist, for you to find" } else { "On your wishlist" },
        "sending" => "On its way to deepcrate",
        "waiting" => "In line at deepcrate",
        "searching" if long.starts_with("Nothing") => "Nothing good found yet",
        "checking" => "Doctor is checking it",
        "failed" => "It did not download",
        "lost" => "No files came through",
        "partial" => "Only a part of it came",
        "stuck" => "Downloaded, but stuck in slskd",
        "held" => "Damaged, so Doctor holds it",
        // "Searching Soulseek", "Queued in slskd", "Downloading 40%"
        _ if !long.is_empty() => &long,
        _ => "On your wishlist",
    };
    let line = if is_album { format!("Its album: {}", small(line)) } else { line.to_string() };
    let far = download["pct"].as_f64().filter(|_| stands == "moving").map(|percent| (percent / 100.0).clamp(0.0, 1.0));
    json!({
        "wanted": want["id"].as_str().filter(|_| !is_album), "more": if long == line { "" } else { &long }, "line": line, "stands": stands, "far": far,
        "retry": want["id"].as_str().filter(|_| with_them && download["retry"].is_string()),
    })
}

pub(crate) fn seconds_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// Puts every song of a playlist that is neither here nor on the wishlist on it, by Atlas's id for the playlist:
/// `{ids}`, their places there. This has deepcrate look for them.
pub fn want_all(server: &Server, list: &str) -> Result<Json, String> {
    let answer = atlas::tell(server, "/api/playlists", &json!({"action": "wish", "id": list}))?;
    Ok(json!({"ids": answer["ids"].as_array().ok_or("Atlas did not say what became of it.")?}))
}

/// Takes those off the wishlist again.
pub fn unwant_all(server: &Server, ids: &[String]) -> Result<Json, String> {
    atlas::tell(server, "/api/playlists", &json!({"action": "unwish", "ids": ids})).map(|_| Json::Null)
}
