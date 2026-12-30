//! New music, as the pretend Atlas and the pretend Library Doctor tell of it: what waits in the Inbox, what comes from
//! Soulseek, what was imported and thrown out, the wishlist, and what the artists put out. What a press asks for is done.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value as Json, json};

use crate::common::{Call, Reply};
use crate::fixes::Fixes;

pub struct Tray {
    items: Vec<Json>,
    past: Vec<Json>,
    bin: Vec<Json>,
    downloads: Vec<Json>,
    searches: Vec<Json>,
    wants: Vec<Json>,
    groups: Vec<Json>,
    /// What Doctor did last, and could not do.
    recent: Vec<Json>,
    looking: bool,
    nth: usize,
    fixes: Fixes,
    /// What "Get all" of a playlist asked for (`bundles` of `api/wants`). None is there unless `PRETEND_BUNDLES` says how many
    /// folders the second one has.
    bundles: Vec<Json>,
}

/// Two bundles and their folders. The first has one of each kind, the second so many that are all ready.
fn bundled(many: usize) -> (Vec<Json>, Vec<Json>) {
    let song = |nth: usize, title: &str, artist: &str, state: &str, single: Json| {
        let album = ["First Light", "The Long Way Round", "Harbour"][nth % 3];
        // Where Doctor puts it is not always what beets likes best: 401 goes on its album, not on its single.
        let into = match single.as_str() {
            Some("look") | None => Json::Null,
            Some(_) => json!({"album": if nth == 401 { "Night Harbour" } else { album }, "artist": artist, "year": 2019, "rg": id(nth % 40)}),
        };
        folder(nth, artist, title, state, 5 + nth as i64, json!({"into": into, "files": 1, "size": 34_000_000, "single": single, "song": title, "best": [{"n": 0, "pct": 32, "id": id(300 + nth), "album": album, "artist": artist, "year": 2019, "missing": 9, "misplaced": 0, "rg": id(nth % 40), "dups": 0}]}))
    };
    let first = vec![
        song(401, "Harbour Lines", "Juniper Static", "look", json!("ready")), song(402, "High Water", "Mira Vale", "dupe", json!("merge")), song(403, "A Night at the Old Observatory, Live", "Kite Season", "look", json!("look")),
        song(404, "Low Tide", "Mira Vale", "dupe", json!("here")), song(405, "Two Rivers", "Rook", "waiting", Json::Null),
    ];
    let second: Vec<Json> = (0..many).map(|nth| song(500 + nth, ["Slow Harbour", "Lantern Year", "Field Notes", "Undertow"][nth % 4], ["Fathom", "Rook", "Dovetail"][nth % 3], "look", json!("ready"))).collect();
    let keys = |all: &[Json]| all.iter().map(|one| one["key"].clone()).collect::<Vec<_>>();
    let mut bundles = vec![json!({"id": "pl-1", "name": "Night drive", "nd": "p-1", "of": 12, "came": 2, "coming": 4, "failed": 1, "keys": keys(&first)})];
    if many > 0 {
        bundles.push(json!({"id": "pl-2", "name": "Songs from every place we ever lived", "nd": null, "of": many, "came": 0, "coming": 0, "failed": 0, "keys": keys(&second)}));
    }
    (bundles, first.into_iter().chain(second).collect())
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// An id as MusicBrainz and slskd make them.
pub fn id(n: usize) -> String {
    format!("{n:08x}-1111-4111-8111-{n:012x}")
}

/// The day so many days from today, as MusicBrainz writes it (Howard Hinnant's way).
fn day(from_today: i64) -> String {
    let days = now().div_euclid(86_400) + from_today + 719_468;
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let from_march = (5 * of_year + 2) / 153;
    let month = if from_march < 10 { from_march + 3 } else { from_march - 9 };
    format!("{}-{month:02}-{:02}", year + days.div_euclid(146_097) * 400 + i64::from(month <= 2), of_year - (153 * from_march + 2) / 5 + 1)
}

pub fn with(mut one: Json, more: Json) -> Json {
    if let (Some(one), Json::Object(more)) = (one.as_object_mut(), more) {
        one.extend(more);
    }
    one
}

fn folder(nth: usize, artist: &str, title: &str, state: &str, minutes: i64, more: Json) -> Json {
    let best = if matches!(state, "nomatch" | "waiting") { Json::Null } else { json!([{"n": 0, "pct": 98, "id": id(300 + nth), "album": title, "artist": artist, "year": 2019, "missing": 0, "misplaced": 0, "rg": id(nth), "dups": u8::from(state == "dupe")}]) };
    with(json!({"key": format!("k{nth}"), "name": format!("{artist} - {title} [FLAC]"), "files": 10, "single": null, "size": 412_000_000_u64, "changed": now() - minutes * 60, "state": state, "best": best, "quality": {"format": "FLAC", "bitdepth": 24, "samplerate": 96_000}, "error": null, "job": null, "looking": false}), more)
}

fn file(nth: usize, state: &str, more: Json) -> Json {
    let got = match state { "done" => 34_000_000, "active" => 15_600_000, _ => 0 };
    with(json!({"id": "f", "name": format!("0{nth} Song {nth}.flac"), "size": 34_000_000, "got": got, "state": state, "why": "", "speed": 0, "place": null, "at": now()}), more)
}

/// A folder of somebody's that is asked for.
fn download(user: &str, folder: &str, state: &str, files: Vec<Json>) -> Json {
    let sum = |name: &str| files.iter().filter_map(|file| file[name].as_u64()).sum::<u64>();
    let count = |state: &str| files.iter().filter(|file| file["state"] == state).count();
    json!({"user": user, "dir": format!("music\\{folder}"), "folder": folder, "state": state, "count": {"done": count("done"), "failed": count("failed"), "active": count("active"), "queued": count("queued")},
        "size": sum("size"), "got": sum("got"), "pct": 0, "speed": if state == "active" { 2_400_000 } else { 0 }, "at": now() - 120, "files": files})
}

fn past(id: &str, minutes: i64, artist: &str, title: &str, year: u32, more: Json) -> Json {
    with(json!({"id": id, "at": now() - minutes * 60, "name": "A folder", "albums": [{"albumartist": artist, "album": title, "year": year}], "replaced": null, "dup": "skip", "undoable": true}), more)
}

fn thrown(id: &str, title: &str, origin: &str, days: f64) -> Json {
    json!({"id": id, "label": title, "origin": origin, "where": "inbox", "created": now() as f64 - (14.0 - days) * 86_400.0, "daysLeft": days, "audio": 9, "size": 301_000_000})
}

fn want(id: &str, title: &str, artist: &str, sleeve: usize, more: Json) -> Json {
    with(json!({"id": id, "kind": "album", "title": title, "artist": artist, "year": 2019, "mbid": self::id(sleeve), "added": format!("{}T12:00:00Z", day(-9)), "have": null, "hold": null, "why": null, "dl": null}), more)
}

/// `date` is in days from today.
fn release(nth: usize, title: &str, artist: &str, kind: &str, date: i64, more: Json) -> Json {
    with(json!({"mbid": id(nth), "title": title, "artist": artist, "arids": [crate::credits::id(artist)], "type": kind, "secondary": [], "date": day(date), "owned": null, "nd": null, "song": false, "wanted": null, "ignored": false}), more)
}

/// What somebody on Soulseek has.
fn found(nth: usize, rank: f64, quality: &str, more: Json) -> Json {
    let list: Vec<Json> = (1..=10).map(|at| json!({"name": format!("{at:02} Song {at}.{}", if rank < 4.0 { "mp3" } else { "flac" }), "size": 31_000_000, "length": 180 + at * 7})).collect();
    with(json!({"user": format!("somebody{nth}"), "dir": format!("share\\Mira Vale\\High Water {nth}"), "folder": if nth % 4 == 2 { "High Water (Deluxe Edition) [2021] with a long name that goes on".to_string() } else { "High Water".to_string() }, "parent": if nth % 3 == 0 { "" } else { "Mira Vale" }, "songs": 10, "files": 11,
        "size": 312_000_000 + nth as u64 * 9_000_000, "length": 2450, "quality": quality, "rank": rank, "free": !nth.is_multiple_of(3), "queue": nth * 2, "speed": 900_000 + (nth * 7919 % 13) as u64 * 400_000, "depth": 16, "rate": 44_100, "kbps": 900, "list": list}), more)
}

impl Tray {
    pub fn new() -> Tray {
        let queued = |many: usize, first: u64| (1..=many).map(|nth| file(nth, "queued", json!({"place": first + nth as u64}))).collect::<Vec<_>>();
        let moving = vec![file(1, "done", json!({})), file(2, "done", json!({})), file(3, "active", json!({"speed": 2_400_000})), file(4, "queued", json!({"place": 3}))];
        let some = vec![file(1, "done", json!({})), file(2, "failed", json!({"why": "timed out"})), file(3, "failed", json!({"why": "timed out"}))];
        let (bundles, more) = std::env::var("PRETEND_BUNDLES").ok().and_then(|many| many.parse().ok()).map(bundled).unwrap_or_default();
        let mut items = vec![
                folder(1, "Mira Vale", "High Water", "ready", 12, json!({})),
                folder(2, "Cold Atlas", "Attic Tapes", "ready", 47, json!({"bundle": {"downloads": 3, "songs": 10, "from": ["a", "b", "c"]}})),
                folder(3, "Fathom", "Crossings", "dupe", 130, json!({})),
                folder(4, "Orla Finch", "The Long Letter Home, and Other Songs for People Who Stayed", "look", 200, json!({"files": 8, "best": [{"n": 0, "pct": 84, "id": id(304), "album": "The Long Letter Home, and Other Songs for People Who Stayed", "artist": "Orla Finch", "year": 2011, "missing": 2, "misplaced": 0, "rg": id(4), "dups": 0}]})),
                folder(5, "Nobody", "Tape 4", "nomatch", 1500, json!({"name": "unknown tape 4 (1994)", "quality": {"format": "MP3", "bitrate": 320_000}})),
                folder(6, "Rook", "Belfry", "waiting", 1600, json!({})),
                folder(7, "Lowlight", "Night Service", "look", 3000, json!({"job": {"op": "import", "state": "failed", "msg": "Error: beets stopped part way."}})),
                // The library here has this one (al-1), so its name on the page of the folder opens it. It does not have "Crossings".
                folder(8, "Mira Vale", "Low Tide", "dupe", 3200, json!({})),
        ];
        items.extend(more);
        Tray {
            items,
            bundles,
            past: vec![
                past("h-1", 60, "Mira Vale", "Low Tide", 2021, json!({})),
                past("h-2", 1700, "Northern Relay", "Signals from the Coast", 2018, json!({"replaced": "l:was", "dup": "replace"})),
                past("h-3", 4400, "Hoshi Trio", "Late Trains", 2024, json!({"merged": [{"moved": 2, "kept": 0, "trashed": 8}], "dup": "keep", "undoable": false})),
                past("h-4", 5000, "Somebody", "Not Read In Yet", 2020, json!({})),
            ],
            bin: vec![thrown("i:1", "Dovetail - Paper Lanterns", "inbox", 13.2), thrown("i:2", "leftovers of Rook - Belfry", "leftovers", 4.0), thrown("l:was", "Signals from the Coast", "replace", 13.0), thrown("l:1", "Hoshi Trio - Slow Signal", "library", 13.0)],
            downloads: vec![
                download("somebody1", "Velvet Antenna - Moon Static", "active", moving),
                download("somebody2", "Kite Season - Wires", "queued", queued(4, 2)),
                download("somebody3", "Beacon Hour - Low Fires", "partial", some),
                download("somebody4", "Dovetail - Small Lights", "done", (1..5).map(|nth| file(nth, "done", json!({}))).collect()),
            ],
            searches: vec![json!({"id": id(70), "q": "mira vale high water", "done": true, "people": 38, "started": now() - 400}), json!({"id": id(71), "q": "nothing like this", "done": true, "people": 0, "started": now() - 90_000})],
            wants: vec![
                want("v-1", "Moon Static", "Velvet Antenna", 11, json!({"dl": {"state": "downloading", "pct": 58, "label": "Downloading 58%"}})),
                want("v-2", "High Water", "Mira Vale", 1, json!({"dl": {"state": "inbox"}})),
                want("v-3", "Harbour Lines", "Juniper Static", 12, json!({"dl": {"state": "failed", "label": "It did not download, {when}", "at": now() - 7200, "retry": "again"}})),
                want("v-4", "Glass Orchard", "Quiet Machines", 13, json!({})),
                want("v-5", "Salt", "Orla Finch", 14, json!({"kind": "song", "mbid": null, "album": "Salt"})),
                want("v-6", "Winter Count", "Alder Row", 15, json!({"hold": true})),
                want("v-7", "Low Tide", "Mira Vale", 16, json!({"why": "replace", "was": "al-1", "note": "Clean copy: 1 song skips"})),
                want("v-8", "Late Trains", "Hoshi Trio", 17, json!({"have": "k", "nd": "al-3", "came": now() - 90_000, "added": format!("{}T12:00:00Z", day(-20))})),
                want("v-9", "Orchard Letters", "Fathom", 18, json!({"have": "k", "nd": "al-11", "came": now() - 3 * 86_400, "added": format!("{}T12:00:00Z", day(-20))})),
                want("v-10", "Station Weather", "Lowlight", 19, json!({"have": "k", "nd": "al-12", "came": now() - 40 * 86_400, "added": format!("{}T12:00:00Z", day(-60))})),
            ],
            groups: (0..30)
                .map(|nth| release(100 + nth, ["Slow Harbour", "Lantern Year", "Two Rivers", "Field Notes", "Undertow", "Northwards and Other Directions We Took"][nth % 6], ["Mira Vale", "Fathom", "Rook", "Dovetail", "Kite Season"][nth % 5], if nth % 4 == 1 { "ep" } else { "album" }, -2 - 2 * nth as i64, if nth == 2 { json!({"owned": "k", "nd": "al-11"}) } else { json!({}) }))
                .chain([
                    release(140, "Tidewater", "Mira Vale", "album", 6, json!({})),
                    release(141, "A Map of Every Quiet Street in Town", "Northern Relay", "album", 41, json!({"wanted": null})),
                    release(142, "Embers", "Ember & Ash", "ep", 400, json!({"owned": "k", "nd": "al-13"})),
                    release(150, "Guest House", "Somebody Else", "album", -12, json!({})),
                    release(151, "Harbour Song", "Fathom", "single", -20, json!({})),
                    release(152, "Not This One", "Rook", "album", -25, json!({"ignored": true})),
                ])
                .collect(),
            recent: Vec::new(),
            looking: false,
            nth: 200,
            fixes: Fixes::new(),
        }
    }

    /// The cover of an album that is not here: which of the made ones. Some have none.
    pub fn cover(path: &str) -> Option<Option<String>> {
        let id = path.strip_prefix("/atlas/api/caa/")?;
        let nth = usize::from_str_radix(id.get(..8)?, 16).ok()?;
        Some((nth % 7 != 5).then(|| format!("c-{}.jpg", nth % 3 + 1)))
    }

    fn next(&mut self) -> usize {
        self.nth += 1;
        self.nth
    }

    fn inbox(&self) -> Json {
        json!({"version": "2.14.0", "trashDays": 14, "counts": {"all": self.items.len(), "past": self.past.len(), "bin": self.bin.len()}, "running": null, "queued": [], "recent": self.recent, "items": self.items})
    }

    /// Takes a folder into the library.
    fn import(&mut self, key: &Json, dup: &str) {
        let Some(at) = self.items.iter().position(|one| one["key"] == *key) else { return };
        let one = self.items.remove(at);
        let (nth, best) = (self.next(), &one["best"][0]);
        let more = json!({"dup": dup, "replaced": if dup == "replace" { json!("l:it") } else { Json::Null }, "folder": one});
        self.past.insert(0, past(&format!("h-{nth}"), 0, best["artist"].as_str().unwrap_or(""), best["album"].as_str().unwrap_or(""), 2019, more));
    }

    fn doctor(&mut self, sent: &Json) -> Reply {
        let said = |words: &str| Reply::json(&json!({"ok": true, "msg": words}).to_string());
        let no = |words: &str| Reply::page(400, "application/json", json!({"ok": false, "msg": words}).to_string().as_bytes());
        if sent["token"] != "token" {
            return Reply::page(409, "application/json", br#"{"ok":false,"stale":true}"#);
        }
        let keys: Vec<Json> = sent["keys"].as_array().cloned().unwrap_or_default();
        let name = |one: &Json| one["name"].as_str().unwrap_or("").to_string();
        match sent["op"].as_str().unwrap_or("") {
            "inbox_import" => {
                self.import(&sent["key"], sent["dup"].as_str().unwrap_or("skip"));
                said("Importing it…")
            }
            "inbox_import_best" => {
                keys.iter().for_each(|key| self.import(key, "skip"));
                said(&if keys.len() == 1 { "Importing 1 album…".to_string() } else { format!("Importing {} albums…", keys.len()) })
            }
            // Each goes in if it still can: the others are left, with why.
            "inbox_import_bundle" => {
                let why = |key: &Json| match self.items.iter().find(|one| one["key"] == *key) {
                    None => Some("gone"),
                    Some(one) if one["single"] == "ready" || one["single"] == "merge" => None,
                    Some(one) => Some(if one["single"].is_null() { "waits" } else if one["single"] == "here" { "here" } else { "look" }),
                };
                let (left, started): (Vec<_>, Vec<_>) = keys.iter().map(|key| (key.clone(), why(key))).partition(|(_, why)| why.is_some());
                let (left, started): (Vec<Json>, Vec<Json>) = (left.into_iter().map(|(key, why)| json!({"key": key, "why": why})).collect(), started.into_iter().map(|(key, _)| key).collect());
                if started.is_empty() {
                    let no = json!({"ok": false, "msg": "Nothing in it can go in without a look.", "started": [], "left": left});
                    return Reply::page(400, "application/json", no.to_string().as_bytes());
                }
                started.iter().for_each(|key| self.import(key, "skip"));
                self.bundles.iter_mut().for_each(|one| one["keys"].as_array_mut().unwrap().retain(|key| !started.contains(key)));
                self.bundles.retain(|one| one["coming"] != 0 || one["keys"].as_array().is_some_and(|keys| !keys.is_empty()));
                Reply::json(&json!({"ok": true, "msg": format!("Importing {}.", if started.len() == 1 { "1 song".to_string() } else { format!("{} songs", started.len()) }), "started": started, "left": left}).to_string())
            }
            "inbox_trash" => {
                for key in keys {
                    if let Some(at) = self.items.iter().position(|one| one["key"] == key) {
                        let (one, nth) = (self.items.remove(at), self.next());
                        self.bin.insert(0, with(thrown(&format!("i:{nth}"), &name(&one), "inbox", 14.0), json!({"folder": one})));
                    }
                }
                said("Moved it to the trash.")
            }
            "inbox_undo" if sent["id"] == "h-2" => {
                self.recent.push(json!({"op": "undo", "hid": "h-2", "state": "failed", "msg": "Error: that album is not in the library any more."}));
                said("Undoing it…")
            }
            "inbox_undo" | "bin_restore" => {
                let all = if sent["op"] == "inbox_undo" { &mut self.past } else { &mut self.bin };
                let Some(at) = all.iter().position(|one| one["id"] == sent["id"]) else { return no("Error: that isn't there any more.") };
                let one = all.remove(at);
                if one["origin"] == "library" {
                    return said("Putting it back…");
                }
                self.items.push(if one["folder"].is_object() { one["folder"].clone() } else { folder(20, "Dovetail", "Paper Lanterns", "ready", 1, json!({})) });
                said("Putting it back…")
            }
            "inbox_lookup" => {
                if sent["album"] == "nobody" {
                    return no("That album isn't on MusicBrainz.");
                }
                if let Some(one) = self.items.iter_mut().find(|one| one["key"] == sent["key"]) {
                    one["searched"] = json!({"id": sent["id"], "artist": sent["artist"], "album": sent["album"]});
                }
                said("Looking it up…")
            }
            "inbox_trash_file" => {
                if let Some(one) = self.items.iter_mut().find(|one| one["key"] == sent["key"]) {
                    let mut gone = one["gone"].as_array().cloned().unwrap_or_default();
                    gone.push(sent["rel"].clone());
                    one["gone"] = gone.into();
                    // Doctor looks the folder up again.
                    one["until"] = (now() + 6).into();
                }
                said("Moved it to the trash.")
            }
            "inbox_split" => {
                if let Some(one) = self.items.iter_mut().find(|one| one["key"] == sent["key"]) {
                    one["bundle"] = Json::Null;
                }
                said("Took it apart.")
            }
            _ => self.fixes.doctor(sent, &mut self.bin).unwrap_or_else(|| no("Unknown action")),
        }
    }

    /// A folder, track by track.
    fn review(&self, key: &str) -> Option<Json> {
        let one = self.items.iter().find(|one| one["key"] == key)?;
        let (files, best) = (one["files"].as_u64()? as usize, &one["best"][0]);
        let gone = |rel: &str| one["gone"].as_array().is_some_and(|gone| gone.iter().any(|one| one == rel));
        let on_disk = |nth: usize| {
            let rel = format!("{nth:02} Song {nth}.flac");
            json!({"file": rel, "rel": rel, "title": format!("Song {nth}"), "track": nth, "length": 170 + nth * 9, "format": one["quality"]["format"], "bitdepth": one["quality"]["bitdepth"], "samplerate": one["quality"]["samplerate"], "bitrate": one["quality"]["bitrate"], "gone": gone(&rel)})
        };
        let extra = json!({"file": "99 Bonus.flac", "rel": "99 Bonus.flac", "title": "Bonus", "track": 99, "length": 61, "format": "FLAC", "gone": gone("99 Bonus.flac")});
        let track = |nth: usize| json!({"title": if nth == 3 { "A Song With a Rather Long Name That Goes On for a While".to_string() } else { format!("Song {nth}") }, "index": nth, "medium": 1, "medium_index": nth, "length": 170 + nth * 9});
        let release = |nth: usize, pct: u64, missing: usize, astray: bool, more: Json, dups: Json| {
            let rows: Vec<Json> = (1..=files + missing).map(|at| {
                let row = json!({"track": track(at), "file": if at <= files { on_disk(at) } else { Json::Null }, "lengthDiff": if at == 2 { 9.0 } else { 0.4 }});
                if astray && at == 4 { with(row, json!({"looksLike": {"index": 5, "medium": 1, "medium_index": 5, "copy": false}})) } else { row }
            }).collect();
            let info = with(json!({"id": id(nth), "album": best["album"].as_str().unwrap_or("Tape 4"), "artist": best["artist"].as_str().unwrap_or("Nobody"), "year": 2019, "label": "Harbour", "country": "GB", "media": "CD", "albumdisambig": null, "mediums": 1, "releasegroup_id": best["rg"], "source": "MusicBrainz"}), more);
            json!({"pct": pct, "missing": missing, "misplaced": u8::from(astray), "penalties": if pct < 90 { json!(["year", "label"]) } else { json!([]) }, "dups": dups, "info": info, "rows": rows, "extra": if pct < 80 { json!([extra]) } else { json!([]) }})
        };
        // With PRETEND_BUNDLES: the album has "Low Tide" (k404) under a title in signs, and Doctor asks about "High Water" (k402).
        let there = if one["single"] == "here" { json!([{"title": "L☰W T1DE", "disc": 1, "track": 8, "length": 179, "rel": "01 Song 1.flac"}]) } else { json!([]) };
        let ask = if one["single"] == "merge" { json!([{"id": "t3", "rel": "01 Song 1.flac", "title": one["song"], "length": 179, "is": {"title": "Flood Season", "medium": 1, "medium_index": 3, "length": 180}, "here": false}]) } else { json!([]) };
        let had = if one["state"] == "dupe" { json!([{"id": 460, "albumartist": best["artist"], "album": best["album"], "year": 2019, "tracks": 12, "format": "MP3", "bitrate": 320_000, "there": there}]) } else { json!([]) };
        let candidates = if one["state"] == "nomatch" { json!([]) } else {
            json!([release(300, best["pct"].as_u64().unwrap_or(98), best["missing"].as_u64().unwrap_or(0) as usize, false, json!({}), had.clone()), release(301, 86, 2, true, json!({"albumdisambig": "Deluxe", "year": 2020}), had.clone()),
                release(302, 71, 0, false, json!({"id": "2noRn2Aes5aoNVsU6iWThc", "source": "Spotify", "releasegroup_id": null, "label": null, "country": null}), json!([]))])
        };
        let all: Vec<Json> = (1..=files).map(|nth| json!({"rel": format!("{nth:02} Song {nth}.flac"), "size": 34_000_000, "audio": true})).chain([json!({"rel": "cover.jpg", "size": 400_000, "audio": false}), json!({"rel": "notes.txt", "size": 1200, "audio": false})]).collect();
        let lookup = if one["state"] == "waiting" { Json::Null } else { json!({"albums": [{"n": 0, "dir": ".", "tags": {"artist": best["artist"], "album": best["album"]}, "files": (1..=files).map(on_disk).collect::<Vec<_>>(), "asisDups": had, "candidates": candidates}]}) };
        Some(json!({"key": key, "name": one["name"], "files": files, "size": one["size"], "changed": one["changed"], "error": one["error"], "stale": one["until"].as_i64().is_some_and(|until| now() < until), "searched": one["searched"], "job": one["job"], "looking": false, "bundle": one["bundle"], "ask": ask, "all": all, "lookup": lookup}))
    }

    fn soulseek(&mut self, sent: &Json) -> Reply {
        let said = |words: &str| Reply::json(&json!({"ok": true, "msg": words}).to_string());
        let no = |words: &str| Reply::page(400, "application/json", json!({"error": words}).to_string().as_bytes());
        let is_it = |one: &Json| one["user"] == sent["user"] && one["dir"] == sent["dir"];
        match sent["action"].as_str().unwrap_or("") {
            "search" => {
                let words = sent["q"].as_str().unwrap_or("");
                if words.chars().count() < 3 {
                    return no("Type at least three letters to search.");
                }
                let nth = self.next();
                self.searches.insert(0, json!({"id": id(nth), "q": words, "done": true, "people": if words.contains("nothing") { 0 } else { 38 }, "started": now()}));
                Reply::json(&json!({"ok": true, "id": id(nth), "q": words}).to_string())
            }
            "browse" => Reply::json(&json!({"ok": true, "songs": 12, "files": 14, "size": 402_000_000, "list": (1..=12).map(|at| json!({"name": format!("{at:02} Song {at}.flac"), "size": 33_000_000, "length": 200})).collect::<Vec<_>>(), "other": [{"name": "cover.jpg", "size": 900_000, "length": 0}, {"name": "back.jpg", "size": 700_000, "length": 0}]}).to_string()),
            "get" if sent["user"] == "somebody4" => no("somebody4 is not online any more."),
            "get" => {
                let dir = sent["dir"].as_str().unwrap_or("");
                let mut new = download(sent["user"].as_str().unwrap_or(""), dir.rsplit('\\').next().unwrap_or(""), "queued", (1..=4).map(|nth| file(nth, "queued", json!({}))).collect());
                new["dir"] = dir.into();
                self.downloads.insert(0, new);
                said("Asked for 10 songs.")
            }
            "cancel" => {
                if let Some(one) = self.downloads.iter_mut().find(|one| is_it(one)) {
                    let files = one["files"].as_array().into_iter().flatten().map(|file| if file["state"] == "done" { file.clone() } else { with(file.clone(), json!({"state": "failed", "why": "stopped"})) }).collect();
                    *one = with(download("", "", "partial", files), json!({"user": sent["user"], "dir": sent["dir"], "folder": one["folder"]}));
                }
                said("Stopped it.")
            }
            "retry" => {
                if let Some(one) = self.downloads.iter_mut().find(|one| is_it(one)) {
                    let files = one["files"].as_array().into_iter().flatten().map(|file| if file["state"] == "done" { file.clone() } else { with(file.clone(), json!({"state": "queued", "why": ""})) }).collect();
                    *one = with(download("", "", "queued", files), json!({"user": sent["user"], "dir": sent["dir"], "folder": one["folder"]}));
                }
                said("Asked again for what did not come.")
            }
            "forget" => {
                self.downloads.retain(|one| !is_it(one));
                said("Took it off the list.")
            }
            "clear" => {
                self.downloads.retain(|one| one["state"] != "done");
                said("Took them off the list.")
            }
            "clear-searches" => {
                self.searches.clear();
                said("Forgot the searches.")
            }
            "forget-search" => {
                self.searches.retain(|one| one["id"] != sent["id"]);
                said("Forgot it.")
            }
            _ => no("Atlas does not know that."),
        }
    }

    fn wish(&mut self, sent: &Json) -> Option<Reply> {
        let ok = |more: Json| Some(Reply::json(&with(json!({"ok": true}), more).to_string()));
        if sent["action"] == "add" {
            let nth = format!("v-{}", self.next());
            let already = self.wants.iter().find(|one| one["title"] == sent["title"] && one["artist"] == sent["artist"] && one["have"].is_null()).map(|one| one["id"].clone());
            let id = already.unwrap_or_else(|| {
                self.wants.push(with(want(&nth, "", "", 0, json!({})), sent.clone()));
                nth.clone().into()
            });
            self.groups.iter_mut().filter(|one| one["mbid"] == sent["mbid"]).for_each(|one| one["wanted"] = id.clone());
            return ok(json!({"item": {"id": id}}));
        }
        let at = self.wants.iter().position(|one| one["id"] == sent["id"])?;
        match sent["action"].as_str()? {
            "remove" if sent["id"] == "v-2" => return Some(Reply::page(400, "application/json", br#"{"error":"It waits in your Inbox."}"#)),
            "remove" => {
                self.wants.remove(at);
                self.groups.iter_mut().filter(|one| one["wanted"] == sent["id"]).for_each(|one| one["wanted"] = Json::Null);
            }
            "hold" => self.wants[at]["hold"] = sent["on"].clone(),
            _ => self.wants[at]["dl"] = json!({"state": "searching", "label": "Searching Soulseek"}),
        }
        ok(json!({"msg": "deepcrate looks once more."}))
    }

    pub fn answer(&mut self, call: &Call) -> Option<Reply> {
        let is_get = call.request_line.starts_with("GET");
        let sent = || serde_json::from_slice::<Json>(&call.body).unwrap_or_default();
        let told = |all: Json| Some(Reply::json(&all.to_string()));
        match (is_get, call.path.as_str()) {
            (true, "/doctor/api/inbox") => told(self.inbox()),
            (true, "/doctor/api/inbox/history") => told(json!({"days": 14, "imports": self.past})),
            (true, "/doctor/api/bin") => told(json!({"days": 14, "batches": self.bin})),
            (true, "/doctor/api/state") => told(self.fixes.state()),
            (true, path) if path.starts_with("/doctor/api/inbox/item/") => Some(match self.review(path.rsplit('/').next()?) {
                Some(one) => Reply::json(&one.to_string()),
                None => Reply::page(404, "application/json", br#"{"error":"gone"}"#),
            }),
            (false, "/doctor/api/action") => Some(self.doctor(&sent())),
            // What MusicBrainz knows of an artist: albums, a few that are here, singles, and one that was played live.
            (true, path) if path.starts_with("/atlas/api/mb/artist/") => {
                let groups: Vec<Json> = (0..21)
                    .map(|nth| {
                        let (kind, secondary) = match nth { 0..15 => (if nth % 5 == 4 { "ep" } else { "album" }, json!([])), 15..19 => ("single", json!([])), _ => ("album", json!(["live"])) };
                        let title = ["Early Light", "The Salt Road", "Paper Weather", "Two Rooms", "A Very Long Name for a Record That Few People Know"][nth % 5];
                        json!({"mbid": id(200 + nth), "title": title, "artist": "Fathom", "type": kind, "secondary": secondary,
                            "year": (2020 - nth).to_string(), "owned": if nth == 3 { json!("k") } else { Json::Null }, "nd": null, "song": false, "wanted": null, "ignored": false})
                    })
                    .collect();
                told(json!({"groups": groups}))
            }
            (true, "/atlas/api/slskd") => told(json!({"ok": true, "status": {"connected": true, "loggedIn": true, "files": 4000}, "downloads": self.downloads})),
            (true, "/atlas/api/slskd/searches") => told(json!({"ok": true, "searches": self.searches})),
            (true, path) if path.starts_with("/atlas/api/slskd/search/") => {
                let id = path.rsplit('/').next()?;
                let Some(one) = self.searches.iter().find(|one| one["id"] == id) else { return Some(Reply::page(404, "application/json", br#"{"error":"slskd answered 404."}"#)) };
                let results: Vec<Json> = if one["people"] == 0 { Vec::new() } else {
                    [found(1, 5.0, "FLAC 24/96", json!({"depth": 24, "rate": 96_000, "size": 912_000_000}))].into_iter().chain((2..27).map(|nth| found(nth, 4.0, "FLAC 16/44.1", json!({})))).chain((30..33).map(|nth| found(nth, 3.0, "MP3 320", json!({"kbps": 320, "size": 98_000_000})))).collect()
                };
                told(json!({"ok": true, "id": id, "q": one["q"], "done": one["done"], "people": one["people"], "results": results}))
            }
            (false, "/atlas/api/slskd") => Some(self.soulseek(&sent())),
            (true, "/atlas/api/wants") => told(json!({"items": self.wants, "bundles": self.bundles, "deepcrate": {"on": true, "paused": false}})),
            (false, "/atlas/api/wants") if sent()["ref"].is_string() => {
                self.fixes.unwant(sent()["ref"].as_str()?);
                Some(Reply::json(r#"{"ok":true,"removed":1}"#))
            }
            (false, "/atlas/api/wants") => self.wish(&sent()),
            (true, "/atlas/api/repair") => told(self.fixes.repairs()),
            (false, "/atlas/api/repair") => Some(self.fixes.repair(&sent())),
            (true, "/atlas/api/releases") => {
                let told = told(json!({"groups": self.groups, "ts": now() - 5 * 3600, "running": self.looking}));
                self.looking = false;
                told
            }
            (false, "/atlas/api/releases") => {
                let sent = sent();
                match sent["action"].as_str()? {
                    "check" => self.looking = true,
                    what => self.groups.iter_mut().filter(|one| one["mbid"] == sent["mbid"]).for_each(|one| one["ignored"] = (what == "ignore").into()),
                }
                Some(Reply::json(r#"{"ok":true}"#))
            }
            _ => None,
        }
    }
}
