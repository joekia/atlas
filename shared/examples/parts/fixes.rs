//! What the pretend Library Doctor found wrong with the library, and the repairs of the pretend Atlas. A press does what
//! it says, and Undo takes it back.

use std::collections::BTreeMap;

use serde_json::{Value as Json, json};

use crate::common::Reply;
use crate::tray::{now, with};

/// A search and a download go one step on each time they are asked for.
pub struct Fixes {
    state: Json,
    repairs: Vec<Json>,
    /// What was taken off the lists, by what brings it back.
    gone: BTreeMap<String, Json>,
    /// How often Doctor is still to say that it is looking.
    looks: usize,
}

fn album(id: u64, artist: &str, title: &str, year: u64, more: Json) -> (String, Json) {
    let one = json!({"id": id, "artist": artist, "title": title, "year": year, "tracks": 10, "expected": 10, "formats": ["FLAC"], "bitdepth": 16, "samplerate": 44_100, "size": 300_000_000, "folder": format!("{artist}/({year}) {title}"), "wanted": false});
    (id.to_string(), with(one, more))
}

fn song(id: u64, album: u64, track: u64, title: &str, length: f64, detail: &str, more: Json) -> Json {
    with(json!({"id": id, "album": album, "disc": 1, "track": track, "title": title, "artist": "Mira Vale", "format": "FLAC", "size": 30_000_000, "length": length, "exists": true, "path": format!("{title}.flac"), "check": "bad", "detail": detail}), more)
}

fn copy(id: &str, length: u64, folder: &str, quality: &str, size: u64, free: bool, queue: u64) -> Json {
    json!({"copy": id, "length": length, "folder": folder, "quality": quality, "size": size, "free": free, "queue": queue, "speed": 900_000})
}

fn copies(length: u64) -> Json {
    json!([
        copy("c1", length, "Low Tide (2021)", "FLAC 16/44.1", 23_000_000, true, 0), copy("c2", length, "2021 - Low Tide [24-96]", "FLAC 24/96", 71_000_000, false, 3), copy("c3", length - 1, "Mira Vale - Low Tide", "FLAC 16/44.1", 22_000_000, true, 0),
        copy("c4", length, "Mira", "FLAC 16/44.1", 23_000_000, false, 1), copy("c5", length, "Low Tide (Deluxe Edition) with a name that goes on for a while", "FLAC 16/44.1", 23_400_000, true, 0), copy("c6", length, "lossless", "FLAC 16/44.1", 23_000_000, true, 0),
    ])
}

fn repair(song: u64, title: &str, artist: &str, of: f64, plays: f64, state: &str, more: Json) -> Json {
    with(json!({"song": song, "title": title, "artist": artist, "of": of, "state": state, "yours": {"plays": plays, "quality": "FLAC 24/96", "size": 60_000_000}}), more)
}

fn state() -> Json {
    let albums: serde_json::Map<String, Json> = [
        album(1, "Mira Vale", "Low Tide", 2021, json!({"bitdepth": 24, "samplerate": 96_000})),
        album(2, "Northern Relay", "Signals from the Coast", 2018, json!({"bitdepth": 24, "samplerate": 96_000, "tracks": 2})),
        album(3, "Hoshi Trio", "Late Trains", 2024, json!({"formats": ["FLAC", "MP3"], "tracks": 5})),
        album(4, "Fathom", "Orchard Letters", 1985, json!({"tracks": 6, "expected": 32})),
        album(5, "Lowlight", "Station Weather", 1996, json!({"wanted": true, "tracks": 8})),
        album(6, "Dovetail", "Lantern Gardens", 2018, json!({})),
        album(7, "Juniper Static", "Meridian Signals", 1977, json!({"tracks": 11, "formats": ["MP3"], "size": 90_000_000, "folder": "Juniper Static/(1977) Meridian Signals (MP3)"})),
        album(8, "Juniper Static", "Meridian Signals", 1977, json!({"tracks": 9})),
        album(9, "Quiet Machines", "Quarry Rooms", 1988, json!({})),
    ]
    .into_iter()
    .collect();
    let numbers: Vec<String> = (1..=32_u64).filter(|n| ![15, 17, 22, 27, 28, 32].contains(n)).map(|n| n.to_string()).collect();
    json!({
        "token": "token", "version": "2.22.0", "run": {"finished": now() - 28_800, "files": 4776, "error": "", "running": false, "progress": "", "next": "04:30"}, "albums": albums,
        "findings": [
            {"album": 1, "found": [{"kind": "decode", "label": "x", "items": [
                song(11, 1, 1, "Paper Boats", 214.0, "Skips 1.2 s of audio at 1:52 and 3 more spots (invalid residual)", json!({})),
                song(12, 1, 5, "A Song With Quite a Long Name Indeed (feat. Somebody Else)", 100.0, "No audio could be decoded (bad header)", json!({})),
            ]}]},
            {"album": 2, "found": [{"kind": "short", "label": "x", "items": [
                song(21, 2, 1, "Glasshouse", 241.0, "Plays 3:50 of 4:01", json!({"ends": "breaks", "of": 241.0, "plays": 230.0})),
                song(22, 2, 2, "Afterimage", 172.0, "Plays 2:31 of 2:52", json!({"ends": "breaks", "of": 172.0, "plays": 151.0})),
            ]}]},
            {"album": 3, "found": [{"kind": "short", "label": "x", "items": [song(31, 3, 4, "Small Hours", 12.0, "Plays 0:11 of 0:12", json!({"ends": "quiet", "of": 12.0, "plays": 11.0}))]}]},
            {"album": 6, "found": [{"kind": "cover", "label": "No cover art in the folder or the files", "items": []}]},
            {"album": 9, "found": [{"kind": "short", "label": "x", "items": [song(91, 9, 1, "Letter Station", 200.0, "Plays 2:51 of 3:20", json!({"ends": "breaks", "of": 200.0, "plays": 171.0}))]}]},
        ],
        "incomplete": [
            {"album": 1, "missing": ["9"], "missingDiscs": 0, "have": 10, "of": 11, "titles": ["Half Light"]},
            {"album": 4, "missing": numbers, "missingDiscs": 0, "have": 6, "of": 32, "titles": null},
            {"album": 5, "missing": [], "missingDiscs": 1, "have": 8, "of": 15, "titles": ["Opening", "Undertow", "Carousel", "The Road Down", "Kitchen Light", "Salt", "Coda"]},
        ],
        "dupes": [{"key": "album:7-8", "why": ["Same artist + title"], "keep": 8, "albums": [7, 8], "fill": 2, "fills": {"7": 0, "8": 2}, "lack": {"7": [], "8": ["Low", "High"]}, "lost": []}],
        "trackDupes": [{"key": "track:41-42", "sameFile": false, "items": [song(41, 4, 22, "Nanou", 205.0, "", json!({"artist": "Fathom", "size": 11_683_054})), song(42, 4, 32, "Nanou", 205.0, "", json!({"artist": "Fathom", "format": "MP3", "size": 8_443_619}))]}],
        "missing": [song(51, 6, 9, "Away", 100.0, "", json!({"artist": "Dovetail"}))], "broken": [],
        "orphans": [{"path": "Nobody/Album", "files": 3, "size": 40_000_000}], "stray": [], "leftovers": [{"path": "Rook/Old", "files": ["cover.jpg", "a.log", "b.cue", "c.txt", "d.nfo"]}],
        "navidrome": {"missing": [{"id": "nd-1", "title": "Ghost", "artist": "Rook", "album": "Belfry"}, {"id": "nd-2", "title": "Ghoul", "artist": "Rook", "album": "Belfry"}]},
        "reports": [{"id": 8, "album": 6, "artist": "Dovetail", "title": "Lantern Gardens", "kinds": ["badcover", "titles"], "note": "It is the blue one", "status": "open"}],
        "intake": {
            "held": [{"id": "h1", "name": "Vale - Night", "when": now() - 90_000, "total": 12, "bad": 2, "artist": "Mira Vale", "album": "Night", "files": [["01 Dusk.flac", "Cut off at 1:00 of 3:20"], ["02 Dawn.flac", "Skips 1.2 s of audio at 2:10 and 1 more spot"]]}],
            "stuck": [{"name": "Kilo (Blue)", "songs": 0, "size": 0, "changed": now() - 90_000, "settled": true}, {"name": "All of it", "songs": 9, "size": 190_000_000, "changed": now() - 7200, "settled": true}],
        },
    })
}

/// Takes those that are so out of a list, and hands them back.
fn out_of(list: &mut Json, is_it: impl Fn(&Json) -> bool) -> Vec<Json> {
    let all = list.as_array_mut().map(std::mem::take).unwrap_or_default();
    let (gone, left): (Vec<Json>, Vec<Json>) = all.into_iter().partition(is_it);
    *list = left.into();
    gone
}

impl Fixes {
    pub fn new() -> Fixes {
        let repairs = vec![
            repair(11, "Paper Boats", "Mira Vale", 214.0, 214.0, "found", json!({"copies": copies(214), "early": 12, "other": 0, "unsaid": 0})),
            repair(22, "Afterimage", "Northern Relay", 172.0, 151.0, "here", json!({"whole": true, "same": true, "new": {"plays": 172.2, "quality": "FLAC 16/44.1", "size": 71_000_000}})),
            repair(91, "Letter Station", "Quiet Machines", 200.0, 171.0, "getting", json!({"still": true, "got": 28_400_000, "size": 71_000_000, "place": 0, "copy": {"folder": "1988 - Quarry Rooms [24-96]", "quality": "FLAC 24/96"}})),
        ];
        Fixes { state: state(), repairs, gone: BTreeMap::new(), looks: 0 }
    }

    pub fn state(&mut self) -> Json {
        let mut told = self.state.clone();
        if self.looks > 0 {
            self.looks -= 1;
            told["run"] = json!({"running": true, "progress": "Playing through file 3 of 10", "files": 0, "error": ""});
        }
        told
    }

    /// The repairs as they stand, and those that move are a step further the next time.
    pub fn repairs(&mut self) -> Json {
        let told = json!({"repairs": self.repairs});
        for one in self.repairs.iter_mut().filter(|one| one["still"] != true) {
            let next = match one["state"].as_str().unwrap_or("") {
                "searching" if one["copies"].is_null() => json!({"copies": [copies(200)[0].clone()]}),
                "searching" => json!({"state": "found", "copies": copies(200), "early": 1, "other": 2, "unsaid": 0}),
                "getting" if one["got"].as_u64() < Some(60_000_000) => json!({"got": one["got"].as_u64().unwrap_or(0) + 30_000_000}),
                "getting" => json!({"state": "checking"}),
                "checking" => json!({"state": "here", "whole": true, "same": null, "new": {"plays": one["of"], "quality": "FLAC 24/96", "size": 71_000_000}}),
                _ => continue,
            };
            *one = with(one.take(), next);
        }
        told
    }

    /// What Atlas is asked to do about a song.
    pub fn repair(&mut self, sent: &Json) -> Reply {
        let at = self.repairs.iter().position(|one| one["song"] == sent["song"]);
        match (sent["action"].as_str().unwrap_or(""), at) {
            ("search", _) => {
                self.repairs.retain(|one| one["song"] != sent["song"]);
                let item = self.state["findings"].as_array().into_iter().flatten().flat_map(|one| one["found"].as_array().unwrap()).flat_map(|one| one["items"].as_array().unwrap()).find(|one| one["id"] == sent["song"]).cloned().unwrap_or_default();
                let length = item["length"].as_f64().unwrap_or(200.0);
                self.repairs.push(repair(sent["song"].as_u64().unwrap_or(0), item["title"].as_str().unwrap_or(""), "", length, item["plays"].as_f64().unwrap_or(length), "searching", json!({})));
            }
            ("get", Some(_)) if sent["copy"] == "c3" => return Reply::page(404, "application/json", br#"{"error":"That copy isn't there any more. Search again."}"#),
            ("get", Some(at)) => {
                let copy = self.repairs[at]["copies"].as_array().into_iter().flatten().find(|one| one["copy"] == sent["copy"]).cloned().unwrap_or_default();
                self.repairs[at] = with(self.repairs[at].take(), json!({"state": "getting", "got": 0, "size": 71_000_000, "place": 0, "copy": copy}));
            }
            (_, Some(at)) => drop(self.repairs.remove(at)),
            _ => {}
        }
        Reply::json(r#"{"ok":true}"#)
    }

    /// Takes an album whose clean copy was wanted off the wishlist again. `of` is "a5".
    pub fn unwant(&mut self, of: &str) {
        self.state["albums"][of.trim_start_matches('a')]["wanted"] = false.into();
    }

    pub fn doctor(&mut self, sent: &Json, bin: &mut Vec<Json>) -> Option<Reply> {
        let say = |words: &str, undo: Json| Some(Reply::json(&json!({"ok": true, "msg": words, "undo": undo}).to_string()));
        let said = |words: &str| say(words, Json::Null);
        let thrown = |bin: &mut Vec<Json>, label: &str, origin: &str| bin.insert(0, json!({"id": format!("l:{}", bin.len() + 40), "label": label, "origin": origin, "where": "library", "created": now(), "daysLeft": 14.0, "audio": 1, "size": 30_000_000}));
        let (id, state) = (&sent["id"], &mut self.state);
        // A song that is off the list with all that was on it.
        let findings = |state: &mut Json, is_it: &dyn Fn(&Json) -> bool| {
            let was = state["findings"].clone();
            for one in state["findings"].as_array_mut().into_iter().flatten() {
                for found in one["found"].as_array_mut().into_iter().flatten().filter(|found| !found["items"].as_array().is_some_and(Vec::is_empty)) {
                    out_of(&mut found["items"], is_it);
                    if found["items"].as_array().is_some_and(Vec::is_empty) {
                        found["kind"] = "done".into();
                    }
                }
                out_of(&mut one["found"], |found| found["kind"] == "done");
            }
            out_of(&mut state["findings"], |one| one["found"].as_array().is_some_and(Vec::is_empty));
            json!({"findings": was})
        };
        match sent["op"].as_str()? {
            "album_fine" => {
                let before = state.clone();
                for list in ["findings", "incomplete", "reports"] {
                    out_of(&mut state[list], |one| one["album"] == sent["aid"]);
                }
                let key = format!("fine:{}", sent["aid"]);
                self.gone.insert(key.clone(), before);
                say("Marked as fine.", json!({"op": "unignore", "keys": [key]}))
            }
            "ignore" => {
                let (before, key) = (state.clone(), sent["key"].as_str()?);
                match key.split_once(':')? {
                    ("inc", aid) => drop(out_of(&mut state["incomplete"], |one| one["album"].to_string() == aid)),
                    ("health", _) => {
                        let mut parts = key.split(':').skip(1);
                        let (aid, kind) = (parts.next()?, parts.next()?);
                        state["findings"].as_array_mut()?.iter_mut().filter(|one| one["album"].to_string() == aid).for_each(|one| drop(out_of(&mut one["found"], |found| found["kind"] == kind)));
                        out_of(&mut state["findings"], |one| one["found"].as_array().is_some_and(Vec::is_empty));
                    }
                    ("album", _) => drop(out_of(&mut state["dupes"], |one| one["key"] == key)),
                    _ => drop(out_of(&mut state["trackDupes"], |one| one["key"] == key)),
                }
                self.gone.insert(key.to_string(), before);
                said("Marked as fine.")
            }
            "unignore" => {
                if let Some(before) = sent["keys"][0].as_str().and_then(|key| self.gone.remove(key)) {
                    *state = before;
                }
                said("It is back.")
            }
            "file_ok" => {
                findings(state, &|one| sent["ids"].as_array().is_some_and(|ids| ids.contains(&one["id"])));
                said("Doctor leaves them alone.")
            }
            "want_clean" if sent["aid"] == 4 => said_no("Atlas can't be reached."),
            "want_clean" => {
                state["albums"][sent["aid"].to_string()]["wanted"] = true.into();
                said("On your wishlist.")
            }
            "cover_add" => said_no("Cover Art Archive has no front cover for this release."),
            "keep_album" => {
                let one = out_of(&mut state["dupes"], |one| one["key"] == sent["key"]);
                thrown(bin, if one.is_empty() { "?" } else { "dupes Juniper Static - Meridian Signals" }, "library");
                said("Kept Juniper Static - Meridian Signals. The other copy is in the trash for 14 days.")
            }
            "report_fixed" => {
                state["reports"][0]["status"] = "fixed".into();
                said("Marked as fixed.")
            }
            "report_reopen" => {
                state["reports"][0]["status"] = "open".into();
                said("Opened again.")
            }
            "trash_item" => {
                out_of(&mut state["trackDupes"], |one| one["items"].as_array().is_some_and(|items| items.iter().any(|one| one["id"] == *id)));
                thrown(bin, "Fathom - Nanou", "library");
                said("Moved it to the trash.")
            }
            "forget_item" => {
                out_of(&mut state["missing"], |one| one["id"] == *id);
                said("Took it off the list.")
            }
            "trash_path" => {
                for list in ["orphans", "leftovers", "stray"] {
                    out_of(&mut state[list], |one| one["path"] == sent["path"]);
                }
                said("Moved it to the trash.")
            }
            "intake_release" | "intake_trash" | "want_held" => {
                out_of(&mut state["intake"]["held"], |one| one["id"] == *id);
                said("Done.")
            }
            "intake_stuck_send" | "intake_stuck_trash" => {
                out_of(&mut state["intake"]["stuck"], |one| one["name"] == sent["name"]);
                said("Done.")
            }
            "nd_remove" if *id == "nd-2" => said_no("Couldn't reach Navidrome."),
            "nd_remove" => {
                out_of(&mut state["navidrome"]["missing"], |one| one["id"] == *id);
                said("Took it off Navidrome's list.")
            }
            "nd_remove_all" => {
                out_of(&mut state["navidrome"]["missing"], |_| true);
                said("Took them off Navidrome's list.")
            }
            "nd_rescan" => said("Navidrome is looking."),
            "health_run" => {
                self.looks = 1;
                said("Doctor is looking.")
            }
            "repair_put" => {
                let was = findings(state, &|one| one["id"] == sent["song"]);
                let one = self.repairs.iter_mut().find(|one| one["song"] == sent["song"])?;
                *one = with(one.take(), json!({"state": "in"}));
                self.gone.insert(format!("repair:{}", sent["song"]), was);
                let title = one["title"].as_str().unwrap_or("").to_string();
                thrown(bin, &title, "repair");
                say(&format!("{title} is whole again. The old file is in the trash for 14 days."), json!({"op": "repair_undo", "song": sent["song"]}))
            }
            "repair_undo" => {
                if let Some(was) = self.gone.remove(&format!("repair:{}", sent["song"])) {
                    state["findings"] = was["findings"].clone();
                }
                if let Some(one) = self.repairs.iter_mut().find(|one| one["song"] == sent["song"]) {
                    *one = with(one.take(), json!({"state": "here"}));
                }
                out_of_bin(bin);
                said("The old file is back.")
            }
            "repair_away" => {
                self.repairs.retain(|one| one["song"] != sent["song"]);
                said("Threw it away.")
            }
            _ => None,
        }
    }
}

fn said_no(words: &str) -> Option<Reply> {
    Some(Reply::page(400, "application/json", json!({"ok": false, "msg": words}).to_string().as_bytes()))
}

fn out_of_bin(bin: &mut Vec<Json>) {
    if let Some(at) = bin.iter().position(|one| one["origin"] == "repair") {
        bin.remove(at);
    }
}
