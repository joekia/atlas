//! ATLAS Connect with two devices that play for real (on pretend sound devices) and Atlas's own `server/atlas_connect.py` between
//! them. The pretend Atlas of tests/connect.rs took what the real one refused, so this one says how it is.
//! `tools/nas-try-connect.sh` starts it. Each step says how long it took until the other device had it.

#![cfg(feature = "navidrome")]

mod common;
#[path = "common/table.rs"]
mod table;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::connect::Connect;
use common::*;
use serde_json::{Value as Json, json};
use table::*;

struct One {
    table: Table,
    connect: Arc<Connect<App>>,
}

fn real(path: &str) -> String {
    format!("{}{path}", std::env::var("ATLAS_REAL").expect("tools/nas-try-connect.sh says where it is"))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().http_status_as_error(false).build().into()
}

fn server() -> FakeNavidrome {
    let library = library();
    FakeNavidrome::start_with_open_lines(move |call| {
        let Some(path) = call.path.strip_prefix("/atlas").filter(|path| path.starts_with("/api/connect")) else { return library(call) };
        let answered = if call.request_line.starts_with("POST") {
            agent().post(real(path)).header("Content-Type", "application/json").send(&call.body[..])
        } else {
            agent().get(real(&format!("{path}?{}", call.raw_query))).call()
        };
        let mut answer = answered.expect("the real one answers");
        let status = answer.status().as_u16();
        Reply::page(status, "application/json", &answer.body_mut().read_to_vec().unwrap())
    })
}

/// Songs as Navidrome has them: one with a cover of its own, one of an album with one disc, and two of an album with several.
fn songs() -> Json {
    let covers = ["mf-a1_66f1a2b3", "al-b2_66f1a2b3", "dc-c3:1_66f1a2b3", "dc-c3:2_66f1a2b3"];
    json!(covers.iter().enumerate().map(|(at, cover)| {
        let mut song = song(&format!("s-{}", at + 1));
        (song["album"], song["album_id"], song["cover"]) = (json!("An Album"), json!(cover[3..5]), json!(cover));
        song
    }).collect::<Vec<_>>())
}

fn one(server: &FakeNavidrome, name: &str, kind: &'static str) -> One {
    let table = table(server, &["s-1"]);
    table.playing.start();
    let file: PathBuf = std::env::temp_dir().join(format!("atlas-real-{}-{kind}", std::process::id())).join("connect.json");
    let connect = Connect::new(table.playing.clone(), &file, kind, name).unwrap();
    connect.start();
    One { table, connect }
}

impl One {
    fn sees(&self, other: &One) -> Json {
        let id = other.connect.list()["me"].clone();
        self.connect.list()["devices"].as_array().unwrap().iter().find(|device| device["device"] == id).cloned().unwrap_or_default()
    }

    /// How long it takes from now until this device sees that of the other.
    fn until(&self, other: &One, what: &str, most: Duration, is_so: impl Fn(&Json) -> bool) {
        let began = Instant::now();
        loop {
            let seen = self.sees(other);
            if is_so(&seen) {
                println!("{:>6} ms  {what}", began.elapsed().as_millis());
                return;
            }
            assert!(began.elapsed() < most, "waited {most:?} for {what}, and it is {} at {}", seen["song"]["id"], seen["at"]);
            thread::sleep(Duration::from_millis(5));
        }
    }
}

const SOON: Duration = Duration::from_millis(1000);

#[test]
#[ignore = "needs tools/nas-try-connect.sh"]
fn the_other_device_has_it_at_once() {
    let server = server();
    let (mac, pc) = (one(&server, "MacBook", "mac"), one(&server, "Gaming PC", "windows"));
    mac.until(&pc, "both know each other", Duration::from_secs(5), |device| device["here"] == true);
    let is_song = |id: &'static str| move |device: &Json| device["song"]["id"] == id;

    pc.table.playing.change(|queue| queue.play(&songs(), 0)).unwrap();
    mac.until(&pc, "a queue is played", SOON, is_song("s-1"));
    for (at, id) in [(1, "s-2"), (2, "s-3"), (3, "s-4"), (0, "s-1")] {
        pc.table.jump(at);
        mac.until(&pc, &format!("a press: {id}"), SOON, is_song(id));
    }
    // By themselves, each at its end.
    for id in ["s-2", "s-3", "s-4"] {
        pc.table.until("the next song", |shown| shown["song"]["id"] == id);
        mac.until(&pc, &format!("the song before ended: {id}"), SOON, is_song(id));
    }

    pc.table.jump(2);
    mac.until(&pc, "back in the queue", SOON, |device| device["song"]["id"] == "s-3" && device["playing"] == true);
    pc.table.speaker.held.store(true, Ordering::SeqCst);
    let me = pc.connect.list()["me"].clone();
    let sends = |what: Json| {
        let mut what = what;
        what["to"] = me.clone();
        mac.connect.send(&what).unwrap();
    };
    sends(json!({"do": "pause"}));
    mac.until(&pc, "a pause from afar", SOON, |device| device["playing"] == false);
    sends(json!({"do": "seek", "at": 1.5}));
    mac.until(&pc, "a jump in the song from afar", SOON, |device| (device["at"].as_f64().unwrap() - 1.5).abs() < 0.3);
    sends(json!({"do": "play"}));
    mac.until(&pc, "on it goes, from afar", SOON, |device| device["playing"] == true);
    sends(json!({"do": "next"}));
    mac.until(&pc, "the next song, from afar", SOON, is_song("s-4"));

    // An Atlas that knows no `name` takes it out of what a device does.
    if mac.sees(&pc)["takes"].as_array().unwrap().contains(&json!("name")) {
        mac.connect.rename_there(me.as_str().unwrap(), "Living room").unwrap();
        mac.until(&pc, "a name given from afar", SOON, |device| device["name"] == "Living room");
    }
    let from = json!({"kind": "album", "id": "al-1", "name": "Souvlaki", "cover": "al-b2_66f1a2b3"});
    let here = mac.table.playing.told()["songs"].clone();
    mac.connect.plays(me.as_str().unwrap(), &songs(), 1, &from).unwrap();
    mac.until(&pc, "a queue that was picked for it on the other one", SOON, |device| device["song"]["id"] == "s-2" && device["playing"] == true && device["queue"]["of"] == 4);
    assert!(mac.table.playing.told()["songs"] == here && !mac.table.playing.goes(), "and here nothing has changed");
    // Another device made the Daily mix.
    let told = || pc.table.app.mixes.load(Ordering::SeqCst);
    let (before, began) = (told(), Instant::now());
    let sent = agent().post(real("/api/daily-mix")).header("Content-Type", "application/json").send(&br#"{"day":"2026-12-16","songs":["s-1","s-2"],"instead":""}"#[..]).unwrap();
    if sent.status().as_u16() == 200 {
        while told() == before {
            assert!(began.elapsed() < SOON, "waited a second for the Daily mix");
            thread::sleep(Duration::from_millis(5));
        }
        println!("{:>6} ms  another Daily mix", began.elapsed().as_millis());
    }

    // Atlas is started again while a song plays.
    agent().get(real("/test/again")).call().unwrap();
    pc.table.jump(1);
    mac.until(&pc, "Atlas was started again, and another song plays", Duration::from_secs(3), is_song("s-2"));
    // It is away for a while, and the song changes meanwhile.
    agent().get(real("/test/down?for=6")).call().unwrap();
    thread::sleep(Duration::from_secs(1));
    pc.table.jump(2);
    mac.until(&pc, "Atlas was away for six seconds, and another song plays", Duration::from_secs(22), is_song("s-3"));
}
