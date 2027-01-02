//! The songs of a playlist, or of an album's release, that are not in the library yet, and where each of them belongs in it.
//!
//! Navidrome's playlists can only hold what it has. One that was imported from Apple Music or Spotify on Atlas's pages
//! has more to it: Atlas keeps the whole of it (`playlist_behind` in its `server/atlas.py`), and Doctor puts each song
//! into Navidrome's once it is in the library. Until then a page shows it in its place, with how it stands on the
//! wishlist. Nothing is looked for from here but what somebody presses.
//!
//! An album is the same with its release: Doctor knows from MusicBrainz which songs that has, and which file is which, and
//! Atlas adds the wishlist (`album_behind` there). The page never waits for it (`on_album`).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::atlas;
use crate::browse::Json;
use crate::inbox::songs as a_few;
use crate::offline::Snapshots;
use crate::subsonic::{Server, written_out};
use crate::when::small;
use crate::wishes::{self, Now};

/// For how long a playlist waits for Atlas. After that it is shown with what Atlas said last.
const PATIENCE: Duration = Duration::from_secs(4);
/// And for how long the missing songs of an album may take: nothing waits for them.
const AT_LEISURE: Duration = Duration::from_secs(20);
/// Of a release that lacks more songs than the first number, a page shows as many as the second at first.
const LONG: usize = 25;
const SHORT: usize = 10;
/// In how many seconds a page asks again: while MusicBrainz is asked about the release, and while something is wished for.
const SOON: u32 = 3;
const NOW_AND_THEN: u32 = 30;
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

/// How something stands on the wishlist.
struct How {
    /// In a few words, and the whole sentence when there is more to say.
    line: String,
    more: String,
    stands: &'static str,
    far: Option<f64>,
    retry: Option<String>,
}

/// How a song of a list stands on the wishlist, by itself or with its album.
fn stands(want: &Value, hunting: bool, now: i64) -> Json {
    if want.is_null() {
        return not_wished();
    }
    let is_album = want["kind"] == "album";
    let how = how(want, hunting, now);
    let line = if is_album { format!("Its album: {}", small(&how.line)) } else { how.line };
    json!({
        "wanted": want["id"].as_str().filter(|_| !is_album), "more": if how.more == line { "" } else { &how.more }, "line": line,
        "stands": how.stands, "far": how.far, "retry": how.retry,
    })
}

fn not_wished() -> Json {
    json!({"wanted": null, "line": "", "more": "", "stands": "", "far": null, "retry": null})
}

fn how(want: &Value, hunting: bool, now: i64) -> How {
    let is_mine = want["hold"] == true;
    let with_them = hunting && !is_mine;
    let download = &want["dl"];
    let state = download["state"].as_str().unwrap_or_default();
    let (mut stands, more) = wishes::how_it_stands(download, with_them, Now { time: now, ahead: 0 });
    let more = more.unwrap_or_default();
    let line = match state {
        "inbox" => "Waits in your Inbox",
        "dropped" => "You deleted its download",
        "imported" if now - download["at"].as_f64().unwrap_or(0.0) as i64 <= SETTLES => SETTLING,
        "imported" => {
            stands = "wrong";
            "What came in was another song"
        }
        _ if !with_them => if is_mine { "On your wishlist, for you to find" } else { WISHED },
        "sending" => "On its way to deepcrate",
        "waiting" => "In line at deepcrate",
        "searching" if more.starts_with("Nothing") => "Nothing good found yet",
        "checking" => "Doctor is checking it",
        "failed" => "It did not download",
        "lost" => "No files came through",
        "partial" => "Only a part of it came",
        "stuck" => "Downloaded, but stuck in slskd",
        "held" => "Damaged, so Doctor holds it",
        // "Searching Soulseek", "Queued in slskd", "Downloading 40%"
        _ if !more.is_empty() => &more,
        _ => WISHED,
    };
    let far = download["pct"].as_f64().filter(|_| stands == "moving").map(|percent| (percent / 100.0).clamp(0.0, 1.0));
    How { line: line.to_string(), stands, far, retry: want["id"].as_str().filter(|_| with_them && download["retry"].is_string()).map(str::to_string), more }
}

const WISHED: &str = "On your wishlist";
const SETTLING: &str = "Imported. Here in a few minutes";

/// Every song of an album's release, in its order, for the album's page: what Atlas says of it, put with the songs the page
/// has. hub/BUILD-JAN-2.md, part 6, says what each field is. `songs` are the numbers of the page's songs, and every one of them is in
/// `rows` once, whatever Atlas knows. What nobody can say, without a connection or with an Atlas from before this, is no failure: the page
/// stays as it is (`unsure`).
pub fn on_album(server: &Server, id: &str, songs: &[String]) -> Json {
    let answer = atlas::get_with_timeout(server, &format!("/api/album/{}/songs", written_out(id)), AT_LEISURE).map(|answer| answer["album"].clone());
    answer.map_or_else(|_| as_it_is("unsure"), |album| the_album(&album, songs, seconds_now()))
}

/// An album's page that stays as it is.
pub fn as_it_is(state: &str) -> Json {
    json!({"state": state, "count": null, "line": "", "stands": "", "all": null, "off": null, "retry": null, "missing": 0, "discs": 1, "more": null, "again_in": null, "anew": false, "rows": []})
}

fn the_album(album: &Value, songs: &[String], now: i64) -> Json {
    let mut page = as_it_is(match album["state"].as_str() {
        Some("known" | "whole") => "known",
        Some("looking") => "looking",
        Some("none") => "none",
        _ => "unsure",
    });
    match page["state"].as_str() {
        Some("looking") => page["again_in"] = SOON.into(),
        Some("none") => page["line"] = "ATLAS does not know which release this is, so it cannot tell which songs are missing.".into(),
        _ => {}
    }
    let all = album["rows"].as_array().map(Vec::as_slice).unwrap_or_default();
    let on_page = |row: &Value| row["song"].as_str().filter(|song| songs.iter().any(|one| one == song)).map(str::to_string);
    if all.is_empty() || all.iter().all(|row| on_page(row).is_some()) {
        return page;
    }
    let (hunting, whole) = (album["hunting"] == true, &album["want"]);
    let missing = all.iter().filter(|row| row["here"] != true).count();
    let (mut rows, mut shown, mut away, mut wished, mut discs, mut waits) = (Vec::new(), Vec::new(), 0, 0, Vec::new(), !whole.is_null());
    for row in all {
        if !discs.contains(&row["disc"]) {
            discs.push(row["disc"].clone());
        }
        if let Some(song) = on_page(row) {
            rows.push(json!({"disc": row["disc"], "song": song}));
            shown.push(song);
            continue;
        }
        let mut one = json!({
            "number": row["no"], "title": row["title"], "artist": row["artist"], "who": if row["artist"] == album["artist"] { "" } else { row["artist"].as_str().unwrap_or_default() },
            "album": album["title"], "seconds": row["length"].as_f64().filter(|length| *length > 0.0), "late": false, "with_album": false, "elsewhere": null, "again": null,
        });
        let mut how = not_wished();
        if row["here"] == true {
            // In the library, but not on this page: Navidrome has it on another album, has not read it yet, or has read it since.
            how["line"] = if row["apart"] == true { "In your library, under another album" } else { SETTLING }.into();
            waits |= row["apart"] != true;
            if row["apart"] != true && row["song"].is_string() {
                page["anew"] = true.into();
            }
        } else {
            away += 1;
            one["late"] = (missing > LONG && away > SHORT).into();
            one["again"] = row["wish"].clone();
            if row["want"]["kind"] == "album" {
                one["with_album"] = true.into();
                how["line"] = "With the album".into();
            } else if !row["want"].is_null() {
                how = stands(&row["want"], hunting, now);
                (wished, waits) = (wished + 1, true);
            } else if let Some(other) = row["elsewhere"]["album"].as_str() {
                one["elsewhere"] = row["elsewhere"].clone();
                how["line"] = format!("You have it on “{other}”").into();
            }
        }
        for (name, value) in how.as_object().into_iter().flatten() {
            one[name] = value.clone();
        }
        rows.push(json!({"disc": row["disc"], "absent": one}));
    }
    let others: Vec<&String> = songs.iter().filter(|song| !shown.contains(song)).collect();
    page["count"] = format!("{} of {}{}", shown.len(), a_few(all.len() as u64), if others.is_empty() { String::new() } else { format!(", {} more", others.len()) }).into();
    rows.extend(others.iter().map(|song| json!({"disc": null, "song": song})));
    if missing > 0 && !whole.is_null() {
        let how = how(whole, hunting, now);
        page["line"] = match how.line.strip_prefix(WISHED) {
            Some(rest) => format!("The album is on your wishlist{rest}."),
            None => format!("The album is on your wishlist: {}.", small(&how.line)),
        }
        .into();
        (page["stands"], page["retry"]) = (how.stands.into(), how.retry.into());
        page["off"] = json!({"words": "Take it off", "id": whole["id"]});
    } else if missing > 0 {
        page["line"] = match (wished, missing) {
            (0, 1) => format!("{} One is not in your library.", it_has(all.len())),
            (0, _) => format!("{} {missing} are not in your library.", it_has(all.len())),
            (1, 1) => "The one that is not in your library is on your wishlist.".to_string(),
            (1, _) => format!("One of the {missing} is on your wishlist."),
            _ if wished == missing => format!("All {missing} are on your wishlist."),
            _ => format!("{wished} of the {missing} are on your wishlist."),
        }
        .into();
        // One that is left has a bookmark of its own.
        if missing - wished > 1 && album["wish"].is_object() {
            let words = if wished == 0 { format!("Bookmark all {missing}") } else { format!("Bookmark the other {}", missing - wished) };
            page["all"] = json!({"words": words, "what": album["wish"]});
        }
    }
    if missing > LONG {
        page["more"] = format!("Show all {missing}").into();
    }
    if waits {
        page["again_in"] = NOW_AND_THEN.into();
    }
    (page["missing"], page["discs"], page["rows"]) = (missing.into(), discs.len().into(), rows.into());
    page
}

fn it_has(songs: usize) -> String {
    format!("This release has {}.", a_few(songs as u64))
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
