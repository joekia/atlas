//! What the library's artists have coming out and have just put out, the albums that are wanted, and the ones that came.
//!
//! Atlas knows all of it. Once a day it asks MusicBrainz what the artists put out (`releases_view` in its
//! `server/atlas.py`), and the wishlist is the one on its own pages (`wants_view`). Here it is sorted, and put in words for
//! the day it is. Nothing is looked for or fetched from here. A cover is fetched when it is first shown:
//! `media://localhost/sleeve/<MusicBrainz's id>/500`, or `/1200`.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

use crate::atlas::{self, Who};
use crate::browse::{self, Json};
use crate::credits::Credits;
use crate::days;
use crate::looks::{piece, refused};
use crate::media::{Answer, Gate};
use crate::shelf::{self, Shelf, letters};
use crate::subsonic::Server;
use crate::when::{DAYS, MONTHS, capital};

/// For how long after its day something is new, in days.
const NEW: i64 = 90;
/// From how far off a day is told with its year, in days.
const FAR: i64 = 300;
/// How much sooner than it was wanted something may have come in, in seconds: a clean copy keeps its album's day.
const SOONER: i64 = 86_400;
/// What puts one thing on the wishlist before another, whenever the two were added, in seconds.
const AHEAD: i64 = 1 << 40;
/// How many covers Atlas is asked for at a time. It may have to ask further for each.
const AT_ONCE: usize = 3;
/// No cover weighs more. The large ones are half a megabyte or so.
const MOST: u64 = 4 * 1024 * 1024;
/// A cover is kept for this long, and then asked for again when it is shown.
const KEPT: Duration = Duration::from_secs(60 * 86_400);


/// When a page asks: the time, in seconds since 1970, and how many minutes its clock is ahead of UTC.
#[derive(Debug, Clone, Copy)]
pub struct Now {
    pub time: i64,
    pub ahead: i64,
}

impl Now {
    /// The day a time is on where the page is, as days since January 1, 1970.
    pub(crate) fn day_of(self, time: i64) -> i64 {
        (time + self.ahead * 60).div_euclid(86_400)
    }

    pub(crate) fn today(self) -> i64 {
        self.day_of(self.time)
    }

    /// How long ago something was, in words: "12 minutes ago", "Yesterday", "December 3".
    pub(crate) fn since(self, time: i64) -> String {
        match (self.time - time).max(0) / 60 {
            0 => "Just now".to_string(),
            1 => "A minute ago".to_string(),
            minutes @ 2..60 => format!("{minutes} minutes ago"),
            60..120 => "An hour ago".to_string(),
            minutes if self.day_of(time) == self.day_of(self.time) => format!("{} hours ago", minutes / 60),
            _ => Date::of(self.day_of(time)).told(self.day_of(self.time)).0,
        }
    }
}

/// The covers of albums that are not in the library, and those of playlists that are not in Navidrome (`imports`).
pub struct Sleeves {
    shelf: Shelf,
    gate: Gate,
}

impl Default for Sleeves {
    fn default() -> Sleeves {
        Sleeves { shelf: Shelf::new("", "", &["jpg"]).with_names(is_a_cover), gate: Gate::new(AT_ONCE) }
    }
}

impl Sleeves {
    /// Keeps the covers in this folder, and lets go of the old ones that are in it.
    pub fn open(&self, dir: PathBuf) {
        for file in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let old = file.metadata().and_then(|about| about.modified()).is_ok_and(|then| then.elapsed().is_ok_and(|age| age > KEPT));
            if old && file.file_name().to_str().is_some_and(is_a_cover) {
                let _ = fs::remove_file(file.path());
            }
        }
        self.shelf.open(dir);
    }

    /// Answers a page with a cover. One that is not here is fetched first.
    pub fn answer(&self, server: &Server, path: &str) -> Answer {
        let nothing = || refused(404, "There is no cover at that address.");
        let Some((id, size)) = path.strip_prefix("/sleeve/").and_then(|rest| rest.split_once('/')) else { return nothing() };
        let name = format!("{id}-{size}.jpg");
        let Some(dir) = self.shelf.dir().ok().filter(|_| is_a_cover(&name)) else { return nothing() };
        let mut none = false;
        let came = self.shelf.once(&name, |path| {
            let _turn = self.gate.enter();
            let asked = match size.strip_prefix('v') {
                Some(turn) => format!("/plcovers/{id}.jpg?v={turn}"),
                None => format!("/api/caa/{id}?s={size}"),
            };
            match atlas::picture(server, Who::Atlas, &asked, MOST)? {
                Some(bytes) => shelf::put(path, &bytes).map_err(|why| format!("The cover could not be kept: {why}.")),
                None => {
                    none = true;
                    Err("Nobody has a cover of it.".to_string())
                }
            }
        });
        match came {
            Ok(()) => piece(&dir.join(&name), None).unwrap_or_else(|_| nothing()),
            Err(why) => refused(if none { 404 } else { 502 }, &why),
        }
    }

    /// The cover itself, for a page to work out its colours from.
    pub fn bytes(&self, server: &Server, path: &str) -> Result<Vec<u8>, String> {
        let answer = self.answer(server, path);
        if answer.status == 200 { Ok(answer.body) } else { Err(String::from_utf8_lossy(&answer.body).into_owned()) }
    }
}

/// True for a path that is answered here.
pub fn is_sleeve(path: &str) -> bool {
    path.starts_with("/sleeve/")
}

/// A cover is kept under MusicBrainz's id of the album and the cover's width, or under Atlas's id of the playlist and the mark
/// that changes with the cover: "am2-v67a1.jpg". Nothing else is ever asked for or written.
fn is_a_cover(name: &str) -> bool {
    name.strip_suffix("-500.jpg").or_else(|| name.strip_suffix("-1200.jpg")).is_some_and(is_an_id) || is_a_lists(name)
}

fn is_a_lists(name: &str) -> bool {
    let plain = |text: &str, most: usize| (1..=most).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    let parts = name.strip_suffix(".jpg").and_then(|name| name.rsplit_once("-v"));
    parts.is_some_and(|(id, turn)| plain(id, 64) && plain(turn, 20))
}

/// MusicBrainz's ids: 8-4-4-4-12 small hex digits.
pub(crate) fn is_an_id(text: &str) -> bool {
    text.len() == 36 && text.bytes().enumerate().all(|(at, byte)| if matches!(at, 8 | 13 | 18 | 23) { byte == b'-' } else { matches!(byte, b'0'..=b'9' | b'a'..=b'f') })
}

/// All Atlas has for the Wishlist page, for `told` to put in words: `{releases, wants, mine}`. `mine` has the artists with
/// albums in the library: `{MusicBrainz's id: Navidrome's id for the artist, or null}`.
pub fn ask(server: &Server, credits: &Credits) -> Result<Json, String> {
    let (releases, wants) = (atlas::get(server, "/api/releases")?, atlas::get(server, "/api/wants")?);
    if !releases["groups"].is_array() || !wants["items"].is_array() {
        return Err("Atlas answered, but not with a wishlist.".to_string());
    }
    Ok(json!({"releases": releases, "wants": wants, "mine": credits.artists(server).unwrap_or_default()}))
}

/// The wishlist and the releases, for the Inbox page, out of what `ask` came back with:
/// `{count, coming, fresh, guests, singles, ignored, wants, arrived, hunting, looked, looking}`. `count` is what stands beside
/// the names of the tabs: `{wanted, releases, arrived}`.
///
/// `coming` is what has its day still ahead, the next one first. The others are new, the newest first: `fresh` the albums
/// and EPs of the library's own artists, `guests` those of whoever else is on its songs, `singles` those of its own artists
/// whose song is not here yet. Each is `{id, title, artist, artist_id, kind, type, year, day, far, album, wanted}`: `day` is
/// when, `far` how far off that is, `album` Navidrome's id when it is in the library, and `wanted` its place on the
/// wishlist. An album with its day ahead may have an `album` already: some of its songs are out.
///
/// `wants` is what has not come yet: `{id, kind, title, artist, list, line, quiet, stands, far, retry, sleeve, album, again}`. What
/// waits in the Inbox is first, then what is on its way, then the last one added. `list` is whose it is to find: "theirs"
/// for deepcrate, "mine" for what somebody finds by hand, "clean" for a clean copy deepcrate looks for. `stands` is "here"
/// in the Inbox, "moving" on its way, "wrong" when it did not come, else empty. `far` is how much of it is here, from 0 to
/// 1, `retry` whether deepcrate can be told to look once more, and `again` what puts it back once it is taken off. It is
/// `quiet` when `line` says no more than since when it is on the list.
///
/// `arrived` is what came, the last one first: `{id, kind, title, artist, album, day, came, when}`, where `when` is the
/// stretch of time it belongs to: "The last 7 days", "December".
pub fn told(all: &Json, now: Now) -> Json {
    let today = now.day_of(now.time);
    let mine = all["mine"].as_object().filter(|mine| !mine.is_empty());
    let (mut coming, mut fresh, mut guests, mut singles, mut ignored) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // The day each wanted album comes out, by its place on the wishlist.
    let mut ahead: HashMap<&str, String> = HashMap::new();
    for one in all["releases"]["groups"].as_array().into_iter().flatten() {
        let Some(date) = one["date"].as_str().and_then(Date::read) else { continue };
        let first = date.first();
        let (still_ahead, is_new) = (first > today, first <= today && first >= today - NEW && date.month.is_some());
        let is_here = one["song"] == true;
        if !(still_ahead || is_new) || is_here {
            continue;
        }
        let whose = one["arids"].as_array().into_iter().flatten().filter_map(Value::as_str).find_map(|id| mine?.get(id));
        let mut card = a_release(one);
        let (day, far) = date.told(today);
        card["day"] = day.into();
        card["far"] = far.into();
        card["artist_id"] = whose.cloned().unwrap_or_default();
        let is_mine = whose.is_some() || mine.is_none();
        let is_single = one["type"] == "single";
        if one["ignored"] == true {
            if is_mine || !is_single {
                ignored.push((first, card));
            }
        } else if still_ahead {
            if let Some(id) = one["wanted"].as_str() {
                ahead.insert(id, date.in_a_sentence(today));
            }
            coming.push((first, card));
        } else if !is_single {
            if is_mine { &mut fresh } else { &mut guests }.push((first, card));
        } else if is_mine && one["owned"].is_null() {
            singles.push((first, card));
        }
    }
    coming.sort_by_key(|(first, _)| *first);
    let cards = |mut some: Vec<(i64, Json)>, newest_first: bool| -> Vec<Json> {
        if newest_first {
            some.sort_by_key(|(first, _)| Reverse(*first));
        }
        some.into_iter().map(|(_, card)| card).collect()
    };

    let hunting = all["wants"]["deepcrate"]["on"] == true && all["wants"]["deepcrate"]["paused"] != true;
    let (mut wants, mut arrived) = (Vec::new(), Vec::new());
    for one in all["wants"]["items"].as_array().into_iter().flatten() {
        let added = one["added"].as_str().and_then(a_time).unwrap_or(0);
        let day = ahead.get(one["id"].as_str().unwrap_or_default());
        let mut card = json!({"id": one["id"], "kind": one["kind"], "title": one["title"], "artist": one["artist"]});
        if one["have"].is_null() {
            let (is_mine, is_clean) = (one["hold"] == true, one["why"] == "replace");
            let (stands, said) = how_it_stands(&one["dl"], hunting && !is_mine, now);
            let mut quiet = false;
            let words = if let Some(said) = said.filter(|_| stands == "here" || day.is_none() && !(is_clean && stands.is_empty())) {
                said
            } else if is_clean {
                let what = one["note"].as_str().and_then(|note| note.strip_prefix("Clean copy: ")).unwrap_or_default();
                if what.is_empty() { "A clean copy".to_string() } else { format!("A clean copy. {what}") }
            } else if let Some(day) = day {
                format!("Comes out {day}")
            } else {
                quiet = true;
                format!("Added {}", in_a_sentence(&Date::of(now.day_of(added)).told(today).0))
            };
            card["line"] = words.into();
            card["quiet"] = quiet.into();
            card["list"] = if is_mine { "mine" } else if is_clean { "clean" } else { "theirs" }.into();
            card["stands"] = stands.into();
            card["far"] = one["dl"]["pct"].as_f64().filter(|_| stands == "moving").map(|percent| (percent / 100.0).clamp(0.0, 1.0)).into();
            card["retry"] = (hunting && !is_mine && one["dl"]["retry"].is_string()).into();
            card["year"] = one["year"].clone();
            card["sleeve"] = one["mbid"].as_str().filter(|id| is_an_id(id) && one["kind"] == "album").into();
            card["album"] = one["was"].clone();
            card["again"] = again(one);
            let first = match stands {
                "here" => 2 * AHEAD,
                "moving" => AHEAD,
                _ => 0,
            };
            wants.push((added + first, card));
        } else if let Some(came) = one["came"].as_i64().filter(|came| day.is_none() && one["nd"].is_string() && came + SOONER >= added) {
            card["album"] = one["nd"].clone();
            card["day"] = Date::of(now.day_of(came)).told(today).0.into();
            card["came"] = came.into();
            card["when"] = stretch(now.day_of(came), today).into();
            arrived.push((came, card));
        }
    }
    let count = json!({"wanted": wants.len(), "releases": coming.len() + fresh.len(), "arrived": arrived.len()});
    let looking = all["releases"]["running"] == true;
    json!({
        "count": count, "coming": cards(coming, false), "fresh": cards(fresh, true), "guests": cards(guests, true), "singles": cards(singles, true), "ignored": cards(ignored, true),
        "wants": cards(wants, true), "arrived": cards(arrived, true), "hunting": hunting,
        "looked": looked(all["releases"]["ts"].as_i64().unwrap_or(0), now.time), "looking": looking,
    })
}

/// What is `fresh` in `told` and not in the library, each with the day it came out.
pub(crate) fn out_lately(all: &Json, now: Now) -> Vec<(i64, Json)> {
    let groups = all["releases"]["groups"].as_array().into_iter().flatten();
    let days: HashMap<&str, i64> = groups.filter(|one| one["owned"].is_null() && one["nd"].is_null()).filter_map(|one| Some((one["mbid"].as_str()?, one["date"].as_str().and_then(Date::read)?.first()))).collect();
    told(all, now)["fresh"].as_array().into_iter().flatten().filter_map(|one| Some((*days.get(one["id"].as_str()?)?, one.clone()))).collect()
}

/// A day as it stands after "out": "today", "3 days ago", "December 3".
pub(crate) fn on_the_day(day: i64, today: i64) -> String {
    Date::of(day).in_a_sentence(today)
}

/// How a download stands, for a mark beside it, and in words. While deepcrate has nothing to do with it (`with_them` is
/// false), only what became of a download that came in is told.
pub(crate) fn how_it_stands(download: &Value, with_them: bool, now: Now) -> (&'static str, Option<String>) {
    let state = download["state"].as_str().unwrap_or_default();
    let stands = match state {
        "inbox" => "here",
        "searching" | "queued" | "downloading" | "checking" => "moving",
        "failed" | "lost" | "partial" | "stuck" | "held" | "gone" => "wrong",
        _ => "",
    };
    let said = match state {
        "inbox" => Some("Waits in your Inbox".to_string()),
        "dropped" => Some("You deleted its download in the Inbox".to_string()),
        _ if with_them || state == "imported" => download["label"].as_str().map(|said| {
            let when = download["at"].as_f64().map(|at| in_a_sentence(&now.since(at as i64))).unwrap_or_default();
            said.replace("{when}", &when).replace("  ", " ")
        }),
        _ => return ("", None),
    };
    (stands, said)
}

/// The stretch of time a day belongs to, both as days since January 1, 1970: "The last 7 days", then its month.
fn stretch(day: i64, today: i64) -> String {
    if today - day < 7 {
        return "The last 7 days".to_string();
    }
    let date = Date::of(day);
    let month = MONTHS[date.month.unwrap_or(1) as usize - 1];
    if date.year == Date::of(today).year { month.to_string() } else { format!("{month} {}", date.year) }
}

/// What an artist (the name, and Navidrome's ids of the albums) put out that is not in the library, from MusicBrainz by way
/// of Atlas, the newest first: `{albums, others, singles}`, each as in `told`, with the year for its day. `others` is what
/// was played live, demos, remixes and collections. Null when Atlas does not know who the artist is.
pub fn missing(server: &Server, credits: &Credits, name: &str, albums: &[String]) -> Result<Json, String> {
    let Some(id) = credits.id_of(server, name, albums)?.filter(|id| is_an_id(id)) else { return Ok(Json::Null) };
    let all = atlas::get(server, &format!("/api/mb/artist/{id}/albums"))?;
    let (mut full, mut others, mut singles) = (Vec::new(), Vec::new(), Vec::new());
    for one in all["groups"].as_array().ok_or("Atlas answered, but with no albums.")? {
        if !one["owned"].is_null() || one["song"] == true {
            continue;
        }
        let mut card = a_release(one);
        card["day"] = one["year"].clone();
        let kinds: Vec<&str> = one["secondary"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let list = match one["type"].as_str() {
            Some("single") => &mut singles,
            _ if kinds.iter().all(|kind| matches!(*kind, "soundtrack" | "mixtape/street")) => &mut full,
            _ => &mut others,
        };
        list.push(card);
    }
    for list in [&mut full, &mut others, &mut singles] {
        list.sort_by_key(|card| Reverse(card["year"].as_str().unwrap_or_default().to_string()));
    }
    Ok(json!({"albums": full, "others": others, "singles": singles}))
}

/// How many of an artist's best known songs a page is told, and how many of them are asked for at a time.
const TOP: usize = 20;
const TOP_AT_ONCE: usize = 5;
/// Atlas asks ListenBrainz for an artist's songs the first time, and gives it 12 seconds.
const TOP_PATIENCE: Duration = Duration::from_secs(20);

/// An artist's best known songs, the best known first: `{songs}`. One that is in the library is `{song}`, told as on every
/// page. One that is not is `{release}`, `{id, title, artist, of, kind, wanted}`: `of` is its album's name, `id` the
/// recording's, and `wanted` its place on the wishlist. Null where nobody can say: Atlas has no token for ListenBrainz yet,
/// or does not know who the artist is.
pub fn top(server: &Server, credits: &Credits, name: &str, albums: &[String]) -> Result<Json, String> {
    let Some(id) = credits.id_of(server, name, albums)?.filter(|id| is_an_id(id)) else { return Ok(Json::Null) };
    let (status, all) = Who::Atlas.asked(server, &format!("/api/topsongs/{id}"), TOP_PATIENCE)?;
    match status {
        200 => {}
        404 | 409 => return Ok(Json::Null),
        _ => return Err(Who::Atlas.refused(status, &all)),
    }
    let all: Vec<&Value> = all["songs"].as_array().ok_or("Atlas answered, but with no songs.")?.iter().take(TOP).collect();
    let row = |one: &Value| match one["nd"].as_str().filter(|id| !id.is_empty()) {
        // One that is gone from the library since is left out: Atlas knows it soon.
        Some(id) => server.song(id).ok().map(|song| json!({"song": browse::a_song(&song)})),
        None => one["title"].as_str().filter(|title| !title.is_empty()).map(|title| {
            let mbid = one["mbid"].as_str().filter(|id| is_an_id(id));
            json!({"release": {"id": mbid, "title": title, "artist": one["artist"], "of": one["album"], "kind": "song", "wanted": one["wanted"].as_str()}})
        }),
    };
    let mut songs = Vec::new();
    for few in all.chunks(TOP_AT_ONCE) {
        songs.extend(std::thread::scope(|scope| few.iter().map(|one| scope.spawn(|| row(one))).collect::<Vec<_>>().into_iter().filter_map(|told| told.join().ok().flatten()).collect::<Vec<_>>()));
    }
    Ok(json!({"songs": songs}))
}

/// Puts something on the wishlist: a release as in `told`, or the `again` of something that was on it. Comes back with its
/// place there. Something that is on it already keeps the place it has.
pub fn want(server: &Server, what: &Json) -> Result<Json, String> {
    let mut body = again(what);
    if !matches!(what["kind"].as_str(), Some("album" | "song")) {
        body["kind"] = "album".into();
    }
    if body["source"].is_null() {
        body["source"] = "releases".into();
    }
    body["action"] = "add".into();
    body["mbid"] = what["mbid"].as_str().or(what["id"].as_str()).filter(|id| is_an_id(id)).into();
    let answer = atlas::tell(server, "/api/wants", &body)?;
    answer["item"]["id"].as_str().map(|id| json!({"id": id})).ok_or_else(|| "Atlas did not say what became of it.".to_string())
}

/// Where songs that are not in the library stand on the wishlist, each `{artist, title}`: a list as long, with the place of each
/// there, or null. It is for the bookmarks on a list that stands already. One that came in since is not wanted any more.
pub fn wanted(server: &Server, songs: &[Json]) -> Result<Json, String> {
    let all = atlas::get(server, "/api/wants")?;
    let named = |one: &Value| ["artist", "title"].map(|part| letters(one[part].as_str().unwrap_or_default()));
    let still = all["items"].as_array().ok_or("Atlas answered, but not with a wishlist.")?.iter().filter(|one| one["kind"] == "song" && one["have"].is_null());
    let places: HashMap<[String; 2], &Value> = still.map(|one| (named(one), &one["id"])).collect();
    Ok(songs.iter().map(|song| places.get(&named(song)).map_or(Json::Null, |place| (*place).clone())).collect())
}

/// Takes something off the wishlist, by its place there.
pub fn unwant(server: &Server, id: &str) -> Result<Json, String> {
    atlas::tell(server, "/api/wants", &json!({"action": "remove", "id": id})).map(|_| Json::Null)
}

/// Keeps something on the wishlist from deepcrate, for somebody to find by hand (`mine`), or has deepcrate look for it.
pub fn hand_over(server: &Server, id: &str, mine: bool) -> Result<Json, String> {
    atlas::tell(server, "/api/wants", &json!({"action": "hold", "id": id, "on": mine})).map(|_| Json::Null)
}

/// Has deepcrate look once more for something that did not come. This reaches other people on Soulseek.
pub fn try_again(server: &Server, id: &str) -> Result<Json, String> {
    atlas::tell(server, "/api/wants", &json!({"action": "retry", "id": id})).map(|answer| json!({"said": answer["msg"]}))
}

/// Leaves a release out of what is new from now on, here and on Atlas's own pages, or no longer.
pub fn ignore(server: &Server, what: &Json, on: bool) -> Result<Json, String> {
    let action = if on { "ignore" } else { "unignore" };
    atlas::tell(server, "/api/releases", &json!({"action": action, "mbid": what["id"], "artist": what["artist"], "title": what["title"]})).map(|_| Json::Null)
}

/// Has Atlas look for new releases now. It takes a couple of minutes.
pub fn look_again(server: &Server) -> Result<Json, String> {
    atlas::tell(server, "/api/releases", &json!({"action": "check"})).map(|_| Json::Null)
}

fn a_release(one: &Value) -> Json {
    let year = one["year"].as_str().or(one["date"].as_str()).map(|date| date.chars().take(4).collect::<String>());
    json!({
        "id": one["mbid"].as_str().filter(|id| is_an_id(id)), "title": one["title"], "artist": one["artist"], "kind": kind_of(one), "type": one["type"], "year": year,
        "album": one["nd"], "wanted": one["wanted"],
    })
}

/// "Album", "EP", "Live album", "Remix single", "Soundtrack".
fn kind_of(one: &Value) -> String {
    let main = match one["type"].as_str() {
        Some("album") => "album",
        Some("ep") => "EP",
        Some("single") => "single",
        _ => "release",
    };
    let first = one["secondary"].as_array().and_then(|kinds| kinds.first()).and_then(Value::as_str);
    match first {
        None => capital(main),
        Some("mixtape/street") => "Mixtape".to_string(),
        Some("dj-mix") => "DJ mix".to_string(),
        Some(one @ ("soundtrack" | "compilation")) => capital(one),
        Some(one) => format!("{} {main}", capital(one)),
    }
}

/// What Atlas needs to put something on the wishlist.
fn again(one: &Value) -> Json {
    ["kind", "artist", "title", "album", "year", "mbid", "type", "source", "note", "why", "ref", "link", "hold"].iter().filter(|name| !one[**name].is_null()).map(|name| (name.to_string(), one[*name].clone())).collect::<serde_json::Map<_, _>>().into()
}

/// A day or a time the way it stands in a sentence: "today" and "an hour ago", but "Friday" and "April 9".
pub(crate) fn in_a_sentence(day: &str) -> String {
    if matches!(day, "Today" | "Tomorrow" | "Yesterday" | "Just now" | "A minute ago" | "An hour ago") { day.to_lowercase() } else { day.to_string() }
}

/// When Atlas last looked for new releases, in words.
fn looked(then: i64, now: i64) -> String {
    let hours = (now - then).max(0) / 3600;
    match hours {
        _ if then == 0 => "Atlas has not looked for new releases yet".to_string(),
        0 => "Atlas looked less than an hour ago".to_string(),
        1 => "Atlas looked an hour ago".to_string(),
        2..48 => format!("Atlas looked {hours} hours ago"),
        _ => format!("Atlas looked {} days ago", hours / 24),
    }
}

/// A date as MusicBrainz has it: a year, a month of it, or a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Date {
    year: i64,
    month: Option<i64>,
    day: Option<i64>,
}

impl Date {
    /// "2027", "2027-04" or "2027-04-09", when there is such a day.
    fn read(text: &str) -> Option<Date> {
        let mut parts = text.split('-').map(|part| if part.bytes().all(|byte| byte.is_ascii_digit()) { part.parse::<i64>().ok() } else { None });
        let date = Date { year: parts.next()??, month: parts.next().map_or(Some(None), |month| month.map(Some))?, day: parts.next().map_or(Some(None), |day| day.map(Some))? };
        let whole = Date { month: date.month.or(Some(1)), day: date.day.or(Some(1)), ..date };
        ((1..10_000).contains(&date.year) && parts.next().is_none() && Date::of(date.first()) == whole).then_some(date)
    }

    /// The date of a day, given as days since January 1, 1970.
    fn of(day: i64) -> Date {
        let (year, month, of_month) = days::date(day);
        Date { year, month: Some(month + 1), day: Some(of_month) }
    }

    /// Its first day, as days since January 1, 1970.
    fn first(self) -> i64 {
        days::day(self.year, self.month.unwrap_or(1) - 1, self.day.unwrap_or(1))
    }

    /// The date as it stands after "comes out": "today", "Friday", "April 9", "in April 2027".
    fn in_a_sentence(self, today: i64) -> String {
        let day = self.told(today).0;
        if self.day.is_some() { in_a_sentence(&day) } else { format!("in {day}") }
    }

    /// The date in words, and how far ahead it is, where that says more: "Friday" and "in 3 days", "April 9" and
    /// "in 108 days", "Yesterday", "5 days ago", "April 2027".
    fn told(self, today: i64) -> (String, String) {
        let Some(month) = self.month.and_then(|month| MONTHS.get(month as usize - 1)) else { return (self.year.to_string(), String::new()) };
        let Some(day) = self.day else { return (format!("{month} {}", self.year), String::new()) };
        let first = self.first();
        let off = first - today;
        let date = if off.abs() > FAR { format!("{month} {day}, {}", self.year) } else { format!("{month} {day}") };
        match off {
            0 => ("Today".to_string(), String::new()),
            1 => ("Tomorrow".to_string(), String::new()),
            -1 => ("Yesterday".to_string(), String::new()),
            2..=6 => (DAYS[days::weekday(first) as usize].to_string(), format!("in {off} days")),
            -6..=-2 => (format!("{} days ago", -off), String::new()),
            7.. => (date, format!("in {off} days")),
            _ => (date, String::new()),
        }
    }
}

/// "2026-12-19T00:49:30Z" as seconds since 1970.
fn a_time(text: &str) -> Option<i64> {
    let (date, clock) = text.split_once('T')?;
    let mut parts = clock.trim_end_matches('Z').split(':').map(|part| part.get(..2).and_then(|part| part.parse::<i64>().ok()));
    let (hours, minutes, seconds) = (parts.next()??, parts.next()??, parts.next().flatten().unwrap_or(0));
    Some(Date::read(date)?.first() * 86_400 + hours * 3600 + minutes * 60 + seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_as_a_calendar_does() {
        assert_eq!([Date::read("1970-01-01").unwrap().first(), Date::read("2026-12-22").unwrap().first(), Date::read("1969-12-31").unwrap().first()], [0, 20_809, -1]);
        for day in (-200_000..200_000).step_by(37) {
            assert_eq!(Date::of(day).first(), day);
        }
        assert_eq!(["2026-02-29", "2028-02-29", "2026-13-01", "2026-00-01", "2026-4-x", "", "2026-01-01-01", "+2026", "20-1-1-", "2026-", "2026-09", "2026"].map(|text| Date::read(text).is_some()), [false, true, false, false, false, false, false, false, false, false, true, true]);
        assert_eq!(a_time("2026-12-19T00:49:30Z"), Some(1_797_641_370));
        assert_eq!(["", "2026-12-19", "2026-12-19T", "2026-12-19Tab:cd"].map(a_time), [None; 4]);
    }

    #[test]
    fn a_day_is_told_from_where_we_are() {
        // A Tuesday.
        let today = Date::read("2026-12-22").unwrap().first();
        let told = |date: &str| Date::read(date).unwrap().told(today);
        for (date, day, far) in [
            ("2026-12-22", "Today", ""), ("2026-12-23", "Tomorrow", ""), ("2026-12-21", "Yesterday", ""), ("2026-12-25", "Friday", "in 3 days"), ("2026-12-28", "Monday", "in 6 days"),
            ("2026-12-29", "December 29", "in 7 days"), ("2027-04-09", "April 9", "in 108 days"), ("2028-01-15", "January 15, 2028", "in 389 days"), ("2026-12-16", "6 days ago", ""),
            ("2026-12-15", "December 15", ""), ("2025-01-02", "January 2, 2025", ""), ("2027-04", "April 2027", ""), ("2027", "2027", ""),
        ] {
            assert_eq!(told(date), (day.to_string(), far.to_string()), "{date}");
        }
    }

    #[test]
    fn what_came_belongs_to_a_stretch_of_time() {
        let day = |date: &str| Date::read(date).unwrap().first();
        for (came, when) in [("2026-01-09", "The last 7 days"), ("2026-01-03", "The last 7 days"), ("2026-01-02", "January"), ("2025-12-31", "December 2025"), ("2025-01-20", "January 2025")] {
            assert_eq!(stretch(day(came), day("2026-01-09")), when, "{came}");
        }
    }

    #[test]
    fn a_cover_is_only_asked_for_by_an_id_and_a_size() {
        let id = "0f1ec7e0-5b79-4825-8865-f759630c4129";
        assert!(is_a_cover(&format!("{id}-500.jpg")) && is_a_cover(&format!("{id}-1200.jpg")));
        for name in [format!("{id}-250.jpg"), format!("{id}.jpg"), format!("{}-500.jpg", id.to_uppercase()), "../../../etc/passwd-500.jpg".into(), format!("{}/-500.jpg", &id[..35]), format!("0{id}-500.jpg"), "-500.jpg".into()] {
            assert!(!is_a_cover(&name), "{name}");
        }
    }
}
