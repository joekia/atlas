//! ATLAS Connect: which device plays what, controlling one from another, and "play here".
//!
//! Atlas on the NAS keeps the list and passes the commands on. What is said to it, and what it says, is written down in
//! `docs/connect.md` in Atlas's repository, and this is the part of it that a device has. A version of ATLAS starts one of
//! these beside its player (`playing`), and asks it by these names:
//!
//! - `connect` (`list`): `{me, name, on, devices: [device]}`, this device first. `on` is false while Atlas can't be asked.
//!   A device is what it said last, with `at` worked out for this moment. One that is away has `here: false`, its `name`,
//!   its `kind` and `away`, in milliseconds. The same comes by itself when it changed (`House::connected`).
//! - `connect_send` (`send`): one press for one device, `{to, do, ...}`. Answers when it was done there.
//! - `connect_here` (`here`): this device takes over from another. Answers once sound comes out here.
//! - `connect_there` (`there`): the other way round.
//! - `connect_app` (`says`): what this device says of its own ATLAS, or, on a Mac, of the one it can bring to a phone.
//! - `connect_play` (`plays`): another device plays what was picked on this one, and nothing changes here.
//! - `connect_name` (`rename`, `rename_there`): what this device is called, or another one. An empty name brings the computer's own back.
//!
//! What goes wrong is a sentence for the page, and only ever comes as the answer to a press. Without Atlas everything plays
//! as before: all of this is done on threads of its own, and nothing waits for it.

use std::collections::HashMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value as Json, json};

use crate::atlas::{self, Who};
use crate::browse;
use crate::playing::{self, Playing};
use crate::shelf::put;
use crate::subsonic::{Server, SongOrder, new_salt};
use crate::system::Press;

/// How long a question stays open at Atlas, and how long to wait for its answer.
const OPEN: u64 = 25;
const PATIENCE: Duration = Duration::from_secs(OPEN + 5);
/// Between two looks at the player, and so the least between two times that Atlas is told something.
const LOOK: Duration = Duration::from_millis(250);
/// A song that is further from where it should be by now than this, in seconds, was jumped in.
const JUMPED: f64 = 1.5;
/// How long to wait after an error, the first time, the second, and from then on.
const AGAIN: [Duration; 3] = [Duration::from_secs(2), Duration::from_secs(5), Duration::from_secs(15)];
/// An Atlas that knows nothing of this is asked again after so long: it may be a newer one by then.
const TOO_OLD: Duration = Duration::from_secs(60);
/// A clock that jumps this far between two looks: the computer slept, or the phone put the app to sleep.
const SLEPT: Duration = Duration::from_secs(5);
/// The least between two questions that are opened anew. Atlas takes four at once from a device.
const ANEW: Duration = Duration::from_secs(3);
/// How long a press may take on the other device, and a queue that is handed over.
const PRESS: Duration = Duration::from_secs(5);
const QUEUE: Duration = Duration::from_secs(PATIENT + 5);
/// How long a press waits for those before it to have gone out (`Connect::joins`).
const TURN: Duration = Duration::from_secs(2);
/// How long a song may take until it is heard once it is here, and how long until it is here. One that Navidrome makes small
/// comes whole before it can begin, which takes a while on a slow line.
const SOUND: Duration = Duration::from_secs(10);
const PATIENT: u64 = 90;
const ARRIVES: Duration = Duration::from_secs(PATIENT);
/// Between two times that a song which is still on its way is put where the other device is by now.
const PUTS: Duration = Duration::from_millis(500);
/// The most songs of a queue that Atlas takes.
const SONGS: usize = 5000;
/// So many songs are asked for one by one. For more, the list of the whole library is read.
const ONE_BY_ONE: usize = 60;
const PAGE: usize = 500;
const AT_ONCE: usize = 6;
const LONGEST_NAME: usize = 60;
/// What this device does when it is told to. `volume` is left out until Joey has said what the volume wheel is to do.
const TAKES: [&str; 10] = ["play", "pause", "next", "previous", "seek", "repeat", "shuffle", "jump", "load", "name"];
/// And with nothing loaded.
const TAKES_IDLE: [&str; 2] = ["load", "name"];
/// The most that Atlas takes of where a queue comes from.
const PLACE: usize = 8;

/// The version of ATLAS that is connected.
pub trait House: playing::House + Send + 'static {
    /// The list changed.
    fn connected(&self, news: Json);
    /// The Daily mix may be another one now: another device made it, or Atlas can be asked again (`daily`).
    fn mixed(&self) {}
    /// The device with this id asks for the new ATLAS that this one has for it (`Connect::says`).
    fn brings(&self, _to: &str) -> Result<(), String> {
        Err("This ATLAS doesn't know that yet.".to_string())
    }
    /// A music video is on show and takes this press. The song stands still under it, and is to stay so.
    fn video_takes(&self, _press: Press) -> bool {
        false
    }
}

/// What this device is.
struct Own {
    id: String,
    /// What Joey called it.
    name: Option<String>,
    computer: String,
    kind: &'static str,
    file: PathBuf,
}

impl Own {
    /// The file has the id, which is made once, and the name. One that can't be read is as good as none.
    fn open(file: &Path, kind: &'static str, computer: &str) -> Result<Own, String> {
        let kept: Json = fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        let id = kept["id"].as_str().filter(|id| (8..=64).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'));
        let computer = Some(tidy(computer)).filter(|name| !name.is_empty()).unwrap_or_else(|| "ATLAS".to_string());
        let mut own = Own { id: String::new(), name: kept["name"].as_str().map(tidy).filter(|name| !name.is_empty()), computer, kind, file: file.to_path_buf() };
        match id {
            Some(id) => own.id = id.to_string(),
            None => {
                own.id = new_salt().map_err(|why| why.to_string())?;
                own.keep()?;
            }
        }
        Ok(own)
    }

    fn keep(&self) -> Result<(), String> {
        put(&self.file, json!({"id": self.id, "name": self.name}).to_string().as_bytes()).map_err(|why| format!("The name could not be kept: {why}."))
    }

    fn called(&self) -> &str {
        self.name.as_ref().unwrap_or(&self.computer)
    }
}

fn tidy(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST_NAME).collect()
}

/// What Atlas was told last.
struct Said {
    /// All of it but where the song is.
    words: Json,
    moves: bool,
    at: f64,
    when: Instant,
}

struct Held {
    own: Own,
    boot: String,
    rev: u64,
    /// The number of the last command that came, and of the last one that was done or refused, with why it was refused.
    after: u64,
    did: u64,
    refused: String,
    /// The devices as Atlas has them, and when it said so.
    devices: Vec<Json>,
    heard: Instant,
    /// Whether Atlas answers.
    on: bool,
    /// The mark of the Daily mix that was made last, as Atlas says it.
    mix: String,
    said: Option<Said>,
    /// What this device says of its ATLAS. Atlas passes it on and does not read it.
    app: Json,
    /// The stamp of the songs that Atlas has.
    songs: String,
    /// How often Atlas was told something.
    told: u64,
    /// Why Atlas took a report only without its covers, or not at all: said once in the record.
    noted: String,
    /// When a question was opened anew, or will be.
    anew: Option<Instant>,
    brought: Option<Brought>,
    /// How many presses have joined the line for Atlas, and the number of the last one that has gone out.
    joined: u64,
    gone: u64,
}

/// A song that came here from a device that plays on until it is heard here.
struct Brought {
    from: String,
    song: Json,
    /// Whether somebody still waits for it (`is_heard`). What is heard later on is for `takes_over_late`.
    waits: bool,
}

/// See the top of this file.
pub struct Connect<T: House> {
    playing: Arc<Playing<T>>,
    held: Mutex<Held>,
    changed: Condvar,
    /// Another one for each run: the numbers a queue gives its songs begin anew with it.
    run: String,
    over: AtomicBool,
    /// The number of the question that counts. One that was asked before has gone nowhere, and its answer is dropped.
    turn: AtomicU64,
    /// `SOUND` and `ARRIVES`, in milliseconds.
    sound: AtomicU64,
    arrives: AtomicU64,
}

impl<T: House> Connect<T> {
    /// `file` is where the device's id and name are kept, `computer` the name it has until it is given another one.
    pub fn new(playing: Arc<Playing<T>>, file: &Path, kind: &'static str, computer: &str) -> Result<Arc<Connect<T>>, String> {
        let held = Held {
            own: Own::open(file, kind, computer)?,
            boot: String::new(), rev: 0, after: 0, did: 0, refused: String::new(),
            devices: Vec::new(), heard: Instant::now(), on: false, mix: String::new(),
            said: None, app: Json::Null, songs: String::new(), told: 0, noted: String::new(), anew: None,
            brought: None, joined: 0, gone: 0,
        };
        let run = new_salt().map_err(|why| why.to_string())?;
        Ok(Arc::new(Connect { playing, held: Mutex::new(held), changed: Condvar::new(), run, over: AtomicBool::new(false), turn: AtomicU64::new(0), sound: AtomicU64::new(SOUND.as_millis() as u64), arrives: AtomicU64::new(ARRIVES.as_millis() as u64) }))
    }

    /// Another patience than `SOUND` and `ARRIVES`. For the tests.
    pub fn patient(&self, sound: Duration, arrives: Duration) {
        self.sound.store(sound.as_millis() as u64, Ordering::SeqCst);
        self.arrives.store(arrives.as_millis() as u64, Ordering::SeqCst);
    }

    /// Listens to Atlas and tells it what plays from now on, on two threads, for as long as somebody has this.
    pub fn start(self: &Arc<Self>) {
        self.listen_on(0);
        let weak = Arc::downgrade(self);
        thread::spawn(move || {
            let (mut failed, mut turn) = (0, 0);
            while let Some(this) = Self::still(&weak) {
                let rest = this.speaks(&mut failed);
                drop(this);
                // What went wrong on another line says nothing about this one.
                if Self::rests(&weak, rest, &mut turn) {
                    failed = 0;
                }
            }
        });
    }

    /// The line may be another one: a question that is open goes nowhere then, and nothing says so. A new one is opened at once,
    /// and what the old one may still bring is dropped. The version calls this when the network changed; that the computer slept
    /// is seen in here.
    pub fn again(self: &Arc<Self>) {
        let rest = {
            let (mut held, now) = (self.held(), Instant::now());
            if held.anew.is_some_and(|due| due > now) {
                return;
            }
            let due = held.anew.map_or(now, |last| (last + ANEW).max(now));
            held.anew = Some(due);
            due - now
        };
        let weak = Arc::downgrade(self);
        thread::spawn(move || {
            thread::sleep(rest);
            if let Some(this) = Self::still(&weak) {
                this.listen_on(this.turn.fetch_add(1, Ordering::SeqCst) + 1);
            }
        });
    }

    fn listen_on(self: &Arc<Self>, mut turn: u64) {
        let weak = Arc::downgrade(self);
        thread::spawn(move || {
            let mut failed = 0;
            while let Some(this) = Self::still(&weak).filter(|this| this.is_turn(turn)) {
                let rest = this.listens(turn, &mut failed);
                drop(this);
                if Self::rests(&weak, rest, &mut turn) {
                    return;
                }
            }
        });
    }

    fn still(weak: &Weak<Self>) -> Option<Arc<Self>> {
        weak.upgrade().filter(|this| !this.over.load(Ordering::SeqCst))
    }

    fn is_turn(&self, turn: u64) -> bool {
        self.turn.load(Ordering::SeqCst) == turn
    }

    /// Rests so long, or until a question is opened anew: then it is true. A clock that jumped says that this device slept.
    fn rests(weak: &Weak<Self>, rest: Duration, turn: &mut u64) -> bool {
        let (began, mut before) = (Instant::now(), SystemTime::now());
        while let Some(left) = rest.checked_sub(began.elapsed()).filter(|left| !left.is_zero()) {
            thread::sleep(left.min(LOOK));
            let Some(this) = Self::still(weak) else { return false };
            let now = SystemTime::now();
            if now.duration_since(before).is_ok_and(|gone| gone > SLEPT) {
                this.again();
            }
            before = now;
            if !this.is_turn(*turn) {
                *turn = this.turn.load(Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    /// The app closes: the others see it as away at once. It takes a second at the most.
    pub fn bye(&self) {
        if self.over.swap(true, Ordering::SeqCst) || !self.held().on {
            return;
        }
        if let Some(server) = self.server() {
            let _ = Who::Atlas.sent(&server, "/api/connect/bye", &json!({"device": self.me()}), Duration::from_secs(1));
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn server(&self) -> Option<Arc<Server>> {
        self.playing.house().server()
    }

    fn me(&self) -> String {
        self.held().own.id.clone()
    }

    // ---- What this device says

    /// How this device stands, as Atlas is told it, without its songs. And whether the sound moves by itself just now.
    fn now(&self) -> (Json, bool) {
        // Read before the player is: what is said to be done has to be in what the player shows.
        let (did, refused) = {
            let held = self.held();
            (held.did, held.refused.clone())
        };
        let shown = self.playing.stands();
        let (stamp, index, of, repeat, shuffle, from) = self.playing.house().queue(|queue| {
            let (first, index) = window(queue.len(), queue.at().unwrap_or(0));
            let mut hash = DefaultHasher::new();
            (&self.run, queue.stamp(), first).hash(&mut hash);
            (format!("{:016x}", hash.finish()), index, queue.len().min(SONGS), queue.repeats(), queue.is_shuffled(), queue.from().clone())
        });
        let song = &shown["song"];
        let has = song["id"].is_string();
        let text = |what: &Json| what.as_str().unwrap_or_default().to_string();
        let held = self.held();
        let mut takes = if has { TAKES.to_vec() } else { TAKES_IDLE.to_vec() };
        if held.app["brings"].is_object() && held.app["phones"].is_object() {
            takes.push("bring");
        }
        let mut now = json!({
            "device": held.own.id, "name": held.own.called(), "kind": held.own.kind, "takes": takes,
            "playing": has && shown["goes"] == true, "at": (shown["at"].as_f64().unwrap_or(0.0).max(0.0) * 10.0).round() / 10.0,
            "volume": shown["volume"]["percent"], "repeat": repeat, "shuffle": shuffle, "sound": if has { text(&shown["signal"]["format"]) } else { String::new() },
            "song": has.then(|| json!({"id": song["id"], "title": text(&song["title"]), "artist": text(&song["artist"]), "album": text(&song["album"]),
                "albumId": id_of(&song["album_id"]), "cover": cover_of(song), "length": shown["length"]})),
            "queue": (of > 0).then(|| json!({"stamp": stamp, "index": index, "of": of})), "from": from,
            "did": did, "said": refused,
        });
        // One that has nothing to say of it reports as before.
        if !held.app.is_null() {
            now["app"] = held.app.clone();
        }
        (now, has && shown["moves"] == true)
    }

    /// Tells Atlas what plays, when that is news. Answers with how long to wait until the next look.
    fn speaks(self: &Arc<Self>, failed: &mut usize) -> Duration {
        let Some(server) = self.server() else { return Duration::from_secs(1) };
        let (mut now, moves) = self.now();
        let when = Instant::now();
        self.takes_over_late(&now, moves);
        let at = now["at"].as_f64().unwrap_or(0.0);
        let stamp = now["queue"]["stamp"].as_str().unwrap_or_default().to_string();
        let mut words = now.clone();
        words["at"] = Json::Null;
        {
            let held = self.held();
            let is_old = held.said.as_ref().is_some_and(|said| {
                let expected = said.at + if said.moves { said.when.elapsed().as_secs_f64() } else { 0.0 };
                said.words == words && said.moves == moves && (at - expected).abs() < JUMPED
            });
            if is_old && held.songs == stamp {
                return LOOK;
            }
            if held.songs != stamp && !stamp.is_empty() {
                drop(held);
                now["songs"] = self.playing.house().queue(|queue| {
                    let (first, _) = window(queue.len(), queue.at().unwrap_or(0));
                    queue.songs().iter().skip(first).take(SONGS).map(|song| song["id"].clone()).collect()
                });
                // The queue was changed between two looks at it.
                if now["songs"].as_array().map(Vec::len) != now["queue"]["of"].as_u64().map(|of| of as usize) {
                    return Duration::from_millis(10);
                }
            }
        }
        let tells = |now: &Json| Who::Atlas.sent(&server, "/api/connect/now", now, Duration::from_secs(10));
        let mut sent = tells(&now);
        // Atlas takes all of it or nothing, and the others would go on showing the song before. So it gets the least there is to say.
        if let Ok((400, why)) = &sent {
            self.notes(format!("Atlas did not take all of what is said about this song: {}", why["error"].as_str().unwrap_or("it gave no reason")));
            sent = tells(&barely(&now));
        }
        let mut held = self.held();
        match sent {
            Ok((200, answer)) => {
                *failed = 0;
                let wants = answer["wants"].as_array().is_some_and(|wants| wants.iter().any(|what| what == "songs"));
                held.songs = if wants { String::new() } else { stamp };
                held.said = Some(Said { words, moves, at, when });
                held.told += 1;
                drop(held);
                self.changed.notify_all();
                LOOK
            }
            Ok((404, _)) => TOO_OLD,
            other => {
                held.said = None;
                if let Ok((status, why)) = other {
                    drop(held);
                    self.notes(format!("Atlas does not take what this device says ({status}): {}", why["error"].as_str().unwrap_or("it gave no reason")));
                    return later(failed);
                }
                drop(held);
                later(failed)
            }
        }
    }

    /// A line for the record, once for as long as it stays the same.
    fn notes(&self, why: String) {
        if std::mem::replace(&mut self.held().noted, why.clone()) != why {
            self.playing.note(&format!("connect: {why}"));
        }
    }

    // ---- What Atlas says

    /// One question to Atlas, open until there is something new. Answers with how long to wait until the next.
    fn listens(self: &Arc<Self>, turn: u64, failed: &mut usize) -> Duration {
        let Some(server) = self.server() else {
            self.is_on(false);
            return Duration::from_secs(1);
        };
        let (path, told) = {
            let held = self.held();
            (format!("/api/connect?device={}&boot={}&since={}&after={}&wait={OPEN}", held.own.id, held.boot, held.rev, held.after), held.told)
        };
        let came = Who::Atlas.asked(&server, &path, PATIENCE);
        // Another one was opened meanwhile. A command in this answer comes with that one too.
        if !self.is_turn(turn) {
            return Duration::ZERO;
        }
        let answer = match came {
            Ok((200, answer)) if answer["boot"].is_string() => answer,
            other => {
                self.is_on(false);
                return if matches!(other, Ok((404 | 200, _))) { TOO_OLD } else { later(failed) };
            }
        };
        *failed = 0;
        let list = |what: &str| answer[what].as_array().cloned().unwrap_or_default();
        let (commands, wants_now) = (list("commands"), list("wants").iter().any(|what| what == "now"));
        let (is_news, is_mixed) = {
            let mut held = self.held();
            let (me, was) = (held.own.id.clone(), std::mem::replace(&mut held.devices, list("devices")));
            let is_news = !held.on || others(&was, &me) != others(&held.devices, &me);
            let mix = answer["mix"].as_str().unwrap_or_default();
            let is_mixed = !held.on || held.mix != mix;
            held.mix = mix.to_string();
            held.boot = answer["boot"].as_str().unwrap_or_default().to_string();
            (held.rev, held.heard, held.on) = (answer["rev"].as_u64().unwrap_or(0), Instant::now(), true);
            if wants_now {
                (held.said, held.songs) = (None, String::new());
            }
            (is_news, is_mixed)
        };
        // The page has the news before the press that made it is answered.
        if is_news {
            self.playing.house().connected(self.list());
        }
        if is_mixed {
            self.playing.house().mixed();
        }
        self.changed.notify_all();
        for command in commands {
            self.obeys(&server, &command);
        }
        if wants_now {
            // Atlas answers at once for as long as it knows nothing of this device.
            let held = self.held();
            drop(self.changed.wait_timeout_while(held, Duration::from_secs(5), |held| held.told == told));
        }
        Duration::ZERO
    }

    fn is_on(&self, on: bool) {
        if std::mem::replace(&mut self.held().on, on) != on {
            self.playing.house().connected(self.list());
        }
    }

    /// Does one command. Each has its number, and is done once.
    fn obeys(self: &Arc<Self>, server: &Arc<Server>, command: &Json) {
        let number = command["n"].as_u64().unwrap_or(0);
        {
            let mut held = self.held();
            if number <= held.after {
                return;
            }
            held.after = number;
        }
        let press = match command["do"].as_str().unwrap_or_default() {
            "play" => Press::Play,
            "pause" => Press::Pause,
            "next" => Press::Next,
            "previous" => Press::Previous,
            "seek" => Press::Jump(command["at"].as_f64().unwrap_or(0.0)),
            "shuffle" => Press::Shuffle(command["on"] == true),
            "repeat" => Press::Repeat(match command["mode"].as_str() {
                Some("all") => "all",
                Some("one") => "one",
                _ => "off",
            }),
            "jump" => return self.did(number, self.jumps(command)),
            "load" => return self.loads(server, command, number),
            "name" => return self.did(number, self.rename(command["name"].as_str().unwrap_or_default()).map(|list| self.playing.house().connected(list))),
            "bring" => return self.did(number, self.playing.house().brings(command["from"].as_str().unwrap_or_default())),
            _ => return self.did(number, Err("This ATLAS doesn't know that yet.".to_string())),
        };
        let done = if self.playing.house().video_takes(press) { Ok(()) } else { self.playing.from_afar(press) };
        self.did(number, done);
    }

    /// The next that Atlas is told says that this command was done, or why not.
    fn did(&self, number: u64, done: Result<(), String>) {
        let mut held = self.held();
        if number > held.did {
            (held.did, held.refused) = (number, done.err().unwrap_or_default());
        }
    }

    fn jumps(self: &Arc<Self>, command: &Json) -> Result<(), String> {
        let (now, _) = self.now();
        if now["queue"]["stamp"] != command["stamp"] {
            return Err("The queue is another one by now.".to_string());
        }
        let news = self.playing.change(|queue| {
            let (first, _) = window(queue.len(), queue.at().unwrap_or(0));
            queue.jump(first + command["index"].as_u64().unwrap_or(0) as usize)
        })?;
        self.playing.house().tell(news);
        Ok(())
    }

    /// A queue is handed over to this device, or was picked for it on another one that plays on (`beside`). It counts as done once it
    /// is heard.
    fn loads(self: &Arc<Self>, server: &Arc<Server>, command: &Json, number: u64) {
        let goes = command["playing"] == true;
        let taken = self.takes(server, command, &command["place"], || command["at"].as_f64().unwrap_or(0.0), goes);
        match taken {
            // The sound is waited for beside it: Pause is to work meanwhile.
            Ok(()) if goes => {
                let (this, over) = (self.clone(), command["beside"] != true);
                // With nobody to take it over from, it begins where it was told to, and nobody is ever told to pause.
                let from = command["from"].as_str().filter(|_| over).unwrap_or_default().to_string();
                thread::spawn(move || {
                    let heard = this.brings(&from, over);
                    // It counts as taken over, and the other one pauses by itself.
                    if heard.is_ok() {
                        this.held().brought = None;
                    }
                    this.did(number, heard.map(drop));
                });
            }
            other => self.did(number, other),
        }
    }

    // ---- What a page asks

    /// This device and the others, as they stand at this moment.
    pub fn list(&self) -> Json {
        let (mut mine, _) = self.now();
        let held = self.held();
        mine["here"] = true.into();
        let since = held.heard.elapsed();
        let mut devices = vec![mine];
        devices.extend(held.devices.iter().filter(|device| device["device"] != held.own.id.as_str()).map(|device| moved_on(device, since)));
        json!({"me": held.own.id, "name": held.own.called(), "on": held.on, "devices": devices})
    }

    /// What this device says of its ATLAS from now on: a small object, or null for nothing. With `brings` in it this device
    /// knows of a new ATLAS for others, and with `phones` too it installs it, and takes the press "bring".
    pub fn says(&self, app: Json) {
        self.held().app = app;
    }

    /// Gives this device a name, or with an empty one the computer's own.
    pub fn rename(&self, name: &str) -> Result<Json, String> {
        {
            let mut held = self.held();
            let was = held.own.name.clone();
            held.own.name = Some(tidy(name)).filter(|name| !name.is_empty());
            if let Err(why) = held.own.keep() {
                held.own.name = was;
                return Err(why);
            }
        }
        Ok(self.list())
    }

    /// The same for another device, which keeps its name itself. Comes back once it is called that.
    pub fn rename_there(&self, device: &str, name: &str) -> Result<Json, String> {
        if device == self.me() {
            return self.rename(name);
        }
        self.send(&json!({"to": device, "do": "name", "name": tidy(name)}))?;
        Ok(self.list())
    }

    /// A place in the line for Atlas. Presses that are sent on threads of their own (`send_as`) go out in the order in which they
    /// joined it: Next and then Pause is another thing than Pause and then Next.
    pub fn joins(&self) -> u64 {
        let mut held = self.held();
        held.joined += 1;
        held.joined
    }

    /// One press for one device: `{to, do, ...}`, as a command is written in docs/connect.md. Comes back once it was done.
    pub fn send(&self, what: &Json) -> Result<(), String> {
        self.send_as(self.joins(), what)
    }

    /// The same for a press that has joined the line already, at this place.
    pub fn send_as(&self, place: u64, what: &Json) -> Result<(), String> {
        let mut what = what.clone();
        what["from"] = self.me().into();
        let to = what["to"].as_str().unwrap_or_default().to_string();
        // One before it that hangs, or never came, holds it up for a moment only.
        drop(self.changed.wait_timeout_while(self.held(), TURN, |held| held.gone + 1 < place));
        let passed = self.passes(&what);
        {
            let mut held = self.held();
            held.gone = held.gone.max(place);
        }
        self.changed.notify_all();
        let number = passed?;
        let patience = if what["do"] == "load" { QUEUE } else { PRESS };
        let held = self.held();
        let (held, waited) = self.changed.wait_timeout_while(held, patience, |held| held.device(&to).is_some_and(|device| device["here"] == true && device["did"].as_u64().unwrap_or(0) < number)).unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(device) = held.device(&to).filter(|device| device["here"] == true) else { return Err("That device isn't here any more.".to_string()) };
        if waited.timed_out() {
            return Err(format!("{} doesn't answer.", named(device)));
        }
        match device["said"].as_str().filter(|said| !said.is_empty() && device["did"] == number) {
            Some(why) => Err(why.to_string()),
            None => Ok(()),
        }
    }

    /// Atlas passes it on, and says by which number.
    fn passes(&self, what: &Json) -> Result<u64, String> {
        let server = self.server().ok_or("Nobody is signed in.")?;
        atlas::tell(&server, "/api/connect/do", what).map_err(plain)?["n"].as_u64().ok_or_else(|| "Atlas passed nothing on.".to_string())
    }

    /// This device takes over from another. The other one is told to pause once sound comes out here, so when that does not
    /// happen the music goes on where it was.
    pub fn here(self: &Arc<Self>, device: &str) -> Result<(), String> {
        let server = self.server().ok_or("Nobody is signed in.")?;
        let theirs = atlas::get_with_timeout(&server, &format!("/api/connect/queue?device={}", in_address(device)), PRESS).map_err(plain)?;
        let (asked, goes) = (Instant::now(), theirs["playing"] == true);
        let at = || theirs["at"].as_f64().unwrap_or(0.0) + if goes { theirs["age"].as_f64().unwrap_or(0.0) / 1000.0 + asked.elapsed().as_secs_f64() } else { 0.0 };
        self.takes(&server, &theirs, &theirs["from"], at, true)?;
        if self.brings(device, goes)? && goes { self.send(&json!({"to": device, "do": "pause"})) } else { Ok(()) }
    }

    /// Waits for what came from this device (`is_heard`). When it is not heard for now and that device plays on, this keeps in
    /// mind that the two are not to play at once.
    fn brings(&self, from: &str, goes: bool) -> Result<bool, String> {
        let song = self.playing.stands()["song"]["id"].clone();
        self.held().brought = goes.then(|| Brought { from: from.to_string(), song, waits: true });
        let heard = self.is_heard(from);
        let mut held = self.held();
        if heard == Ok(true) {
            held.brought = None;
        } else if let Some(brought) = &mut held.brought {
            brought.waits = false;
        }
        heard
    }

    /// The song that nobody waits for any more is heard after all: the device it came from is told to pause, if it still plays.
    /// Another song that was put on here since has nothing to do with that device.
    fn takes_over_late(self: &Arc<Self>, now: &Json, moves: bool) {
        let mut held = self.held();
        let Some(brought) = held.brought.as_ref().filter(|brought| !brought.waits) else { return };
        let is_it = brought.song == now["song"]["id"];
        if is_it && !moves {
            return;
        }
        let from = held.brought.take().map(|brought| brought.from).unwrap_or_default();
        if is_it && held.device(&from).is_some_and(|device| device["here"] == true && device["playing"] == true) {
            let this = self.clone();
            thread::spawn(move || {
                if let Err(why) = this.send(&json!({"to": from, "do": "pause"})) {
                    this.playing.note(&format!("connect: the device the song came from could not be paused. {why}"));
                }
            });
        }
    }

    /// Another device takes over from this one, and this one pauses once it plays there.
    pub fn there(self: &Arc<Self>, device: &str) -> Result<(), String> {
        let (now, _) = self.now();
        let songs: Vec<Json> = self.playing.house().queue(|queue| {
            let (first, _) = window(queue.len(), queue.at().unwrap_or(0));
            queue.songs().iter().skip(first).take(SONGS).map(|song| song["id"].clone()).collect()
        });
        if songs.is_empty() || now["queue"].is_null() {
            return Err("Nothing is lined up here.".to_string());
        }
        self.send(&json!({"to": device, "do": "load", "songs": songs, "index": now["queue"]["index"], "at": now["at"], "playing": now["playing"], "repeat": now["repeat"], "place": now["from"]}))?;
        if now["playing"] == true { self.playing.from_afar(Press::Pause) } else { Ok(()) }
    }

    /// Another device plays these songs from the one at `at` on, and everything here stays as it is. `songs` are as a page has them,
    /// or only their ids, and `place` says where they come from, as a queue has it. Comes back once they are heard over there.
    pub fn plays(&self, device: &str, songs: &Json, at: usize, place: &Json) -> Result<(), String> {
        let id = |song: &Json| Some(song.as_str().or(song["id"].as_str())?.to_string());
        let ids: Vec<String> = songs.as_array().into_iter().flatten().map(id).collect::<Option<_>>().unwrap_or_default();
        if at >= ids.len() {
            return Err("There is nothing to play.".to_string());
        }
        let first = at.min(ids.len().saturating_sub(SONGS));
        let some = &ids[first..ids.len().min(first + SONGS)];
        let repeat = self.held().device(device).map_or(Json::Null, |device| device["repeat"].clone());
        // Atlas takes all of a command or nothing, and this is only for the eye.
        let place: serde_json::Map<String, Json> = place.as_object().into_iter().flatten().filter(|(_, what)| what.is_string() || what.is_u64()).take(PLACE).map(|(name, what)| (name.clone(), what.clone())).collect();
        self.send(&json!({"to": device, "do": "load", "songs": some, "index": at - first, "at": 0, "playing": true, "repeat": repeat.as_str().unwrap_or("off"),
            "place": (!place.is_empty()).then_some(place), "beside": true}))
    }

    // ---- A queue that comes from another device

    /// Has it take the place of the queue here.
    fn takes(self: &Arc<Self>, server: &Arc<Server>, theirs: &Json, place: &Json, at: impl Fn() -> f64, goes: bool) -> Result<(), String> {
        let ids: Vec<&str> = theirs["songs"].as_array().into_iter().flatten().filter_map(Json::as_str).collect();
        let index = theirs["index"].as_u64().unwrap_or(0) as usize;
        let id = ids.get(index).ok_or("Nothing is lined up there.")?.to_string();
        let songs = songs_of(server, &ids)?;
        if !songs.contains_key(&id) {
            return Err("The song isn't in the library any more.".to_string());
        }
        // Others that are gone are left out.
        let before = ids[..index].iter().filter(|id| songs.contains_key(**id)).count();
        let lined: Vec<&Json> = ids.iter().filter_map(|id| songs.get(*id)).collect();
        self.playing.takes_over(&json!(lined), before, place, theirs["repeat"].as_str().unwrap_or("off"), at(), goes)
    }

    /// Waits until the song is heard, or the one that somebody went on to meanwhile. While it is still on its way the music goes
    /// on over there (`from`), so it is to begin where that is by then. False when somebody pressed Pause here and left it at
    /// that, or put on another song that is not heard yet: that one is never paused, and nothing is said about it here.
    fn is_heard(&self, from: &str) -> Result<bool, String> {
        let (sound, arrives) = (Duration::from_millis(self.sound.load(Ordering::SeqCst)), Duration::from_millis(self.arrives.load(Ordering::SeqCst)));
        let asked = Instant::now();
        let (mut arrived, mut went, mut put) = (asked, asked, asked);
        let shown = self.playing.stands();
        let (mut song, mut at, mut is_another) = (shown["song"]["id"].clone(), shown["at"].as_f64().unwrap_or(0.0), false);
        loop {
            let (shown, is_paused) = (self.playing.stands(), self.playing.is_paused());
            if shown["song"]["id"] != song {
                (song, is_another) = (shown["song"]["id"].clone(), true);
                (arrived, went) = (Instant::now(), Instant::now());
                if let Some(brought) = &mut self.held().brought {
                    brought.song = song.clone();
                }
            }
            if shown["moves"] == true {
                return Ok(true);
            }
            let opens = shown["arrives"] == true;
            if opens || is_paused {
                arrived = Instant::now();
            }
            if !is_paused {
                went = Instant::now();
            } else if went.elapsed() >= sound {
                return Ok(false);
            }
            let stands = shown["goes"] == false && !is_paused && asked.elapsed() > Duration::from_millis(500);
            let late = asked.elapsed() >= arrives;
            if stands || late || arrived.elapsed() >= sound {
                if is_another {
                    return Ok(false);
                }
                let how = if stands { "and the player stands" } else if opens { "and the song is not here yet" } else { "though the song is here" };
                self.playing.note(&format!("connect: no sound came of it in {:.1} s, {how}", asked.elapsed().as_secs_f64()));
                if shown["goes"] == true && !is_paused {
                    // It is not to begin by itself later on: it plays over there still.
                    let _ = self.playing.from_afar(Press::Pause);
                }
                if late && opens && !is_paused {
                    return Err("The song takes too long to arrive.".to_string());
                }
                return Err(shown["says"]["words"].as_str().filter(|words| !words.is_empty()).unwrap_or("The song didn't start.").to_string());
            }
            if opens && put.elapsed() >= PUTS {
                put = Instant::now();
                if let Some(now) = self.stands_at(from, &song).filter(|now| self.playing.opens_at(at, *now)) {
                    at = now;
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Where another device is by now in this song. None when it plays another one, or is gone.
    fn stands_at(&self, device: &str, song: &Json) -> Option<f64> {
        let held = self.held();
        let theirs = held.device(device).filter(|theirs| theirs["here"] == true && theirs["song"]["id"] == *song)?;
        moved_on(theirs, held.heard.elapsed())["at"].as_f64()
    }
}

impl Held {
    fn device(&self, id: &str) -> Option<&Json> {
        self.devices.iter().find(|device| device["device"] == id)
    }
}

/// The part of a queue that Atlas is told, when it is longer than Atlas takes: where it begins, and where the current song
/// is in it. It begins at a round number, so that it stays the same for a good while.
fn window(len: usize, at: usize) -> (usize, usize) {
    let first = if len <= SONGS { 0 } else { (at / 1000 * 1000).min(len - SONGS) };
    (first, at - first.min(at))
}

/// An id as Atlas takes one, or nothing.
fn id_of(id: &Json) -> Json {
    let fits = |id: &&str| (1..=64).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte));
    id.as_str().filter(fits).into()
}

/// The cover of a song, as Atlas takes one: with a colon too, for a disc of several has one of its own, "dc-<album>:2".
fn cover_of(song: &Json) -> Json {
    let fits = |id: &&str| (1..=100).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_:-".contains(&byte));
    song["cover"].as_str().filter(fits).into()
}

/// What Atlas has to know, without all that can be left out.
fn barely(now: &Json) -> Json {
    let mut now = now.clone();
    (now["from"], now["sound"]) = (Json::Null, "".into());
    // An Atlas from before there was one.
    if let Some(fields) = now.as_object_mut() {
        fields.remove("app");
    }
    if now["song"].is_object() {
        (now["song"]["cover"], now["song"]["albumId"]) = (Json::Null, Json::Null);
    }
    now
}

fn later(failed: &mut usize) -> Duration {
    let rest = AGAIN[(*failed).min(AGAIN.len() - 1)];
    *failed += 1;
    rest
}

/// What is told of the other devices, without the time that goes by.
fn others(devices: &[Json], me: &str) -> Vec<Json> {
    let mut others: Vec<Json> = devices.iter().filter(|device| device["device"] != me).cloned().collect();
    for device in others.iter_mut().filter_map(Json::as_object_mut) {
        device.remove("age");
        device.remove("away");
    }
    others
}

/// A device as it stands so much later: its song went on by the clock of this one.
fn moved_on(device: &Json, since: Duration) -> Json {
    let mut device = device.clone();
    let millis = |what: &Json| what.as_u64().unwrap_or(0) + since.as_millis() as u64;
    if device["here"] != true {
        device["away"] = millis(&device["away"]).into();
        return device;
    }
    if device["playing"] == true {
        let at = device["at"].as_f64().unwrap_or(0.0) + millis(&device["age"]) as f64 / 1000.0;
        device["at"] = device["song"]["length"].as_f64().filter(|length| *length > 0.0).map_or(at, |length| at.min(length)).into();
    }
    if let Some(fields) = device.as_object_mut() {
        fields.remove("age");
    }
    device
}

fn named(device: &Json) -> &str {
    device["name"].as_str().filter(|name| !name.is_empty()).unwrap_or("The other device")
}

/// Atlas's own sentences are written for the screen as they are.
fn plain(why: String) -> String {
    why.strip_prefix("Atlas says: ").map(str::to_string).unwrap_or(why)
}

fn in_address(device: &str) -> String {
    device.chars().filter(|mark| mark.is_ascii_alphanumeric() || *mark == '-').collect()
}

/// These songs by their ids, as a queue takes them. Those that are not in the library any more are left out.
pub(crate) fn songs_of(server: &Server, ids: &[&str]) -> Result<HashMap<String, Json>, String> {
    let mut wanted: Vec<&str> = ids.to_vec();
    wanted.sort_unstable();
    wanted.dedup();
    let mut songs = HashMap::new();
    if wanted.len() <= ONE_BY_ONE {
        for some in wanted.chunks(AT_ONCE) {
            for came in browse::at_once(some, |id| browse::song_if_there(server, id), browse::broke_off) {
                if let Some(song) = came.map_err(browse::in_words)? {
                    songs.insert(song["id"].as_str().unwrap_or_default().to_string(), song);
                }
            }
        }
    } else {
        let mut from = 0;
        while songs.len() < wanted.len() {
            let pages: Vec<usize> = (0..AT_ONCE).map(|page| from + page * PAGE).collect();
            let mut is_last = false;
            for came in browse::at_once(&pages, |from| server.songs(SongOrder::ByTitle, PAGE, *from), browse::broke_off) {
                let page = came.map_err(browse::in_words)?;
                is_last |= page.taken < PAGE;
                for song in page.songs.iter().filter(|song| wanted.binary_search(&song.id.as_str()).is_ok()) {
                    songs.insert(song.id.clone(), browse::a_song(song));
                }
            }
            if is_last {
                break;
            }
            from += AT_ONCE * PAGE;
        }
    }
    Ok(songs)
}
