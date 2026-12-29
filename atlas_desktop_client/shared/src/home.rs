//! What a version of ATLAS holds while it runs, and how the parts are joined. See `lib.rs`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use audio_probe::account::{self, Ask, Start, Tries, Who};
use audio_probe::autoplay::{self, Asked, Setting};
use audio_probe::awake::Awake;
use audio_probe::deck::{Deck, Devices, Follower};
use audio_probe::keys::{Keys, Locker};
use audio_probe::listens::{self, Listens};
use audio_probe::media::{self, Answer, Desk};
use audio_probe::offline::Snapshots;
use audio_probe::queue::{Queue, SavedQueue};
use audio_probe::subsonic::Server;
use audio_probe::waveform::Waveforms;
use audio_probe::{downloads, credits, fixes, history, inbox, looks, mixing, moving, picks, playing, room, rules, sound, stories, videos, wishes};
use serde_json::{Value as Json, json};

/// How many covers are asked of Navidrome at once. As in the Tauri app, which says why.
const COVERS_AT_ONCE: usize = 3;

/// Where a version of ATLAS keeps things, and what it is called.
#[derive(Debug, Clone)]
pub struct Places {
    /// For the settings, the queue and the address and user name. Never the password.
    pub settings: PathBuf,
    /// For what can be fetched again: songs, covers, pages.
    pub cache: PathBuf,
    /// The name Navidrome lists this version under.
    pub client: String,
    pub version: String,
}

/// What news goes to: its name, as the pages of the Tauri app hear it ("player", "autoplay-failed"), and what it says.
pub type Tells = Box<dyn Fn(&str, &Json) + Send + Sync>;

pub(crate) fn lock<T: ?Sized>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The computer's clock.
pub(crate) fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// Another number each time.
pub(crate) fn seed() -> u64 {
    now().as_nanos() as u64
}

/// The parts that the engine's own threads reach too. It holds no player and no engine, so nothing holds itself.
pub(crate) struct Parts {
    pub places: Places,
    tells: Tells,
    pub signed: Mutex<Option<Arc<Server>>>,
    pub pages: Arc<Snapshots>,
    pub queue: Mutex<Queue>,
    pub saved: SavedQueue,
    pub auto: Mutex<Setting>,
    picking: AtomicBool,
    pub desk: Arc<Desk>,
    pub chosen: Chosen,
    /// Whether plays, hearts and changes to playlists go out to Navidrome and Atlas (`commands::WRITES`).
    pub reports: AtomicBool,
    /// A music video is on show (`Home::video_on`).
    pub watches: AtomicBool,
    playing: OnceLock<Weak<Playing>>,
}

pub(crate) type Playing = playing::Playing<Here>;

/// Where the engine finds the queue, the songs and Navidrome.
#[derive(Clone)]
pub(crate) struct Here(pub Arc<Parts>);

impl mixing::Has for Here {
    fn queue<R>(&self, what: impl FnOnce(&mut Queue) -> R) -> R {
        what(&mut lock(&self.0.queue))
    }

    fn desk(&self) -> Arc<Desk> {
        self.0.desk.clone()
    }

    fn server(&self) -> Option<Arc<Server>> {
        lock(&self.0.signed).clone()
    }
}

impl playing::House for Here {
    /// The desk is told which song now plays after the current one, so that it is fetched ahead.
    fn lined_up(&self) {
        self.0.fetch_ahead();
        self.0.top_up();
    }

    fn tell(&self, news: Json) {
        self.0.tell("player", &news);
    }
}

impl Parts {
    pub fn tell(&self, name: &str, news: &Json) {
        (self.tells)(name, news);
    }

    pub fn server(&self) -> Result<Arc<Server>, String> {
        lock(&self.signed).clone().ok_or_else(|| "Nobody is signed in.".to_string())
    }

    fn fetch_ahead(&self) {
        let Some(server) = self.server().ok().filter(|server| server.line().up) else { return };
        let after = lock(&self.queue).after().and_then(|song| song["id"].as_str()).map(str::to_string);
        self.desk.then(&server, after.as_deref());
    }

    /// The song that plays by itself when this one ends, for the engine to have it follow with no gap.
    fn follows(&self, now: &str) -> Option<Follower> {
        let (id, joined) = {
            let queue = lock(&self.queue);
            let (song, joined) = queue.follows_on(now)?;
            (song["id"].as_str()?.to_string(), joined)
        };
        let server = self.server().ok()?;
        if !server.line().up && !self.desk.song_on_disk(&server, &id) {
            return None;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let reader = self.desk.reader(&server, &id, stop.clone());
        Some(Follower { name: id, reader: Box::new(reader), stop, joined })
    }

    /// Has autoplay line up more songs when it is on and the queue is about to run out: one lot at a time, on a thread of
    /// its own. A failure is told as "autoplay-failed" and leaves the queue as it is.
    pub fn top_up(self: &Arc<Self>) {
        let setting = *lock(&self.auto);
        let Some(server) = self.server().ok().filter(|server| setting.on && server.line().up) else { return };
        let Some(asked) = autoplay::asked(&lock(&self.queue)) else { return };
        if self.picking.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = self.clone();
        std::thread::spawn(move || {
            let picked = autoplay::more(&server, &asked, setting.strength, seed());
            let longer = picked.as_ref().is_ok_and(|songs| this.lines_up(&asked, songs));
            this.picking.store(false, Ordering::SeqCst);
            match (picked, longer) {
                (Err(why), _) => this.tell("autoplay-failed", &why.into()),
                (Ok(_), true) => this.fetch_ahead(),
                // The queue was changed while the songs were picked. If it still wants more, they are picked anew.
                (Ok(songs), false) if !songs.is_empty() => this.top_up(),
                (Ok(_), false) => {}
            }
        });
    }

    fn lines_up(&self, asked: &Asked, songs: &[Json]) -> bool {
        let playing = self.playing.get().and_then(Weak::upgrade);
        playing.is_some_and(|playing| playing.lines_up(|queue| autoplay::line_up(queue, asked, songs).is_some()))
    }
}

/// The keychain a version brings, whichever it is.
pub(crate) struct Chain(Box<dyn Locker + Send + Sync>);

impl Locker for Chain {
    fn peek(&self, account: &str) -> Result<Option<String>, String> {
        self.0.peek(account)
    }
    fn read(&self, account: &str) -> Result<Option<String>, String> {
        self.0.read(account)
    }
    fn write(&self, account: &str, secret: &str) -> Result<(), String> {
        self.0.write(account, secret)
    }
    fn remove(&self, account: &str) -> Result<(), String> {
        self.0.remove(account)
    }
}

/// See the top of `lib.rs`.
pub struct Home {
    pub(crate) parts: Arc<Parts>,
    pub(crate) playing: Arc<Playing>,
    /// This device among the others, once it was asked for (`Home::connect`).
    pub(crate) connect: OnceLock<crate::connect::Connected>,
    pub(crate) keys: Keys<Chain>,
    tries: Tries,
    pub(crate) listens: Arc<Listens>,
    pub(crate) waveforms: Waveforms,
    pub(crate) looks: Arc<looks::Looks>,
    pub(crate) stories: stories::Stories,
    pub(crate) credits: credits::Credits,
    pub(crate) shelf: Arc<rules::Shelf>,
    pub(crate) sleeves: wishes::Sleeves,
    pub(crate) inbox: inbox::Inbox,
    pub(crate) fixes: fixes::Fixes,
    pub(crate) moving: moving::Moving,
    pub(crate) videos: Arc<videos::Videos>,
    pub(crate) history: history::History,
    pub(crate) picks: picks::Picks,
    pub(crate) downloads: Arc<downloads::Downloads>,
    pub(crate) backup: Arc<audio_probe::backup::Backup>,
    pub(crate) room: Mutex<room::Room>,
    pub(crate) awake: Awake,
    pub(crate) deck: Arc<Deck>,
    /// Which headphones the sound of which output is corrected for.
    pub(crate) headphones: Mutex<audio_probe::correct::Chosen>,
    /// The volume in percent as it was last set, and as it stands in its file.
    pub(crate) loud: AtomicU32,
    loud_kept: Mutex<u32>,
    /// For an app that keeps itself up to date (`update`).
    pub(crate) upkeep: OnceLock<crate::update::Upkeep>,
}

/// What the volume is kept in for the next start. One that was never set is at full, as is one that can't be read.
const LOUD: &str = "volume.json";

fn loud(kept: Option<&str>) -> u32 {
    let percent = kept.and_then(|text| serde_json::from_str::<Json>(text).ok()).and_then(|told| told["percent"].as_u64());
    percent.and_then(|percent| u32::try_from(percent).ok()).filter(|percent| *percent <= 100).unwrap_or(100)
}

/// The sound device chosen in the app, by its name, or none for the system's own choice.
pub type Chosen = Arc<Mutex<Option<String>>>;

impl Home {
    /// Plays to the system's sound devices.
    pub fn new(places: Places, keychain: Box<dyn Locker + Send + Sync>, tells: Tells) -> Arc<Home> {
        Home::with_devices(places, keychain, tells, |chosen| Box::new(move || device(lock(&chosen).as_deref())))
    }

    /// The same with no sound: every song goes to `Silent`.
    pub fn silent(places: Places, keychain: Box<dyn Locker + Send + Sync>, tells: Tells) -> Arc<Home> {
        Home::with_devices(places, keychain, tells, |_| Box::new(|| Ok((Box::new(crate::Silent::default()) as Box<dyn audio_probe::play::Output>, None))))
    }

    /// The same with other devices: the tests bring a pretend one.
    pub fn with_devices(places: Places, keychain: Box<dyn Locker + Send + Sync>, tells: Tells, devices: impl FnOnce(Chosen) -> Devices) -> Arc<Home> {
        let kept = |name: &str| std::fs::read_to_string(places.settings.join(name)).ok();
        let chosen: Chosen = Arc::new(Mutex::new(kept("sound-out.json").and_then(|text| sound::kept(&text))));
        // Autoplay is on until it was switched off. Shuffle goes by the same fit.
        let auto = kept("autoplay.json").map(|text| Setting::read(&text)).unwrap_or_default();
        let mut queue = Queue::new();
        queue.set_fit(auto.strength);
        queue.set_mixed(kept("mix.json").is_some_and(|text| mixing::read(&text)));
        let loud = loud(kept(LOUD).as_deref());
        let room = kept("room.json").map(|text| room::Room::with(room::Setting::read(&text))).unwrap_or_default();

        let desk = Desk::new(COVERS_AT_ONCE);
        desk.keep_on_disk(&places.cache.join("songs"), media::SONGS_ON_DISK);
        desk.keep_covers(&places.cache.join("covers"));
        let pages = Snapshots::default();
        pages.open(&places.cache.join("pages-v1"), 64);
        let deck = Arc::new(Deck::new(devices(chosen.clone())));
        let headphones = kept("headphones.json").map(|text| audio_probe::correct::Chosen::read(&text)).unwrap_or_default();
        deck.correct(headphones.clone());
        let backup = Arc::<audio_probe::backup::Backup>::default();
        backup.open(&places.settings);
        let parts = Arc::new(Parts {
            tells,
            signed: Mutex::default(),
            pages: Arc::new(pages),
            queue: Mutex::new(queue),
            saved: SavedQueue::default(),
            auto: Mutex::new(auto),
            picking: AtomicBool::new(false),
            desk: Arc::new(desk),
            chosen,
            // Off until it is asked for. A version that is being tried must not count a song a second time.
            reports: AtomicBool::new(false),
            watches: AtomicBool::new(false),
            playing: OnceLock::new(),
            places,
        });
        deck.mix_with(Box::new(mixing::Mixer(Here(parts.clone()))));
        let follows = parts.clone();
        deck.follow_with(Box::new(move |now| follows.follows(now)));

        // What was heard goes to Navidrome from a thread of its own, or nowhere while nothing is to be reported.
        // One that can't be told now is kept: a phone plays its downloads without a connection.
        let listens = Arc::new(Listens::new());
        listens.keep_in(&parts.places.settings.join("listens-kept.json"));
        let (signed, record) = (parts.clone(), Arc::downgrade(&deck));
        let heard = listens::follow(
            listens.clone(),
            move || signed.server().ok().filter(|_| signed.reports.load(Ordering::SeqCst)),
            || u64::try_from(now().as_millis()).unwrap_or(0),
            move |line| {
                if let Some(deck) = record.upgrade() {
                    deck.say(line);
                }
            },
        );
        let engines = heard.clone();
        deck.tell_with(Box::new(move |played| drop(engines.send(played))));
        let playing = playing::Playing::new(Here(parts.clone()), deck.clone(), heard);
        let _ = parts.playing.set(Arc::downgrade(&playing));
        // `OtherPlayer.swift` does the same.
        playing.other_goes_by_the_cube();
        // As loud as the last time, before the first song.
        playing.volume(loud);
        playing.start();

        let cache = parts.places.cache.clone();
        let picks = picks::Picks::default();
        picks.open(parts.places.settings.join("picks"));
        let home = Arc::new(Home {
            connect: OnceLock::new(),
            keys: Keys::new(Chain(keychain), true),
            tries: Tries::default(),
            listens,
            waveforms: Waveforms::default(),
            looks: Arc::default(),
            stories: stories::Stories::default(),
            credits: credits::Credits::default(),
            shelf: Arc::default(),
            sleeves: wishes::Sleeves::default(),
            inbox: inbox::Inbox::default(),
            fixes: fixes::Fixes::default(),
            moving: moving::Moving::default(),
            videos: Arc::default(),
            history: history::History::default(),
            picks,
            downloads: Arc::default(),
            backup,
            room: Mutex::new(room),
            awake: Awake::default(),
            parts,
            playing,
            deck,
            headphones: Mutex::new(headphones),
            loud: AtomicU32::new(loud),
            loud_kept: Mutex::new(loud),
            upkeep: OnceLock::new(),
        });
        home.waveforms.open(&cache.join("waveforms-v1"), 64);
        home.looks.open(cache.join("looks-v1"));
        home.stories.open(cache.join("stories-v1"));
        home.credits.open(cache.join("credits-v1"));
        home.sleeves.open(cache.join("sleeves-v1"));
        home.moving.open(cache.join("moving-v2"));
        home.videos.open(cache.join("videos-v1"));
        home.history.open(cache.join("history-v1"));
        home.keep_queue();
        home
    }

    /// The volume is written down when it was changed: not with each step of a turn of the dial.
    fn keep_loud(&self) {
        // Held until the file is there: an app that closes while it is being written waits for it.
        let mut kept = lock(&self.loud_kept);
        let loud = self.loud.load(Ordering::SeqCst);
        if *kept != loud {
            self.keep(LOUD, &json!({ "percent": loud }).to_string());
            *kept = loud;
        }
    }

    /// Has Navidrome told of the plays that ended without a connection, once there is one.
    fn tell_kept_listens(&self) {
        let Ok(server) = self.parts.server() else { return };
        if !self.parts.reports.load(Ordering::SeqCst) || !server.line().up || !self.listens.may_send(&server) {
            return;
        }
        let (listens, deck) = (self.listens.clone(), Arc::downgrade(&self.deck));
        std::thread::spawn(move || {
            let (told, why) = listens.send_kept(&server);
            if let Some(deck) = deck.upgrade() {
                deck.say(&format!("listen: Navidrome was told of {told} kept from before. {}", why.unwrap_or_default()));
            }
        });
    }

    /// Once a second, for as long as somebody has this: the volume and the queue are written down when they changed, and the sleep timer
    /// hears what time it is.
    fn keep_queue(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        std::thread::spawn(move || {
            let mut reported = false;
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let Some(home) = weak.upgrade() else { return };
                home.keep_loud();
                if home.parts.server().is_err() {
                    continue;
                }
                home.tell_kept_listens();
                home.playing.lines_up(|queue| queue.look_at_clock(now().as_secs()));
                match home.parts.saved.tick(&home.parts.queue) {
                    Err(why) if !reported => {
                        reported = true;
                        eprintln!("The queue could not be kept for next time: {why}");
                    }
                    kept => reported = kept.is_err(),
                }
            }
        });
    }

    /// Writes the queue and the volume down as they stand. For when the app closes, or an iPhone puts it aside.
    pub fn save(&self) -> Result<(), String> {
        self.keep_loud();
        self.parts.saved.save(&self.parts.queue).map_err(|why| format!("The queue could not be saved: {why}."))
    }

    /// Whether plays, hearts and changes to playlists go out (`commands::WRITES`).
    pub fn report(&self, on: bool) {
        self.parts.reports.store(on, Ordering::SeqCst);
    }

    // ---- Signing in

    fn sign_in_file(&self) -> PathBuf {
        self.parts.places.settings.join("sign-in.json")
    }

    /// Who is signed in: from the shell's three settings, or from what was kept.
    pub(crate) fn session(&self) -> Json {
        match account::start(&|name| std::env::var(name).ok(), &self.sign_in_file(), &self.keys, &self.parts.places.client) {
            Start::SignedIn(server, who) => self.signed_in(server, who),
            Start::Ask(ask) => {
                *lock(&self.parts.signed) = None;
                self.playing.quiet();
                asks(ask)
            }
        }
    }

    /// Navidrome is asked first, and only a sign-in it accepts is kept.
    pub(crate) fn sign_in(&self, address: &str, user: &str, password: &str) -> Result<Json, String> {
        let (server, who) = account::sign_in(address, user, password, &self.sign_in_file(), &self.keys, &self.parts.places.client, &self.tries)?;
        Ok(self.signed_in(server, who))
    }

    fn signed_in(&self, server: Server, who: Who) -> Json {
        let whose = format!("{} {}", server.address(), server.user());
        self.parts.saved.sign_in(&self.parts.places.settings, whose, &self.parts.queue);
        let offline = !server.line().up;
        *lock(&self.parts.signed) = Some(Arc::new(server));
        self.playing.brought_back();
        json!({"signed_in": true, "offline": offline, "address": who.address, "user": who.user, "server": who.server, "note": who.note, "why": null, "can_retry": false})
    }

    // ---- What is looked at and listened to

    /// A picture, a song's bytes or a video, by the path a page asks for after `media://localhost`: "/cover/al-1/400".
    /// `range` is what a player asks for, as in an address's Range header.
    pub fn media(&self, path: &str, range: Option<&str>) -> Answer {
        if picks::is_pick(path) {
            let answer = self.picks.answer(path);
            // It answers a page, which may not have a font by an address. An app that is no page asks for one here too.
            if answer.status != 404 {
                return answer;
            }
            return match self.picks.bytes(path.strip_prefix("/pick/").unwrap_or_default()) {
                Ok(body) => Answer { status: 200, headers: vec![("Content-Type", "application/octet-stream".to_string()), ("Content-Length", body.len().to_string())], body },
                Err(_) => answer,
            };
        }
        let server = match self.parts.server() {
            Ok(server) => server,
            Err(why) => return Answer { status: 401, headers: vec![("Content-Type", "text/plain; charset=utf-8".to_string())], body: why.into_bytes() },
        };
        let desk = &self.parts.desk;
        if moving::is_moving(path) {
            self.moving.answer(path, range)
        } else if videos::is_video(path) {
            self.videos.answer(&server, desk, path, range)
        } else if looks::is_look(path) {
            self.looks.answer(&server, desk, path, range)
        } else if credits::is_face(path) {
            self.credits.answer(&server, desk, path)
        } else if wishes::is_sleeve(path) {
            self.sleeves.answer(&server, path)
        } else {
            desk.answer_ahead(&server, path, range)
        }
    }

    /// Writes a setting down for the next time. One that can't be still holds while the app runs.
    pub(crate) fn keep(&self, name: &str, text: &str) {
        if let Err(why) = write(&self.parts.places.settings, name, text) {
            eprintln!("{name} could not be kept for next time: {why}");
        }
    }
}

fn write(folder: &Path, name: &str, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    std::fs::write(folder.join(name), text)
}

/// What to put on the sign-in screen.
fn asks(ask: Ask) -> Json {
    json!({"signed_in": false, "offline": false, "address": ask.address, "user": ask.user, "server": "", "note": null, "why": ask.why, "can_retry": ask.can_retry})
}

/// The device the engine plays to, made anew for each song.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn device(chosen: Option<&str>) -> Result<(Box<dyn audio_probe::play::Output>, Option<String>), String> {
    audio_probe::output::open_chosen(chosen).map(|(device, note)| (Box::new(device) as Box<dyn audio_probe::play::Output>, note))
}

/// On an iPhone and an iPad iOS chooses the way out.
#[cfg(target_os = "ios")]
fn device(_chosen: Option<&str>) -> Result<(Box<dyn audio_probe::play::Output>, Option<String>), String> {
    Ok((Box::new(audio_probe::phone::open()), None))
}

/// The engine has no sound for the NAS.
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "ios")))]
fn device(_chosen: Option<&str>) -> Result<(Box<dyn audio_probe::play::Output>, Option<String>), String> {
    Err("this build has no sound output".to_string())
}

/// The system's sound devices.
pub(crate) fn listed() -> Result<Vec<audio_probe::play::Listed>, String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    return audio_probe::output::list();
    #[cfg(target_os = "ios")]
    return audio_probe::phone::list();
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "ios")))]
    Err("this build has no sound output".to_string())
}
