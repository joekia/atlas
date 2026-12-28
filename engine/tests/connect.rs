//! ATLAS Connect, with two devices that play for real (on pretend sound devices) and a pretend Atlas between them, which
//! does what docs/connect.md in Atlas's repository says. Atlas's own side is tested there.

#![cfg(feature = "navidrome")]

mod common;
#[path = "common/table.rs"]
mod table;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::connect::Connect;
use audio_probe::system::Press;
use common::*;
use serde_json::{Value as Json, json};
use table::*;

// ---- Atlas

#[derive(Default)]
struct Desk {
    boot: String,
    rev: u64,
    number: u64,
    /// (id, what it said last, when, here, its songs, their stamp, the commands for it)
    devices: Vec<(String, Json, Option<Instant>, bool, Json, Json, Vec<Json>)>,
    /// It is an Atlas from before all this.
    old: bool,
}

struct Atlas {
    desk: Mutex<Desk>,
    changed: Condvar,
}

impl Atlas {
    fn new() -> Arc<Atlas> {
        Arc::new(Atlas { desk: Mutex::new(Desk { boot: "b1".into(), rev: 1, number: 100, ..Desk::default() }), changed: Condvar::new() })
    }

    fn change(&self, what: impl FnOnce(&mut Desk)) {
        what(&mut self.desk.lock().unwrap());
        self.changed.notify_all();
    }

    fn answer(&self, call: &Call) -> Option<Reply> {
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
                                return json!({"device": id, "here": false, "name": now["name"], "kind": now["kind"], "away": age});
                            }
                            let mut told = now.clone();
                            (told["here"], told["age"]) = (true.into(), age.into());
                            told.as_object_mut().unwrap().remove("songs");
                            told
                        }).collect();
                        let wants = if is_here { json!([]) } else { json!(["now"]) };
                        return Some(Reply::json(&json!({"boot": desk.boot, "rev": desk.rev, "wants": wants, "devices": devices, "commands": commands}).to_string()));
                    }
                    desk = self.changed.wait_timeout(desk, Duration::from_millis(200)).unwrap().0;
                }
            }
            "/now" => {
                assert!(!call.body.windows(6).any(|part| part == b"sesame" || part == b"/rest/"), "a sign-in went to Atlas");
                let place = desk.devices.iter().position(|device| device.0 == who).unwrap_or_else(|| {
                    desk.devices.push((who.clone(), Json::Null, None, true, Json::Null, Json::Null, Vec::new()));
                    desk.devices.len() - 1
                });
                let device = &mut desk.devices[place];
                if body["songs"].is_array() {
                    assert_eq!(body["songs"].as_array().unwrap().len(), body["queue"]["of"].as_u64().unwrap() as usize);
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

// ---- The devices

struct One {
    table: Table,
    connect: Arc<Connect<App>>,
}

fn folder() -> PathBuf {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    std::env::temp_dir().join(format!("atlas-connect-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)))
}

fn server(atlas: &Arc<Atlas>) -> FakeNavidrome {
    let (atlas, library) = (atlas.clone(), library());
    FakeNavidrome::start_with_open_lines(move |call| match (call.path.as_str(), call.param("id")) {
        ("/rest/getSong", Some(id)) if id.starts_with("gone") => Reply::refused(70, "not found"),
        _ => atlas.answer(call).unwrap_or_else(|| library(call)),
    })
}

fn one(server: &FakeNavidrome, name: &str, kind: &'static str, songs: &[&str]) -> One {
    let table = table(server, songs);
    table.playing.start();
    let connect = Connect::new(table.playing.clone(), &folder().join("connect.json"), kind, name).unwrap();
    connect.start();
    One { table, connect }
}

impl One {
    fn me(&self) -> String {
        self.connect.list()["me"].as_str().unwrap().to_string()
    }

    /// The other device, as this one sees it.
    fn sees(&self, other: &One) -> Json {
        let id = other.me();
        self.connect.list()["devices"].as_array().unwrap().iter().find(|device| device["device"] == id.as_str()).cloned().unwrap_or_default()
    }

    fn until(&self, other: &One, what: &str, is_so: impl Fn(&Json) -> bool) -> Json {
        let began = Instant::now();
        loop {
            let seen = self.sees(other);
            if is_so(&seen) {
                return seen;
            }
            assert!(began.elapsed() < Duration::from_secs(10), "waited ten seconds for {what}, and it is {seen}");
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// The sound stands still, but the song counts as playing.
    fn stands_still(&self) {
        self.table.speaker.held.store(true, Ordering::SeqCst);
    }
}

fn two(atlas: &Arc<Atlas>, mine: &[&str], theirs: &[&str]) -> (FakeNavidrome, One, One) {
    let server = server(atlas);
    let (mac, pc) = (one(&server, "MacBook", "mac", mine), one(&server, "Gaming PC", "windows", theirs));
    mac.until(&pc, "the PC to be on the list", |device| device["here"] == true);
    pc.until(&mac, "the Mac to be on the list", |device| device["here"] == true);
    (server, mac, pc)
}

#[test]
fn each_sees_what_the_other_plays() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2", "s-3"]);
    let list = mac.connect.list();
    // This device comes first.
    assert_eq!((&list["on"], &list["name"], &list["devices"][0]["name"], &list["devices"][0]["device"]), (&json!(true), &json!("MacBook"), &json!("MacBook"), &list["me"]));
    pc.stands_still();
    pc.table.jump(0);
    let seen = mac.until(&pc, "the song", |device| device["playing"] == true);
    assert_eq!((&seen["song"]["id"], &seen["song"]["title"], &seen["name"], &seen["kind"], &seen["queue"]["of"]), (&json!("s-2"), &json!("S-2"), &json!("Gaming PC"), &json!("windows"), &json!(2)));
    assert!(seen["age"].is_null() && !seen["takes"].as_array().unwrap().contains(&json!("volume")), "{seen}");
    // The page was told by itself too.
    assert!(mac.table.app.connected.lock().unwrap().iter().any(|news| news["devices"][1]["song"]["id"] == "s-2"));
    pc.connect.bye();
    let gone = mac.until(&pc, "the PC to be away", |device| device["here"] == false);
    assert!(gone["song"].is_null() && gone["away"].is_u64() && gone["name"] == "Gaming PC", "{gone}");
    let why = mac.connect.send(&json!({"to": pc.me(), "do": "play"})).unwrap_err();
    assert_eq!(why, "That device isn't here any more.");
}

#[test]
fn a_press_here_is_done_there() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2", "s-3", "s-4"]);
    pc.stands_still();
    let to = pc.me();
    let send = |what: &str, more: Json| {
        let mut press = json!({"to": to, "do": what});
        more.as_object().unwrap().iter().for_each(|(name, value)| press[name] = value.clone());
        mac.connect.send(&press)
    };
    // What comes back is that it was done, and this device sees it at once.
    send("play", json!({})).unwrap();
    assert_eq!(mac.sees(&pc)["playing"], true);
    // The page had the news of it before the answer.
    assert_eq!(mac.table.app.connected.lock().unwrap().last().unwrap()["devices"][1]["playing"], true);
    send("next", json!({})).unwrap();
    assert_eq!(mac.until(&pc, "the next song", |device| device["song"]["id"] == "s-3")["queue"]["index"], 1);
    send("repeat", json!({"mode": "all"})).unwrap();
    mac.until(&pc, "repeat", |device| device["repeat"] == "all");
    let stamp = mac.sees(&pc)["queue"]["stamp"].clone();
    send("jump", json!({"index": 0, "stamp": stamp})).unwrap();
    mac.until(&pc, "the first song", |device| device["song"]["id"] == "s-2");
    // A place in a queue that is another one by now would be the wrong song.
    assert_eq!(send("jump", json!({"index": 0, "stamp": "old"})).unwrap_err(), "The queue is another one by now.");
    // The refusal was that one's: the next press is fine.
    send("pause", json!({})).unwrap();
    let seen = mac.until(&pc, "the pause", |device| device["playing"] == false);
    assert_eq!(seen["said"], "");
    assert!(!pc.table.playing.goes());
    // Under a music video the song is paused already, and Pause is the video's.
    send("play", json!({})).unwrap();
    pc.table.app.video.store(true, Ordering::SeqCst);
    send("pause", json!({})).unwrap();
    assert!(pc.table.playing.goes());
    // Nothing of this is anybody else's doing.
    assert!(!mac.table.playing.goes());
    assert!(pc.table.lines().contains("connect: another device, next"));
}

#[test]
fn play_here_brings_the_music_here() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2", "s-3", "gone-4", "s-5"]);
    pc.stands_still();
    mac.stands_still();
    pc.table.playing.change(|queue| {
        let then = queue.jump(1);
        queue.come_from(&json!({"kind": "album", "id": "al-1", "name": "Souvlaki"}));
        queue.repeat("all")?;
        then
    }).unwrap();
    mac.table.playing.press(Press::Shuffle(true)).unwrap();
    mac.until(&pc, "the song", |device| device["song"]["id"] == "s-3" && device["playing"] == true && device["queue"]["of"] == 4);
    mac.connect.here(&pc.me()).unwrap();
    // The queue is here in the order it had there, without the song that is gone, and the other one stands.
    let told = mac.table.playing.told();
    let ids: Vec<&str> = told["songs"].as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap()).collect();
    assert_eq!((ids, &told["at"], &told["shuffle"], &told["repeat"], &told["from"]["name"]), (vec!["s-2", "s-3", "s-5"], &json!(1), &json!(false), &json!("all"), &json!("Souvlaki")));
    assert!(mac.table.playing.goes() && !pc.table.playing.goes());
    // Back again, from the other side.
    mac.connect.there(&pc.me()).unwrap();
    assert!(pc.table.playing.goes() && !mac.table.playing.goes());
    let told = pc.table.playing.told();
    assert_eq!((told["songs"].as_array().unwrap().len(), &told["player"]["song"]["id"]), (3, &json!("s-3")));
}

#[test]
fn it_plays_on_there_when_it_cannot_be_played_here() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["gone-1", "s-2"]);
    pc.stands_still();
    // A song that isn't in the library any more.
    atlas.change(|desk| {
        let pc = desk.devices.iter_mut().find(|device| device.1["name"] == "Gaming PC").unwrap();
        pc.1["playing"] = true.into();
    });
    let before = mac.table.playing.told()["songs"].clone();
    let why = mac.connect.here(&pc.me()).unwrap_err();
    assert_eq!((why.as_str(), &mac.table.playing.told()["songs"]), ("The song isn't in the library any more.", &before));
    // No sound comes out here.
    pc.table.jump(1);
    mac.until(&pc, "the song", |device| device["song"]["id"] == "s-2" && device["playing"] == true);
    mac.table.speaker.refuses.store(true, Ordering::SeqCst);
    assert!(mac.connect.here(&pc.me()).is_err());
    assert!(pc.table.playing.goes(), "it was told to pause, and nothing plays anywhere");
}

#[test]
fn a_queue_that_waits_there_waits_here() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1", "s-2"], &["s-3"]);
    pc.table.speaker.held.store(true, Ordering::SeqCst);
    pc.table.jump(0);
    mac.until(&pc, "the song", |device| device["playing"] == true);
    // Handed over while it stands: it stands there too, at the same place, and what played there is over.
    mac.connect.there(&pc.me()).unwrap();
    let shown = pc.table.shown();
    assert_eq!((&shown["song"]["id"], &shown["goes"]), (&json!("s-1"), &json!(false)));
    let command = json!({"to": pc.me(), "do": "load", "songs": ["s-2", "s-1"], "index": 1, "at": 2.0, "playing": false, "repeat": "off", "place": null});
    mac.connect.send(&command).unwrap();
    let shown = pc.table.shown();
    assert_eq!((&shown["song"]["id"], &shown["at"], &shown["goes"]), (&json!("s-1"), &json!(2.0), &json!(false)));
    pc.table.playing.press(Press::Play).unwrap();
    assert!(pc.table.until("the sound", |shown| shown["moves"] == true)["at"].as_f64().unwrap() >= 2.0);
}

#[test]
fn atlas_may_be_started_again_or_know_nothing_of_it() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2"]);
    atlas.change(|desk| {
        let number = desk.number;
        *desk = Desk { boot: "b2".into(), rev: 1, number: number + 1000, ..Desk::default() };
    });
    // What they knew of each other is from before, so it is Atlas that says when both are back.
    let began = Instant::now();
    while atlas.desk.lock().unwrap().devices.len() < 2 {
        assert!(began.elapsed() < Duration::from_secs(10), "they are not back");
        thread::sleep(Duration::from_millis(10));
    }
    pc.stands_still();
    mac.connect.send(&json!({"to": pc.me(), "do": "play"})).unwrap();
    // One from before all this: the music plays as ever, and the list says that nobody is there to ask.
    atlas.change(|desk| (desk.old, desk.rev) = (true, 99));
    let began = Instant::now();
    while mac.connect.list()["on"] == true {
        assert!(began.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(20));
    }
    assert!(pc.table.playing.goes());
    mac.table.jump(0);
    mac.table.until("the sound", |shown| shown["moves"] == true);
}

#[test]
fn a_device_keeps_its_id_and_its_name() {
    let atlas = Atlas::new();
    let server = server(&atlas);
    let table = table(&server, &["s-1"]);
    let file = folder().join("deeper").join("connect.json");
    let open = || Connect::new(table.playing.clone(), &file, "windows", "  DESKTOP-7   ").unwrap();
    let first = open();
    let id = first.list()["me"].clone();
    assert_eq!((first.list()["name"].clone(), id.as_str().unwrap().len() >= 8), (json!("DESKTOP-7"), true));
    assert_eq!(first.rename(" Gaming   PC ").unwrap()["name"], "Gaming PC");
    let second = open();
    assert_eq!((second.list()["me"].clone(), second.list()["name"].clone()), (id.clone(), json!("Gaming PC")));
    // No name is the computer's.
    assert_eq!(second.rename("  ").unwrap()["name"], "DESKTOP-7");
    // A file that is broken gives a new id, and the app still starts.
    std::fs::write(&file, "{").unwrap();
    assert_ne!(open().list()["me"], id);
}

#[test]
fn a_long_queue_comes_from_the_list_of_the_library() {
    // More songs than are asked for one by one: the library's own list is read.
    let atlas = Atlas::new();
    let library = library();
    let theirs = atlas.clone();
    let server = FakeNavidrome::start_with_open_lines(move |call| match call.path.as_str() {
        "/api/song" => {
            let of = |name: &str| call.param(name).unwrap().parse::<usize>().unwrap();
            let songs: Vec<Json> = (of("_start")..of("_end").min(700)).map(|number| json!({"id": format!("s-{number}"), "title": format!("Song {number}")})).collect();
            Reply { more: vec![("X-Total-Count", "700".to_string())], ..Reply::json(&json!(songs).to_string()) }
        }
        "/auth/login" => Reply::json(r#"{"token":"a.b.c","id":"u"}"#),
        "/rest/getSong" => panic!("one by one: {}", call.raw_query),
        _ => theirs.answer(call).unwrap_or_else(|| library(call)),
    });
    let songs: Vec<String> = (0..650).rev().map(|number| format!("s-{number}")).collect();
    let pc = one(&server, "PC", "windows", &["s-1"]);
    let mac = one(&server, "Mac", "mac", &["s-2"]);
    pc.stands_still();
    mac.until(&pc, "the PC", |device| device["here"] == true);
    mac.connect.send(&json!({"to": pc.me(), "do": "load", "songs": songs, "index": 600, "at": 0, "playing": false, "repeat": "off", "place": null})).unwrap();
    let told = pc.table.playing.told();
    assert_eq!((told["songs"].as_array().unwrap().len(), &told["player"]["song"]["id"], &told["songs"][0]["title"]), (650, &json!("s-49"), &json!("Song 649")));
}
