//! What the pretend Atlas knows besides Navidrome: the songs of a playlist that are not here yet, the wishlist, the playlists
//! that wait from Apple Music, and what was played this month.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value as Json, json};

use crate::common::{Call, Reply};

/// The playlist of Navidrome's that has more to it.
const LIST: &str = "p-2";
/// How long it takes until an import is made.
const MADE_IN: Duration = Duration::from_millis(1500);

struct Import {
    id: &'static str,
    name: &'static str,
    songs: Vec<(String, &'static str, &'static str, Option<String>)>,
    within: Option<&'static str>,
    modified: &'static str,
    art: bool,
    asked: Option<Instant>,
    gone: bool,
    made: bool,
}

pub struct Brought {
    imports: Vec<Import>,
    /// The songs that are missing in the playlist, each with the place it has on the wishlist, and after which song it comes.
    away: Vec<(usize, &'static str, &'static str, &'static str, Json)>,
    wants: usize,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

fn want(id: &str, download: Json) -> Json {
    json!({"id": id, "kind": "song", "title": "", "hold": null, "dl": download})
}

impl Brought {
    pub fn new(songs: &[&str]) -> Brought {
        // Every so many of its songs are here.
        let import = |id, name, many: usize, every: usize, from: usize, modified, within, art| Import {
            id, name, within, modified, art, asked: None, gone: false, made: false,
            songs: (0..many).map(|at| (format!("Song {} of it", at + 1), "Somebody Else", "Elsewhere", (every > 0 && at % every == 0).then(|| songs[(from + at * 5) % songs.len()].to_string()))).collect(),
        };
        Brought {
            imports: vec![
                import("am1", "Rainy windows", 24, 2, 20, "2024-10-17", None, true),
                import("am2", "Rainy windows", 11, 2, 20, "2024-08-02", Some("am1"), false),
                import("am3", "Bus rides", 7, 1, 60, "2025-02-11", None, false),
                import("am4", "A list for the long drive to the coast and all the way back again", 40, 3, 90, "2023-06-30", None, false),
                import("am5", "Untouched", 5, 0, 0, "2021-01-09", None, false),
            ],
            away: vec![
                (0, "Weathervane", "Mira Vale", "High Water", Json::Null),
                (2, "Tin Roof", "Cold Atlas", "Attic Tapes", want("w-1", json!({"state": "downloading", "pct": 40, "label": "Downloading 40%"}))),
                (2, "Salt", "Orla Finch", "Salt", Json::Null),
                (4, "Ferry Song", "Fathom", "Crossings", want("w-2", json!({"state": "inbox"}))),
                (5, "The Last Bus Home from Everywhere", "Lowlight", "Night Service", want("w-3", json!({"state": "failed", "label": "It did not download", "retry": "again"}))),
                (8, "Anchor", "Pale Meridian", "Moorings", Json::Null),
            ],
            wants: 3,
        }
    }

    fn told(&self, list: &Import, whole: bool) -> Json {
        let here: Vec<&String> = list.songs.iter().filter_map(|song| song.3.as_ref()).collect();
        // The other one must be there for this to be a copy.
        let within = list.within.filter(|other| self.imports.iter().any(|one| one.id == *other && !one.gone));
        let mut told = json!({"id": list.id, "name": list.name, "source": "Apple Music", "n": list.songs.len(), "have": here.len(), "modified": list.modified, "within": within,
            "art": list.art.then_some("plcovers/am1.jpg?v=67a1"), "faces": here.iter().take(4).collect::<Vec<_>>(), "nd": if list.asked.is_some() { json!({"on": true}) } else { Json::Null }});
        if whole {
            told["items"] = list.songs.iter().map(|(title, artist, album, here)| json!({"title": title, "artist": artist, "album": album, "state": if here.is_some() { "have" } else { "missing" }})).collect();
        }
        told
    }

    /// The imports whose time has come, each once: the name and its songs that are here.
    pub fn made(&mut self) -> Vec<(String, Vec<String>)> {
        let due = |list: &&mut Import| !list.made && list.asked.is_some_and(|asked| asked.elapsed() > MADE_IN);
        self.imports.iter_mut().filter(due).map(|list| {
            list.made = true;
            (list.name.to_string(), list.songs.iter().filter_map(|song| song.3.clone()).collect())
        }).collect()
    }

    fn new_want(&mut self) -> String {
        self.wants += 1;
        format!("w-{}", self.wants)
    }

    /// `songs` are the ids of all there are, `behind` those of the playlist that has more to it.
    pub fn answer(&mut self, call: &Call, songs: &[&str], behind: &[String]) -> Option<Reply> {
        let is_get = call.request_line.starts_with("GET");
        let sent = || serde_json::from_slice::<Json>(&call.body).unwrap_or_default();
        let ids = |sent: &Json| sent["ids"].as_array().into_iter().flatten().filter_map(|id| id.as_str().map(String::from)).collect::<Vec<_>>();
        let waits = json!({"state": "searching", "label": "Searching Soulseek"});
        Some(match call.path.as_str() {
            "/atlas/api/playlists" if is_get => match call.param("nd") {
                Some(LIST) => {
                    let mut all: Vec<Json> = Vec::new();
                    for at in 0..=behind.len() {
                        all.extend(at.checked_sub(1).map(|at| json!(behind[at])));
                        all.extend(self.away.iter().filter(|one| one.0 == at).map(|(_, title, artist, album, want)| json!({"title": title, "artist": artist, "album": album, "year": "2001", "length": 200, "want": want})));
                    }
                    Reply::json(&json!({"playlist": {"id": "am-morning", "name": "Morning coffee", "source": "Apple Music", "hunting": true, "songs": all}}).to_string())
                }
                Some(_) => Reply::json(r#"{"playlist":null}"#),
                None => Reply::json(&json!({"playlists": self.imports.iter().filter(|list| !list.gone && !list.made).map(|list| self.told(list, false)).collect::<Vec<_>>(), "removed": [], "built": true}).to_string()),
            },
            "/atlas/api/playlists" => {
                let sent = sent();
                let mut done = ids(&sent);
                match sent["action"].as_str()? {
                    "wish" => {
                        done.clear();
                        for at in 0..self.away.len() {
                            if self.away[at].4.is_null() {
                                let id = self.new_want();
                                self.away[at].4 = want(&id, waits.clone());
                                done.push(id);
                            }
                        }
                    }
                    "unwish" => self.away.iter_mut().filter(|one| done.iter().any(|id| one.4["id"] == **id)).for_each(|one| one.4 = Json::Null),
                    // One that is refused, to see that said.
                    "import" if done == ["am5"] => return Some(Reply::page(400, "application/json", br#"{"error":"That playlist isn't there any more."}"#)),
                    what => for list in self.imports.iter_mut().filter(|list| done.iter().any(|id| id == list.id)) {
                        match what {
                            "import" => list.asked = Some(Instant::now()),
                            what => list.gone = what == "remove",
                        }
                    },
                }
                Reply::json(&json!({"ok": true, "ids": done}).to_string())
            }
            "/atlas/api/wants" if !is_get && sent()["ref"].is_null() => {
                let sent = sent();
                match sent["action"].as_str()? {
                    "add" => {
                        let id = self.new_want();
                        let at = self.away.iter().position(|one| sent["title"] == one.1)?;
                        self.away[at].4 = want(&id, waits);
                        Reply::json(&json!({"ok": true, "item": {"id": id}}).to_string())
                    }
                    // One that stays, to see why.
                    "remove" if sent["id"] == "w-2" => Reply::page(400, "application/json", br#"{"error":"It waits in your Inbox."}"#),
                    what => {
                        let one = self.away.iter_mut().find(|one| one.4["id"] == sent["id"])?;
                        match what {
                            "remove" => one.4 = Json::Null,
                            _ => one.4["dl"] = waits,
                        }
                        Reply::json(r#"{"ok":true,"msg":"deepcrate looks once more."}"#)
                    }
                }
            }
            path if is_get && path.starts_with("/atlas/api/playlists/") => match self.imports.iter().find(|list| path.ends_with(&format!("/{}", list.id))) {
                Some(list) => Reply::json(&self.told(list, true).to_string()),
                None => Reply::page(404, "application/json", br#"{"error":"That playlist isn't there."}"#),
            },
            // What was played: 30 of the songs a few times each, all within this hour.
            "/atlas/api/lib" => Reply::json(&json!({"tracks": songs.iter().map(|id| json!([format!("k-{id}")])).collect::<Vec<_>>(), "listensN": HEARD}).to_string()),
            "/atlas/api/listens" => {
                let first = now() - HEARD as u64;
                let gaps: Vec<u64> = (0..HEARD).map(|at| if at == 0 { first } else { 1 }).collect();
                // The first of them the most often.
                let heard: Vec<usize> = (0..HEARD).map(|at| (at * at / 40 % 30) * 7 % songs.len()).collect();
                Reply::json(&json!({"dt": gaps, "ti": heard}).to_string())
            }
            _ => return None,
        })
    }
}

/// How many listens there are.
const HEARD: usize = 400;

/// The months before this one, the last first, as their playlists are called.
pub fn months_before(many: usize) -> Vec<String> {
    const NAMES: [&str; 12] = ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"];
    // Which month a day is in, counted from the year 0 (Howard Hinnant's way).
    let days = now() as i64 / 86_400 + 719_468;
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let month = (5 * (of_era - (365 * year + year / 4 - year / 100)) + 2) / 153;
    let (year, month) = (year + days.div_euclid(146_097) * 400 + i64::from(month >= 10), (month + 2) % 12);
    (1..=many as i64).map(|back| (year * 12 + month - back).div_euclid(12)..(year * 12 + month - back).rem_euclid(12)).map(|at| format!("{} {}", NAMES[at.end as usize], at.start)).collect()
}
