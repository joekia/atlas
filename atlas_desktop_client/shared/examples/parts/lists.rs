//! The pretend server's playlists and the folders they are in. What is changed stays changed while it runs.

use serde_json::{Value as Json, json};

use crate::common::{Call, Reply};

struct List {
    id: String,
    name: String,
    songs: Vec<String>,
    note: &'static str,
    rules: Option<Json>,
    cover: Option<Vec<u8>>,
    /// How often it was changed. A list of playlists says when, and a cover's address goes by that.
    turn: usize,
}

pub struct Lists {
    all: Vec<List>,
    folders: Json,
    made: usize,
}

impl Lists {
    /// `songs` are the ids of all there are.
    pub fn new(songs: &[&str]) -> Lists {
        let some = |from: usize, step: usize, many: usize| songs.iter().skip(from).step_by(step).take(many).map(|id| id.to_string()).collect::<Vec<_>>();
        let list = |id: &str, name: &str, songs: Vec<String>| List { id: id.into(), name: name.into(), songs, note: "", rules: None, cover: None, turn: 0 };
        let mut first = some(0, 1, 5);
        first.extend(some(12, 17, 9));
        let rules = json!({"all": [{"is": {"loved": true}}, {"gt": {"playcount": 3}}], "sort": "playcount", "order": "desc", "limit": 50});
        let months = crate::brought::months_before(4).into_iter().enumerate().map(|(at, name)| list(&format!("p-m{}", at + 1), &name, some(5 + at * 9, 8, 20 - at * 3)));
        Lists {
            all: [
                list("p-1", "Night drive", first),
                list("p-2", "Morning coffee", some(3, 29, 8)),
                list("p-3", "Harbour walks, and the long way home after them", some(7, 11, 22)),
                list("p-4", "Loud rooms", some(31, 5, 40)),
                list("p-5", "Slow Sundays", some(18, 13, 11)),
                list("p-6", "Kitchen radio", some(44, 7, 18)),
                list("p-7", "Coast road", some(60, 9, 12)),
                List { rules: Some(rules), ..list("p-8", "Loved and often", Vec::new()) },
                list("p-9", "Empty shelf", Vec::new()),
                List { note: "AudioMuse mood mix", ..list("p-10", "Relaxed & Happy · Rock, Indie", some(25, 6, 15)) },
            ].into_iter().chain(months).collect(),
            folders: json!({"v": 3, "folders": [{"id": "f-1", "name": "Weekends", "parent": null}, {"id": "f-2", "name": "Summer", "parent": "f-1"}, {"id": "f-3", "name": "Old ones", "parent": null}], "in": {"p-5": "f-1", "p-6": "f-1", "p-7": "f-2"}}),
            made: 0,
        }
    }

    /// The cover that was sent for one, and which of the three pretend covers it has when none was.
    pub fn cover(&self, id: &str) -> Option<Result<&[u8], usize>> {
        let list = self.all.iter().find(|list| Some(list.id.as_str()) == id.strip_prefix("pl-"))?;
        Some(list.cover.as_deref().ok_or_else(|| list.id.bytes().map(usize::from).sum::<usize>() % 3 + 1))
    }

    pub fn songs(&self, id: &str) -> &[String] {
        self.all.iter().find(|list| list.id == id).map_or(&[], |list| &list.songs)
    }

    pub fn add(&mut self, name: &str, songs: Vec<String>) {
        self.made += 1;
        self.all.push(List { id: format!("p-new-{}", self.made), name: name.into(), songs, note: "", rules: None, cover: None, turn: 0 });
    }

    /// None when it is not about playlists. `row` tells a song as Navidrome's own page gets it.
    pub fn answer(&mut self, call: &Call, loved: &[String], row: impl Fn(&str) -> Json) -> Option<Reply> {
        let method = call.request_line.split(' ').next().unwrap_or("");
        let body = || serde_json::from_slice::<Json>(&call.body).unwrap_or_default();
        let named = |key: &str| call.param(key).unwrap_or("").to_string();
        let gone = || Reply::refused(70, "Playlist not found");
        let songs_of = |list: &List| if list.rules.is_some() { loved.to_vec() } else { list.songs.clone() };
        let told = |list: &List| {
            let songs = songs_of(list);
            let seconds: u64 = songs.iter().filter_map(|id| row(id)["duration"].as_u64()).sum();
            json!({"id": list.id, "name": list.name, "songCount": songs.len(), "duration": seconds, "owner": "joey", "comment": list.note, "readonly": list.rules.is_some(),
                "created": "2026-03-04T10:00:00Z", "changed": format!("2026-12-17T02:{:02}:{:02}Z", list.turn / 60, list.turn % 60), "coverArt": format!("pl-{}", list.id)})
        };
        Some(match call.path.as_str() {
            "/rest/getPlaylists" => {
                let mut all: Vec<&List> = self.all.iter().collect();
                all.sort_by_key(|list| list.name.to_lowercase());
                Reply::ok(&format!("\"playlists\":{}", json!({"playlist": all.into_iter().map(told).collect::<Vec<_>>()})))
            }
            // One name that is refused, to see that said.
            "/rest/createPlaylist" | "/rest/updatePlaylist" if named("name") == "Not this" => Reply::refused(50, "Not today"),
            "/rest/createPlaylist" => {
                self.made += 1;
                let list = List { id: format!("p-new-{}", self.made), name: named("name"), songs: Vec::new(), note: "", rules: None, cover: None, turn: 0 };
                let reply = Reply::ok(&format!("\"playlist\":{}", told(&list)));
                self.all.push(list);
                reply
            }
            "/rest/updatePlaylist" => match self.all.iter_mut().find(|list| list.id == named("playlistId")) {
                Some(list) => {
                    (list.name, list.turn) = (named("name"), list.turn + 1);
                    Reply::ok("")
                }
                None => gone(),
            },
            "/rest/deletePlaylist" => {
                self.all.retain(|list| list.id != named("id"));
                Reply::ok("")
            }
            "/atlas/api/playlist-folders" if method == "GET" => Reply::json(&self.folders.to_string()),
            "/atlas/api/playlist-folders" => {
                let mut sent = body();
                if sent["v"] != self.folders["v"] {
                    return Some(Reply::page(409, "application/json", br#"{"error":"changed meanwhile"}"#));
                }
                sent["v"] = json!(sent["v"].as_u64().unwrap_or(0) + 1);
                self.folders = sent;
                Reply::json(r#"{"ok":true}"#)
            }
            "/api/playlist" if method == "POST" => {
                let sent = body();
                let name = sent["name"].as_str()?.to_string();
                // One name that is refused here too.
                if name == "Not this" {
                    return Some(Reply::page(400, "application/json", b"{}"));
                }
                self.made += 1;
                let id = format!("p-new-{}", self.made);
                self.all.push(List { id: id.clone(), name, songs: Vec::new(), note: "", rules: Some(sent["rules"].clone()), cover: None, turn: 0 });
                Reply::json(&json!({"id": id}).to_string())
            }
            path => {
                let mut parts = path.strip_prefix("/api/playlist/")?.split('/');
                let (id, what, at) = (parts.next()?, parts.next().unwrap_or(""), parts.next().and_then(|at| at.parse::<usize>().ok()));
                let Some(list) = self.all.iter_mut().find(|list| list.id == id) else { return Some(Reply::page(404, "application/json", b"{}")) };
                match (method, what, at) {
                    ("GET", "", _) => return Some(Reply::json(&json!({"id": list.id, "name": list.name, "rules": list.rules}).to_string())),
                    ("PUT", "", _) => (list.name, list.rules) = (body()["name"].as_str()?.to_string(), Some(body()["rules"].clone())),
                    ("GET", "tracks", _) => {
                        let rows: Json = songs_of(list).iter().enumerate().map(|(at, id)| {
                            let mut row = row(id);
                            (row["mediaFileId"], row["id"]) = (json!(id), json!((at + 1).to_string()));
                            row
                        }).collect();
                        return Some(Reply::json(&rows.to_string()));
                    }
                    ("POST", "tracks", _) => list.songs.extend(body()["ids"].as_array()?.iter().filter_map(|id| Some(id.as_str()?.to_string()))),
                    ("DELETE", "tracks", _) => {
                        // Any number of places, all counted as they stand before.
                        let out: Vec<usize> = call.query.iter().filter(|(key, _)| key == "id").filter_map(|(_, at)| at.parse().ok()).collect();
                        if out.is_empty() || !out.iter().all(|at| (1..=list.songs.len()).contains(at)) {
                            return None;
                        }
                        let mut at = 0;
                        list.songs.retain(|_| {
                            at += 1;
                            !out.contains(&at)
                        });
                    }
                    ("PUT", "tracks", Some(from)) if (1..=list.songs.len()).contains(&from) => {
                        let to: usize = body()["insert_before"].as_str()?.parse().ok()?;
                        let song = list.songs.remove(from - 1);
                        list.songs.insert((to - 1).min(list.songs.len()), song);
                    }
                    ("POST", "image", _) => {
                        // A form with one file in it: what stands between its head and the last line.
                        let find = |what: &[u8], from: usize| call.body[from..].windows(what.len()).position(|part| part == what).map(|at| at + from);
                        let start = find(b"\r\n\r\n", 0)? + 4;
                        list.cover = Some(call.body[start..find(b"\r\n--atlas-", start)?].to_vec());
                    }
                    ("DELETE", "image", _) => list.cover = None,
                    _ => return None,
                }
                list.turn += 1;
                Reply::json("{}")
            }
        })
    }
}
