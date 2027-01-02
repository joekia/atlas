//! What is wrong with the library: songs that skip or end too early, albums with songs missing, albums that are there
//! twice, and whatever else Library Doctor comes upon.
//!
//! Doctor plays every file through at night and compares the library with beets, Navidrome and MusicBrainz (`api_state` in
//! its `doctor/library_doctor.py`). Here what it found is sorted by album and put in words, each with what can be done about
//! it. A page shows the keys as they are given and sends back the `what` of the one that was pressed. Nothing is ever done
//! to a file without a press, and what goes to Doctor's trash can be put back.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::asking::Asking;
use crate::atlas::{self, Who};
use crate::browse::{self, Json, counted};
use crate::inbox::{Back, have_doctor, in_a_line, in_navidrome, in_the_trash, in_words, number, plural, quality, size, songs, text, time, whole};
use crate::repair;
use crate::shelf::held;
use crate::subsonic::{AlbumOrder, Server};
use crate::wishes::Now;

pub(crate) const PATIENCE: Duration = Duration::from_secs(20);
/// Doctor may be reading the whole library first.
const LONG: Duration = Duration::from_secs(60);
/// How long what Doctor found is used again: it takes Doctor a second to tell all of it. While it plays files through, and
/// right after it was asked to, it is asked more often.
const FRESH: Duration = Duration::from_secs(60);
const RUNNING: Duration = Duration::from_secs(4);
/// How long the count is good for where nothing but the count is shown.
const COUNTED: Duration = Duration::from_secs(600);
/// How long Doctor has to begin after it was asked to look through everything.
const BEGINS: Duration = Duration::from_secs(20);
/// How long Navidrome's list of albums is used again, how many come at once, and how often it is asked for more.
pub(crate) const ALBUMS: Duration = Duration::from_secs(300);
/// The same for the page of a download: an import there makes an album come, or go for another one.
pub const ALBUMS_NOW: Duration = Duration::from_secs(5);
const AT_ONCE: usize = 500;
const PAGES: usize = 40;
/// How many rows a part has at most, and how many things of the trash.
const ROWS: usize = 40;
const OUT: usize = 12;
/// How many songs an album may have for each of them to be shown as a square.
const SQUARES: u64 = 60;

/// What is kept between two askings.
#[derive(Default)]
pub struct Fixes {
    token: Mutex<Option<String>>,
    found: Mutex<Option<Found>>,
    /// Another turn with each press: what Doctor told before it is old.
    doctor: Asking,
    /// Navidrome's albums, when they came, and the turn they were asked in.
    albums: Mutex<Option<(Instant, u64, Json)>>,
    navidrome: Asking,
    began: Mutex<Option<Instant>>,
    /// The last good answer of each of the smaller ones (`Fixes::or_last`).
    last: Mutex<BTreeMap<&'static str, Json>>,
}

/// What Doctor told, with when, the turn it was asked in, and what it had done last by then.
struct Found {
    asked: Instant,
    turn: u64,
    after: Option<String>,
    state: Value,
}

fn doctor(server: &Server, path: &str, patience: Duration) -> Result<Value, String> {
    Who::Doctor.asked(server, path, patience).and_then(|(status, answer)| if status == 200 { Ok(answer) } else { Err(Who::Doctor.refused(status, &answer)) })
}

impl Fixes {
    /// All there is for the page, for `told` to put in words.
    pub fn ask(&self, server: &Server) -> Result<Json, String> {
        let (inbox, bin, repairs) = thread::scope(|all| {
            let bin = all.spawn(|| doctor(server, "/api/bin", PATIENCE).ok());
            let repairs = all.spawn(|| repair::all(server));
            (doctor(server, "/api/inbox", PATIENCE).ok(), bin.join().ok().flatten(), repairs.join().ok().flatten())
        });
        let (inbox, bin, repairs) = (self.or_last("inbox", inbox), self.or_last("bin", bin), self.or_last("repairs", repairs));
        // Something it was at is done: then the library is another one.
        let after = Some(inbox["recent"].to_string());
        let began = held(&self.began).is_some_and(|at| at.elapsed() < BEGINS);
        let state = self.state(server, after, |found, after| found.asked.elapsed() < if began || found.state["run"]["running"] == true { RUNNING } else { FRESH } && (found.after.is_none() || found.after == *after))?;
        let albums = if state["albums"].as_object().is_some_and(|albums| !albums.is_empty()) { self.albums(server, ALBUMS) } else { json!([]) };
        Ok(json!({"state": state, "bin": bin["batches"], "inbox": inbox, "albums": albums, "began": began, "repairs": repairs}))
    }

    /// What one of them told, or what it told last when it does not answer: a song must not lose its repair for that, nor the
    /// page what was taken out.
    fn or_last(&self, name: &'static str, told: Option<Json>) -> Json {
        let mut last = held(&self.last);
        if let Some(told) = told {
            last.insert(name, told);
        }
        last.get(name).cloned().unwrap_or_default()
    }

    /// How many albums need a fix, for where only the number is shown: `{count}`.
    pub fn count(&self, server: &Server) -> Result<Json, String> {
        self.state(server, None, |found, _| found.asked.elapsed() < COUNTED).map(|state| json!({"count": needs(&state)}))
    }

    /// What Doctor told last, or, when that is not `good` any more, what it tells now.
    fn state(&self, server: &Server, after: Option<String>, good: impl Fn(&Found, &Option<String>) -> bool) -> Result<Value, String> {
        let known = || held(&self.found).as_ref().filter(|found| found.turn == self.doctor.turn() && good(found, &after)).map(|found| found.state.clone());
        self.doctor.once(known, || {
            let turn = self.doctor.turn();
            let mut state = doctor(server, "/api/state", LONG)?;
            // It is not for a page.
            if let Some(token) = state.as_object_mut().and_then(|state| state.remove("token")) {
                *held(&self.token) = token.as_str().map(str::to_string);
            }
            *held(&self.found) = Some(Found { asked: Instant::now(), turn, after: after.clone(), state: state.clone() });
            Ok(state)
        })
    }

    /// Every album Navidrome has, as of no longer than `good` ago. Without an answer they stay the ones they were, or there are
    /// none: then a card has no cover and does not open. `inbox::review` finds in it what of a folder is here already.
    pub fn albums(&self, server: &Server, good: Duration) -> Json {
        let known = || held(&self.albums).as_ref().filter(|(asked, turn, _)| *turn == self.navidrome.turn() && asked.elapsed() < good).map(|(.., albums)| albums.clone());
        let asked = self.navidrome.once(known, || {
            let (turn, mut all) = (self.navidrome.turn(), Vec::new());
            for page in 0..PAGES {
                let some = server.albums(AlbumOrder::ByName, AT_ONCE, page * AT_ONCE).map_err(browse::in_words)?;
                let last = some.len() < AT_ONCE;
                all.extend(some.into_iter().map(|album| json!({"id": album.id, "name": album.name, "artist": album.artist, "year": album.year, "songs": album.song_count, "cover": album.cover_art})));
                if last {
                    break;
                }
            }
            let all = Json::from(all);
            *held(&self.albums) = Some((Instant::now(), turn, all.clone()));
            Ok(all)
        });
        asked.unwrap_or_else(|_| held(&self.albums).as_ref().map_or_else(|| json!([]), |(.., albums)| albums.clone()))
    }

    /// The albums are others than they were: one has another number.
    pub fn anew(&self) {
        *held(&self.albums) = None;
    }

    /// Has something done. `what` is the one `told` gave with the key. Comes back with `{said, undo}`, where `undo` is another
    /// `what` that takes it back, when there is one.
    pub fn tell(&self, server: &Server, what: &Json) -> Result<Json, String> {
        let (aid, id, key) = (&what["aid"], &what["id"], &what["key"]);
        let act = what["act"].as_str().unwrap_or_default();
        let mut undo = Json::Null;
        let mut body = match act {
            // Everything on an album at once.
            "fine" => json!({"op": "album_fine", "aid": aid}),
            // One thing on it, a pair of songs, or two copies that both stay.
            "fine-one" => {
                undo = json!({"act": "unfine", "keys": [key]});
                json!({"op": "ignore", "key": key})
            }
            "fine-songs" => json!({"op": "file_ok", "ids": what["ids"]}),
            "unfine" => json!({"op": "unignore", "keys": what["keys"]}),
            "clean" => json!({"op": "want_clean", "aid": aid}),
            "unclean" => {
                atlas::tell(server, "/api/wants", &json!({"action": "remove", "ref": format!("a{}", number(aid))}))?;
                self.doctor.anew();
                return Ok(json!({"said": "", "undo": null}));
            }
            "cover" => json!({"op": "cover_add", "aid": aid}),
            "keep" => json!({"op": "keep_album", "key": key, "id": id, "merge": what["merge"] == true}),
            "fixed" => {
                undo = json!({"act": "reopen", "id": id});
                json!({"op": "report_fixed", "id": id})
            }
            "reopen" => json!({"op": "report_reopen", "id": id}),
            // `others` are the same song: Doctor leaves the last one of them alone.
            "out" => json!({"op": "trash_item", "id": id, "others": what["others"]}),
            "off" => json!({"op": "forget_item", "id": id}),
            "out-path" => json!({"op": "trash_path", "path": what["path"]}),
            "let-in" => json!({"op": "intake_release", "id": id}),
            "want-held" => json!({"op": "want_held", "id": id}),
            "out-held" => json!({"op": "intake_trash", "id": id}),
            "send" => json!({"op": "intake_stuck_send", "name": what["name"]}),
            "out-stuck" => json!({"op": "intake_stuck_trash", "name": what["name"]}),
            "ghost" => json!({"op": "nd_remove", "id": id}),
            "ghosts" => return self.take_off(server, &what["ids"]),
            "rescan" => json!({"op": "nd_rescan"}),
            "check" => json!({"op": "health_run"}),
            // Atlas's part of a repair. How it stands comes with the page.
            "repair-search" | "repair-get" | "repair-stop" => return repair::tell(server, &act["repair-".len()..], what).map(|()| json!({"said": "", "undo": null})),
            "repair-put" => {
                undo = json!({"act": "repair-undo", "song": what["song"], "at": what["at"]});
                json!({"op": "repair_put", "song": what["song"]})
            }
            "repair-undo" => json!({"op": "repair_undo", "song": what["song"]}),
            "repair-away" => json!({"op": "repair_away", "song": what["song"]}),
            _ => return Err("Doctor does not know how to do that.".to_string()),
        };
        let answer = have_doctor(server, &self.token, &mut body);
        // Also when it could not: then what is on show is likely to be of before.
        self.doctor.anew();
        let answer = answer?;
        if act == "check" {
            *held(&self.began) = Some(Instant::now());
        }
        if matches!(act, "keep" | "out" | "off" | "ghost" | "ghosts") {
            self.navidrome.anew();
        }
        if let Some(keys) = answer["undo"]["keys"].as_array().filter(|keys| !keys.is_empty()) {
            undo = json!({"act": "unfine", "keys": keys});
        }
        let said = match act {
            "check" => "Doctor is looking through the library.",
            // The album says so itself from then on, with the key to take it off again.
            "clean" => "",
            _ => text(&answer["msg"]),
        };
        let mut answer = json!({"said": said, "undo": undo});
        if matches!(act, "repair-put" | "repair-undo" | "repair-away") {
            // Its file is another one now, or the new one is gone: for `Playing::swapped`.
            answer["swapped"] = json!({"song": what["song"], "at": if act == "repair-away" { &Json::Null } else { &what["at"] }});
        }
        Ok(answer)
    }

    /// Takes these off Navidrome's list, one by one. Doctor's own way to take all of them off asks Navidrome anew which they are:
    /// then songs may be among them whose folder was only out of reach for a moment, and how often they were played is gone.
    fn take_off(&self, server: &Server, ids: &Json) -> Result<Json, String> {
        let ids = ids.as_array().map_or(&[][..], Vec::as_slice);
        for (gone, id) in ids.iter().enumerate() {
            if let Err(why) = self.tell(server, &json!({"act": "ghost", "id": id})) {
                return Err(if gone == 0 { why } else { format!("Only {gone} of {} went: {why}", ids.len()) });
            }
        }
        Ok(json!({"said": format!("{} {} off Navidrome's list.", songs(ids.len() as u64), if ids.len() == 1 { "is" } else { "are" }), "undo": null}))
    }
}

/// The song on an album that Doctor found something in, as the queue takes it. Navidrome has other numbers for songs than
/// Doctor, so it goes by the place on the album, and by the title where another song is there. With `new`, it is the file that
/// waits to take its place (`repair`).
pub fn hear(server: &Server, song: &Json) -> Result<Json, String> {
    let (_, all) = server.album(text(&song["album"])).map_err(browse::in_words)?;
    let (disc, track, title) = (number(&song["disc"]).max(1), number(&song["track"]), text(&song["title"]).to_lowercase());
    let named = |one: &&crate::subsonic::Song| one.title.to_lowercase().starts_with(&title);
    let placed = |one: &&crate::subsonic::Song| u64::from(one.disc.unwrap_or(1)) == disc && one.track.map(u64::from) == Some(track);
    let found = all.iter().find(|one| placed(one) && named(one)).or_else(|| all.iter().find(named)).or_else(|| all.iter().find(placed));
    let found = found.map(browse::a_song).ok_or("Navidrome does not have this song.")?;
    Ok(if song["new"].is_object() { repair::as_guest(found, &song["new"]) } else { found })
}

// ---- In words

/// A key: what it says, and what is sent back when it is pressed. `sure` is what is asked first: `{question, yes, warning}`.
pub(crate) fn key(words: &str, what: Json) -> Json {
    json!({"words": words, "what": what})
}

pub(crate) fn main_key(words: &str, what: Json) -> Json {
    json!({"words": words, "what": what, "main": true})
}

/// One that asks first. With a `warning`, something goes away by it.
fn asking(words: &str, what: Json, question: String, yes: &str, warning: Option<&str>) -> Json {
    json!({"words": words, "what": what, "danger": warning.is_some(), "sure": {"question": question, "yes": yes, "warning": warning}})
}

/// The key with a bin on it.
fn throwing(words: &str, what: Json, question: String) -> Json {
    let mut key = asking(words, what, question, "Throw it out", Some("Throw it out?"));
    key["sign"] = "bin".into();
    key
}

/// One thing that is wrong with an album.
struct Wrong {
    kind: String,
    /// The key it is marked as fine by, where Doctor has one.
    fine: Option<Json>,
    told: Json,
}

/// How bad it is: the lower, the worse.
fn rank(kind: &str) -> usize {
    ["decode", "short", "report", "missing", "cover", "order", "split", "ndorder", "ndmissing"].iter().position(|one| *one == kind).unwrap_or(9)
}

/// The albums Doctor found something on, each with all of it.
fn wrongs(state: &Value) -> BTreeMap<u64, Vec<Wrong>> {
    let mut all: BTreeMap<u64, Vec<Wrong>> = BTreeMap::new();
    let each = |name: &str| state[name].as_array().into_iter().flatten();
    for one in each("findings") {
        let aid = number(&one["album"]);
        for found in one["found"].as_array().into_iter().flatten() {
            let kind = text(&found["kind"]);
            let items: Vec<&Value> = found["items"].as_array().into_iter().flatten().collect();
            all.entry(aid).or_default().push(a_finding(aid, kind, text(&found["label"]), &items));
        }
    }
    for one in each("incomplete") {
        let aid = number(&one["album"]);
        all.entry(aid).or_default().push(Wrong { kind: "missing".into(), fine: Some(json!({"act": "fine-one", "key": format!("inc:{aid}")})), told: what_is_missing(one) });
    }
    for one in each("reports").filter(|one| one["status"] == "open") {
        let kinds = one["kinds"].as_array().into_iter().flatten().map(|kind| Some(reported(text(kind)).to_string()));
        let told = json!({"words": "You reported it", "note": in_a_line(kinds), "quote": text(&one["note"]), "keys": [key("It is fixed", json!({"act": "fixed", "id": one["id"]}))]});
        all.entry(number(&one["album"])).or_default().push(Wrong { kind: "report".into(), fine: None, told });
    }
    for wrongs in all.values_mut() {
        wrongs.sort_by_key(|one| rank(&one.kind));
    }
    all
}

/// The words Doctor has for what somebody reports.
fn reported(kind: &str) -> &str {
    match kind {
        "decode" => "Skips or cuts out",
        "short" => "Ends too early",
        "missing" => "Songs are missing",
        "cover" => "It has no cover",
        "badcover" => "The wrong cover",
        "order" => "Numbers or order are wrong",
        "titles" => "Titles or names are wrong",
        "split" => "Split up in Navidrome",
        _ => "Something else",
    }
}

fn a_finding(aid: u64, kind: &str, label: &str, items: &[&Value]) -> Wrong {
    let many = items.len() as u64;
    let songs_of = |one: &str, more: &str| format!("{} {}", songs(many), if many == 1 { one } else { more });
    let all_end = |how: &str| !items.is_empty() && items.iter().all(|song| song["ends"] == how);
    let look_again = || json!([key("Have Navidrome look again", json!({"act": "rescan"}))]);
    let (words, note, keys) = match kind {
        "decode" => (songs_of("skips or cuts out", "skip or cut out"), "", json!([])),
        "short" => match (all_end("breaks"), all_end("quiet")) {
            (true, _) => (songs_of("breaks off", "break off"), "", json!([])),
            (_, true) => (songs_of("is shorter than on another edition", "are shorter than on another edition"), "", json!([])),
            _ => (songs_of("ends too early", "end too early"), "", json!([])),
        },
        "cover" => ("It has no cover".to_string(), "Neither in its folder nor in its files.", json!([key("Get one", json!({"act": "cover", "aid": aid}))])),
        "order" => ("The track numbers are off".to_string(), label, json!([])),
        "split" => ("Navidrome shows it as more than one album".to_string(), "", look_again()),
        "ndorder" => ("Navidrome plays it in another order".to_string(), "", look_again()),
        "ndmissing" => (songs_of("is not in Navidrome yet", "are not in Navidrome yet"), "", look_again()),
        _ => (label.to_string(), "", json!([])),
    };
    let is_heard = matches!(kind, "decode" | "short");
    // Only where it can be told from the words which ones they are.
    let rows: Vec<Json> = if is_heard || matches!(kind, "order" | "ndmissing") { items.iter().map(|song| a_song(song, is_heard)).collect() } else { Vec::new() };
    let fine = if is_heard { json!({"act": "fine-songs", "ids": items.iter().map(|song| &song["id"]).collect::<Vec<_>>()}) } else { json!({"act": "fine-one", "key": format!("health:{aid}:{kind}")}) };
    Wrong { kind: kind.to_string(), fine: Some(fine), told: json!({"words": words, "note": note, "songs": rows, "keys": keys}) }
}

/// A song something is wrong with. `spot` is where in it, from 0 to 1, and `ends` says that nothing comes after it. `from` is
/// where to start to hear it, in seconds.
fn a_song(song: &Value, is_heard: bool) -> Json {
    let long = song["length"].as_f64().unwrap_or(0.0);
    let mut told = json!({"id": song["id"], "disc": song["disc"], "track": number(&song["track"]), "title": text(&song["title"]), "words": "", "spot": null, "ends": false, "from": null, "repair": null});
    if !is_heard {
        return told;
    }
    let (mut words, at, ends) = what_is_heard(text(&song["detail"]), long);
    // Doctor listened to its last moment too.
    let of = song["of"].as_f64().unwrap_or(long);
    let clock = |seconds: f64| time(seconds.max(0.0) as u64);
    match (text(&song["ends"]), at) {
        ("breaks", Some(at)) => words = format!("Breaks off at {} of {}", clock(at), clock(of.round())),
        ("quiet", Some(at)) => words = format!("Ends quietly at {}. Another edition runs to {}", clock(at), clock(of.round())),
        _ => {}
    }
    (told["of"], told["quiet"]) = (of.into(), (song["ends"] == "quiet").into());
    told["words"] = words.into();
    told["ends"] = ends.into();
    if let Some(at) = at {
        told["spot"] = (long > 0.0).then(|| (at / long).clamp(0.0, 1.0)).into();
        // Long enough before it to be in the song when it comes.
        told["from"] = (at - if ends { 12.0 } else { 6.0 }).max(0.0).floor().into();
    }
    told
}

/// What Doctor heard in a song, out of its words for it: `(words, the second it is at, whether the song ends there)`.
fn what_is_heard(detail: &str, long: f64) -> (String, Option<f64>, bool) {
    // What ffmpeg said of it stands behind in brackets.
    let detail = detail.split(" (").next().unwrap_or_default().trim();
    let two = |words: &str| words.split_once(" of ").and_then(|(end, of)| Some((end.to_string(), a_clock(end)?, of.to_string())));
    if let Some((end, at, of)) = detail.strip_prefix("Plays ").or_else(|| detail.strip_prefix("Cut off at ")).and_then(two) {
        return (format!("Ends at {end} instead of {of}"), Some(at), true);
    }
    if let Some((_, spots)) = detail.split_once(" of audio at ") {
        let (first, more) = spots.split_once(" and ").map_or((spots, String::new()), |(first, more)| {
            let more = more.split(' ').next().and_then(|count| count.parse::<u64>().ok()).unwrap_or(1);
            (first, if more == 1 { ", and once more".to_string() } else { format!(", and {more} more times") })
        });
        return (format!("Skips at {first}{more}"), a_clock(first), false);
    }
    if detail.starts_with("Cuts out ") {
        return ("Cuts out just before its end".to_string(), Some(long).filter(|long| *long > 0.0), true);
    }
    if detail.starts_with("No audio") {
        return ("Nothing in it can be played".to_string(), None, false);
    }
    (detail.to_string(), None, false)
}

/// "3:58" and "1:02:03" in seconds.
fn a_clock(words: &str) -> Option<f64> {
    words.trim().split(':').try_fold(0.0, |sum, part| part.parse::<f64>().ok().map(|part| sum * 60.0 + part))
}

/// What an album lacks: `squares` has each of its songs, true where it is here, when that is known, and `far` how much of it
/// is here.
fn what_is_missing(one: &Value) -> Json {
    let (have, of) = (number(&one["have"]), number(&one["of"]));
    let titles: Vec<&str> = one["titles"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|title| !title.is_empty()).collect();
    let numbers: Vec<u64> = one["missing"].as_array().into_iter().flatten().filter_map(|n| n.as_u64().or_else(|| n.as_str()?.parse().ok())).collect();
    let discs = number(&one["missingDiscs"]);
    let gone = if of > have { of - have } else { (titles.len() as u64).max(numbers.len() as u64) };
    let all = of.max(have + gone);
    let words = match gone {
        0 => "A part of it is missing".to_string(),
        _ => format!("{gone} of {} {} missing", songs(all), if gone == 1 { "is" } else { "are" }),
    };
    // On an album with more than one disc a number says too little, and so it does when there are not as many as are missing.
    let is_known = discs == 0 && gone > 0 && all <= SQUARES && numbers.len() as u64 == gone && numbers.iter().all(|n| (1..=all).contains(n));
    let names: Vec<String> = match () {
        () if !titles.is_empty() => titles.iter().map(|title| title.to_string()).collect(),
        () if !numbers.is_empty() => vec![format!("{} {}", if numbers.len() == 1 { "Number" } else { "Numbers" }, runs(&numbers))],
        () => Vec::new(),
    };
    let note = match discs {
        0 => String::new(),
        1 => "A whole disc of it is not here.".to_string(),
        _ => format!("{discs} whole discs of it are not here."),
    };
    json!({
        "words": words, "note": note, "names": names, "keys": [], "far": if all > 0 { have as f64 / all as f64 } else { 0.0 },
        "squares": is_known.then(|| (1..=all).map(|n| !numbers.contains(&n)).collect::<Vec<bool>>()),
    })
}

/// "1 to 14, 16, 18 to 21".
fn runs(numbers: &[u64]) -> String {
    let mut numbers = numbers.to_vec();
    numbers.sort_unstable();
    numbers.dedup();
    let runs: Vec<String> = (numbers.chunk_by(|one, next| one + 1 == *next))
        .flat_map(|run| match run {
            [first, .., last] if run.len() > 2 => vec![format!("{first} to {last}")],
            some => some.iter().map(u64::to_string).collect(),
        })
        .collect();
    runs.join(", ")
}

/// "FLAC 24/96", or "FLAC and MP3" where there is more than one kind.
fn kinds_of(album: &Value) -> Option<String> {
    let formats: Vec<&str> = album["formats"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    match formats[..] {
        [] => None,
        [one] => quality(&json!({"format": one, "bitdepth": album["bitdepth"], "samplerate": album["samplerate"]})),
        _ => Some(formats.join(" and ")),
    }
}

/// How many albums need somebody to do something. One that waits for its clean copy does not.
fn needs(state: &Value) -> usize {
    let some = wrongs(state).keys().filter(|aid| state["albums"][aid.to_string()]["wanted"] != true).count();
    some + state["dupes"].as_array().map_or(0, Vec::len)
}

/// The page, out of what `Fixes::ask` came back with: `{fixes, count, about, checking, wrong, albums, copies, parts, out, busy}`.
///
/// `albums` has a card for each album something is wrong with, the worst first: `{key, title, artist, album, cover, facts,
/// wanted, wrongs, keys}`. `album` is Navidrome's id, when it has it. Each of `wrongs` is `{kind, words, note, quote, songs,
/// squares, far, names, keys, fine}`, and each of its songs has `repair`, what can be done about that one (`repair::told`). `copies` has the albums that are there more than once: `{key, title, artist, copies,
/// keys}`. `parts` are the other things, each a list of rows: `{name, title, about, count, keys, rows}`, a row
/// `{key, title, words, lines, keys}`. `out` is what was taken out of the library, for `Inbox::tell` to put back.
///
/// Every key is `{words, what, main, danger, sign, sure}` (see `key`), and its `what` goes to `Fixes::tell`.
pub fn told(all: &Json, now: Now) -> Json {
    let state = &all["state"];
    let run = &state["run"];
    let same_name = |this: &Value| state["albums"].as_object().into_iter().flatten().filter(|(_, other)| other["title"] == this["title"] && other["artist"] == this["artist"]).count() > 1;
    let place = |this: &Value| {
        let named = json!({"album": this["title"], "albumartist": this["artist"], "year": this["year"]});
        let id = in_navidrome(&all["albums"], &named, same_name(this));
        let cover = id.as_ref().and_then(|id| all["albums"].as_array()?.iter().find(|album| album["id"] == *id)).map(|album| album["cover"].clone());
        (id, cover)
    };

    // An Atlas of before says nothing of repairs, and then none is offered.
    let repairs: Option<BTreeMap<u64, &Json>> = all["repairs"].as_array().map(|all| all.iter().map(|one| (number(&one["song"]), one)).collect());
    let mut on_a_row = BTreeSet::new();
    let mut albums: Vec<(bool, usize, String, Json)> = wrongs(state)
        .into_iter()
        .map(|(aid, mut wrongs)| {
            let this = &state["albums"][aid.to_string()];
            // One that was reported may have left the library since.
            let report = state["reports"].as_array().into_iter().flatten().find(|one| number(&one["album"]) == aid);
            let named = if this.is_object() { this } else { report.unwrap_or(&Value::Null) };
            let (id, cover) = place(named);
            let wanted = this["wanted"] == true;
            let worst = wrongs.first().map_or(9, |one| rank(&one.kind));
            let several = wrongs.len() > 1;
            let kinds: Vec<String> = wrongs.iter().map(|one| one.kind.clone()).collect();
            let has = |some: &[&str]| kinds.iter().any(|kind| some.contains(&kind.as_str()));
            // A song at a time can be repaired, where the album is on the list for what is heard in it.
            let repairs = repairs.as_ref().filter(|_| !wanted && this.is_object());
            let mut all_quiet = kinds.iter().all(|kind| kind == "short");
            for one in wrongs.iter_mut().filter(|one| matches!(one.kind.as_str(), "decode" | "short")) {
                for row in one.told["songs"].as_array_mut().into_iter().flatten() {
                    all_quiet &= row["quiet"] == true;
                    if let Some(repairs) = repairs {
                        let (song, at) = (number(&row["id"]), json!({"album": id, "disc": row["disc"], "track": row["track"], "title": row["title"]}));
                        on_a_row.insert(song);
                        row["repair"] = repair::told(row, &at, repairs.get(&song).copied(), row["quiet"] != true);
                    }
                }
            }
            let mut keys = Vec::new();
            let get = |words: &str| if repairs.is_some() || all_quiet { key(words, json!({"act": "clean", "aid": aid})) } else { main_key(words, json!({"act": "clean", "aid": aid})) };
            if wanted {
                keys.push(key("Take it off the wishlist", json!({"act": "unclean", "aid": aid})));
            } else if has(&["decode", "short"]) && this.is_object() {
                keys.push(get("Get a clean copy"));
            } else if has(&["missing", "report"]) && this.is_object() {
                keys.push(main_key(if has(&["report"]) { "Get a clean copy" } else { "Get the whole album" }, json!({"act": "clean", "aid": aid})));
            }
            let fine = json!({"act": "fine", "aid": aid});
            // Nothing breaks off in it: most likely that is just how this edition is.
            if all_quiet && !wanted {
                keys.insert(0, main_key("It's fine", fine));
            } else {
                keys.push(key("It's fine", fine));
            }
            let told: Vec<Json> = (wrongs.into_iter())
                .map(|one| {
                    let mut told = one.told;
                    told["kind"] = one.kind.into();
                    // With only one thing on it, the key for the whole album says it.
                    told["fine"] = one.fine.filter(|_| several).map_or(Json::Null, |what| match what["act"].as_str() {
                        Some("fine-songs") => {
                            let count = what["ids"].as_array().map_or(0, Vec::len);
                            let question = if count == 1 { "Doctor leaves this song alone until its file changes. This has no Undo." } else { "Doctor leaves these songs alone until their files change. This has no Undo." };
                            asking("Fine", what, question.to_string(), "It's fine", None)
                        }
                        _ => key("Fine", what),
                    });
                    told
                })
                .collect();
            let facts = in_a_line([Some(number(&named["year"])).filter(|year| *year > 0).map(|year| year.to_string()), kinds_of(this), Some(number(&this["tracks"])).filter(|count| *count > 0).map(songs)]);
            let (title, artist) = (text(&named["title"]), text(&named["artist"]));
            let told = json!({"key": format!("a{aid}"), "title": title, "artist": artist, "album": id, "cover": cover, "facts": facts, "wanted": wanted, "wrongs": told, "keys": keys});
            (wanted, worst, format!("{artist} {title}").to_lowercase(), told)
        })
        .collect();
    albums.sort_by(|one, other| (one.0, one.1, &one.2).cmp(&(other.0, other.1, &other.2)));
    let albums: Vec<Json> = albums.into_iter().map(|(.., told)| told).collect();

    let copies: Vec<Json> = state["dupes"].as_array().into_iter().flatten().map(|group| some_copies(group, state, &place)).collect();
    let back = Back::of(&all["inbox"]);
    let out: Vec<Json> = (all["bin"].as_array().into_iter().flatten())
        .filter(|one| matches!(text(&one["origin"]), "library" | "repair") && number(&one["audio"]) > 0)
        .filter_map(|one| {
            let label = text(&one["label"]);
            // A download goes back to the Inbox's side of things, and a cover is put back by getting another one.
            let (title, from) = match label {
                _ if one["origin"] == "repair" => (label, "Swapped for a whole one"),
                _ if label.starts_with("download ") || label.starts_with("cover ") => return None,
                _ => label.strip_prefix("merged into ").map(|title| (title, "Left over from a merge")).unwrap_or((label.strip_prefix("dupes ").unwrap_or(label), "Taken out")),
            };
            Some(in_the_trash(one, title, from, &back, now))
        })
        .take(OUT)
        .collect();

    let mut parts = the_rest(state, now);
    let left: Vec<&Json> = repairs.iter().flatten().filter(|(song, _)| !on_a_row.contains(song)).map(|(_, one)| *one).collect();
    let left: Vec<Json> = left.into_iter().filter_map(repair::left_over).collect();
    if !left.is_empty() {
        parts.insert(0, json!({"name": "repairs", "title": "Songs being repaired", "about": "What was wrong with them is off the list, but a new file was asked for.", "count": left.len(), "keys": [], "rows": left}));
    }
    let is_at_it = repairs.iter().flatten().any(|(_, one)| repair::is_at_it(one));

    let running = run["running"] == true || all["began"] == true;
    let finished = whole(&run["finished"]);
    let about = [
        Some(number(&run["files"])).filter(|files| *files > 0).map(|files| format!("{} songs played through", thousands(files))),
        (finished > 0).then(|| format!("Last look {}", in_words(&now.since(finished)))),
        run["next"].as_str().filter(|next| !next.is_empty()).map(|next| format!("The next one is at {next}")),
    ];
    json!({
        "fixes": true, "count": needs(state), "about": about.into_iter().flatten().collect::<Vec<_>>(), "checking": running.then(|| Some(text(&run["progress"])).filter(|words| !words.is_empty()).unwrap_or("Doctor is looking through the library")),
        "wrong": text(&run["error"]), "check": key("Look now", json!({"act": "check"})), "albums": albums, "copies": copies, "parts": parts, "out": out, "busy": running || is_at_it || !back.jobs.is_empty(),
    })
}

/// "4,776".
fn thousands(count: u64) -> String {
    let digits = count.to_string();
    let parts: Vec<&str> = digits.as_bytes().rchunks(3).rev().filter_map(|part| std::str::from_utf8(part).ok()).collect();
    parts.join(",")
}

/// An album that is there more than once, copy by copy. Doctor's pick stands first.
fn some_copies(group: &Value, state: &Value, place: &dyn Fn(&Value) -> (Option<String>, Option<Json>)) -> Json {
    let ids: Vec<u64> = group["albums"].as_array().into_iter().flatten().map(number).collect();
    let others = ids.len().saturating_sub(1);
    let (go, them) = if others == 1 { ("The other copy goes".to_string(), "it") } else { (format!("The other {others} copies go"), "them") };
    let pick = number(&group["keep"]);
    let mut copies: Vec<Json> = (ids.iter())
        .map(|aid| {
            let this = &state["albums"][aid.to_string()];
            let (id, cover) = place(this);
            let fills = number(&group["fills"][aid.to_string()]);
            let lacks: Vec<&str> = group["lack"][aid.to_string()].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let what = |merge: bool| json!({"act": "keep", "key": group["key"], "id": aid, "merge": merge});
            let mut keys = Vec::new();
            if fills > 0 {
                let question = format!("{} {} into this copy. {go} to the trash, and can be put back from there for two weeks.", songs(fills), if fills == 1 { "moves" } else { "move" });
                keys.push(asking(&format!("Keep it, with {fills} more {}", if fills == 1 { "song" } else { "songs" }), what(true), question, "Do it", Some(if others == 1 { "One copy goes" } else { "Copies go" })));
            }
            let lost = match lacks.len() {
                0 => String::new(),
                1 => format!(" A song this copy does not have goes with {them}: {}.", lacks[0]),
                count => format!(" {count} songs this copy does not have go with {them}: {}.", a_few(&lacks)),
            };
            keys.push(asking("Keep only this one", what(false), format!("{go} to the trash, and can be put back from there for two weeks.{lost}"), "Keep this one", Some(if others == 1 { "One copy goes" } else { "Copies go" })));
            json!({
                "album": id, "cover": cover, "pick": *aid == pick, "folder": this["folder"],
                "facts": in_a_line([Some(number(&this["year"])).filter(|year| *year > 0).map(|year| year.to_string()), kinds_of(this), Some(songs(number(&this["tracks"]))), Some(size(number(&this["size"])))]),
                "note": match lacks.len() { 0 => "It has every song".to_string(), 1 => format!("Without {}", lacks[0]), count => format!("Without {count} songs the other has") },
                "keys": keys,
            })
        })
        .collect();
    copies.sort_by_key(|copy| copy["pick"] != true);
    let first = &state["albums"][pick.to_string()];
    let first = if first.is_object() { first } else { &state["albums"][ids.first().copied().unwrap_or(0).to_string()] };
    json!({"key": group["key"], "title": text(&first["title"]), "artist": text(&first["artist"]), "copies": copies, "keys": [key(if others == 1 { "Keep both" } else { "Keep them all" }, json!({"act": "fine-one", "key": group["key"]}))]})
}

/// The first of these, and how many more there are.
fn a_few(names: &[&str]) -> String {
    if names.len() > 4 { format!("{} and {} more", names[..3].join(", "), names.len() - 3) } else { names.join(", ") }
}

/// What is wrong with something that is not an album.
fn the_rest(state: &Value, now: Now) -> Vec<Json> {
    let each = |all: &Value| all.as_array().cloned().unwrap_or_default();
    let to_trash = |what: &str| format!("{what} goes to the trash.");
    let part = |name: &str, title: &str, about: &str, rows: Vec<Json>| json!({"name": name, "title": title, "about": about, "count": rows.len(), "keys": [], "rows": rows.into_iter().take(ROWS).collect::<Vec<_>>()});
    let row = |id: String, title: &str, words: String, keys: Vec<Json>| json!({"key": id, "title": title, "words": words, "lines": [], "keys": keys});
    let song = |one: &Value| in_a_line([Some(text(&one["artist"]).to_string()), Some(text(&state["albums"][number(&one["album"]).to_string()]["title"]).to_string())]);
    let mut parts = Vec::new();

    let twice = (each(&state["trackDupes"]).iter())
        .map(|pair| {
            let (items, same) = (each(&pair["items"]), pair["sameFile"] == true);
            let first = items.first().cloned().unwrap_or_default();
            let on = |one: &Value| text(&state["albums"][number(&one["album"]).to_string()]["title"]).to_string();
            let lines: Vec<Json> = (items.iter())
                .map(|one| {
                    let mut what = json!({"act": if same { "off" } else { "out" }, "id": one["id"]});
                    if !same {
                        what["others"] = items.iter().map(|other| &other["id"]).filter(|id| **id != one["id"]).cloned().collect();
                    }
                    let from = [Some(number(&one["track"])).filter(|track| *track > 0).map(|track| format!("number {track}")), Some(on(one)).filter(|title| !title.is_empty())].into_iter().flatten().collect::<Vec<_>>().join(" on ");
                    let words = in_a_line([Some(text(&one["format"]).to_string()), Some(size(number(&one["size"]))), Some(from)]);
                    let one_out = if same {
                        asking("Take this one off", what, "Both are the same file. Only one of the two entries goes, and the file stays.".to_string(), "Take it off", None)
                    } else {
                        throwing("Throw this one out", what, format!("{} It can be put back for two weeks.", to_trash(&format!("The {} of {}", text(&one["format"]), text(&one["title"])))))
                    };
                    json!({"words": words, "keys": [one_out]})
                })
                .collect();
            json!({"key": pair["key"], "title": text(&first["title"]), "words": text(&first["artist"]), "lines": lines, "keys": [key("Keep both", json!({"act": "fine-one", "key": pair["key"]}))]})
        })
        .collect();
    parts.push(part("twice", "The same song twice", "One recording, in the library more than once.", twice));

    let intake = &state["intake"];
    let held = (each(&intake["held"]).iter())
        .map(|one| {
            let (artist, album) = (text(&one["artist"]), text(&one["album"]));
            let title = if album.is_empty() { text(&one["name"]) } else { album };
            let (bad, total) = (number(&one["bad"]), number(&one["total"]));
            let words = in_a_line([Some(artist.to_string()), Some(format!("{bad} of {} {} damaged", counted(total, "file", "files"), if bad == 1 { "is" } else { "are" })), Some(format!("came {}", in_words(&now.since(whole(&one["when"])))))]);
            let mut keys = vec![key("Import it anyway", json!({"act": "let-in", "id": one["id"]}))];
            if !artist.is_empty() && !album.is_empty() {
                keys.insert(0, main_key("Get a clean copy", json!({"act": "want-held", "id": one["id"]})));
            }
            keys.push(throwing("Throw it out", json!({"act": "out-held", "id": one["id"]}), to_trash(title)));
            let lines = each(&one["files"]).iter().take(6).map(|file| json!({"words": in_a_line([Some(text(&file[0]).to_string()), Some(what_is_heard(text(&file[1]), 0.0).0)]), "keys": []})).collect::<Vec<_>>();
            json!({"key": format!("h{}", text(&one["id"])), "title": title, "words": words, "lines": lines, "keys": keys})
        })
        .collect();
    parts.push(part("held", "Downloads held back", "Doctor found damaged files in them, so they are not in the Inbox.", held));

    let stuck = (each(&intake["stuck"]).iter())
        .map(|one| {
            let name = text(&one["name"]);
            let (count, settled) = (number(&one["songs"]), one["settled"] == true);
            let since = in_words(&now.since(whole(&one["changed"])));
            let words = in_a_line([Some(if count == 0 { "There is no music in it".to_string() } else { songs(count) }), Some(size(number(&one["size"]))), Some(if settled { format!("since {since}") } else { "its files may still be coming".to_string() })]);
            let mut keys = Vec::new();
            if settled && count > 0 {
                keys.push(key("Send it on to the Inbox", json!({"act": "send", "name": name})));
            }
            if settled {
                keys.push(throwing("Throw it out", json!({"act": "out-stuck", "name": name}), to_trash(name)));
            }
            row(format!("s{name}"), name, words, keys)
        })
        .collect();
    parts.push(part("stuck", "Downloads that got stuck", "They came, or a part of them did, and never went on to the Inbox.", stuck));

    let gone = (each(&state["missing"]).iter())
        .map(|one| row(format!("g{}", number(&one["id"])), text(&one["title"]), song(one), vec![asking("Take it off", json!({"act": "off", "id": one["id"]}), "Only its entry goes. The file is gone already.".to_string(), "Take it off", None)]))
        .collect();
    parts.push(part("gone", "The file is gone", "These songs are on the list, but their files are not there.", gone));

    let empty = (each(&state["broken"]).iter())
        .map(|one| row(format!("e{}", number(&one["id"])), text(&one["title"]), song(one), vec![throwing("Throw it out", json!({"act": "out", "id": one["id"]}), to_trash(text(&one["title"])))]))
        .collect();
    parts.push(part("empty", "Empty files", "There is next to nothing in them.", empty));

    let path_row = |path: &str, words: String| {
        let name = path.rsplit('/').next().unwrap_or(path);
        row(format!("p{path}"), path, words, vec![throwing("Throw it out", json!({"act": "out-path", "path": path}), to_trash(name))])
    };
    let unknown = (each(&state["orphans"]).iter())
        .map(|one| path_row(text(&one["path"]), in_a_line([Some(counted(number(&one["files"]), "file", "files")), Some(size(number(&one["size"])))])))
        .chain(each(&state["stray"]).iter().map(|one| path_row(text(&one["path"]), size(number(&one["size"])))))
        .collect();
    parts.push(part("unknown", "Files nobody knows", "They lie in the library's folder, but they are not in the library.", unknown));

    let bare = each(&state["leftovers"])
        .iter()
        .map(|one| {
            let files = each(&one["files"]);
            let names: Vec<&str> = files.iter().filter_map(Value::as_str).collect();
            path_row(text(&one["path"]), if names.is_empty() { "Nothing in it".to_string() } else { a_few(&names) })
        })
        .collect();
    parts.push(part("bare", "Folders without music", "What an album left behind when it went.", bare));

    let missing = each(&state["navidrome"]["missing"]);
    let goes = |who: String, they: &str| format!("{who} from Navidrome's list, and how often you played {they} goes too. No file is touched.");
    let ghosts: Vec<Json> = (missing.iter())
        .map(|one| row(format!("n{}", text(&one["id"])), text(&one["title"]), in_a_line([Some(text(&one["artist"]).to_string()), Some(text(&one["album"]).to_string())]), vec![asking("Take it off", json!({"act": "ghost", "id": one["id"]}), goes(format!("{} goes", text(&one["title"])), "it"), "Take it off", None)]))
        .collect();
    let many = ghosts.len();
    let mut ghosts = part("ghosts", "Still on Navidrome's list", "Their files are gone. Navidrome keeps them in its list, with their plays, until they are taken off.", ghosts);
    if many > 1 {
        ghosts["keys"] = json!([asking("Take them all off", json!({"act": "ghosts", "ids": missing.iter().map(|one| &one["id"]).collect::<Vec<_>>()}), goes(format!("{} go", plural(many as u64, "song", "songs")), "them"), "Take them off", None)]);
    }
    parts.push(ghosts);
    parts.retain(|part| part["count"] != 0);
    parts
}
