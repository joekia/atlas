//! ATLAS Connect, with two devices that play for real (on pretend sound devices) and a pretend Atlas between them, which
//! does what docs/connect.md in Atlas's repository says. Atlas's own side is tested there.

#![cfg(feature = "navidrome")]

mod common;
#[path = "common/atlas.rs"]
mod atlas;
#[path = "common/table.rs"]
mod table;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::connect::Connect;
use audio_probe::system::Press;
use atlas::*;
use common::*;
use serde_json::{Value as Json, json};
use table::*;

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

/// Each press goes out on a thread of its own, and they get there in the order in which they were made.
#[test]
fn quick_presses_are_done_in_their_order() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2", "s-3"]);
    pc.stands_still();
    let press = |what: &str| json!({"to": pc.me(), "do": what});
    let (first, second) = (mac.connect.joins(), mac.connect.joins());
    let (connect, play) = (mac.connect.clone(), press("play"));
    let plays = thread::spawn(move || connect.send_as(second, &play));
    thread::sleep(Duration::from_millis(300));
    mac.connect.send_as(first, &press("pause")).unwrap();
    plays.join().unwrap().unwrap();
    assert!(pc.table.playing.goes(), "Play was pressed last");
    // One that never goes out, or fails, doesn't hold up the others for good.
    mac.connect.joins();
    let began = Instant::now();
    mac.connect.send(&press("pause")).unwrap();
    assert!(!pc.table.playing.goes() && began.elapsed() < Duration::from_secs(4));
    mac.connect.send(&json!({"to": "nobody", "do": "play"})).unwrap_err();
    let began = Instant::now();
    mac.connect.send(&press("play")).unwrap();
    assert!(began.elapsed() < Duration::from_millis(1500), "{:?}", began.elapsed());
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

/// A song that could not be asked for is not one that is gone: it is asked for once more, and the queue never comes with a hole.
#[test]
fn a_song_that_could_not_be_asked_for_is_not_left_out() {
    let (atlas, library, asked) = (Atlas::new(), library(), AtomicUsize::new(0));
    let (theirs, down) = (atlas.clone(), Arc::new(AtomicBool::new(false)));
    let is_down = down.clone();
    let server = FakeNavidrome::start_with_open_lines(move |call| match (call.path.as_str(), call.param("id")) {
        ("/rest/getSong", Some("s-3")) if is_down.load(Ordering::SeqCst) || asked.fetch_add(1, Ordering::SeqCst) == 0 => Reply::page(502, "text/plain", b"busy"),
        _ => theirs.answer(call).unwrap_or_else(|| library(call)),
    });
    let (mac, pc) = (one(&server, "MacBook", "mac", &["s-1"]), one(&server, "Gaming PC", "windows", &["s-2", "s-3", "s-4"]));
    mac.stands_still();
    let ids = |one: &One| one.table.playing.told()["songs"].as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    mac.until(&pc, "the song", |device| device["queue"]["of"] == 3);
    mac.connect.here(&pc.me()).unwrap();
    assert_eq!(ids(&mac), ["s-2", "s-3", "s-4"]);
    // And when it can't be had at all nothing is taken over, and the words are about the line.
    down.store(true, Ordering::SeqCst);
    mac.table.playing.change(|queue| queue.play(&json!([{"id": "s-1", "title": "S-1"}]), 0)).unwrap();
    let why = mac.connect.here(&pc.me()).unwrap_err();
    assert_eq!((why.as_str(), ids(&mac)), ("Navidrome's address answered with HTTP 502.", vec!["s-1".to_string()]));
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

/// An iPhone that plays a song of a minute, which has all of it, and an iPad that has to wait this long for any part of it.
fn slow(late: Duration) -> (FakeNavidrome, One, One) {
    let atlas = Atlas::new();
    let (library, long, theirs) = (library(), plain_flac(&signal(16, 2, 60 * 44_100), 2, 4096).0, atlas.clone());
    let is_late = Arc::new(AtomicBool::new(false));
    let waits = is_late.clone();
    let server = FakeNavidrome::start_with_open_lines(move |call| match (call.path.as_str(), call.param("id")) {
        ("/rest/stream", Some("s-long" | "s-late")) => {
            if waits.load(Ordering::SeqCst) {
                thread::sleep(late);
            }
            Reply::file(call, "audio/flac", &long)
        }
        _ => theirs.answer(call).unwrap_or_else(|| library(call)),
    });
    let (pad, phone) = (one(&server, "iPad", "ipad", &["s-1"]), one(&server, "iPhone", "iphone", &["s-long", "s-2", "s-late"]));
    pad.until(&phone, "the iPhone to be on the list", |device| device["here"] == true);
    phone.table.jump(0);
    let there = phone.table.app.server.clone().unwrap();
    pad.until(&phone, "the song", |device| device["playing"] == true && phone.table.app.desk.song_here(&there, "s-long").is_some_and(|(here, total)| here == total));
    is_late.store(true, Ordering::SeqCst);
    (server, pad, phone)
}

/// Joey, Dec 29, 2026, from the iPhone to the iPad: "a error is shown and a pause then play is needed". A song that comes made
/// small comes whole before it can begin, and that took longer than it was waited for.
#[test]
fn a_song_that_is_long_on_its_way_is_waited_for() {
    let (_server, pad, phone) = slow(Duration::from_millis(1500));
    pad.connect.patient(Duration::from_millis(400), Duration::from_secs(20));
    let left = phone.table.shown()["at"].as_f64().unwrap();
    pad.connect.here(&phone.me()).unwrap();
    // The music went on over there meanwhile, and goes on here from where it was by then.
    let (here, there) = (pad.table.shown(), phone.table.shown());
    let (at, stood) = (here["at"].as_f64().unwrap(), there["at"].as_f64().unwrap());
    assert!(here["moves"] == true && there["goes"] == false && stood > left + 3.0, "{here} {there}");
    // The pretend device plays more than four times as fast as a real one, so it is further on than Atlas can say.
    assert!(at > left + 1.0 && at < stood + 0.5, "it began at {at}, and over there it was at {stood} (it left at {left})");
}

#[test]
fn a_song_that_does_not_arrive_does_not_begin_by_itself_later() {
    let (_server, pad, phone) = slow(Duration::from_millis(2500));
    pad.connect.patient(Duration::from_millis(400), Duration::from_millis(1000));
    assert_eq!(pad.connect.here(&phone.me()).unwrap_err(), "The song takes too long to arrive.");
    assert!(!pad.table.playing.goes() && phone.table.playing.goes());
    assert!(pad.table.lines().contains("the song is not here yet"), "{}", pad.table.lines());
    thread::sleep(Duration::from_millis(2200));
    assert!(!pad.table.playing.goes() && phone.table.playing.goes());
    // Play is pressed here after all: the iPhone stands once the song is heard here.
    pad.table.playing.press(Press::Play).unwrap();
    pad.until(&phone, "the iPhone to stand", |device| device["playing"] == false);
    assert!(pad.table.playing.goes() && !phone.table.playing.goes());
}

#[test]
fn another_song_that_is_put_on_meanwhile_is_not_paused_for_the_one_before() {
    let (_server, pad, phone) = slow(Duration::from_millis(1500));
    pad.connect.patient(Duration::from_millis(600), Duration::from_millis(1000));
    let (connect, id) = (pad.connect.clone(), phone.me());
    let brings = thread::spawn(move || connect.here(&id));
    pad.table.until("the song", |shown| shown["song"]["id"] == "s-long" && shown["opening"] == true);
    thread::sleep(Duration::from_millis(300));
    pad.table.jump(2);
    brings.join().unwrap().unwrap();
    assert!(pad.table.playing.goes() && pad.table.shown()["song"]["id"] == "s-late", "{}", pad.table.shown());
    // It is on its way itself, and the iPhone plays on until it is heard.
    assert!(pad.table.shown()["moves"] == false && phone.table.playing.goes());
    pad.until(&phone, "the iPhone to stand", |device| device["playing"] == false);
    assert!(pad.table.playing.goes() && !phone.table.playing.goes());
}

#[test]
fn a_pause_and_a_place_chosen_while_it_is_on_its_way_hold() {
    let (_server, pad, phone) = slow(Duration::from_millis(1800));
    pad.connect.patient(Duration::from_millis(900), Duration::from_secs(20));
    let brings = |then: &dyn Fn()| {
        let (connect, id) = (pad.connect.clone(), phone.me());
        let brings = thread::spawn(move || connect.here(&id));
        pad.table.until("the song", |shown| shown["song"]["id"] == "s-long" && shown["opening"] == true);
        then();
        brings.join().unwrap()
    };
    // Paused, and on again: no error comes of it, and the iPhone stands once it is heard here.
    brings(&|| {
        pad.table.playing.press(Press::Pause).unwrap();
        thread::sleep(Duration::from_millis(600));
        pad.table.playing.press(Press::Play).unwrap();
        pad.table.playing.press(Press::Jump(50.0)).unwrap();
    }).unwrap();
    assert!(pad.table.shown()["at"].as_f64().unwrap() >= 50.0 && !phone.table.playing.goes());
}

#[test]
fn a_pause_that_is_left_at_that_is_no_error() {
    let (_server, pad, phone) = slow(Duration::from_millis(1800));
    pad.connect.patient(Duration::from_millis(400), Duration::from_secs(20));
    let (connect, id) = (pad.connect.clone(), phone.me());
    let brings = thread::spawn(move || connect.here(&id));
    pad.table.until("the song", |shown| shown["song"]["id"] == "s-long" && shown["opening"] == true);
    pad.table.playing.press(Press::Pause).unwrap();
    brings.join().unwrap().unwrap();
    assert!(!pad.table.playing.goes() && phone.table.playing.goes());
    // And Play later on takes over, as it would have at once.
    pad.table.playing.press(Press::Play).unwrap();
    pad.until(&phone, "the iPhone to stand", |device| device["playing"] == false);
    assert!(pad.table.playing.goes() && !phone.table.playing.goes());
}

#[test]
fn a_song_that_was_left_paused_and_replaced_pauses_nobody() {
    let (_server, pad, phone) = slow(Duration::from_millis(1800));
    pad.connect.patient(Duration::from_millis(400), Duration::from_secs(20));
    let (connect, id) = (pad.connect.clone(), phone.me());
    let brings = thread::spawn(move || connect.here(&id));
    pad.table.until("the song", |shown| shown["song"]["id"] == "s-long" && shown["opening"] == true);
    pad.table.playing.press(Press::Pause).unwrap();
    brings.join().unwrap().unwrap();
    // Another song here, later: that is not what was brought.
    pad.table.jump(1);
    pad.table.until("the other song", |shown| shown["song"]["id"] == "s-2" && shown["moves"] == true);
    thread::sleep(Duration::from_millis(600));
    assert!(phone.table.playing.goes());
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
    // Atlas may know the PC a moment before the Mac has heard of it.
    while let Err(why) = mac.connect.send(&json!({"to": pc.me(), "do": "play"})) {
        assert!(began.elapsed() < Duration::from_secs(10), "{why}");
        thread::sleep(Duration::from_millis(10));
    }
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

/// As Navidrome tells a song of an album with two discs: its cover has a colon in it.
fn of_a_disc(id: &str) -> Json {
    let mut song = song(id);
    (song["cover"], song["album_id"]) = (json!("dc-5Q8gRLN050Vf2IZ0o6Hg1p:1"), json!("5Q8gRLN050Vf2IZ0o6Hg1p"));
    song
}

/// Joey, Dec 28, 2026: "my macbook pro wasn't pulling the latest song playing and was stuck on the first song". Atlas refused
/// whatever was said of a song with such a cover.
#[test]
fn a_song_of_a_disc_is_seen_at_once() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2"]);
    pc.stands_still();
    pc.table.playing.change(|queue| queue.play(&json!([song("s-2"), of_a_disc("s-3"), of_a_disc("s-4")]), 0)).unwrap();
    mac.until(&pc, "the first song", |device| device["song"]["id"] == "s-2" && device["playing"] == true);
    for (at, id) in [(1, "s-3"), (2, "s-4"), (0, "s-2")] {
        let began = Instant::now();
        pc.table.jump(at);
        let seen = mac.until(&pc, "the song after it", |device| device["song"]["id"] == id);
        assert!(began.elapsed() < Duration::from_millis(1500), "{id} took {:?}", began.elapsed());
        if at > 0 {
            assert_eq!(seen["song"]["cover"], "dc-5Q8gRLN050Vf2IZ0o6Hg1p:1", "the cover is its disc's");
        }
    }
    assert!(atlas.desk.lock().unwrap().refused.is_empty());
}

#[test]
fn what_atlas_does_not_take_is_said_with_less() {
    let atlas = Atlas::new();
    atlas.change(|desk| desk.fussy = true);
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2"]);
    pc.stands_still();
    pc.table.playing.change(|queue| queue.play(&json!([of_a_disc("s-3"), of_a_disc("s-4")]), 0)).unwrap();
    let seen = mac.until(&pc, "the song without its cover", |device| device["song"]["id"] == "s-3" && device["playing"] == true);
    assert!(seen["song"]["cover"].is_null() && seen["song"]["title"] == "S-3", "{seen}");
    pc.table.jump(1);
    mac.until(&pc, "the next one", |device| device["song"]["id"] == "s-4");
    // Each is refused once, and not over and over.
    thread::sleep(Duration::from_millis(700));
    let refused = atlas.desk.lock().unwrap().refused.len();
    thread::sleep(Duration::from_millis(1000));
    assert!((2..=8).contains(&refused) && atlas.desk.lock().unwrap().refused.len() == refused, "{refused}");
    let lines = pc.table.playing.lines(0).to_string();
    assert_eq!(lines.matches("Atlas did not take all").count(), 1, "{lines}");
}

/// After sleep, or on another Wi-Fi, an open question goes nowhere and nothing says so.
#[test]
fn a_dead_line_is_left_when_the_network_changed() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2", "s-3"]);
    pc.stands_still();
    atlas.change(|desk| (desk.dead, desk.rev) = (true, desk.rev + 1));
    thread::sleep(Duration::from_millis(500));
    atlas.change(|desk| desk.dead = false);
    pc.table.jump(1);
    thread::sleep(Duration::from_millis(1500));
    assert_ne!(mac.sees(&pc)["song"]["id"], "s-3", "its question is on the dead line");
    let began = Instant::now();
    // More than once, as a Wi-Fi does that comes and goes.
    (0..5).for_each(|_| mac.connect.again());
    mac.until(&pc, "the song", |device| device["song"]["id"] == "s-3");
    assert!(began.elapsed() < Duration::from_secs(1), "{:?}", began.elapsed());
    // It listens on, once, and does what it is told.
    pc.connect.again();
    mac.connect.send(&json!({"to": pc.me(), "do": "previous"})).unwrap();
    mac.until(&pc, "the song before", |device| device["song"]["id"] == "s-2");
}

/// Nobody presses anything: the first song is over, and the next one begins.
#[test]
fn a_song_that_follows_by_itself_is_seen_at_once() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2"]);
    pc.table.playing.change(|queue| queue.play(&json!([song("s-2"), of_a_disc("s-3"), song("s-4")]), 0)).unwrap();
    for id in ["s-3", "s-4"] {
        pc.table.until("the song after it", |shown| shown["song"]["id"] == id);
        let began = Instant::now();
        let seen = mac.until(&pc, "it on the other device", |device| device["song"]["id"] == id);
        assert!(began.elapsed() < Duration::from_secs(1) && seen["playing"] == true, "{id} took {:?}: {seen}", began.elapsed());
    }
}

#[test]
fn atlas_that_is_started_again_while_a_song_plays_has_it_back_at_once() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2"]);
    pc.stands_still();
    pc.table.playing.change(|queue| queue.play(&json!([of_a_disc("s-3"), of_a_disc("s-4")]), 0)).unwrap();
    mac.until(&pc, "the first song", |device| device["song"]["id"] == "s-3");
    atlas.change(|desk| *desk = Desk { boot: "b2".into(), rev: 1, number: desk.number + 1000, ..Desk::default() });
    let began = Instant::now();
    pc.table.jump(1);
    mac.until(&pc, "the song that came meanwhile", |device| device["song"]["id"] == "s-4" && device["playing"] == true);
    assert!(began.elapsed() < Duration::from_millis(1500), "{:?}", began.elapsed());
}

/// A phone says which ATLAS it has, also once it is closed, and asks the Mac that has a newer one for it.
#[test]
fn a_phone_asks_the_mac_for_the_new_atlas() {
    let atlas = Atlas::new();
    let (_server, mac, phone) = two(&atlas, &["s-1"], &["s-2"]);
    assert!(phone.sees(&mac)["app"].is_null());
    let why = phone.connect.send(&json!({"to": mac.me(), "do": "bring"})).unwrap_err();
    assert!(why.contains("can't do that"), "{why}");

    // It knows of a newer one and installs nothing: the phone is told, and has nothing to press.
    mac.connect.says(json!({"brings": {"commit": "new"}}));
    let seen = phone.until(&mac, "what the Mac knows of", |device| device["app"]["brings"]["commit"] == "new");
    assert!(!seen["takes"].as_array().unwrap().contains(&json!("bring")), "{seen}");

    phone.connect.says(json!({"commit": "old", "front": true}));
    mac.connect.says(json!({"brings": {"commit": "new"}, "phones": {}}));
    mac.until(&phone, "what the phone has", |device| device["app"]["commit"] == "old");
    phone.until(&mac, "what the Mac brings", |device| device["app"]["brings"]["commit"] == "new" && device["takes"].as_array().unwrap().contains(&json!("bring")));
    phone.connect.send(&json!({"to": mac.me(), "do": "bring"})).unwrap();
    assert_eq!(*mac.table.app.asked.lock().unwrap(), [phone.me()]);
    // Playing goes on being told as before.
    phone.connect.bye();
    let gone = mac.until(&phone, "the phone to be gone", |device| device["here"] == false);
    assert_eq!(gone["app"]["commit"], "old");
}

/// The songs are what counts: an Atlas that takes no "app" gets the rest.
#[test]
fn an_atlas_that_does_not_know_app_still_hears_what_plays() {
    let atlas = Atlas::new();
    atlas.change(|desk| desk.before_app = true);
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2"]);
    pc.stands_still();
    pc.connect.says(json!({"commit": "old"}));
    pc.connect.send(&json!({"to": mac.me(), "do": "pause"})).unwrap();
    pc.table.playing.change(|queue| queue.play(&json!([of_a_disc("s-3")]), 0)).unwrap();
    let seen = mac.until(&pc, "the song", |device| device["song"]["id"] == "s-3");
    assert!(seen["app"].is_null(), "{seen}");
}

/// Joey, Jan 2, 2027, to "Play there": something is picked on one device and begins on the other, and what plays here goes on.
#[test]
fn play_there_changes_nothing_here() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1", "s-2"], &["s-3", "s-4"]);
    pc.stands_still();
    mac.stands_still();
    mac.table.jump(0);
    pc.table.playing.change(|queue| queue.repeat("all")).unwrap();
    mac.until(&pc, "repeat", |device| device["repeat"] == "all");
    let here = mac.table.playing.told();
    // As a page has them: whole songs, and where they come from, with a part that Atlas would refuse all of it for.
    let album = json!([song("s-5"), song("s-6"), song("s-7")]);
    let from = json!({"kind": "album", "id": "al-1", "name": "Souvlaki", "cover": null, "more": ["a", "b"], "is": true});
    mac.connect.plays(&pc.me(), &album, 1, &from).unwrap();
    let there = pc.table.playing.told();
    let ids = |told: &Json| told["songs"].as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!((ids(&there), &there["player"]["song"]["id"], &there["repeat"]), (vec!["s-5".to_string(), "s-6".into(), "s-7".into()], &json!("s-6"), &json!("all")));
    assert_eq!(there["from"], json!({"kind": "album", "id": "al-1", "name": "Souvlaki", "cover": null}));
    assert!(pc.table.playing.goes() && there["player"]["at"].as_f64().unwrap() < 1.0);
    let now = mac.table.playing.told();
    assert_eq!((&now["songs"], &now["at"], &now["from"], now["player"]["goes"] == true), (&here["songs"], &here["at"], &here["from"], true));
    // Only their ids will do, and from nowhere.
    mac.connect.plays(&pc.me(), &json!(["s-9"]), 0, &Json::Null).unwrap();
    assert_eq!((ids(&pc.table.playing.told()), &pc.table.playing.told()["from"]), (vec!["s-9".to_string()], &Json::Null));
    for (songs, at) in [(json!([]), 0), (json!(["s-9"]), 1), (json!(["s-9", {"title": "No id"}]), 0), (Json::Null, 0)] {
        assert_eq!(mac.connect.plays(&pc.me(), &songs, at, &Json::Null).unwrap_err(), "There is nothing to play.");
    }
    // What can't be played there is said here, and here it plays on.
    assert_eq!(mac.connect.plays(&pc.me(), &json!(["gone-1"]), 0, &Json::Null).unwrap_err(), "The song isn't in the library any more.");
    pc.connect.bye();
    mac.until(&pc, "the PC to be gone", |device| device["here"] == false);
    assert_eq!(mac.connect.plays(&pc.me(), &json!(["s-9"]), 0, &Json::Null).unwrap_err(), "That device isn't here any more.");
    assert!(mac.table.playing.goes());
}

/// The very song that plays here begins at its start over there, and the one that sent it is never paused, however late it is heard.
#[test]
fn play_there_takes_nothing_over() {
    let (_server, pad, phone) = slow(Duration::from_millis(1500));
    pad.connect.patient(Duration::from_millis(400), Duration::from_secs(20));
    phone.table.playing.press(Press::Jump(40.0)).unwrap();
    pad.until(&phone, "the place", |device| device["at"].as_f64().unwrap() >= 40.0);
    phone.connect.plays(&pad.me(), &json!(["s-long"]), 0, &Json::Null).unwrap();
    let at = pad.table.shown()["at"].as_f64().unwrap();
    assert!(at < 20.0 && pad.table.playing.goes() && phone.table.playing.goes(), "it began at {at}");
    // Given up after a second, and Play is pressed there later on.
    pad.connect.patient(Duration::from_millis(400), Duration::from_millis(700));
    assert_eq!(phone.connect.plays(&pad.me(), &json!(["s-late"]), 0, &Json::Null).unwrap_err(), "The song takes too long to arrive.");
    pad.table.playing.press(Press::Play).unwrap();
    pad.table.until("the sound", |shown| shown["song"]["id"] == "s-late" && shown["moves"] == true);
    thread::sleep(Duration::from_millis(700));
    assert!(phone.table.playing.goes(), "nothing was taken over from it");
}

#[test]
fn of_more_songs_than_atlas_takes_the_ones_from_the_picked_one_on_go() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2"]);
    let many: Vec<String> = (0..6000).map(|number| format!("gone-{number}")).collect();
    // The library has none of them: what was sent is all that counts.
    let sent = |at: usize| {
        mac.connect.plays(&pc.me(), &json!(many), at, &Json::Null).unwrap_err();
        atlas.desk.lock().unwrap().loads.pop().unwrap()
    };
    for (at, first, index) in [(0, "gone-0", 0), (700, "gone-700", 0), (5_500, "gone-1000", 4_500)] {
        let load = sent(at);
        assert_eq!((load["songs"].as_array().unwrap().len(), &load["songs"][0], &load["index"], &load["beside"]), (5_000, &json!(first), &json!(index), &json!(true)));
    }
}

#[test]
fn a_device_is_given_its_name_from_another_one() {
    let atlas = Atlas::new();
    let (_server, mac, phone) = two(&atlas, &["s-1"], &["s-2"]);
    assert!(mac.sees(&phone)["takes"].as_array().unwrap().contains(&json!("name")));
    let list = mac.connect.rename_there(&phone.me(), "  Joey's \n phone ").unwrap();
    // The answer knows it already, and so does the one that is called that, with its page.
    assert_eq!((&list["devices"][1]["name"], &phone.connect.list()["name"]), (&json!("Joey's phone"), &json!("Joey's phone")));
    assert_eq!(phone.table.app.connected.lock().unwrap().last().unwrap()["name"], "Joey's phone");
    // Its own name again, and its own id is this device.
    mac.connect.rename_there(&phone.me(), " ").unwrap();
    assert_eq!(phone.connect.list()["name"], "Gaming PC");
    assert_eq!((&mac.connect.rename_there(&mac.me(), "Studio").unwrap()["name"], &phone.until(&mac, "the name", |device| device["name"] == "Studio")["here"]), (&json!("Studio"), &json!(true)));
    // One that does not know it is not asked.
    atlas.change(|desk| desk.devices.iter_mut().filter(|device| device.1["name"] == "Gaming PC").for_each(|device| device.1["takes"] = json!(["load"])));
    assert!(mac.connect.rename_there(&phone.me(), "Else").is_err());
    assert_eq!(phone.connect.list()["name"], "Gaming PC");
}

/// The Daily mix is the same on all devices (`daily`): each hears when it may be another one.
#[test]
fn another_daily_mix_is_told() {
    let atlas = Atlas::new();
    let (_server, mac, pc) = two(&atlas, &["s-1"], &["s-2"]);
    let told = |one: &One| one.table.app.mixes.load(Ordering::SeqCst);
    let until = |one: &One, times: usize| {
        let began = Instant::now();
        while told(one) != times {
            assert!(began.elapsed() < Duration::from_secs(10) && told(one) < times, "told {} times, and not {times}", told(one));
            thread::sleep(Duration::from_millis(10));
        }
    };
    // Once Atlas answers for the first time.
    (until(&mac, 1), until(&pc, 1));
    let began = Instant::now();
    atlas.change(|desk| (desk.mix, desk.rev) = ("one".into(), desk.rev + 1));
    (until(&mac, 2), until(&pc, 2));
    assert!(began.elapsed() < Duration::from_secs(1), "{:?}", began.elapsed());
    // Other news is no news of it.
    pc.stands_still();
    pc.table.jump(0);
    mac.until(&pc, "the song", |device| device["playing"] == true);
    assert_eq!((told(&mac), told(&pc)), (2, 2));
    // Atlas was away: what was made meanwhile is to be given, or to be fetched.
    atlas.change(|desk| (desk.old, desk.rev) = (true, desk.rev + 1));
    let began = Instant::now();
    while mac.connect.list()["on"] == true {
        assert!(began.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(20));
    }
    atlas.change(|desk| desk.old = false);
    mac.connect.again();
    until(&mac, 3);
}
