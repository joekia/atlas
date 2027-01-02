//! A pretend Atlas with its part of ATLAS Connect: it does what docs/connect.md in Atlas's repository says.
#![allow(dead_code)]

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use crate::common::*;

#[derive(Default)]
pub struct Desk {
    pub boot: String,
    pub rev: u64,
    pub number: u64,
    /// (id, what it said last, when, here, its songs, their stamp, the commands for it)
    pub devices: Vec<(String, Json, Option<Instant>, bool, Json, Json, Vec<Json>)>,
    /// It is an Atlas from before all this.
    pub old: bool,
    /// The line of a question that is asked now is dead: nothing ever comes back on it.
    pub dead: bool,
    /// Song ids that it takes no covers for, whatever they are.
    pub fussy: bool,
    /// It is an Atlas from before a report had "app", and refuses what it does not know.
    pub before_app: bool,
    /// Every queue that was sent to a device.
    pub loads: Vec<Json>,
    /// The mark of the Daily mix that was made last.
    pub mix: String,
    /// Why it did not take something.
    pub refused: Vec<String>,
}

/// What Atlas's own `read_song` and `read_from` ask for (server/atlas_connect.py).
fn wrong(now: &Json, fussy: bool) -> Option<String> {
    let fits = |id: &Json, most: usize, signs: &[u8]| id.as_str().is_some_and(|id| (1..=most).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || signs.contains(&byte)));
    let is_id = |id: &Json| fits(id, 64, b"_-");
    let song = &now["song"];
    if song.is_object() {
        if !is_id(&song["id"]) {
            return Some("song.id isn't an id.".into());
        }
        for (part, is_one) in [("albumId", is_id(&song["albumId"])), ("cover", fits(&song["cover"], 100, b"_-:"))] {
            if !song[part].is_null() && (fussy || !is_one) {
                return Some(format!("song.{part} isn't an id."));
            }
        }
    }
    if let Some(place) = now["from"].as_object() {
        if place.len() > 8 || place.values().any(|value| !value.is_null() && !value.is_string() && !value.is_u64()) {
            return Some("from isn't a place.".into());
        }
    }
    let songs = now["songs"].as_array()?;
    if songs.len() as u64 != now["queue"]["of"].as_u64().unwrap_or(0) { Some("songs isn't the whole queue.".into()) } else { songs.iter().any(|song| !is_id(song)).then(|| "One of songs isn't an id.".into()) }
}

pub struct Atlas {
    pub desk: Mutex<Desk>,
    pub changed: Condvar,
}

impl Atlas {
    pub fn new() -> Arc<Atlas> {
        Arc::new(Atlas { desk: Mutex::new(Desk { boot: "b1".into(), rev: 1, number: 100, ..Desk::default() }), changed: Condvar::new() })
    }

    pub fn change(&self, what: impl FnOnce(&mut Desk)) {
        what(&mut self.desk.lock().unwrap());
        self.changed.notify_all();
    }

    pub fn answer(&self, call: &Call) -> Option<Reply> {
        let path = call.path.strip_prefix("/atlas/api/connect")?;
        let mut desk = self.desk.lock().unwrap();
        if desk.old {
            return Some(Reply::page(404, "application/json", br#"{"error":"not found"}"#));
        }
        let body: Json = serde_json::from_slice(&call.body).unwrap_or_default();
        let who = call.param("device").or(body["device"].as_str()).unwrap_or("").to_string();
        let refused = |status, why: &str| Some(Reply::page(status, "application/json", json!({"error": why}).to_string().as_bytes()));
        match path {
            "" => {
                let told = |name: &str| call.param(name).unwrap_or("").to_string();
                let is_known = told("boot") == desk.boot;
                let (since, after) = if is_known { (told("since").parse().unwrap(), told("after").parse().unwrap()) } else { (0, 0) };
                let began = Instant::now();
                if desk.dead {
                    drop(desk);
                    std::thread::sleep(Duration::from_secs(12));
                    return Some(Reply::page(502, "text/plain", b"dead"));
                }
                loop {
                    let is_here = desk.devices.iter().any(|device| device.0 == who && device.3);
                    if let Some(device) = desk.devices.iter_mut().find(|device| device.0 == who) {
                        device.6.retain(|command| command["n"].as_u64().unwrap() > after);
                    }
                    let commands = desk.devices.iter().find(|device| device.0 == who).map(|device| device.6.clone()).unwrap_or_default();
                    if !is_here || since != desk.rev || !commands.is_empty() || began.elapsed() > Duration::from_secs(2) {
                        let devices: Vec<Json> = desk.devices.iter().map(|(id, now, when, here, ..)| {
                            let age = when.unwrap().elapsed().as_millis() as u64;
                            if !here {
                                let mut gone = json!({"device": id, "here": false, "name": now["name"], "kind": now["kind"], "away": age});
                                if now["app"].is_object() {
                                    gone["app"] = now["app"].clone();
                                }
                                return gone;
                            }
                            let mut told = now.clone();
                            (told["here"], told["age"]) = (true.into(), age.into());
                            told.as_object_mut().unwrap().remove("songs");
                            told
                        }).collect();
                        let wants = if is_here { json!([]) } else { json!(["now"]) };
                        let mut told = json!({"boot": desk.boot, "rev": desk.rev, "wants": wants, "devices": devices, "commands": commands});
                        if !desk.mix.is_empty() {
                            told["mix"] = desk.mix.as_str().into();
                        }
                        return Some(Reply::json(&told.to_string()));
                    }
                    desk = self.changed.wait_timeout(desk, Duration::from_millis(200)).unwrap().0;
                }
            }
            "/now" => {
                assert!(!call.body.windows(6).any(|part| part == b"sesame" || part == b"/rest/"), "a sign-in went to Atlas");
                if let Some(why) = wrong(&body, desk.fussy).or_else(|| (desk.before_app && !body["app"].is_null()).then(|| "app isn't known.".to_string())) {
                    desk.refused.push(why.clone());
                    return refused(400, &why);
                }
                let place = desk.devices.iter().position(|device| device.0 == who).unwrap_or_else(|| {
                    desk.devices.push((who.clone(), Json::Null, None, true, Json::Null, Json::Null, Vec::new()));
                    desk.devices.len() - 1
                });
                let device = &mut desk.devices[place];
                if body["songs"].is_array() {
                    (device.4, device.5) = (body["songs"].clone(), body["queue"]["stamp"].clone());
                }
                let wants = if !body["queue"].is_null() && device.5 != body["queue"]["stamp"] { json!(["songs"]) } else { json!([]) };
                (device.1, device.2, device.3) = (body, Some(Instant::now()), true);
                desk.rev += 1;
                self.changed.notify_all();
                Some(Reply::json(&json!({"ok": true, "boot": desk.boot, "wants": wants}).to_string()))
            }
            "/do" => {
                desk.number += 1;
                let (number, to) = (desk.number, body["to"].clone());
                let Some(device) = desk.devices.iter_mut().find(|device| to == device.0.as_str() && device.3) else { return refused(404, "That device isn't here any more.") };
                if !device.1["takes"].as_array().unwrap().contains(&body["do"]) {
                    return refused(409, "It can't do that.");
                }
                if body["do"] == "load" {
                    desk.loads.push(body.clone());
                }
                let Some(device) = desk.devices.iter_mut().find(|device| to == device.0.as_str()) else { return refused(404, "gone") };
                let mut command = body.clone();
                command["n"] = number.into();
                device.6.push(command);
                self.changed.notify_all();
                Some(Reply::json(&json!({"ok": true, "n": number}).to_string()))
            }
            "/bye" => {
                if let Some(device) = desk.devices.iter_mut().find(|device| device.0 == who) {
                    device.3 = false;
                }
                desk.rev += 1;
                self.changed.notify_all();
                Some(Reply::json(r#"{"ok": true}"#))
            }
            "/queue" => {
                let Some(device) = desk.devices.iter().find(|device| device.0 == who && device.3) else { return refused(404, "That device isn't here any more.") };
                let (now, age) = (&device.1, device.2.unwrap().elapsed().as_millis() as u64);
                Some(Reply::json(&json!({"device": who, "songs": device.4, "stamp": device.5, "index": now["queue"]["index"], "at": now["at"], "age": age,
                    "playing": now["playing"], "repeat": now["repeat"], "from": now["from"]}).to_string()))
            }
            other => panic!("Atlas has no {other}"),
        }
    }
}
