//! The player with everything it works with, for the tests of it: the engine on a pretend device, the queue, the store,
//! and a pretend Navidrome.
#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::connect;
use audio_probe::deck::{Deck, Follower, Played};
use audio_probe::media::{Desk, Patience};
use audio_probe::mixing::Has;
use audio_probe::play::{Feed, Offer, Output, Plan, Wire};
use audio_probe::player::Said;
use audio_probe::playing::{House, Playing};
use audio_probe::queue::Queue;
use audio_probe::subsonic::Server;
use audio_probe::system::Press;
use serde_json::{Value as Json, json};

use crate::common::*;

// ---- A device that plays three seconds in less than one, or stands still

#[derive(Clone, Default)]
pub struct Speaker {
    /// While true it takes nothing: a song stands where it is.
    pub held: Arc<AtomicBool>,
    /// While true it can't be opened.
    pub refuses: Arc<AtomicBool>,
}

pub struct Output1 {
    pub speaker: Speaker,
    pub running: Option<(Arc<AtomicBool>, thread::JoinHandle<()>)>,
}

impl Output for Output1 {
    fn name(&self) -> String {
        "Pretend Solo".to_string()
    }

    fn offers(&self) -> Result<Vec<Offer>, String> {
        Ok(vec![Offer { channels: 2, min_rate: 44_100, max_rate: 44_100, wire: Wire::F32 }])
    }

    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.stop();
        if self.speaker.refuses.load(Ordering::SeqCst) {
            return Err("the device is in use".to_string());
        }
        let (stop, held) = (Arc::new(AtomicBool::new(false)), self.speaker.held.clone());
        let stopped = stop.clone();
        let device = thread::spawn(move || {
            let mut out = vec![0.0f32; 512];
            while !stopped.load(Ordering::SeqCst) && !feed.is_played_out() {
                if held.load(Ordering::SeqCst) || (feed.waiting() < out.len() && !feed.is_ending()) {
                    thread::sleep(Duration::from_micros(200));
                } else {
                    feed.pull_f32(&mut out, Instant::now());
                    // A song has to last longer than the time between two looks at the engine, as every real one does.
                    thread::sleep(Duration::from_micros(1_200));
                }
            }
        });
        self.running = Some((stop, device));
        Ok(Some(plan.rate))
    }

    fn stop(&mut self) {
        if let Some((stop, device)) = self.running.take() {
            stop.store(true, Ordering::SeqCst);
            device.join().unwrap();
        }
    }
}

// ---- The app around it

#[derive(Clone)]
pub struct App {
    pub queue: Arc<Mutex<Queue>>,
    pub desk: Arc<Desk>,
    pub server: Option<Arc<Server>>,
    pub lined: Arc<AtomicUsize>,
    pub news: Arc<Mutex<Vec<Json>>>,
    /// What came by itself of the other devices, and whether a music video is on show.
    pub connected: Arc<Mutex<Vec<Json>>>,
    pub video: Arc<AtomicBool>,
    /// Who asked for a new ATLAS.
    pub asked: Arc<Mutex<Vec<String>>>,
    /// How often it was told that the Daily mix may be another one.
    pub mixes: Arc<AtomicUsize>,
}

impl Has for App {
    fn queue<R>(&self, what: impl FnOnce(&mut Queue) -> R) -> R {
        what(&mut self.queue.lock().unwrap())
    }

    fn desk(&self) -> Arc<Desk> {
        self.desk.clone()
    }

    fn server(&self) -> Option<Arc<Server>> {
        self.server.clone()
    }
}

impl House for App {
    fn lined_up(&self) {
        self.lined.fetch_add(1, Ordering::SeqCst);
    }

    fn tell(&self, news: Json) {
        self.news.lock().unwrap().push(news);
    }
}

impl connect::House for App {
    fn connected(&self, news: Json) {
        self.connected.lock().unwrap().push(news);
    }

    fn mixed(&self) {
        self.mixes.fetch_add(1, Ordering::SeqCst);
    }

    fn brings(&self, to: &str) -> Result<(), String> {
        self.asked.lock().unwrap().push(to.to_string());
        Ok(())
    }

    fn video_takes(&self, press: Press) -> bool {
        press == Press::Pause && self.video.load(Ordering::SeqCst)
    }
}

pub struct Table {
    pub app: App,
    pub playing: Arc<Playing<App>>,
    pub speaker: Speaker,
    pub heard: Receiver<Played>,
}

/// A song of three seconds. The name says which one it is.
pub fn song(id: &str) -> Json {
    json!({"id": id, "title": id.to_uppercase(), "artist": "Slowdive", "seconds": 3, "loved": false})
}

/// A Navidrome with songs whose names start with "s", which loves s-2 and takes every heart but that of "s-9". A song
/// whose name starts with "x" is no music.
pub fn navidrome() -> FakeNavidrome {
    FakeNavidrome::start_with_open_lines(library())
}

pub fn library() -> impl Fn(&Call) -> Reply + Send + Sync + 'static {
    let file = plain_flac(&signal(16, 2, 3 * 44_100), 2, 4096).0;
    let short = plain_flac(&signal(16, 2, 4_410), 2, 4096).0;
    move |call| match (call.path.as_str(), call.param("id").unwrap_or("")) {
        ("/rest/stream", "short-1") => Reply::file(call, "audio/flac", &short),
        ("/rest/stream", id) if id.starts_with('s') => Reply::file(call, "audio/flac", &file),
        ("/rest/stream", id) if id.starts_with('x') => Reply::file(call, "audio/flac", &noise(50_000, 3)),
        ("/rest/getSong", id) => Reply::ok(&format!(r#""song":{{"id":"{id}","title":"{id}"{}}}"#, if id == "s-2" { r#","starred":"2026-12-13T10:00:00Z""# } else { "" })),
        ("/rest/star" | "/rest/unstar", "s-9") => Reply::refused(70, "not found"),
        ("/rest/star" | "/rest/unstar", _) => Reply::ok(""),
        ("/atlas/api/songkeys", _) => Reply::json(r#"{"songs":{"s-1":{"use":"Am"},"s-2":{"use":"C"}}}"#),
        _ => Reply::refused(70, "not found"),
    }
}

/// The app with these songs in its queue, joined up as the real one is.
pub fn table(navidrome: &FakeNavidrome, songs: &[&str]) -> Table {
    let mut queue = Queue::new();
    queue.play(&json!(songs.iter().map(|id| song(id)).collect::<Vec<_>>()), 0).unwrap();
    let desk = Arc::new(Desk::new(3).patient(Patience { wait: Duration::from_millis(500), retry_first: Duration::from_millis(10), retry_longest: Duration::from_millis(40) }));
    let server = Some(Arc::new(Server::new(&navidrome.base, "somebody", "sesame").unwrap()));
    let app = App { queue: Arc::new(Mutex::new(queue)), desk, server, lined: Arc::default(), news: Arc::default(), connected: Arc::default(), video: Arc::default(), asked: Arc::default(), mixes: Arc::default() };
    let speaker = Speaker::default();
    let theirs = speaker.clone();
    let deck = Arc::new(Deck::new(Box::new(move || Ok((Box::new(Output1 { speaker: theirs.clone(), running: None }) as Box<dyn Output>, None)))));
    let follows = app.clone();
    deck.follow_with(Box::new(move |now| {
        let queue = follows.queue.lock().unwrap();
        let (next, joined) = queue.follows_on(now)?;
        let id = next["id"].as_str()?.to_string();
        let stop = Arc::new(AtomicBool::new(false));
        let reader = follows.desk.reader(follows.server.as_ref()?, &id, stop.clone());
        Some(Follower { name: id, reader: Box::new(reader), stop, joined })
    }));
    let (sender, heard) = mpsc::channel();
    let tells = sender.clone();
    deck.tell_with(Box::new(move |played| drop(tells.send(played))));
    Table { playing: Playing::new(app.clone(), deck, sender), app, speaker, heard }
}

impl Table {
    pub fn shown(&self) -> Json {
        self.playing.told()["player"].clone()
    }

    pub fn jump(&self, at: usize) -> Json {
        self.playing.change(|queue| queue.jump(at)).unwrap()
    }

    /// Waits until something can be seen on the player, and gives up after ten seconds.
    pub fn until(&self, what: &str, is_so: impl Fn(&Json) -> bool) -> Json {
        let began = Instant::now();
        loop {
            let shown = self.shown();
            if is_so(&shown) {
                return shown;
            }
            assert!(began.elapsed() < Duration::from_secs(10), "waited ten seconds for {what}, and it is {shown}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn started(&self) -> Vec<(u64, String)> {
        self.heard.try_iter().filter_map(|played| if let Played::Started { play, song, .. } = played { Some((play, song)) } else { None }).collect()
    }

    pub fn lines(&self) -> String {
        self.playing.lines(0)["lines"].as_array().unwrap().iter().map(|line| line.as_str().unwrap().to_string()).collect::<Vec<_>>().join("\n")
    }

    /// The other player says how it stands with the song it was given last.
    pub fn other(&self, stands: &str, at: f64) -> Json {
        let number = self.shown()["other"]["number"].as_u64().unwrap();
        self.playing.other_says(&Said { number, stands: stands.to_string(), at, length: None, why: None })
    }
}
