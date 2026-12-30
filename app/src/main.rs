//! The Atlas desktop client: the app's window, and what its pages ask of it.
//!
//! The pages in `ui/` are plain HTML, CSS and JavaScript. They never talk to Navidrome, Atlas or Doctor
//! themselves, and they are never given a sign-in to keep. They ask this side in two ways:
//!
//! - **Commands**, for signing in: `about`, `session`, `sign_in`, `sign_out`. And for the library: `artists`,
//!   `artist`, `albums`, `album`, `search`, `song`. For the queue: `queue` and the `queue_…` commands, each of
//!   which answers with the queue and with how the player stands from then on. For the player: `player_press` for its
//!   keys, `player_shuffle` and `love`, `player_other` for what the page's own player says of itself, `player_switch`
//!   for who plays, `player_lines` for the record. What changes by itself comes as the event `player`. `autoplay` and
//!   `autoplay_set` for
//!   whether songs are lined up when the queue is about to run out, `queue_mix` for whether songs go over into
//!   each other. And `look`, which says why a cover
//!   did not load. And `sound_out`, which lists the
//!   system's sound output devices and says which one the engine would play to.
//!   `lyrics` for a song's words, with the moment of each line where Navidrome knows it. `waveform` for how
//!   loud a song is from its start to its end, as far as it has arrived. The `update` commands are for
//!   updates from GitHub (update.rs). The `room` commands are for the picture that has the whole screen when ATLAS
//!   is left alone. The `video` commands are for music videos: which songs have one, and whose they are. The `mini`
//!   commands are for the mini player, the small window over all others. Its page plays nothing: the large window's
//!   page tells it how things stand, and does what is pressed there.
//! - **Addresses that start `media:`**, for a cover in a picture and a song in a player. This side answers
//!   them by asking Navidrome itself.
//!
//! What is decided here is little. Who is signed in and how that is kept is in the engine
//! (`audio_probe::account`), what a page is told about the library (`audio_probe::browse`), and what a
//! `media:` address is answered with (`audio_probe::media`). What plays after what is there too
//! (`audio_probe::queue`), what each key of the player does and what is shown of it (`audio_probe::player`), and when a song
//! counts as a listen (`audio_probe::listens`). All of it is tested there. This file passes things along, and holds the one
//! part that can't be tested off a Mac or a Windows machine: the system's keychain.

// On Windows, a release build opens no console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
mod pc;
mod row;
mod update;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use audio_probe::absent;
use audio_probe::airplay;
use audio_probe::account::{self, Ask, Start, Tries, Who};
use audio_probe::atlas;
use audio_probe::autoplay::{self, Asked, Setting};
use audio_probe::awake::{self, Awake};
use audio_probe::backup;
use audio_probe::browse::{self, Json};
use audio_probe::connect::{self, Connect};
use audio_probe::correct;
use audio_probe::daily;
use audio_probe::days;
use audio_probe::deck::{Deck, Follower};
use audio_probe::folders;
use audio_probe::history;
use audio_probe::imports;
use audio_probe::keys::{Keys, Locker};
use audio_probe::library;
use audio_probe::lines;
use audio_probe::listens::{self, Listens};
use audio_probe::looks;
use audio_probe::loud::Loud;
use audio_probe::loved;
use audio_probe::picks;
use audio_probe::pins;
use audio_probe::lyrics as words;
use audio_probe::media;
use audio_probe::months;
use audio_probe::mixing;
use audio_probe::moving;
use audio_probe::orbits;
use audio_probe::photos;
use audio_probe::play::{Listed, Output};
use audio_probe::player::Said;
use audio_probe::playing;
use audio_probe::playlists;
use audio_probe::queue::{Queue, SavedQueue, Then};
use audio_probe::radio;
use audio_probe::room;
use audio_probe::credits;
use audio_probe::mini;
use audio_probe::rules;
use audio_probe::inbox;
use audio_probe::fixes;
use audio_probe::wishes;
use audio_probe::stories;
use audio_probe::system;
use audio_probe::sound;
use audio_probe::subsonic::Server;
use audio_probe::vibe;
use audio_probe::videos;
use audio_probe::waveform::Waveforms;
use serde::Serialize;
use tauri::{Manager, http};

/// How many covers are asked of Navidrome at once. A page of albums wants dozens. Navidrome turns callers
/// away when too many are lined up, and on a slow line each one on its way takes a share from the song.
const COVERS_AT_ONCE: usize = 3;

/// The name Navidrome lists the app under in its Players list. Atlas's Lyrics page shows it too.
const CLIENT: &str = "Atlas";

/// Who is signed in to Navidrome, while the app runs.
#[derive(Default)]
struct Session {
    signed: Mutex<Option<Signed>>,
    /// What the page was told of the sign-in, for a page that is loaded again to show an update.
    told: Mutex<Option<SessionInfo>>,
    pages: Arc<audio_probe::offline::Snapshots>,
}

#[derive(Clone)]
struct Signed {
    server: Arc<Server>,
}

impl Session {
    fn now(&self) -> Option<Signed> {
        self.signed.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    fn set(&self, signed: Option<Signed>) {
        *self.signed.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = signed;
    }

    fn told(&self) -> Option<SessionInfo> {
        self.told.lock().ok()?.clone()
    }

    fn tell(&self, info: &SessionInfo) {
        if let Ok(mut told) = self.told.lock() {
            *told = Some(info.clone());
        }
    }

    fn server(&self) -> Result<Arc<Server>, String> {
        self.now().map(|signed| signed.server).ok_or_else(|| "Nobody is signed in.".to_string())
    }
}

/// The system's keychain. Every entry is filed under the app's identifier. What is asked of it, and when, is in
/// the engine (`audio_probe::keys`), and tested there.
struct Keychain {
    service: String,
}

impl Keychain {
    fn entry(&self, account: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(&self.service, account).map_err(|why| why.to_string())
    }
}

/// Does something with the keychain that must not bring up a question. It fails where the Mac would ask.
#[cfg(target_os = "macos")]
fn unasked<T>(what: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let _no_questions = security_framework::os::macos::keychain::SecKeychain::disable_user_interaction().map_err(|why| why.to_string())?;
    what()
}

/// Windows never asks.
#[cfg(not(target_os = "macos"))]
fn unasked<T>(what: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    what()
}

impl Locker for Keychain {
    fn peek(&self, account: &str) -> Result<Option<String>, String> {
        unasked(|| self.read(account))
    }

    fn read(&self, account: &str) -> Result<Option<String>, String> {
        match self.entry(account)?.get_password() {
            Ok(password) => Ok(Some(password)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(why) => Err(why.to_string()),
        }
    }

    fn write(&self, account: &str, secret: &str) -> Result<(), String> {
        self.entry(account)?.set_password(secret).map_err(|why| why.to_string())
    }

    /// The keyring crate reads an entry before it deletes it, and the Mac asks about reading. This does not read.
    #[cfg(target_os = "macos")]
    fn remove(&self, account: &str) -> Result<(), String> {
        const NOT_THERE: i32 = -25300; // errSecItemNotFound
        unasked(|| match security_framework::passwords::delete_generic_password(&self.service, account) {
            Err(why) if why.code() != NOT_THERE => Err(why.to_string()),
            _ => Ok(()),
        })
    }

    #[cfg(not(target_os = "macos"))]
    fn remove(&self, account: &str) -> Result<(), String> {
        match self.entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(why) => Err(why.to_string()),
        }
    }
}

/// The one way to the keychain: it remembers what it has read, to hand it to the version that comes after this one.
fn keys(service: &str) -> &'static Keys<Keychain> {
    static KEYS: OnceLock<Keys<Keychain>> = OnceLock::new();
    KEYS.get_or_init(|| Keys::new(Keychain { service: service.to_string() }, update::packaged()))
}

/// What an app that is being replaced starts the new one with (`update::close`). The new one files what it reads
/// from its input as its own, opens no window and ends. app/mac/Info.plist says that this app knows the word.
///
/// Every later app has to know it too, and end by itself. On Windows an ATLAS starts each new one with it before it takes it
/// (`update::starts`): one that opened its window instead would be stopped and refused, on every PC that has ATLAS by then.
const TAKE_KEYS: &str = "--take-keys";

fn take_keys(service: &str) -> Result<(), String> {
    let words = std::io::read_to_string(std::io::stdin()).map_err(|why| why.kind().to_string())?;
    audio_probe::keys::take(&Keychain { service: service.to_string() }, &words)
}

/// Where the address and the user name are kept, and the keychain the password is kept in.
/// The songs lined up to play. They are written down as they change and brought back the next time the
/// app runs (`keep_queue`, `bring_back`).
#[derive(Default)]
struct Lined {
    queue: Mutex<Queue>,
    saved: SavedQueue,
}

impl Lined {
    /// The id of the song that plays by itself when this one ends, when one does, and whether it is the next
    /// track of the same album.
    fn follows(&self, now: &str) -> Option<(String, bool)> {
        let queue = self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let (song, joined) = queue.follows_on(now)?;
        Some((song["id"].as_str()?.to_string(), joined))
    }

    /// The queue as a page is told it.
    fn told(&self) -> Json {
        let queue = self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        queue.told(Then::Stay)
    }

    /// Sets how much the fit counts when the songs are shuffled, 0 to 100.
    fn set_fit(&self, strength: u32) {
        self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).set_fit(strength);
    }

    /// How the queue stands, when autoplay should line up more songs.
    fn asked(&self) -> Option<Asked> {
        let queue = self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        autoplay::asked(&queue)
    }

    /// The id of the song that plays after the current one, when one does.
    fn after(&self) -> Option<String> {
        let queue = self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        queue.after().and_then(|song| song["id"].as_str()).map(str::to_string)
    }
}

/// What plays, and what each key does (`audio_probe::playing`).
type Playing = Arc<playing::Playing<Here>>;

/// Changes the queue for a page.
fn lined_up(app: &tauri::AppHandle, what: impl FnOnce(&mut Queue) -> Result<Then, String>) -> Result<Json, String> {
    app.state::<Playing>().change(what)
}

/// Restore only on a change of account. A page reload keeps the queue in memory.
fn bring_back(app: &tauri::AppHandle, server: &Server) {
    let lined = app.state::<Lined>();
    let who = format!("{} {}", server.address(), server.user());
    // The sign-in settings already came from this folder (places).
    if let Ok(folder) = app.path().app_config_dir() {
        lined.saved.sign_in(&folder, who, &lined.queue);
    }
}

/// The computer's clock, in whole seconds.
fn seconds_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |now| now.as_secs())
}

/// Check once a second on a thread of its own. Retry a failed write without filling the log. The same look
/// tells the sleep timer the time.
fn keep_queue(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let lined = app.state::<Lined>();
        let (mut reported, mut loud_reported) = (false, false);
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            match keep_loud(&app) {
                Err(why) if !loud_reported => {
                    eprintln!("How loud it is could not be kept for next time: {why}");
                    loud_reported = true;
                }
                Err(_) => {}
                Ok(()) => loud_reported = false,
            }
            if app.state::<Session>().now().is_none() {
                continue;
            }
            app.state::<Playing>().lines_up(|queue| queue.look_at_clock(seconds_now()));
            if let Err(why) = lined.saved.tick(&lined.queue) {
                if !reported {
                    eprintln!("The queue could not be kept for next time: {why}");
                }
                reported = true;
            } else {
                reported = false;
            }
        }
    });
}

/// Keeps how loud it is for the next start. The rules are in the engine (`audio_probe::loud`).
fn keep_loud(app: &tauri::AppHandle) -> Result<(), String> {
    match (app.try_state::<Loud>(), app.try_state::<Playing>()) {
        (Some(loud), Some(playing)) => loud.keep(playing.loud()),
        _ => Ok(()),
    }
}

/// Autoplay: the listener's setting, and whether songs are being picked right now. The setting is kept in
/// a file in the app's settings folder. The rules are in the engine (`audio_probe::autoplay`).
#[derive(Default)]
struct Auto {
    setting: Mutex<Setting>,
    busy: AtomicBool,
}

impl Auto {
    fn now(&self) -> Setting {
        *self.setting.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn set(&self, setting: Setting) {
        *self.setting.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = setting;
    }
}

/// Where the autoplay setting is kept.
fn autoplay_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_config_dir().map_err(|why| format!("The app's settings folder could not be found: {why}."))?;
    Ok(folder.join("autoplay.json"))
}

/// Has autoplay line up more songs when it is on and the queue is about to run out. Navidrome is asked on
/// a thread of its own, one lot at a time, and the page hears of the longer queue. A
/// failure is told as `autoplay-failed` and leaves the queue as it is.
fn top_up(app: &tauri::AppHandle) {
    use tauri::Emitter;
    let auto = app.state::<Auto>();
    let setting = auto.now();
    if !setting.on {
        return;
    }
    let Ok(server) = app.state::<Session>().server() else { return };
    if !server.line().up { return; }
    let Some(asked) = app.state::<Lined>().asked() else { return };
    if auto.busy.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |now| now.as_nanos() as u64);
        let picked = autoplay::more(&server, &asked, setting.strength, seed);
        let longer = picked.as_ref().is_ok_and(|songs| app.state::<Playing>().lines_up(|queue| autoplay::line_up(queue, &asked, songs).is_some()));
        app.state::<Auto>().busy.store(false, Ordering::SeqCst);
        match (picked, longer) {
            (Err(why), _) => {
                let _ = app.emit("autoplay-failed", why);
            }
            (Ok(_), true) => app.state::<Arc<media::Desk>>().then(&server, app.state::<Lined>().after().as_deref()),
            // The queue was changed while the songs were picked. If it still wants more, they are picked
            // anew for the queue as it is now. A library with nothing left to offer is left alone.
            (Ok(songs), false) if !songs.is_empty() => top_up(&app),
            (Ok(_), false) => {}
        }
    });
}

/// Whether autoplay is on, and how much the fit counts: `{on, strength}`.
#[tauri::command]
fn autoplay(auto: tauri::State<'_, Auto>) -> Json {
    auto.now().told()
}

/// Switches autoplay on or off and sets how much the fit counts, from 0 (any song) to 100 (a close fit).
/// The fit is shuffle's too, from the next time the songs are shuffled. Kept for the next time the app
/// runs. Songs already lined up stay, and so does an order already made. Answers as `autoplay` does.
#[tauri::command]
fn autoplay_set(app: tauri::AppHandle, auto: tauri::State<'_, Auto>, on: bool, strength: u32) -> Json {
    let setting = Setting::new(on, strength);
    auto.set(setting);
    app.state::<Lined>().set_fit(setting.strength);
    // A setting that can't be written down still holds while the app runs. The reason goes to the Terminal.
    let kept = autoplay_file(&app).and_then(|file| {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
        }
        std::fs::write(&file, setting.keep()).map_err(|why| why.to_string())
    });
    if let Err(why) = kept {
        eprintln!("The autoplay setting could not be kept for next time: {why}");
    }
    top_up(&app);
    setting.told()
}

/// Where the choice of mixing songs into each other is kept.
fn mix_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_config_dir().map_err(|why| format!("The app's settings folder could not be found: {why}."))?;
    Ok(folder.join("mix.json"))
}

/// Has songs mixed into each other, or no longer, from the song that plays now on, and keeps it for the next time the
/// app runs. A shuffle and what autoplay lines up look for songs that mix from then on. Answers with the queue, whose
/// `mix` says what comes of it. The rules are in the engine (`audio_probe::mixing`).
#[tauri::command]
fn queue_mix(app: tauri::AppHandle, on: bool) -> Result<Json, String> {
    let kept = mix_file(&app).and_then(|file| {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
        }
        std::fs::write(&file, mixing::keep(on)).map_err(|why| why.to_string())
    });
    if let Err(why) = kept {
        eprintln!("Whether songs are mixed could not be kept for next time: {why}");
    }
    lined_up(&app, |queue| {
        queue.set_mixed(on);
        Ok(Then::Stay)
    })
}

/// Where the engine finds the queue, the songs and Navidrome, and what the player tells of itself.
#[derive(Clone)]
struct Here(tauri::AppHandle);

impl mixing::Has for Here {
    fn queue<R>(&self, what: impl FnOnce(&mut Queue) -> R) -> R {
        what(&mut self.0.state::<Lined>().queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }

    fn desk(&self) -> Arc<media::Desk> {
        self.0.state::<Arc<media::Desk>>().inner().clone()
    }

    fn server(&self) -> Option<Arc<Server>> {
        self.0.state::<Session>().server().ok()
    }
}

impl playing::House for Here {
    /// The desk is told which song now plays after the current one, so that it is fetched ahead and a line that drops does
    /// not stop the sound at a song's end.
    fn lined_up(&self) {
        let app = &self.0;
        if let Ok(server) = app.state::<Session>().server() && server.line().up {
            app.state::<Arc<media::Desk>>().then(&server, app.state::<Lined>().after().as_deref());
        }
        top_up(app);
    }

    fn tell(&self, news: Json) {
        use tauri::Emitter;
        let _ = self.0.emit("player", news);
    }
}

impl connect::House for Here {
    fn connected(&self, news: Json) {
        use tauri::Emitter;
        let _ = self.0.emit("connect", news);
    }

    fn video_takes(&self, press: system::Press) -> bool {
        use tauri::Emitter;
        let words = press.for_video().filter(|_| self.0.state::<Watching>().0.load(Ordering::SeqCst));
        words.is_some_and(|words| self.0.emit("system-press", words).is_ok())
    }
}

/// ATLAS Connect: this device and the others (`audio_probe::connect`).
type Connected = Arc<Connect<Here>>;

/// Starts it beside the player. Without it ATLAS plays as ever, and the page's Devices key stays away.
fn start_connect(app: &tauri::AppHandle, playing: &Playing) -> Result<(), String> {
    let folder = app.path().app_config_dir().map_err(|why| why.to_string())?;
    let mut computer = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default();
    // Two on one computer are two devices.
    if app.config().identifier.ends_with(".canary") {
        computer = format!("{computer} Canary");
    }
    let connect = Connect::new(playing.clone(), &folder.join("connect.json"), if cfg!(target_os = "windows") { "windows" } else { "mac" }, &computer)?;
    connect.start();
    app.manage(connect);
    Ok(())
}

/// Asks Connect for something that waits for another device.
async fn afar<R: Send + 'static>(app: &tauri::AppHandle, what: impl FnOnce(&Connected) -> Result<R, String> + Send + 'static) -> Result<R, String> {
    let connect = app.try_state::<Connected>().ok_or("Connect could not start.")?.inner().clone();
    tauri::async_runtime::spawn_blocking(move || what(&connect)).await.unwrap_or_else(|_| Err("Asking the other device stopped part way.".to_string()))
}

/// The devices: `{me, name, on, devices}`, this one first (`Connect::list`). The event "connect" has the same.
#[tauri::command]
async fn connect(app: tauri::AppHandle) -> Result<Json, String> {
    afar(&app, |connect| Ok(connect.list())).await
}

/// The network is another one, or came back: what is asked of Atlas is asked anew, instead of waiting on a line that is dead.
#[tauri::command]
async fn connect_again(app: tauri::AppHandle) -> Result<(), String> {
    afar(&app, |connect| {
        connect.again();
        Ok(())
    })
    .await
}

/// One press for one device: `{to, do, ...}`. Answers once it was done there.
#[tauri::command]
async fn connect_send(app: tauri::AppHandle, what: Json) -> Result<(), String> {
    afar(&app, move |connect| connect.send(&what)).await
}

/// This device takes over from another.
#[tauri::command]
async fn connect_here(app: tauri::AppHandle, device: String) -> Result<(), String> {
    afar(&app, move |connect| connect.here(&device)).await
}

/// Another device takes over from this one.
#[tauri::command]
async fn connect_there(app: tauri::AppHandle, device: String) -> Result<(), String> {
    afar(&app, move |connect| connect.there(&device)).await
}

/// What this device is called. An empty name is the computer's own.
#[tauri::command]
async fn connect_name(app: tauri::AppHandle, name: String) -> Result<Json, String> {
    afar(&app, move |connect| connect.rename(&name)).await
}

/// Across the room: the rule for the picture that comes when ATLAS is left alone (`audio_probe::room`), what keeps
/// the screen on (`audio_probe::awake`), and whether it was the picture that gave the window the whole screen.
#[derive(Default)]
struct Across {
    room: Mutex<room::Room>,
    awake: Awake,
    whole: AtomicBool,
}

impl Across {
    fn room(&self) -> std::sync::MutexGuard<'_, room::Room> {
        self.room.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn room_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_config_dir().map_err(|why| format!("The app's settings folder could not be found: {why}."))?;
    Ok(folder.join("room.json"))
}

/// The setting of the picture for the whole screen: `{on, minutes, shows, choices}`.
#[tauri::command]
fn room(across: tauri::State<'_, Across>) -> Json {
    across.room().setting.told()
}

/// Sets whether it comes by itself, after how many minutes, and what it shows. Kept for the next time the app runs.
/// Answers as `room` does.
#[tauri::command]
fn room_set(app: tauri::AppHandle, across: tauri::State<'_, Across>, on: bool, minutes: u32, shows: String) -> Json {
    let setting = room::Setting::new(on, minutes, &shows);
    across.room().setting = setting;
    let kept = room_file(&app).and_then(|file| {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
        }
        std::fs::write(&file, setting.keep()).map_err(|why| why.to_string())
    });
    if let Err(why) = kept {
        eprintln!("The setting of the picture for the whole screen could not be kept for next time: {why}");
    }
    setting.told()
}

/// Asked by the page every few seconds, with how it stands. Answers whether the picture is to "come", to "go" or to
/// "stay" as it is, and keeps the screen on for as long as it should be.
#[tauri::command]
fn room_ask(window: tauri::WebviewWindow, across: tauri::State<'_, Across>, told: room::Page) -> &'static str {
    let front = row::front(&window) && !window.is_minimized().unwrap_or(false);
    let machine = room::Machine { still: awake::still(), front, plugged: awake::plugged() };
    let (does, keeps) = across.room().ask(std::time::Instant::now(), &told, &machine);
    across.awake.keep(keeps);
    does.word()
}

/// Gives the window the whole screen, or puts it back as it was. One that has the whole screen already keeps it.
///
/// On the Mac this is the way from before full screen had a desktop of its own: the window covers the menu bar and the
/// Dock where it is, at once, with nothing sliding by. The page is dark for that moment.
#[tauri::command]
fn room_whole(window: tauri::WebviewWindow, across: tauri::State<'_, Across>, on: bool) {
    if on == across.whole.load(Ordering::SeqCst) || (on && window.is_fullscreen().unwrap_or(false)) {
        return;
    }
    if let Err(why) = window.set_simple_fullscreen(on) {
        eprintln!("The window could not be given the whole screen, or put back: {why}");
        return;
    }
    across.whole.store(on, Ordering::SeqCst);
    #[cfg(target_os = "macos")]
    if !on {
        let back = window.clone();
        let _ = window.run_on_main_thread(move || row::again(&back));
    }
    // A window whose frame changes hands the keyboard to itself. The page is to have it.
    let page: &tauri::Webview = window.as_ref();
    let _ = page.set_focus();
}

fn places(app: &tauri::AppHandle) -> Result<(PathBuf, &'static Keys<Keychain>), String> {
    let folder = app.path().app_config_dir().map_err(|why| format!("The app's settings folder could not be found: {why}."))?;
    Ok((folder.join("sign-in.json"), keys(&app.config().identifier)))
}

/// What the app is, for the pages to show.
#[derive(Serialize)]
struct About {
    name: &'static str,
    version: &'static str,
    /// "macos" or "windows".
    system: &'static str,
}

#[tauri::command]
fn about() -> About {
    About { name: "Atlas", version: env!("CARGO_PKG_VERSION"), system: std::env::consts::OS }
}

/// Who is signed in, or what to put on the sign-in screen. Never a password.
#[derive(Serialize, Default, Clone)]
struct SessionInfo {
    signed_in: bool,
    offline: bool,
    address: String,
    user: String,
    /// What the server says it is: "navidrome 0.65.0".
    server: String,
    /// Something to tell the person beside the sign-in itself.
    note: Option<String>,
    /// Why nobody is signed in, when there is something to say.
    why: Option<String>,
    /// True when trying the kept sign-in again could work.
    can_retry: bool,
}

impl SessionInfo {
    fn signed_in(who: Who, offline: bool) -> SessionInfo {
        SessionInfo { signed_in: true, offline, address: who.address, user: who.user, server: who.server, note: who.note, ..SessionInfo::default() }
    }

    fn ask(ask: Ask) -> SessionInfo {
        SessionInfo { address: ask.address, user: ask.user, why: ask.why, can_retry: ask.can_retry, ..SessionInfo::default() }
    }
}

/// Works out who is signed in: from the shell's three settings, or from what was kept. Asked when the app
/// starts, and again by "Try again".
#[tauri::command]
async fn session(app: tauri::AppHandle, session: tauri::State<'_, Session>) -> Result<SessionInfo, String> {
    // New pages came in while the app runs. Who is signed in has not changed, so Navidrome is not asked.
    if session.pages.in_a_hurry()
        && let Ok(server) = session.server()
        && let Some(info) = session.told()
    {
        return Ok(SessionInfo { offline: !server.line().up, ..info });
    }
    let (file, keychain) = places(&app)?;
    // This waits on the keychain and on Navidrome, so it runs where waiting holds nothing else up.
    let started = tauri::async_runtime::spawn_blocking(move || account::start(&|name| std::env::var(name).ok(), &file, keychain, CLIENT)).await;
    match started {
        Ok(Start::SignedIn(server, who)) => {
            bring_back(&app, &server);
            let info = SessionInfo::signed_in(who, !server.line().up);
            session.set(Some(Signed { server: Arc::new(server) }));
            session.tell(&info);
            app.state::<Playing>().brought_back();
            Ok(info)
        }
        Ok(Start::Ask(ask)) => {
            session.set(None);
            app.state::<Playing>().quiet();
            Ok(SessionInfo::ask(ask))
        }
        Err(_) => Err("Checking the sign-in stopped part way.".to_string()),
    }
}

/// Signs in with what was typed. Navidrome is asked first, and only a sign-in it accepts is kept: the address
/// and user name in the settings folder, the password in the keychain. An error is a sentence for the screen.
#[tauri::command]
async fn sign_in(
    app: tauri::AppHandle,
    session: tauri::State<'_, Session>,
    tries: tauri::State<'_, Arc<Tries>>,
    address: String,
    user: String,
    password: String,
) -> Result<SessionInfo, String> {
    let (file, keychain) = places(&app)?;
    // The count of refusals, so the screen can say when Navidrome may be turning every try away.
    let tries = tries.inner().clone();
    let signed = tauri::async_runtime::spawn_blocking(move || account::sign_in(&address, &user, &password, &file, keychain, CLIENT, &tries)).await;
    match signed {
        Ok(Ok((server, who))) => {
            bring_back(&app, &server);
            let info = SessionInfo::signed_in(who, !server.line().up);
            session.set(Some(Signed { server: Arc::new(server) }));
            session.tell(&info);
            app.state::<Playing>().brought_back();
            Ok(info)
        }
        Ok(Err(why)) => Err(why),
        Err(_) => Err("Signing in stopped part way.".to_string()),
    }
}

/// Asks Navidrome something for a page, as whoever is signed in, where waiting holds nothing else up. An
/// error is a sentence for the page to show.
async fn ask(session: &Session, what: impl FnOnce(&Server) -> Result<Json, String> + Send + 'static) -> Result<Json, String> {
    let server = session.server()?;
    match tauri::async_runtime::spawn_blocking(move || what(&server)).await {
        Ok(answer) => answer,
        Err(_) => Err("Asking Navidrome stopped part way.".to_string()),
    }
}

// What a page puts on show comes as `{mark, page}`. A page that has something on show sends that mark back
// as `have` when it asks again, and is told `{same: true}` when Navidrome's answer has not changed.

// Only read-only library calls go through the disk cache. Include pagination and sort
// in the key, but never the change marker supplied by a particular window.
async fn page(session: &Session, key: String, have: Option<String>, load: impl FnOnce(&Server) -> Result<Json, String> + Send + 'static) -> Result<Json, String> {
    let pages = session.pages.clone();
    ask(session, move |server| browse::unless_had(pages.page(server, &key, || load(server)), have.as_deref())).await
}

// A page that is opened for the first time since the start asks with `saved` first (`offline::Snapshots::at_hand`).

/// Every artist, filed by letter.
#[tauri::command]
async fn artists(session: tauri::State<'_, Session>, have: Option<String>) -> Result<Json, String> {
    page(&session, "artists".into(), have, move |server| browse::artists(server)).await
}

/// One artist and the artist's albums.
#[tauri::command]
async fn artist(session: tauri::State<'_, Session>, id: String, have: Option<String>) -> Result<Json, String> {
    page(&session, format!("artist/{id}"), have, move |server| browse::artist(server, &id)).await
}

/// The Library page (`library::page`).
#[tauri::command]
async fn library(session: tauri::State<'_, Session>, have: Option<String>, saved: bool) -> Result<Json, String> {
    if saved {
        let pages = session.pages.clone();
        return ask(&session, move |server| Ok(pages.at_hand(server, "library", Some))).await;
    }
    page(&session, "library".into(), have, library::page).await
}

/// The next albums of the library, leaving out the first `from`. `order` is "newest", "name" or "artist".
#[tauri::command]
async fn albums(session: tauri::State<'_, Session>, order: String, from: usize) -> Result<Json, String> {
    page(&session, format!("albums/{order}/{from}"), None, move |server| browse::albums(server, &order, from)).await
}

/// The next songs of the library, leaving out the first `from`. `order` is "title", "artist", "newest" or
/// "plays".
#[tauri::command]
async fn songs(session: tauri::State<'_, Session>, order: String, from: usize, have: Option<String>) -> Result<Json, String> {
    page(&session, format!("songs/{order}/{from}"), have, move |server| browse::songs(server, &order, from)).await
}

/// The whole map, or with `saved` what this computer has of it (`orbits::answer`).
#[tauri::command]
async fn orbit_library(session: tauri::State<'_, Session>, have: Option<String>, saved: bool) -> Result<Json, String> {
    let pages = session.pages.clone();
    ask(&session, move |server| orbits::answer(&pages, server, have.as_deref(), saved)).await
}

/// How loud a song is from its start to its end, for the player bar, as far as the song has arrived: see
/// `Waveforms::of`.
#[tauri::command]
async fn waveform(session: tauri::State<'_, Session>, desk: tauri::State<'_, Arc<media::Desk>>, waveforms: tauri::State<'_, Arc<Waveforms>>, id: String) -> Result<Json, String> {
    let (desk, waveforms) = (desk.inner().clone(), waveforms.inner().clone());
    ask(&session, move |server| Ok(waveforms.of(&desk, server, &id))).await
}

/// The key of each song, from Atlas, by the song's id and worded for the screen.
#[tauri::command]
async fn song_keys(session: tauri::State<'_, Session>) -> Result<Json, String> {
    ask(&session, |server| atlas::keys(server).map(|keys| keys.into_iter().map(|(id, key)| (id, Json::from(key))).collect())).await
}

/// The Explore page: the daily mix and rows of albums. `day` is today where the person is, like "2026-12-16".
/// With `again`, another mix is made for today.
#[tauri::command]
async fn explore(app: tauri::AppHandle, session: tauri::State<'_, Session>, day: String, again: bool, have: Option<String>, saved: bool) -> Result<Json, String> {
    if saved {
        let pages = session.pages.clone();
        return ask(&session, move |server| Ok(pages.at_hand(server, "explore", |page| (page["day"] == day.as_str()).then_some(page)))).await;
    }
    let folder = app.path().app_config_dir().map_err(|why| format!("The app's settings folder could not be found: {why}."))?;
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |now| now.as_nanos() as u64);
    page(&session, "explore".into(), have, move |server| daily::page(server, &folder.join("daily-mix.json"), &day, again, seed)).await
}

/// Where the pinned playlists are kept.
fn pins_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_config_dir().map_err(|why| format!("The app's settings folder could not be found: {why}."))?;
    Ok(folder.join("pins.json"))
}

/// The pinned playlists, for a page that is there without them too.
fn pinned(app: &tauri::AppHandle) -> Vec<String> {
    pins_file(app).and_then(|file| pins::read(&file)).unwrap_or_else(|why| {
        eprintln!("{why}");
        Vec::new()
    })
}

/// Every playlist, the folders they are in and which are pinned. Without `audiomuse`, the ones AudioMuse made are
/// left out.
#[tauri::command]
async fn playlists(app: tauri::AppHandle, session: tauri::State<'_, Session>, audiomuse: bool, have: Option<String>, saved: bool) -> Result<Json, String> {
    let pages = session.pages.clone();
    let pins = pinned(&app);
    if saved {
        return ask(&session, move |server| Ok(pages.at_hand(server, "playlists", |shelf| Some(playlists::shown(shelf, audiomuse, &pins))))).await;
    }
    ask(&session, move |server| {
        let shelf = pages.page(server, "playlists", || playlists::shelf(server));
        browse::unless_had(shelf.map(|shelf| playlists::shown(shelf, audiomuse, &pins)), have.as_deref())
    })
    .await
}

/// One playlist and its songs, and whether it is pinned.
#[tauri::command]
async fn playlist(app: tauri::AppHandle, session: tauri::State<'_, Session>, id: String, have: Option<String>, saved: Option<bool>) -> Result<Json, String> {
    let pages = session.pages.clone();
    let pinned = pinned(&app).contains(&id);
    ask(&session, move |server| {
        let page = format!("playlist/{id}");
        let told = |mut list: Json| {
            list["pinned"] = pinned.into();
            list
        };
        if saved == Some(true) {
            return Ok(pages.at_hand(server, &page, |list| Some(told(list))));
        }
        browse::unless_had(pages.page(server, &page, || playlists::one(server, &id)).map(told), have.as_deref())
    })
    .await
}

/// The playlists from Apple Music that are not in Navidrome yet.
#[tauri::command]
async fn imports(session: tauri::State<'_, Session>, have: Option<String>) -> Result<Json, String> {
    ask(&session, move |server| browse::unless_had(imports::waiting(server), have.as_deref())).await
}

/// One of them, with its songs.
#[tauri::command]
async fn imports_one(session: tauri::State<'_, Session>, id: String) -> Result<Json, String> {
    ask(&session, move |server| imports::one(server, &id)).await
}

/// Has these made in Navidrome.
#[tauri::command]
async fn imports_bring(session: tauri::State<'_, Session>, ids: Vec<String>) -> Result<Json, String> {
    ask(&session, move |server| imports::bring(server, &ids)).await
}

/// Deletes these from the list, and `imports_back` puts them back.
#[tauri::command]
async fn imports_delete(session: tauri::State<'_, Session>, ids: Vec<String>) -> Result<Json, String> {
    ask(&session, move |server| imports::delete(server, &ids)).await
}

#[tauri::command]
async fn imports_back(session: tauri::State<'_, Session>, ids: Vec<String>) -> Result<Json, String> {
    ask(&session, move |server| imports::put_back(server, &ids)).await
}

/// The songs played most since `since` (seconds since 1970), which is when the month `month` ("2026-12") began where
/// the person is.
#[tauri::command]
async fn month_played(session: tauri::State<'_, Session>, month: String, since: u64) -> Result<Json, String> {
    page(&session, format!("month/{month}"), None, move |server| months::played(server, since)).await
}

/// Makes the playlist of a month, with these songs in it.
#[tauri::command]
async fn month_make(session: tauri::State<'_, Session>, month: String, songs: Vec<String>) -> Result<Json, String> {
    ask(&session, move |server| months::make(server, &month, &songs)).await
}

/// Whether Atlas can make a playlist out of words. It gets itself ready when it is asked.
#[tauri::command]
async fn vibe_ready(session: tauri::State<'_, Session>) -> Result<Json, String> {
    ask(&session, vibe::ready).await
}

/// The songs that fit these words, without the parts in `off` and the songs in `seen`.
#[tauri::command]
async fn vibe(session: tauri::State<'_, Session>, words: String, off: Vec<String>, seen: Vec<String>) -> Result<Json, String> {
    ask(&session, move |server| vibe::songs(server, &words, &off, &seen)).await
}

/// A smart playlist and its rules for the editor, or with no id what a new one starts from. The library is read
/// meanwhile, for `rules_try`.
#[tauri::command]
async fn rules_open(session: tauri::State<'_, Session>, shelf: tauri::State<'_, Arc<rules::Shelf>>, id: Option<String>) -> Result<Json, String> {
    let (shelf, server) = (shelf.inner().clone(), session.server()?);
    shelf.forget();
    tauri::async_runtime::spawn_blocking(move || shelf.warm(&server));
    ask(&session, move |server| rules::open(server, id.as_deref())).await
}

/// What the rules in the editor find now.
#[tauri::command]
async fn rules_try(session: tauri::State<'_, Session>, shelf: tauri::State<'_, Arc<rules::Shelf>>, draft: Json) -> Result<Json, String> {
    let shelf = shelf.inner().clone();
    ask(&session, move |server| rules::tried(server, &shelf, &draft, i64::try_from(seconds_now()).unwrap_or(0))).await
}

/// What there is to pick from for a rule about `about`, with what was typed in it.
#[tauri::command]
async fn rules_offer(session: tauri::State<'_, Session>, shelf: tauri::State<'_, Arc<rules::Shelf>>, about: String, typed: String, but: Option<String>) -> Result<Json, String> {
    let shelf = shelf.inner().clone();
    ask(&session, move |server| rules::offers(server, &shelf, &about, &typed, but.as_deref())).await
}

/// Saves the rules of a smart playlist, or makes a new one, in `folder` when there is one.
#[tauri::command]
async fn rules_save(session: tauri::State<'_, Session>, id: Option<String>, name: String, draft: Json, was: Json, folder: Option<String>) -> Result<Json, String> {
    ask(&session, move |server| {
        let made = rules::save(server, id.as_deref(), &name, &draft, &was)?;
        if let Some(folder) = folder.filter(|_| id.is_none()) {
            // Without Atlas it stands at the top.
            let _ = folders::put(server, made["id"].as_str().unwrap_or_default(), Some(&folder));
        }
        Ok(made)
    })
    .await
}

/// Pins a playlist, or takes its pin out.
#[tauri::command]
fn playlist_pin(app: tauri::AppHandle, id: String, on: bool) -> Result<(), String> {
    pins::set(&pins_file(&app)?, &id, on)
}

/// Everything that is loved: songs, albums and artists.
#[tauri::command]
async fn favorites(session: tauri::State<'_, Session>, have: Option<String>, saved: bool) -> Result<Json, String> {
    if saved {
        let pages = session.pages.clone();
        return ask(&session, move |server| Ok(pages.at_hand(server, "favorites", Some))).await;
    }
    page(&session, "favorites".into(), have, loved::page).await
}

/// Gives an album or an artist Navidrome's star, or takes it off.
#[tauri::command]
async fn love_mark(session: tauri::State<'_, Session>, kind: String, id: String, on: bool) -> Result<Json, String> {
    ask(&session, move |server| loved::mark(server, &kind, &id, on)).await
}

/// Makes a playlist, with these songs in it.
#[tauri::command]
async fn playlist_make(session: tauri::State<'_, Session>, name: String, songs: Vec<String>) -> Result<Json, String> {
    ask(&session, move |server| playlists::make(server, &name, &songs)).await
}

#[tauri::command]
async fn playlist_rename(session: tauri::State<'_, Session>, id: String, name: String) -> Result<Json, String> {
    ask(&session, move |server| playlists::rename(server, &id, &name)).await
}

#[tauri::command]
async fn playlist_delete(app: tauri::AppHandle, session: tauri::State<'_, Session>, id: String) -> Result<Json, String> {
    ask(&session, move |server| {
        let done = playlists::delete(server, &id)?;
        // Its pin goes with it. One that stays shows nowhere.
        let _ = pins_file(&app).and_then(|file| pins::set(&file, &id, false));
        Ok(done)
    })
    .await
}

/// Adds songs at the end of a playlist, each only once.
#[tauri::command]
async fn playlist_add(session: tauri::State<'_, Session>, id: String, songs: Vec<String>) -> Result<Json, String> {
    ask(&session, move |server| playlists::add(server, &id, &songs)).await
}

/// Takes `song` out of a playlist, where it is at the place `at`.
#[tauri::command]
async fn playlist_remove(session: tauri::State<'_, Session>, id: String, at: usize, song: String) -> Result<Json, String> {
    ask(&session, move |server| playlists::remove(server, &id, at, &song)).await
}

/// Moves `song` in a playlist from the place `at` to the place `to`.
#[tauri::command]
async fn playlist_move(session: tauri::State<'_, Session>, id: String, at: usize, song: String, to: usize) -> Result<Json, String> {
    ask(&session, move |server| playlists::shift(server, &id, at, &song, to)).await
}

/// Gives a playlist a cover, or with none takes its own off.
#[tauri::command]
async fn playlist_cover(session: tauri::State<'_, Session>, id: String, picture: Option<Vec<u8>>) -> Result<Json, String> {
    ask(&session, move |server| playlists::cover(server, &id, picture.as_deref())).await
}

/// Makes a folder for playlists, in another one or at the top.
#[tauri::command]
async fn folder_make(session: tauri::State<'_, Session>, name: String, parent: Option<String>) -> Result<Json, String> {
    ask(&session, move |server| folders::make(server, &name, parent.as_deref())).await
}

#[tauri::command]
async fn folder_rename(session: tauri::State<'_, Session>, id: String, name: String) -> Result<Json, String> {
    ask(&session, move |server| folders::rename(server, &id, &name)).await
}

#[tauri::command]
async fn folder_move(session: tauri::State<'_, Session>, id: String, parent: Option<String>) -> Result<Json, String> {
    ask(&session, move |server| folders::shift(server, &id, parent.as_deref())).await
}

/// Deletes a folder. The playlists in it stay.
#[tauri::command]
async fn folder_delete(session: tauri::State<'_, Session>, id: String) -> Result<Json, String> {
    ask(&session, move |server| folders::delete(server, &id)).await
}

/// Puts a playlist into a folder, or at the top.
#[tauri::command]
async fn playlist_put(session: tauri::State<'_, Session>, id: String, folder: Option<String>) -> Result<Json, String> {
    ask(&session, move |server| folders::put(server, &id, folder.as_deref())).await
}

/// Albums asked for again by a page that has some on show. `have` is the marks of the pages it has, in
/// order. `{same: true}` when none of them has changed, or else the first page, to start again from.
#[tauri::command]
async fn albums_again(session: tauri::State<'_, Session>, order: String, have: Vec<String>) -> Result<Json, String> {
    let pages = session.pages.clone();
    ask(&session, move |server| browse::check_albums(&have, |from| {
        pages.page(server, &format!("albums/{order}/{from}"), || browse::albums(server, &order, from))
    })).await
}

/// One album and its songs.
#[tauri::command]
async fn album(session: tauri::State<'_, Session>, id: String, have: Option<String>) -> Result<Json, String> {
    page(&session, format!("album/{id}"), have, move |server| browse::album(server, &id)).await
}

/// What a search for `words` finds: artists, albums and songs, so many of each.
#[tauri::command]
async fn search(session: tauri::State<'_, Session>, words: String, have: Option<String>) -> Result<Json, String> {
    ask(&session, move |server| browse::unless_had(browse::search(server, &words), have.as_deref())).await
}

/// The songs with these words in their lyrics or in what those mean in English, by the line. `all` is the list to have whole
/// (`lines::found`).
#[tauri::command]
async fn search_lines(session: tauri::State<'_, Session>, words: String, all: Option<String>) -> Result<Json, String> {
    ask(&session, move |server| Ok(lines::found(server, &words, all.as_deref()))).await
}

/// How the line to Navidrome stands, for the notice at the top of the page: up or down, why, and for how
/// long. Navidrome is asked only when what the other calls have shown is old news.
#[tauri::command]
async fn line(session: tauri::State<'_, Session>) -> Result<Json, String> {
    ask(&session, |server| Ok(browse::line(server))).await
}

/// One song. No address in it: the page makes the `media:` addresses from the ids.
#[tauri::command]
async fn song(session: tauri::State<'_, Session>, id: String) -> Result<Json, String> {
    ask(&session, move |server| browse::song(server, &id)).await
}

/// A song's lyrics: `{timing, lang, lines: [{at, end, text, words, back, voice, sound, sounds}]}`, as `audio_probe::lyrics::read` tells them.
/// `timing` is "lines" when each line has its moment in the song, "plain" when not, "none" when Navidrome
/// has no words for the song.
#[tauri::command]
async fn lyrics(session: tauri::State<'_, Session>, id: String) -> Result<Json, String> {
    let pages = session.pages.clone();
    ask(&session, move |server| words::kept(&pages, server, &id).map(|read| words::shown(&read))).await
}

/// Report only complete local files. Never fetch audio to answer this question.
#[tauri::command]
async fn available(session: tauri::State<'_, Session>, desk: tauri::State<'_, Arc<media::Desk>>, ids: Vec<String>) -> Result<Vec<String>, String> {
    let server = session.server()?;
    Ok(ids.into_iter().filter(|id| desk.song_on_disk(&server, id)).collect())
}

/// The queue and the player as they stand.
#[tauri::command]
fn queue(playing: tauri::State<'_, Playing>) -> Json {
    playing.told()
}

/// These songs take the queue's place, and the one at `at` plays. `from` says where they come from:
/// `{kind, id, name, cover}`.
#[tauri::command]
fn queue_play(app: tauri::AppHandle, songs: Json, at: usize, from: Option<Json>) -> Result<Json, String> {
    lined_up(&app, |queue| {
        let then = queue.play(&songs, at)?;
        queue.come_from(&from.unwrap_or_default());
        Ok(then)
    })
}

/// Song Radio: the song with this id plays, or plays on, and songs like it take the place of what was lined up.
#[tauri::command]
async fn song_radio(app: tauri::AppHandle, session: tauri::State<'_, Session>, id: String, from: Option<Json>) -> Result<Json, String> {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |now| now.as_nanos() as u64);
    let songs = ask(&session, move |server| radio::songs(server, &id, seed)).await?;
    lined_up(&app, |queue| {
        let then = queue.radio(&songs)?;
        queue.come_from(&from.unwrap_or_default());
        Ok(then)
    })
}

/// Moves the song at `at` so that it stands at `to`, counted with it taken out.
#[tauri::command]
fn queue_move(app: tauri::AppHandle, at: usize, to: usize) -> Result<Json, String> {
    lined_up(&app, |queue| queue.shift(at, to))
}

/// Takes out every song after the current one. `queue_undo_clear` brings them back.
#[tauri::command]
fn queue_clear_rest(app: tauri::AppHandle) -> Result<Json, String> {
    lined_up(&app, Queue::clear_rest)
}

#[tauri::command]
fn queue_undo_clear(app: tauri::AppHandle) -> Result<Json, String> {
    lined_up(&app, Queue::undo_clear)
}

/// The sleep timer: the sound stops at the end of the song that plays `minutes` from now, or at the end of
/// this one with 0. None switches it off.
#[tauri::command]
fn queue_sleep(app: tauri::AppHandle, minutes: Option<u64>) -> Result<Json, String> {
    lined_up(&app, |queue| queue.sleep(minutes, seconds_now()))
}

/// Adds songs: right after the current one (`next`), or at the end.
#[tauri::command]
fn queue_add(app: tauri::AppHandle, songs: Json, next: bool) -> Result<Json, String> {
    lined_up(&app, |queue| queue.add(&songs, next))
}

/// Plays the song at `at` in the queue.
#[tauri::command]
fn queue_jump(app: tauri::AppHandle, at: usize) -> Result<Json, String> {
    lined_up(&app, |queue| queue.jump(at))
}

/// The song counts as played to its end: its video was.
#[tauri::command]
fn queue_ended(app: tauri::AppHandle) -> Result<Json, String> {
    lined_up(&app, |queue| Ok(queue.ended()))
}

/// Plays a song from somewhere in it (`Playing::hear`).
#[tauri::command]
fn queue_hear(playing: tauri::State<'_, Playing>, song: Json, seconds: f64) -> Result<Json, String> {
    playing.hear(&song, seconds)
}

/// A press on one of the player's keys, by its name (`Playing::key`).
#[tauri::command]
fn player_press(playing: tauri::State<'_, Playing>, what: String, to: Option<f64>) -> Result<Json, String> {
    playing.key(&what, to)
}

/// Asks the player for something that takes a moment.
async fn slowly(playing: tauri::State<'_, Playing>, what: impl FnOnce(&Playing) -> Result<Json, String> + Send + 'static) -> Result<Json, String> {
    let playing = playing.inner().clone();
    match tauri::async_runtime::spawn_blocking(move || what(&playing)).await {
        Ok(answer) => answer,
        Err(_) => Err("Asking the player stopped part way.".to_string()),
    }
}

/// Turns shuffle on or off, or without `on` to the other of the two. The current song plays on, and the others are put in a new order or back in
/// the order they were lined up in. The new order is a smart one, by the fit set with `autoplay_set`: at
/// 0 it is by chance alone. The first time, the songs' keys are asked of Atlas for it. Without Atlas the
/// order goes by tempo and genres.
#[tauri::command]
async fn player_shuffle(playing: tauri::State<'_, Playing>, on: Option<bool>) -> Result<Json, String> {
    slowly(playing, move |playing| match on {
        Some(on) => playing.press(system::Press::Shuffle(on)),
        None => playing.shuffle_on(),
    })
    .await
}

/// A press on the heart: the current song gets Navidrome's star, or loses it.
#[tauri::command]
async fn love(playing: tauri::State<'_, Playing>) -> Result<Json, String> {
    slowly(playing, |playing| playing.love()).await
}

/// Gives any song Navidrome's star, or takes it off.
#[tauri::command]
async fn love_song(playing: tauri::State<'_, Playing>, id: String, on: bool) -> Result<Json, String> {
    slowly(playing, move |playing| playing.love_song(&id, on)).await
}

/// What the page's own player says of itself (`player::Said`).
#[tauri::command]
fn player_other(playing: tauri::State<'_, Playing>, said: Said) -> Json {
    playing.other_says(&said)
}

/// Who plays the songs from now on: the engine, or the page's own player.
#[tauri::command]
fn player_switch(playing: tauri::State<'_, Playing>, engine: bool) -> Json {
    playing.switch(engine)
}

/// The lines for the record after the one numbered `since`: `{lines, upto}`.
#[tauri::command]
fn player_lines(playing: tauri::State<'_, Playing>, since: u64) -> Json {
    playing.lines(since)
}

/// Takes the song at `at` out of the queue.
#[tauri::command]
fn queue_remove(app: tauri::AppHandle, at: usize) -> Result<Json, String> {
    lined_up(&app, |queue| queue.remove(at))
}

/// Empties the queue.
#[tauri::command]
fn queue_clear(app: tauri::AppHandle) -> Result<Json, String> {
    lined_up(&app, |queue| Ok(queue.clear()))
}

/// Says what this side answers for a `media:` address, in a line: "200, image/jpeg, 34,112 bytes, a JPEG
/// picture", or the status and the reason it was refused. A page can't see why a picture did not load. With
/// this it can ask, and put the answer in its record.
#[tauri::command]
async fn look(session: tauri::State<'_, Session>, path: String) -> Result<String, String> {
    let server = session.server()?;
    let said = tauri::async_runtime::spawn_blocking(move || media::describe(&media::answer(&server, &path, None))).await;
    said.map_err(|_| "The look stopped part way.".to_string())
}

/// The bytes of a cover, for the page to work out its colours from (`media::Desk::cover_bytes`).
#[tauri::command]
async fn cover_bytes(session: tauri::State<'_, Session>, desk: tauri::State<'_, Arc<media::Desk>>, sleeves: tauri::State<'_, Arc<wishes::Sleeves>>, path: String) -> Result<tauri::ipc::Response, String> {
    let (server, desk, sleeves) = (session.server()?, desk.inner().clone(), sleeves.inner().clone());
    let bytes = tauri::async_runtime::spawn_blocking(move || if wishes::is_sleeve(&path) { sleeves.bytes(&server, &path) } else { desk.cover_bytes(&server, &path) }).await;
    bytes.map_err(|_| "Reading the cover stopped part way.".to_string())?.map(tauri::ipc::Response::new)
}

/// What an artist's page is dressed in: what Atlas found, and over it what is picked by hand (`picks::dress`).
#[tauri::command]
async fn artist_look(session: tauri::State<'_, Session>, looks: tauri::State<'_, Arc<looks::Looks>>, picked: tauri::State<'_, picks::Picks>, id: String, name: String, albums: Vec<String>) -> Result<Json, String> {
    let looks = looks.inner().clone();
    let pick = picked.of(&id).unwrap_or_else(|why| {
        eprintln!("{why}");
        Json::Null
    });
    let is_picked = pick.as_object().is_some_and(|parts| !parts.is_empty());
    ask(&session, move |server| match looks.of(server, &name, &albums) {
        Ok(look) => Ok(picks::dress(&look, &pick)),
        // The pick is here, whether Atlas can be asked or not.
        Err(why) if is_picked => {
            eprintln!("{why}");
            Ok(picks::dress(&Json::Null, &pick))
        }
        Err(why) => Err(why),
    })
    .await
}

/// What stands for each artist on the Artists tab (`photos::of_all`). The small photos are then brought in quietly, one
/// after the other, so that all of them are here the next time and offline.
#[tauri::command]
async fn artist_photos(session: tauri::State<'_, Session>, looks: tauri::State<'_, Arc<looks::Looks>>, picked: tauri::State<'_, picks::Picks>, desk: tauri::State<'_, Arc<media::Desk>>) -> Result<Json, String> {
    let (server, pages) = (session.server()?, session.pages.clone());
    let (looks, desk) = (looks.inner().clone(), desk.inner().clone());
    let picks = picked.all().unwrap_or_else(|why| {
        eprintln!("{why}");
        Default::default()
    });
    tauri::async_runtime::spawn_blocking(move || {
        let mut all = pages.page(&server, "artist-photos", || photos::of_all(&server, &looks))?;
        static BRINGING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let files = photos::files(&all);
        photos::picked(&mut all, &picks);
        std::thread::spawn(move || {
            // One round at a time, and none without the line.
            let Ok(_mine) = BRINGING.try_lock() else { return };
            for file in files {
                if let Err(why) = looks.bring(&server, &desk, &file) {
                    eprintln!("Photos of the artists: {why}");
                    if !server.line().up {
                        return;
                    }
                }
            }
        });
        Ok(all)
    })
    .await
    .map_err(|_| "Asking for the photos stopped part way.".to_string())?
}

/// Keeps what is picked for an artist. An empty pick puts everything back.
#[tauri::command]
fn artist_pick(picked: tauri::State<'_, picks::Picks>, id: String, pick: Json) -> Result<(), String> {
    picked.set(&id, &pick)
}

/// The fonts added by hand: `[{f, name}]`.
#[tauri::command]
fn pick_fonts(picked: tauri::State<'_, picks::Picks>) -> Result<Json, String> {
    picked.fonts()
}

#[tauri::command]
fn pick_font_drop(picked: tauri::State<'_, picks::Picks>, file: String) -> Result<(), String> {
    picked.drop_font(&file)
}

/// Keeps a file that was chosen on a page. Its bytes are the whole message. The headers say whether it is a font or
/// a picture (`part`), and what it was called (`name`, written as in an address: a header takes no other letters).
#[tauri::command]
fn pick_file(picked: tauri::State<'_, picks::Picks>, request: tauri::ipc::Request<'_>) -> Result<Json, String> {
    let said = |name: &str| request.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => std::borrow::Cow::Borrowed(bytes),
        // Tauri's second way to Rust, taken when the first fails, sends bytes as a list of numbers.
        tauri::ipc::InvokeBody::Json(list) => std::borrow::Cow::Owned(serde::Deserialize::deserialize(list).map_err(|_| "The file did not arrive.".to_string())?),
    };
    picked.keep(said("part") == "font", said("name"), &bytes)
}

/// The bytes of a file added by hand (`picks::Picks::bytes`).
#[tauri::command]
fn pick_bytes(picked: tauri::State<'_, picks::Picks>, file: String) -> Result<tauri::ipc::Response, String> {
    picked.bytes(&file).map(tauri::ipc::Response::new)
}

/// Fetches an artist's video, and answers once all of it is here to be played.
#[tauri::command]
async fn look_bring(session: tauri::State<'_, Session>, looks: tauri::State<'_, Arc<looks::Looks>>, desk: tauri::State<'_, Arc<media::Desk>>, file: String) -> Result<(), String> {
    let (server, looks, desk) = (session.server()?, looks.inner().clone(), desk.inner().clone());
    tauri::async_runtime::spawn_blocking(move || looks.bring(&server, &desk, &file)).await.map_err(|_| "Fetching the video stopped part way.".to_string())?
}

/// The songs that have a music video (`videos::Videos::songs`).
#[tauri::command]
async fn video_songs(session: tauri::State<'_, Session>, videos: tauri::State<'_, Arc<videos::Videos>>) -> Result<Json, String> {
    let videos = videos.inner().clone();
    ask(&session, move |server| videos.songs(server)).await
}

/// The video of a song, or null (`videos::Videos::of`).
#[tauri::command]
async fn video_of(session: tauri::State<'_, Session>, videos: tauri::State<'_, Arc<videos::Videos>>, id: String) -> Result<Json, String> {
    let videos = videos.inner().clone();
    ask(&session, move |server| videos.of(server, &id)).await
}

/// Where a song's video stands when the song is at `seconds`, or with `back` the other way round (`videos::Videos::beside`).
#[tauri::command]
async fn video_beside(session: tauri::State<'_, Session>, videos: tauri::State<'_, Arc<videos::Videos>>, id: String, seconds: f64, back: bool) -> Result<Json, String> {
    let videos = videos.inner().clone();
    ask(&session, move |server| videos.beside(server, &id, seconds, back)).await
}

/// The videos of an artist's songs (`videos::Videos::of_artist`).
#[tauri::command]
async fn artist_videos(session: tauri::State<'_, Session>, videos: tauri::State<'_, Arc<videos::Videos>>, id: String) -> Result<Json, String> {
    let videos = videos.inner().clone();
    ask(&session, move |server| videos.of_artist(server, &id)).await
}

/// Says that a file is not this song's video, or takes it back (`videos::Videos::wrong`).
#[tauri::command]
async fn video_wrong(session: tauri::State<'_, Session>, videos: tauri::State<'_, Arc<videos::Videos>>, id: String, name: String, wrong: bool) -> Result<Json, String> {
    let videos = videos.inner().clone();
    ask(&session, move |server| videos.wrong(server, &id, &name, wrong)).await
}

/// Whether a music video is on show. While one is, the system's media keys are the page's, which gives them to the
/// video. Once none is, nothing more of it is fetched.
#[derive(Default)]
struct Watching(AtomicBool);

#[tauri::command]
fn video_shown(watching: tauri::State<'_, Watching>, videos: tauri::State<'_, Arc<videos::Videos>>, on: bool) {
    watching.0.store(on, Ordering::SeqCst);
    // The web view plays its sound, which it can't as long as a paused song has the device to itself.
    #[cfg(target_os = "windows")]
    audio_probe::exclusive::wanted(on);
    if !on {
        videos.over();
    }
}

/// Why the video on show does not come, or null (`videos::Videos::trouble`).
#[tauri::command]
fn video_trouble(videos: tauri::State<'_, Arc<videos::Videos>>) -> Option<String> {
    videos.trouble()
}

/// The albums whose covers move (`moving::Moving::albums`).
#[tauri::command]
async fn moving_albums(session: tauri::State<'_, Session>, moving: tauri::State<'_, Arc<moving::Moving>>) -> Result<Json, String> {
    let moving = moving.inner().clone();
    ask(&session, move |server| moving.albums(server)).await
}

/// The file with an album's moving cover, small, or null (`moving::Moving::small`).
#[tauri::command]
async fn moving_small(session: tauri::State<'_, Session>, moving: tauri::State<'_, Arc<moving::Moving>>, desk: tauri::State<'_, Arc<media::Desk>>, id: String) -> Result<Option<String>, String> {
    let (server, moving, desk) = (session.server()?, moving.inner().clone(), desk.inner().clone());
    tauri::async_runtime::spawn_blocking(move || moving.small(&server, &desk, &id)).await.map_err(|_| "Fetching the moving cover stopped part way.".to_string())?
}

/// The file with the moving cover of an album, all of it here, or null (`moving::Moving::of`).
#[tauri::command]
async fn moving_cover(session: tauri::State<'_, Session>, moving: tauri::State<'_, Arc<moving::Moving>>, desk: tauri::State<'_, Arc<media::Desk>>, id: String) -> Result<Option<String>, String> {
    let (server, moving, desk) = (session.server()?, moving.inner().clone(), desk.inner().clone());
    tauri::async_runtime::spawn_blocking(move || moving.of(&server, &desk, &id)).await.map_err(|_| "Fetching the moving cover stopped part way.".to_string())?
}

/// Fetches a moving cover anew that a page could not play: its file, or null when that was done before (`moving::Moving::anew`).
#[tauri::command]
async fn moving_anew(session: tauri::State<'_, Session>, moving: tauri::State<'_, Arc<moving::Moving>>, desk: tauri::State<'_, Arc<media::Desk>>, file: String) -> Result<Option<String>, String> {
    let (server, moving, desk) = (session.server()?, moving.inner().clone(), desk.inner().clone());
    tauri::async_runtime::spawn_blocking(move || moving.anew(&server, &desk, &file)).await.map_err(|_| "Fetching the moving cover stopped part way.".to_string())?
}

/// How much of the one asked for last is here, and how much there is, while it comes (`moving::Moving::far`).
#[tauri::command]
fn moving_far(moving: tauri::State<'_, Arc<moving::Moving>>) -> Option<(u64, u64)> {
    moving.far()
}

/// Who made a song (`credits::Credits::song`).
#[tauri::command]
async fn who_made(session: tauri::State<'_, Session>, credits: tauri::State<'_, Arc<credits::Credits>>, id: String) -> Result<Json, String> {
    let credits = credits.inner().clone();
    ask(&session, move |server| credits.song(server, &id)).await
}

/// Everything of one person (`credits::Credits::person`).
#[tauri::command]
async fn person(session: tauri::State<'_, Session>, credits: tauri::State<'_, Arc<credits::Credits>>, id: String, have: Option<String>) -> Result<Json, String> {
    let credits = credits.inner().clone();
    page(&session, format!("person/{id}"), have, move |server| credits.person(server, &id)).await
}

/// The chain of people between two artists, with a song for every step (`credits::Credits::chain`).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn chain(session: tauri::State<'_, Session>, credits: tauri::State<'_, Arc<credits::Credits>>, from: Option<String>, to: Option<String>, seen: Vec<Vec<String>>, luck: String, whole: bool) -> Result<Json, String> {
    let (credits, pages) = (credits.inner().clone(), session.pages.clone());
    ask(&session, move |server| {
        let artists = pages.page(server, "artists", || browse::artists(server))?;
        // An album that was opened before is there offline.
        let album = |id: &str| pages.page(server, &format!("album/{id}"), || browse::album(server, id));
        credits.chain(server, &artists, &credits::Ask { from, to, seen, luck, whole }, &album)
    })
    .await
}

/// The artists a chain can have at its other end, with how many people are between (`credits::Credits::chain_ends`).
#[tauri::command]
async fn chain_ends(session: tauri::State<'_, Session>, credits: tauri::State<'_, Arc<credits::Credits>>, other: Option<String>) -> Result<Json, String> {
    let (credits, pages) = (credits.inner().clone(), session.pages.clone());
    ask(&session, move |server| credits.chain_ends(server, &pages.page(server, "artists", || browse::artists(server))?, other.as_deref())).await
}

/// The artists who are connected with one (`credits::Credits::connected`).
#[tauri::command]
async fn connected(session: tauri::State<'_, Session>, credits: tauri::State<'_, Arc<credits::Credits>>, id: String, name: String, albums: Vec<String>) -> Result<Json, String> {
    let (credits, pages) = (credits.inner().clone(), session.pages.clone());
    ask(&session, move |server| pages.page(server, &format!("connected/{id}"), || credits.connected(server, &name, &albums))).await
}

/// What the library's artists put out, what is wanted, and what came (`wishes::told`). `now` is the time in seconds, and
/// `ahead` how many minutes the page's clock is ahead of UTC.
#[tauri::command]
async fn wishes(session: tauri::State<'_, Session>, credits: tauri::State<'_, Arc<credits::Credits>>, now: i64, ahead: i64, have: Option<String>) -> Result<Json, String> {
    let (credits, pages) = (credits.inner().clone(), session.pages.clone());
    ask(&session, move |server| {
        // What is kept for when there is no connection is what Atlas said, not the words for the day it was.
        let all = pages.page(server, "wishes", || wishes::ask(server, &credits));
        browse::unless_had(all.map(|all| wishes::told(&all, wishes::Now { time: now, ahead })), have.as_deref())
    })
    .await
}

/// What an artist put out that is not in the library (`wishes::missing`).
#[tauri::command]
async fn artist_missing(session: tauri::State<'_, Session>, credits: tauri::State<'_, Arc<credits::Credits>>, id: String, name: String, albums: Vec<String>) -> Result<Json, String> {
    let (credits, pages) = (credits.inner().clone(), session.pages.clone());
    ask(&session, move |server| pages.page(server, &format!("missing/{id}"), || wishes::missing(server, &credits, &name, &albums))).await
}

/// Puts something on the wishlist, and says its place there.
#[tauri::command]
async fn want_add(session: tauri::State<'_, Session>, what: Json) -> Result<Json, String> {
    ask(&session, move |server| wishes::want(server, &what)).await
}

/// Takes something off the wishlist.
#[tauri::command]
async fn want_remove(session: tauri::State<'_, Session>, id: String) -> Result<Json, String> {
    ask(&session, move |server| wishes::unwant(server, &id)).await
}

/// Puts all songs of an imported playlist that are not here on the wishlist, by Atlas's id for the playlist.
#[tauri::command]
async fn want_all(session: tauri::State<'_, Session>, list: String) -> Result<Json, String> {
    ask(&session, move |server| absent::want_all(server, &list)).await
}

/// Takes the ones that were put on it that way off again.
#[tauri::command]
async fn want_none(session: tauri::State<'_, Session>, ids: Vec<String>) -> Result<Json, String> {
    ask(&session, move |server| absent::unwant_all(server, &ids)).await
}

/// Keeps something on the wishlist from deepcrate, for somebody to find by hand, or has deepcrate look for it.
#[tauri::command]
async fn want_hand_over(session: tauri::State<'_, Session>, id: String, mine: bool) -> Result<Json, String> {
    ask(&session, move |server| wishes::hand_over(server, &id, mine)).await
}

/// Has deepcrate look once more for something that did not come.
#[tauri::command]
async fn want_again(session: tauri::State<'_, Session>, id: String) -> Result<Json, String> {
    ask(&session, move |server| wishes::try_again(server, &id)).await
}

/// Leaves a release out of what is new, or no longer.
#[tauri::command]
async fn release_ignore(session: tauri::State<'_, Session>, what: Json, on: bool) -> Result<Json, String> {
    ask(&session, move |server| wishes::ignore(server, &what, on)).await
}

/// Has Atlas look for new releases now.
#[tauri::command]
async fn releases_look(session: tauri::State<'_, Session>) -> Result<Json, String> {
    ask(&session, wishes::look_again).await
}

/// What waits in the Inbox, what is on its way, and what came in (`inbox::told`).
#[tauri::command]
async fn inbox(session: tauri::State<'_, Session>, inbox: tauri::State<'_, Arc<inbox::Inbox>>, now: i64, ahead: i64, have: Option<String>) -> Result<Json, String> {
    let inbox = inbox.inner().clone();
    ask(&session, move |server| browse::unless_had(inbox.ask(server).map(|all| inbox::told(&all, wishes::Now { time: now, ahead })), have.as_deref())).await
}

/// How many albums wait in the Inbox (`Inbox::count`).
#[tauri::command]
async fn inbox_count(session: tauri::State<'_, Session>, inbox: tauri::State<'_, Arc<inbox::Inbox>>) -> Result<Json, String> {
    let inbox = inbox.inner().clone();
    ask(&session, move |server| inbox.count(server)).await
}

/// One folder of the Inbox, track by track (`inbox::review`).
#[tauri::command]
async fn inbox_review(session: tauri::State<'_, Session>, key: String, have: Option<String>) -> Result<Json, String> {
    ask(&session, move |server| browse::unless_had(inbox::review(server, &key), have.as_deref())).await
}

/// Has Doctor import a folder, look it up again, throw it out, or put something back (`inbox::Inbox::tell`).
#[tauri::command]
async fn inbox_tell(session: tauri::State<'_, Session>, inbox: tauri::State<'_, Arc<inbox::Inbox>>, what: Json) -> Result<Json, String> {
    let inbox = inbox.inner().clone();
    ask(&session, move |server| inbox.tell(server, &what)).await
}

/// What Doctor found wrong in the library, with what can be done about it (`fixes::told`).
#[tauri::command]
async fn fixes(session: tauri::State<'_, Session>, fixes: tauri::State<'_, Arc<fixes::Fixes>>, now: i64, ahead: i64, have: Option<String>) -> Result<Json, String> {
    let fixes = fixes.inner().clone();
    ask(&session, move |server| browse::unless_had(fixes.ask(server).map(|all| fixes::told(&all, wishes::Now { time: now, ahead })), have.as_deref())).await
}

/// How many albums need a fix (`fixes::Fixes::count`).
#[tauri::command]
async fn fixes_count(session: tauri::State<'_, Session>, fixes: tauri::State<'_, Arc<fixes::Fixes>>) -> Result<Json, String> {
    let fixes = fixes.inner().clone();
    ask(&session, move |server| fixes.count(server)).await
}

/// Has Doctor do what a key on that page is for (`fixes::Fixes::tell`).
#[tauri::command]
async fn fixes_tell(session: tauri::State<'_, Session>, fixes: tauri::State<'_, Arc<fixes::Fixes>>, playing: tauri::State<'_, Playing>, what: Json) -> Result<Json, String> {
    let (fixes, playing) = (fixes.inner().clone(), playing.inner().clone());
    ask(&session, move |server| fixes.tell(server, &what).inspect(|answer| playing.swapped(&answer["swapped"]))).await
}

/// The song Doctor found something in, as the queue takes it (`fixes::hear`).
#[tauri::command]
async fn fixes_song(session: tauri::State<'_, Session>, song: Json) -> Result<Json, String> {
    ask(&session, move |server| fixes::hear(server, &song)).await
}

/// Starts a search on Soulseek (`inbox::search`).
#[tauri::command]
async fn soulseek_search(session: tauri::State<'_, Session>, what: Json) -> Result<Json, String> {
    ask(&session, move |server| inbox::search(server, &what)).await
}

/// What a search on Soulseek found so far (`inbox::found`).
#[tauri::command]
async fn soulseek_found(session: tauri::State<'_, Session>, id: String, have: Option<String>) -> Result<Json, String> {
    ask(&session, move |server| browse::unless_had(inbox::found(server, &id), have.as_deref())).await
}

/// Everything in a folder of somebody's on Soulseek (`inbox::folder`).
#[tauri::command]
async fn soulseek_folder(session: tauri::State<'_, Session>, user: String, dir: String) -> Result<Json, String> {
    ask(&session, move |server| inbox::folder(server, &user, &dir)).await
}

/// Downloads what a search found in a folder of somebody's, or all of the folder (`inbox::take`).
#[tauri::command]
async fn soulseek_take(session: tauri::State<'_, Session>, user: String, dir: String, search: String, whole: bool) -> Result<Json, String> {
    ask(&session, move |server| inbox::take(server, &user, &dir, &search, whole)).await
}

/// Stops a download, asks for it again, or takes it off the list (`inbox::change`).
#[tauri::command]
async fn soulseek_change(session: tauri::State<'_, Session>, act: String, user: String, dir: String) -> Result<Json, String> {
    ask(&session, move |server| inbox::change(server, &act, &user, &dir)).await
}

/// Takes finished downloads or searches off the list (`inbox::clear`).
#[tauri::command]
async fn soulseek_clear(session: tauri::State<'_, Session>, what: String) -> Result<Json, String> {
    ask(&session, move |server| inbox::clear(server, &what)).await
}

/// The number on the app's icon, in the Dock or on the taskbar. None at 0. Windows draws none itself: it takes a small
/// picture for the icon's corner, and forgets it with the button (`pc::number`).
#[tauri::command]
fn badge(window: tauri::WebviewWindow, count: i64) {
    #[cfg(target_os = "windows")]
    pc::number(&window, count);
    #[cfg(not(target_os = "windows"))]
    let _ = window.set_badge_count((count > 0).then_some(count));
}

/// What was listened to, and what a page asks of it (`history::Question`). `zone` says from when on the page's clock is how
/// many minutes ahead of UTC.
fn a_question(typed: String, now: i64, zone: Vec<(i64, i64)>, year: Option<i64>) -> history::Question {
    history::Question { typed, now, zone: days::Zone::new(zone), year }
}

/// What was listened to, for what is typed (`history::History::page`).
#[tauri::command]
async fn history(session: tauri::State<'_, Session>, heard: tauri::State<'_, Arc<history::History>>, typed: String, now: i64, zone: Vec<(i64, i64)>, year: Option<i64>) -> Result<Json, String> {
    let heard = heard.inner().clone();
    ask(&session, move |server| heard.page(server, &a_question(typed, now, zone, year))).await
}

/// More of its sittings (`history::History::more`).
#[tauri::command]
async fn history_more(session: tauri::State<'_, Session>, heard: tauri::State<'_, Arc<history::History>>, typed: String, now: i64, zone: Vec<(i64, i64)>, from: usize) -> Result<Json, String> {
    let heard = heard.inner().clone();
    ask(&session, move |server| heard.more(server, &a_question(typed, now, zone, None), from)).await
}

/// Has Atlas look for new listens, and gets them (`history::History::look`).
#[tauri::command]
async fn history_look(session: tauri::State<'_, Session>, heard: tauri::State<'_, Arc<history::History>>) -> Result<Json, String> {
    let heard = heard.inner().clone();
    ask(&session, move |server| heard.look(server)).await
}

/// You and this song: what there is to say about one song, for the place beside the player (`history::History::song`).
#[tauri::command]
async fn song_past(session: tauri::State<'_, Session>, heard: tauri::State<'_, Arc<history::History>>, listens: tauri::State<'_, Arc<Listens>>, id: String, names: [String; 3], now: i64, zone: Vec<(i64, i64)>) -> Result<Json, String> {
    let (heard, before) = (heard.inner().clone(), listens.before(&id));
    let [title, artist, album] = names;
    ask(&session, move |server| heard.song(server, &history::Song { id, title, artist, album }, now, &days::Zone::new(zone), before)).await
}

/// On this day: what was heard on today's date in other years, for the card on Explore (`history::History::this_day`).
#[tauri::command]
async fn this_day(session: tauri::State<'_, Session>, heard: tauri::State<'_, Arc<history::History>>, now: i64, zone: Vec<(i64, i64)>) -> Result<Json, String> {
    let heard = heard.inner().clone();
    ask(&session, move |server| heard.this_day(server, now, &days::Zone::new(zone))).await
}

/// The songs of one of those days, as a queue takes them (`history::History::day_again`).
#[tauri::command]
async fn this_day_songs(session: tauri::State<'_, Session>, heard: tauri::State<'_, Arc<history::History>>, day: i64, zone: Vec<(i64, i64)>) -> Result<Json, String> {
    let (heard, pages) = (heard.inner().clone(), session.pages.clone());
    ask(&session, move |server| heard.day_again(server, day, &days::Zone::new(zone), &|id: &str| pages.page(server, &format!("album/{id}"), || browse::album(server, id)))).await
}

/// The songs of a sitting, or the ones with these ids, as a queue takes them (`history::History::sitting`, `songs`).
#[tauri::command]
async fn history_songs(session: tauri::State<'_, Session>, heard: tauri::State<'_, Arc<history::History>>, at: Option<i64>, ids: Option<Vec<String>>) -> Result<Json, String> {
    let (heard, pages) = (heard.inner().clone(), session.pages.clone());
    ask(&session, move |server| {
        // An album that was opened before is there offline.
        let album = |id: &str| pages.page(server, &format!("album/{id}"), || browse::album(server, id));
        match at {
            Some(at) => heard.sitting(server, at, &album),
            None => heard.songs(server, &ids.unwrap_or_default(), &album),
        }
    })
    .await
}

/// What there is to read about an album, or null (`stories::Stories::album`).
#[tauri::command]
async fn album_story(session: tauri::State<'_, Session>, stories: tauri::State<'_, Arc<stories::Stories>>, id: String) -> Result<Json, String> {
    let stories = stories.inner().clone();
    ask(&session, move |server| stories.album(server, &id)).await
}

/// What there is to read about an artist, or null (`stories::Stories::artist`).
#[tauri::command]
async fn artist_story(session: tauri::State<'_, Session>, stories: tauri::State<'_, Arc<stories::Stories>>, name: String, albums: Vec<String>) -> Result<Json, String> {
    let stories = stories.inner().clone();
    ask(&session, move |server| stories.artist(server, &name, &albums)).await
}

/// What this side got when it asked for a song's start itself.
/// The system's sound output devices, as the engine's device code lists them.
#[cfg(target_os = "macos")]
fn listed() -> Result<Vec<Listed>, String> {
    audio_probe::output::list()
}

/// The same on Windows, and the speakers of the house that take AirPlay (`audio_probe::airplay`), as far as they are known.
#[cfg(target_os = "windows")]
fn listed() -> Result<Vec<Listed>, String> {
    let mut all = audio_probe::output::list()?;
    all.extend(airplay::air().listed());
    Ok(all)
}

/// The engine has device code for the Mac and for Windows only.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn listed() -> Result<Vec<Listed>, String> {
    Err("this build has no sound output".to_string())
}

/// The sound output devices the system has, each with the rate it runs at now and the rates it offers, and
/// which one the engine would play to. Nothing is opened and no sound is made. What is said is worded in
/// the engine (`audio_probe::sound`).
#[tauri::command]
async fn sound_out(chosen: tauri::State<'_, Chosen>) -> Result<Json, String> {
    let (chosen, alone) = chosen.now();
    // Asking the system can take a moment, so it runs where waiting holds nothing else up.
    tauri::async_runtime::spawn_blocking(move || {
        let mut told = sound::devices(listed(), chosen.as_deref());
        told["alone"] = Json::from(alone);
        // The speakers of the house take a second to answer. A page that is told so asks once more.
        #[cfg(target_os = "windows")]
        {
            let due = airplay::air().is_due();
            told["looks"] = Json::from(due);
            if due {
                std::thread::spawn(|| airplay::air().look(std::time::Duration::from_millis(1500)));
            }
            if let Some(name) = told["plays_to"].as_str().filter(|name| name.ends_with(airplay::MARK)) {
                told["speaker"]["volume"] = Json::from(airplay::air().volume(name));
            }
        }
        told
    })
    .await
    .map_err(|_| "Listing the sound output devices stopped part way.".to_string())
}

/// Chooses the device the engine plays to, by its name, or goes back to the usual rule with nothing. The
/// choice is kept for the next time the app is opened. The song that plays goes on there from its place, without a gap
/// (`Deck::move_there`). A speaker of the house is reached first: when it can't be, nothing changes, and the error says
/// why. Answers as `sound_out` does.
#[tauri::command]
async fn sound_pick(app: tauri::AppHandle, chosen: tauri::State<'_, Chosen>, name: Option<String>) -> Result<Json, String> {
    let name = name.filter(|name| !name.is_empty() && name.len() <= 500);
    #[cfg(target_os = "windows")]
    if let Some(speaker) = name.clone().filter(|name| name.ends_with(airplay::MARK)) {
        tauri::async_runtime::spawn_blocking(move || airplay::air().reach(&speaker)).await.map_err(|_| "Asking the speaker stopped part way".to_string())??;
    }
    chosen.set(|now| now.0 = name);
    app.state::<Arc<Deck>>().move_there();
    keep_chosen(&app, &chosen);
    sound_out(chosen).await
}

/// Has ATLAS keep the device to itself while it plays, or share it: Windows' exclusive mode. It holds from the next song
/// on, as the choice of a device does. Answers as `sound_out` does. The Mac has no such switch.
#[tauri::command]
async fn sound_alone(app: tauri::AppHandle, chosen: tauri::State<'_, Chosen>, on: bool) -> Result<Json, String> {
    chosen.set(|now| now.1 = now.1.map(|_| on));
    app.state::<Arc<Deck>>().chosen_anew();
    keep_chosen(&app, &chosen);
    sound_out(chosen).await
}

/// The headphones whose sound can be corrected, for the output the engine plays to (`audio_probe::correct`).
#[tauri::command]
async fn headphones(app: tauri::AppHandle) -> Result<Json, String> {
    let (now, chosen) = (app.state::<Corrected>().now(), app.state::<Chosen>().now().0);
    tauri::async_runtime::spawn_blocking(move || now.told(plays_to(chosen.as_deref()).as_deref())).await.map_err(|_| "Looking for the headphones stopped part way.".to_string())
}

/// Corrects the sound for these headphones on an output, or for none with nothing: on the one that is named, or the one it
/// plays to. It is kept by the output's name. Answers as `headphones` does.
#[tauri::command]
async fn headphones_pick(app: tauri::AppHandle, output: Option<String>, to: Option<String>) -> Result<Json, String> {
    let chosen = app.state::<Chosen>().now().0;
    let output = match output {
        Some(output) => output,
        None => tauri::async_runtime::spawn_blocking(move || plays_to(chosen.as_deref())).await.ok().flatten().ok_or("There is no sound output to correct.")?,
    };
    let kept = app.state::<Corrected>().pick(&output, to.as_deref())?;
    app.state::<Arc<Deck>>().correct(kept.clone());
    let written = headphones_file(&app).and_then(|file| {
        file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&file, kept.text())).map_err(|why| why.to_string())
    });
    if let Err(why) = written {
        eprintln!("The headphones that were chosen could not be kept for next time: {why}");
    }
    headphones(app).await
}

/// How loud the speaker is that is played to over AirPlay, out of 100. It is kept for each one by its name.
#[tauri::command]
async fn airplay_volume(app: tauri::AppHandle, percent: u32) -> Result<(), String> {
    let chosen = app.state::<Chosen>().now().0.filter(|name| name.ends_with(airplay::MARK)).ok_or("No speaker is chosen.")?;
    airplay::air().set_volume(&chosen, percent);
    let folder = app.path().app_config_dir().map_err(|why| why.to_string())?;
    if let Err(why) = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(folder.join("airplay.json"), airplay::air().volumes())) {
        eprintln!("How loud the speaker is could not be kept for next time: {why}");
    }
    Ok(())
}

/// The output the engine plays to, or would.
fn plays_to(chosen: Option<&str>) -> Option<String> {
    sound::devices(listed(), chosen)["plays_to"].as_str().map(str::to_string)
}

fn headphones_file(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let folder = app.path().app_config_dir().map_err(|why| format!("The app's settings folder could not be found: {why}."))?;
    Ok(folder.join("headphones.json"))
}

/// Which headphones the sound of which output is corrected for.
#[derive(Default)]
struct Corrected(Mutex<correct::Chosen>);

impl Corrected {
    fn now(&self) -> correct::Chosen {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    fn pick(&self, output: &str, to: Option<&str>) -> Result<correct::Chosen, String> {
        let mut chosen = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        chosen.pick(output, to)?;
        Ok(chosen.clone())
    }
}

/// Has the backup do something, and comes back with how it stands: `audio_probe::backup` says what is told.
async fn of_backup(app: tauri::AppHandle, what: impl FnOnce(&Arc<backup::Backup>) -> Result<(), String> + Send + 'static) -> Result<Json, String> {
    let backup = app.state::<Arc<backup::Backup>>().inner().clone();
    // A drive that sleeps takes seconds to answer.
    tauri::async_runtime::spawn_blocking(move || what(&backup).map(|()| backup.told())).await.map_err(|_| "The backup stopped part way.".to_string())?
}

#[tauri::command]
async fn backup(app: tauri::AppHandle) -> Result<Json, String> {
    of_backup(app, |_| Ok(())).await
}

#[tauri::command]
async fn backup_folder(app: tauri::AppHandle, path: Option<std::path::PathBuf>) -> Result<Json, String> {
    of_backup(app, move |backup| backup.choose(path.as_deref())).await
}

/// Asks for the folder with Windows' own panel. Closed without one, everything stays as it is.
#[tauri::command]
async fn backup_pick(app: tauri::AppHandle) -> Result<Json, String> {
    #[cfg(target_os = "windows")]
    let over = app.get_webview_window("main").and_then(|window| window.hwnd().ok()).map_or(0, |window| window.0 as isize);
    of_backup(app, move |backup| {
        #[cfg(target_os = "windows")]
        if let Some(folder) = pc::pick_folder(over, "Choose where the backup goes")? {
            backup.choose(Some(&folder))?;
        }
        #[cfg(not(target_os = "windows"))]
        let _ = backup;
        Ok(())
    })
    .await
}

/// With `checks` every copy that is there is read again.
#[tauri::command]
async fn backup_start(app: tauri::AppHandle, checks: Option<bool>) -> Result<Json, String> {
    let (desk, signed) = (app.state::<Arc<media::Desk>>().inner().clone(), app.clone());
    of_backup(app, move |backup| backup.start(desk, move || signed.state::<Session>().server().ok(), checks.unwrap_or_default())).await
}

#[tauri::command]
async fn backup_stop(app: tauri::AppHandle) -> Result<Json, String> {
    of_backup(app, |backup| {
        backup.stop();
        Ok(())
    })
    .await
}

#[tauri::command]
async fn backup_videos(app: tauri::AppHandle, on: bool) -> Result<Json, String> {
    of_backup(app, move |backup| backup.with_videos(on)).await
}

#[tauri::command]
async fn backup_remind(app: tauri::AppHandle, on: bool) -> Result<Json, String> {
    of_backup(app, move |backup| backup.remind(on)).await
}

/// No reminder for a week.
#[tauri::command]
async fn backup_later(app: tauri::AppHandle) -> Result<Json, String> {
    of_backup(app, |backup| backup.later()).await
}

/// A choice that can't be written down still holds while the app runs. The reason goes to the Terminal.
fn keep_chosen(app: &tauri::AppHandle, chosen: &Chosen) {
    let kept = chosen_file(app).and_then(|file| {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
        }
        let (name, alone) = chosen.now();
        std::fs::write(&file, sound::keep(name.as_deref(), alone)).map_err(|why| why.to_string())
    });
    if let Err(why) = kept {
        eprintln!("The chosen sound output device could not be kept for next time: {why}");
    }
}

/// The device chosen in the app, by its name, or nothing. And on Windows whether ATLAS is to have it to itself, which is
/// nothing on the Mac. Kept in a file in the app's settings folder, so that it holds after the app is closed and opened again.
#[derive(Clone)]
struct Chosen(Arc<Mutex<(Option<String>, Option<bool>)>>);

impl Chosen {
    /// As it is before anything was chosen.
    fn none() -> Chosen {
        Chosen(Arc::new(Mutex::new((None, cfg!(target_os = "windows").then_some(true)))))
    }

    fn now(&self) -> (Option<String>, Option<bool>) {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    fn set(&self, change: impl FnOnce(&mut (Option<String>, Option<bool>))) {
        change(&mut self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
    }
}

/// Where the chosen device is kept.
fn chosen_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_config_dir().map_err(|why| format!("The app's settings folder could not be found: {why}."))?;
    Ok(folder.join("sound-out.json"))
}

/// The device the engine plays to, made anew for each song: the one chosen in the app when it is
/// connected, or else the system's default output (`audio_probe::play::pick_chosen`).
#[cfg(target_os = "macos")]
fn device((chosen, _): (Option<String>, Option<bool>)) -> Result<(Box<dyn Output>, Option<String>), String> {
    audio_probe::output::open_chosen(chosen.as_deref()).map(|(device, note)| (Box::new(device) as Box<dyn Output>, note))
}

/// The same on Windows, where ATLAS has it to itself when that is on and can be had (`audio_probe::alone`).
#[cfg(target_os = "windows")]
fn device((chosen, alone): (Option<String>, Option<bool>)) -> Result<(Box<dyn Output>, Option<String>), String> {
    if let Some(speaker) = chosen.as_deref().and_then(|name| airplay::air().open(name)) {
        return Ok((Box::new(speaker), None));
    }
    let (device, note) = audio_probe::output::open_chosen(chosen.as_deref())?;
    Ok((Box::new(audio_probe::output::either(device, alone == Some(true))), note))
}

/// The engine has device code for the Mac and for Windows only.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn device(_chosen: (Option<String>, Option<bool>)) -> Result<(Box<dyn Output>, Option<String>), String> {
    Err("this build has no sound output".to_string())
}

/// Turns the engine's answer into the kind the window takes.
fn respond(answer: media::Answer) -> http::Response<Vec<u8>> {
    let mut response = http::Response::builder().status(answer.status);
    for (name, value) in &answer.headers {
        response = response.header(*name, value.as_str());
    }
    response.body(answer.body).unwrap_or_else(|_| {
        let mut broken = http::Response::new(b"The answer could not be put together.".to_vec());
        *broken.status_mut() = http::StatusCode::INTERNAL_SERVER_ERROR;
        broken
    })
}

// ---- The system's media controls
//
// The one part of the app that knows the library (playwire). The rule is in the engine: `system::Watch`
// says what the controls are told, and `Playing::press` what a press does.

/// How often the controls are told how the song stands.
const SYSTEM_LOOK: std::time::Duration = std::time::Duration::from_millis(500);

/// Joins the system's media controls to the engine: twice a second, and on Windows after a press, they are told what the engine plays,
/// and their presses go to the player, or to the page while that shows a music video. An app that can't have them runs
/// without.
fn system_controls(app: &tauri::App) {
    use tauri::Emitter;
    let config = playwire::PlayerConfig::new("Atlas");
    // Windows hangs its controls on a window.
    #[cfg(target_os = "windows")]
    let config = match app.get_webview_window("main").and_then(|window| window.hwnd().ok()) {
        Some(window) => config.hwnd(window.0 as usize as u64).app_media_id(app.config().identifier.clone()),
        None => config,
    };
    let (press, presses) = std::sync::mpsc::channel::<(system::Press, std::time::Instant)>();
    let (look, looks) = std::sync::mpsc::channel::<()>();
    #[cfg(target_os = "windows")]
    let heard = Arc::new(Mutex::new(system::Heard::default()));
    #[cfg(target_os = "windows")]
    let hears = heard.clone();
    let there = app.handle().clone();
    std::thread::spawn(move || {
        for (pressed, came) in presses {
            let playing = there.state::<Playing>();
            #[cfg(not(target_os = "windows"))]
            let _ = came;
            #[cfg(target_os = "windows")]
            let Some(pressed) = hears.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).meant(pressed, playing.goes(), came) else { continue };
            // Under a video Windows was told that the song stands, so of its one key for Play and Pause it always makes Play.
            #[cfg(target_os = "windows")]
            let pressed = if pressed == system::Press::Play && there.state::<Watching>().0.load(Ordering::SeqCst) { system::Press::Toggle } else { pressed };
            // The song stands still under a video, and is to stay so.
            if let Some(words) = pressed.for_video().filter(|_| there.state::<Watching>().0.load(Ordering::SeqCst)) {
                let _ = there.emit("system-press", words);
                continue;
            }
            playing.pressed(pressed);
            // Windows goes by what it was told when the key is pressed again, so it is told at once.
            if cfg!(target_os = "windows") {
                let _ = look.send(());
            }
        }
    });
    let controls = playwire::MediaControls::new(config, move |event| {
        // Called on a thread of the system's: nothing here waits.
        let pressed = match event {
            playwire::Event::Play => system::Press::Play,
            playwire::Event::Pause => system::Press::Pause,
            playwire::Event::PlayPause => system::Press::Toggle,
            playwire::Event::Stop => system::Press::Stop,
            playwire::Event::Next => system::Press::Next,
            playwire::Event::Previous => system::Press::Previous,
            playwire::Event::SeekTo(place) => system::Press::Jump(place.as_secs_f64()),
            playwire::Event::SetShuffle(on) => system::Press::Shuffle(on),
            playwire::Event::SetRepeat(playwire::Repeat::Off) => system::Press::Repeat("off"),
            playwire::Event::SetRepeat(playwire::Repeat::All) => system::Press::Repeat("all"),
            playwire::Event::SetRepeat(playwire::Repeat::One) => system::Press::Repeat("one"),
            _ => return,
        };
        let _ = press.send((pressed, std::time::Instant::now()));
    });
    let mut controls = match controls {
        Ok(controls) => controls,
        Err(why) => {
            eprintln!("The system's media controls could not be had, so the app runs without them: {why}");
            return;
        }
    };
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        let mut watch = system::Watch::new();
        // The cover the controls were last given: its id in Navidrome, the address of the file it is in, and the file.
        let mut cover = (String::new(), String::new(), None::<PathBuf>);
        // The song whose cover Windows' panel was last given, which takes it from here and not from the library.
        #[cfg(target_os = "windows")]
        let mut told = None;
        let mut failed = false;
        // What the Mac was last told of shuffle and repeat.
        #[cfg(target_os = "macos")]
        let mut modes: Option<(bool, String)> = None;
        loop {
            // Until the next look, or a press. Several presses are one look.
            if looks.recv_timeout(SYSTEM_LOOK) == Err(std::sync::mpsc::RecvTimeoutError::Disconnected) {
                std::thread::sleep(SYSTEM_LOOK);
            }
            while looks.try_recv().is_ok() {}
            let queue = handle.state::<Lined>().told();
            let deck = handle.state::<Arc<Deck>>().told(u64::MAX);
            #[cfg(target_os = "windows")]
            let pictured;
            let state = match watch.look(&queue, &deck, std::time::Instant::now()) {
                system::Tell::Show(song) => {
                    // The library does not tell the Mac whether shuffle and repeat are on. So it is told
                    // here, when either changes, on the app's main thread as Apple's interface wants.
                    #[cfg(target_os = "macos")]
                    if modes.as_ref() != Some(&(song.shuffle, song.repeat.clone())) {
                        let now = (song.shuffle, song.repeat.clone());
                        modes = Some(now.clone());
                        let _ = handle.run_on_main_thread(move || mac_modes(now.0, &now.1));
                    }
                    if song.cover != cover.0 {
                        let file = cover_file(&handle, &song.cover);
                        cover = (song.cover.clone(), file.as_deref().and_then(address).unwrap_or_default(), file);
                    }
                    #[cfg(target_os = "windows")]
                    {
                        pictured = Some((song.title.clone(), song.artist.clone(), song.album.clone(), song.id.clone(), song.length));
                    }
                    let seconds = |seconds: f64| std::time::Duration::try_from_secs_f64(seconds).unwrap_or_default();
                    playwire::PlaybackState {
                        track: Some(playwire::Track {
                            id: song.id,
                            title: song.title,
                            artists: if song.artist.is_empty() { Vec::new() } else { vec![song.artist] },
                            album: song.album,
                            artwork_url: cover.1.clone(),
                            url: String::new(),
                        }),
                        // For Windows as a press finds it: it makes Play or Pause of its one key by this.
                        playing: if cfg!(target_os = "windows") { handle.state::<Playing>().goes() } else { song.playing },
                        position: seconds(song.at),
                        duration: song.length.map(seconds),
                        volume: 1.0,
                        shuffle: song.shuffle,
                        repeat: match song.repeat.as_str() {
                            "all" => playwire::Repeat::All,
                            "one" => playwire::Repeat::One,
                            _ => playwire::Repeat::Off,
                        },
                        capabilities: playwire::Capabilities { can_go_next: song.can_next, can_go_previous: true, can_seek: song.can_jump },
                    }
                }
                system::Tell::Clear => {
                    #[cfg(target_os = "windows")]
                    {
                        pictured = None;
                    }
                    playwire::PlaybackState::default()
                }
                system::Tell::Nothing => continue,
            };
            // A refusal is said once, not twice a second.
            match controls.set_state(&state) {
                Ok(()) => {
                    failed = false;
                    #[cfg(target_os = "windows")]
                    if state.track.is_some() {
                        heard.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).tell(state.playing, std::time::Instant::now());
                    }
                    // The library clears the picture with each song, and once more when it hears how long the song is.
                    #[cfg(target_os = "windows")]
                    if told != pictured {
                        told = pictured.clone();
                        if let Some(window) = handle.get_webview_window("main") {
                            let shown = told.as_ref().map(|(title, artist, album, ..)| pc::Shown { title, artist, album, cover: cover.2.as_deref() });
                            if let Err(why) = pc::panel(&window, shown.as_ref()) {
                                eprintln!("Windows' panel does not show what plays as it should: {why}");
                            }
                        }
                    }
                }
                Err(why) if !failed => {
                    failed = true;
                    eprintln!("The system's media controls could not be told what plays: {why}");
                }
                Err(_) => {}
            }
        }
    });
}

/// Tells the Mac whether shuffle is on and how the queue repeats, so that the Now Playing panel, and
/// whatever reads it, can show them. Must run on the app's main thread.
#[cfg(target_os = "macos")]
fn mac_modes(shuffle: bool, repeat: &str) {
    use objc2_media_player::{MPRemoteCommandCenter, MPRepeatType, MPShuffleType};
    // Apple's two commands each hold the mode that is on now. Setting it is all this does.
    unsafe {
        let center = MPRemoteCommandCenter::sharedCommandCenter();
        center.changeShuffleModeCommand().setCurrentShuffleType(if shuffle { MPShuffleType::Items } else { MPShuffleType::Off });
        center.changeRepeatModeCommand().setCurrentRepeatType(match repeat {
            "all" => MPRepeatType::All,
            "one" => MPRepeatType::One,
            _ => MPRepeatType::Off,
        });
    }
}

/// Puts a song's cover in a file of the app's cache folder, for the system's media controls: they open a picture by
/// themselves, and are never handed Navidrome's address, which carries the sign-in. None when there is no cover or it can't
/// be had.
fn cover_file(app: &tauri::AppHandle, cover: &str) -> Option<PathBuf> {
    if cover.is_empty() {
        return None;
    }
    let server = app.state::<Session>().server().ok()?;
    // The id as it stands in an address: every mark that means something there is written out of the way.
    let id: String = cover.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect();
    let answer = app.state::<Arc<media::Desk>>().answer(&server, &format!("/cover/{id}/400"), None);
    if answer.status != 200 || answer.body.is_empty() {
        return None;
    }
    let dir = app.path().app_cache_dir().ok()?.join("now-playing");
    // One file at a time: the folder is emptied first. The name changes with each cover, so that the
    // system does not show the picture it had for the same address.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).ok()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |now| now.as_millis());
    let file = dir.join(format!("cover-{now}"));
    std::fs::write(&file, &answer.body).ok()?;
    Some(file)
}

/// A file's address, for the Mac's controls. Windows' open addresses on the network only, and are given the file (pc.rs).
fn address(file: &std::path::Path) -> Option<String> {
    if cfg!(target_os = "windows") {
        return None;
    }
    let path: String = file.to_str()?.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~/".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect();
    Some(format!("file://{path}"))
}

/// The mini player: how it was left, and whether the large window was put away because of it (`audio_probe::mini`). It is a
/// window of its own, and there only while it is open.
#[derive(Default)]
struct Mini {
    left: Mutex<mini::Left>,
    aside: Mutex<mini::Aside>,
}

const MINI: &str = "mini";

impl Mini {
    fn left(&self) -> std::sync::MutexGuard<'_, mini::Left> {
        self.left.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn aside(&self) -> std::sync::MutexGuard<'_, mini::Aside> {
        self.aside.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn mini_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_config_dir().map_err(|why| format!("The app's settings folder could not be found: {why}."))?;
    Ok(folder.join("mini.json"))
}

/// Keeps how it was left for the next time the app runs.
fn keep_mini(app: &tauri::AppHandle) {
    let left = *app.state::<Mini>().left();
    let kept = mini_file(app).and_then(|file| {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
        }
        std::fs::write(&file, left.keep()).map_err(|why| why.to_string())
    });
    if let Err(why) = kept {
        eprintln!("Where the mini player stands could not be kept for next time: {why}");
    }
}

/// A screen without its menu bar and its Dock, in the units the rule goes by.
#[cfg(not(target_os = "windows"))]
fn screen(monitor: &tauri::Monitor) -> mini::Area {
    let (room, scale) = (monitor.work_area(), monitor.scale_factor());
    mini::Area::new(room.position.to_logical::<f64>(scale).into(), room.size.to_logical::<f64>(scale).into())
}

#[cfg(not(target_os = "windows"))]
fn screens(app: &tauri::AppHandle) -> Vec<mini::Area> {
    app.available_monitors().unwrap_or_default().iter().map(screen).collect()
}

/// A screen of Windows' without its taskbar, in dots (`mini::Screen`).
#[cfg(target_os = "windows")]
fn screen(monitor: &tauri::Monitor) -> mini::Screen {
    let room = monitor.work_area();
    mini::Screen { room: mini::Area::new(room.position.to_logical::<f64>(1.0).into(), room.size.to_logical::<f64>(1.0).into()), scale: monitor.scale_factor() }
}

/// Brings the large window back, wherever it is: closed while the mini player was open, in the Dock, or under others.
fn to_front(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        app.state::<Mini>().aside().back();
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn open_mini(app: &tauri::AppHandle) -> tauri::Result<()> {
    let beside = app.get_webview_window("main").and_then(|window| window.current_monitor().ok().flatten()).map(|monitor| screen(&monitor));
    #[cfg(not(target_os = "windows"))]
    let screens = screens(app);
    let left = *app.state::<Mini>().left();
    let (wide, high) = left.shape.size();
    let window = tauri::WebviewWindowBuilder::new(app, MINI, tauri::WebviewUrl::App("mini.html".into()))
        .title("ATLAS mini player")
        .inner_size(wide, high)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        // A press on a key counts at once, also while another app is in front.
        .accept_first_mouse(true)
        .background_color(tauri::utils::config::Color(5, 5, 5, 255))
        .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)
        // It comes on show with something on it. Loaded again for an update, it is on show already.
        .visible(false)
        .on_page_load(|window, load| {
            if load.event() == tauri::webview::PageLoadEvent::Finished && !window.is_visible().unwrap_or(true) {
                let _ = window.show();
            }
        });
    // Windows' web view knows no `background_throttling`. A switch in tauri.conf.json does it there, beside the two that Tauri
    // gives by itself when none are named. Its scroll bars lie over the page, as the Mac's do, when they are asked to. All
    // windows are drawn by one browser, so this one has to ask for the same. It is as deaf to files dropped on it as the
    // large one, too: in Wine both have to be (tools/nas-try-windows.sh).
    #[cfg(target_os = "windows")]
    let window = {
        let config = app.config();
        // Tauri makes room for a frame around a window that is to have a shadow. Windows keeps that room out of sight on a
        // window whose size can be changed. On this one it would be white. The shadow comes with the round corners (pc.rs).
        let mut window = window.scroll_bar_style(tauri::webview::ScrollBarStyle::FluentOverlay).shadow(false);
        if let Some(main) = config.app.windows.first() {
            if let Some(switches) = main.additional_browser_args.as_deref() {
                window = window.additional_browser_args(switches);
            }
            if !main.drag_drop_enabled {
                window = window.disable_drag_drop_handler();
            }
        }
        window
    };
    #[cfg(not(target_os = "windows"))]
    let window = match left.opens(&screens, beside) {
        Some((x, y)) => window.position(x, y),
        None => window.center(),
    }
    .build()?;
    // Made in the corner of the screen it goes to, for that one's scale, and then put in its place in dots. It is not on show yet.
    #[cfg(target_os = "windows")]
    let window = {
        let screens: Vec<mini::Screen> = app.available_monitors().unwrap_or_default().iter().map(screen).collect();
        let to = left.opens_on(&screens, beside.and_then(|beside| screens.iter().position(|one| *one == beside)));
        match to {
            Some((on, (x, y))) => {
                let window = window.position(on.corner().0, on.corner().1).build()?;
                window.set_position(tauri::PhysicalPosition::new(x, y))?;
                window
            }
            None => window.center().build()?,
        }
    };
    #[cfg(target_os = "macos")]
    window.clone().run_on_main_thread(move || {
        round_corners(&window);
        hold(&window, left.pinned);
    })?;
    #[cfg(target_os = "windows")]
    pc::round_corners(&window);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    drop(window);
    tell_mini(app, true);
    Ok(())
}

/// The mini player is the one window with round corners (docs/PROJECT.md). A Mac window without a title bar has square ones,
/// so what is in it is cut round, and nothing is drawn where the corners were.
#[cfg(target_os = "macos")]
fn round_corners(window: &tauri::WebviewWindow) {
    use objc2_app_kit::{NSColor, NSWindow};
    let Ok(window) = window.ns_window() else { return };
    // Tauri's own pointer to the window, which is there for as long as this runs on the main thread.
    let window = unsafe { &*window.cast::<NSWindow>() };
    let Some(page) = window.contentView() else { return };
    page.setWantsLayer(true);
    let Some(layer) = page.layer() else { return };
    layer.setCornerRadius(20.0);
    layer.setMasksToBounds(true);
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    // The shadow follows what is drawn, and is worked out anew only when it is asked for.
    window.invalidateShadow();
}

/// Pinned, the mini player stays when ATLAS is hidden: Apple's own word for a window that does not go along. Runs on the
/// main thread. Windows hides no app as a whole, so there it needs nothing.
#[cfg(target_os = "macos")]
fn hold(window: &tauri::WebviewWindow, pinned: bool) {
    let Ok(window) = window.ns_window() else { return };
    // As in round_corners.
    unsafe { &*window.cast::<objc2_app_kit::NSWindow>() }.setCanHide(!pinned);
}

/// Listens for ATLAS being hidden (Command and H, its menu, the Dock's) and coming to the front. What that means for the
/// large window is the engine's to say (`mini::Aside`). Without a pinned mini player it is nothing: the Mac hides and
/// shows all windows itself.
#[cfg(target_os = "macos")]
fn hides_and_comes(app: &tauri::AppHandle) {
    use objc2_app_kit::{NSApplicationDidBecomeActiveNotification, NSApplicationWillHideNotification};
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSNotificationName};
    let hears = |name: &NSNotificationName, does: fn(&tauri::AppHandle)| {
        let app = app.clone();
        let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| does(&app));
        // Said on the main thread, where this runs too. The centre keeps the block for as long as the app runs.
        unsafe { NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(Some(name), None, None, &block) };
    };
    hears(unsafe { NSApplicationWillHideNotification }, hides);
    hears(unsafe { NSApplicationDidBecomeActiveNotification }, comes);
}

#[cfg(target_os = "macos")]
fn hides(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else { return };
    let mini = app.state::<Mini>();
    let pinned = app.get_webview_window(MINI).is_some() && mini.left().pinned;
    // One that fills the screen has a desktop of its own, which the Mac puts away and brings back whole.
    let on_show = window.is_visible().unwrap_or(false) && !window.is_fullscreen().unwrap_or(false);
    let goes = mini.aside().hides(pinned, on_show);
    if goes {
        let _ = window.hide();
    }
}

#[cfg(target_os = "macos")]
fn comes(app: &tauri::AppHandle) {
    let by_mini = app.get_webview_window(MINI).and_then(|window| window.ns_window().ok()).is_some_and(|window| {
        // As in round_corners.
        let (at, mouse) = (unsafe { &*window.cast::<objc2_app_kit::NSWindow>() }.frame(), objc2_app_kit::NSEvent::mouseLocation());
        let within = |mouse: f64, from: f64, long: f64| mouse >= from && mouse <= from + long;
        within(mouse.x, at.origin.x, at.size.width) && within(mouse.y, at.origin.y, at.size.height)
    });
    let back = app.state::<Mini>().aside().front(by_mini);
    if back {
        to_front(app);
    }
}

/// Tells the page that plays whether there is a mini player to keep up with.
fn tell_mini(app: &tauri::AppHandle, open: bool) {
    use tauri::Emitter;
    let _ = app.emit_to("main", "mini", open);
}

/// Whether the mini player is open.
#[tauri::command]
fn mini(app: tauri::AppHandle) -> bool {
    app.get_webview_window(MINI).is_some()
}

/// Opens the mini player, or closes it.
#[tauri::command]
async fn mini_toggle(app: tauri::AppHandle) -> Result<(), String> {
    match app.get_webview_window(MINI) {
        Some(window) => window.close(),
        None => open_mini(&app),
    }
    .map_err(|why| {
        eprintln!("The mini player: {why}");
        format!("The mini player could not be opened or closed: {why}")
    })
}

/// Gives the mini player its other form.
#[tauri::command]
async fn mini_turn(app: tauri::AppHandle) -> Result<(), String> {
    let Some(window) = app.get_webview_window(MINI) else { return Ok(()) };
    let now = window.outer_position().map_err(|why| why.to_string())?;
    #[cfg(not(target_os = "windows"))]
    let (now, screens) = (now.to_logical::<f64>(window.scale_factor().unwrap_or(1.0)), screens(&app));
    // On Windows by the screen it is on alone, and in its dots.
    #[cfg(target_os = "windows")]
    let (now, on) = (now.to_logical::<f64>(1.0), window.current_monitor().map_err(|why| why.to_string())?.map(|monitor| screen(&monitor)).ok_or("It is on no screen.")?);
    let (to, size) = {
        let mini = app.state::<Mini>();
        let mut left = mini.left();
        #[cfg(not(target_os = "windows"))]
        let to = left.turns(now.into(), &screens);
        #[cfg(target_os = "windows")]
        let to = left.turns_on(now.into(), &on);
        (to, left.shape.size())
    };
    // Both in one go, so that it is never seen with the new size in the old place.
    app.run_on_main_thread(move || {
        let _ = window.set_size(tauri::LogicalSize::new(size.0, size.1));
        #[cfg(not(target_os = "windows"))]
        let _ = window.set_position(tauri::LogicalPosition::new(to.0, to.1));
        #[cfg(target_os = "windows")]
        let _ = window.set_position(tauri::PhysicalPosition::new(to.0, to.1));
        #[cfg(target_os = "macos")]
        round_corners(&window);
    })
    .map_err(|why| why.to_string())
}

/// Whether the mini player is pinned.
#[tauri::command]
fn mini_pinned(state: tauri::State<'_, Mini>) -> bool {
    state.left().pinned
}

/// Pins the mini player, or lets it go. It is kept at once: how it stands is only written down when it closes.
#[tauri::command]
async fn mini_pin(app: tauri::AppHandle, pinned: bool) -> Result<(), String> {
    app.state::<Mini>().left().pinned = pinned;
    keep_mini(&app);
    #[cfg(target_os = "macos")]
    if let Some(window) = app.get_webview_window(MINI) {
        app.run_on_main_thread(move || hold(&window, pinned)).map_err(|why| why.to_string())?;
    }
    Ok(())
}

/// From the mini player back to the large window.
#[tauri::command]
async fn mini_back(app: tauri::AppHandle) {
    to_front(&app);
    if let Some(window) = app.get_webview_window(MINI) {
        let _ = window.close();
    }
}

/// What happens to a window has to do with the other one. The large one holds the page that plays, so with a mini player
/// open it is only put out of sight, and the music goes on. Without the mini player it has to be there again.
fn windows_go(window: &tauri::Window, event: &tauri::WindowEvent) {
    let app = window.app_handle();
    #[cfg(not(target_os = "macos"))]
    if window.label() == "main" && matches!(event, tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(_)) {
        row::changed(app);
    }
    match event {
        tauri::WindowEvent::CloseRequested { api, .. } if window.label() == "main" && app.get_webview_window(MINI).is_some() => {
            api.prevent_close();
            if window.is_fullscreen().unwrap_or(false) {
                // Its desktop would stay behind, black. The Mac takes about a second to fold it up.
                let window = window.clone();
                std::thread::spawn(move || {
                    let _ = window.set_fullscreen(false);
                    std::thread::sleep(std::time::Duration::from_millis(1200));
                    let _ = window.hide();
                });
            } else {
                let _ = window.hide();
            }
        }
        tauri::WindowEvent::Moved(to) if window.label() == MINI => {
            // On Windows in dots (`mini::Screen`).
            let scale = if cfg!(target_os = "windows") { 1.0 } else { window.scale_factor().unwrap_or(1.0) };
            app.state::<Mini>().left().at = Some(to.to_logical::<f64>(scale).into());
        }
        tauri::WindowEvent::Destroyed if window.label() == MINI => {
            keep_mini(app);
            tell_mini(app, false);
            // One that was put in the Dock by hand stays there.
            if app.get_webview_window("main").is_some_and(|window| !window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false)) {
                to_front(app);
            }
        }
        _ => {}
    }
}

/// Adds "Settings..." to the app's own menu in the Mac's menu bar, under About, with Command and comma as
/// its key, as Mac apps have it, and "Check for Updates..." under that. A press on either brings the window to the front
/// and tells the page to open its settings. "Mini Player" goes in the Window menu. The rest of the menu bar is Tauri's
/// usual one.
#[cfg(target_os = "macos")]
fn menu_bar(app: &tauri::App) -> tauri::Result<()> {
    use tauri::Emitter;
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    let menu = Menu::default(app.handle())?;
    if let Some(first) = menu.items()?.first().and_then(|item| item.as_submenu()) {
        let settings = MenuItem::with_id(app, "settings", "Settings...", true, Some("CmdOrCtrl+,"))?;
        let updates = MenuItem::with_id(app, "updates", "Check for Updates...", true, None::<&str>)?;
        // After About and the line under it.
        first.insert_items(&[&settings, &updates, &PredefinedMenuItem::separator(app)?], 2)?;
    }
    if let Some(windows) = menu.get(tauri::menu::WINDOW_SUBMENU_ID).as_ref().and_then(|item| item.as_submenu()) {
        windows.insert(&MenuItem::with_id(app, "mini", "Mini Player", true, Some("CmdOrCtrl+Shift+M"))?, 0)?;
    }
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        if event.id() == "mini" {
            tauri::async_runtime::spawn(mini_toggle(app.clone()));
        }
        if event.id() == "updates" {
            app.state::<update::Watch>().look_now();
        }
        if event.id() == "settings" || event.id() == "updates" {
            to_front(app);
            let _ = app.emit("open-settings", ());
        }
    });
    Ok(())
}

fn main() {
    let chosen = Chosen::none();
    let for_deck = chosen.clone();
    let mut context = tauri::generate_context!();
    if std::env::args().nth(1).as_deref() == Some(TAKE_KEYS) {
        std::process::exit(if take_keys(&context.config().identifier).is_ok() { 0 } else { 1 });
    }
    #[cfg(target_os = "windows")]
    {
        pc::name(&context.config().identifier);
        // An update was put in the place of the ATLAS before.
        if std::env::args().nth(1).as_deref() == Some(pc::AFTER) {
            pc::after(std::env::args().nth(2).and_then(|program| program.parse().ok()).unwrap_or(0));
            pc::icons_anew();
        }
        // Asked for once, when the program has been put in its place (docs/WINDOWS.md).
        if std::env::args().nth(1).as_deref() == Some("--start-menu") {
            let done = pc::start_menu(&context.config().identifier);
            if let Err(why) = &done {
                eprintln!("ATLAS could not be put in the Start menu: {why}");
            }
            std::process::exit(if done.is_ok() { 0 } else { 1 });
        }
    }
    // One that is open already comes to the front, and this one ends.
    #[cfg(target_os = "windows")]
    let Some(calls) = pc::only_one(&context.config().identifier) else { return };
    // Windows' title bar stays away, and ATLAS's own row does what it did (row.rs). On the Mac tauri.conf.json says so: there
    // the system's buttons stay.
    #[cfg(target_os = "windows")]
    for window in &mut context.config_mut().app.windows {
        window.decorations = false;
    }
    let watch = update::serve(&mut context);
    let app = tauri::Builder::default()
        .manage(watch)
        .manage(Session::default())
        .manage(Lined::default())
        .manage(Auto::default())
        .manage(Across::default())
        .manage(Mini::default())
        .manage(Arc::new(Listens::new()))
        .manage(Arc::new(Tries::default()))
        .manage(Arc::new(Waveforms::default()))
        .manage(Arc::new(looks::Looks::default()))
        .manage(Arc::new(stories::Stories::default()))
        .manage(Arc::new(credits::Credits::default()))
        .manage(Arc::new(backup::Backup::default()))
        .manage(Corrected::default())
        .manage(Arc::new(rules::Shelf::default()))
        .manage(Arc::new(wishes::Sleeves::default()))
        .manage(Arc::new(inbox::Inbox::default()))
        .manage(Arc::new(fixes::Fixes::default()))
        .manage(Arc::new(moving::Moving::default()))
        .manage(Arc::new(videos::Videos::default()))
        .manage(Watching::default())
        .manage(Arc::new(history::History::default()))
        .manage(picks::Picks::default())
        // The engine's player. It opens no device until a song is played through it.
        .manage(Arc::new(Deck::new(Box::new(move || device(for_deck.now())))))
        .manage(chosen)
        // While the app is being built, each thing asked of Navidrome for a picture or a player is written
        // to the Terminal window the app was started from: what, how long it took, what else was going on.
        .manage(Arc::new(media::Desk::new(COVERS_AT_ONCE).recording(|line| eprintln!("{line}"))))
        // Songs that have arrived whole are kept in the app's cache folder, so that they are still there
        // after the app is closed and opened again.
        .setup(|app| {
            match app.path().app_cache_dir() {
                Ok(dir) => {
                    let desk = app.state::<Arc<media::Desk>>();
                    desk.keep_on_disk(&dir.join("songs"), media::SONGS_ON_DISK);
                    desk.keep_covers(&dir.join("covers"));
                    app.state::<Session>().pages.open(&dir.join("pages-v1"), 64);
                    app.state::<Arc<Waveforms>>().open(&dir.join("waveforms-v1"), 64);
                    app.state::<Arc<looks::Looks>>().open(dir.join("looks-v1"));
                    app.state::<Arc<stories::Stories>>().open(dir.join("stories-v1"));
                    app.state::<Arc<credits::Credits>>().open(dir.join("credits-v1"));
                    app.state::<Arc<wishes::Sleeves>>().open(dir.join("sleeves-v1"));
                    app.state::<Arc<moving::Moving>>().open(dir.join("moving-v2"));
                    app.state::<Arc<videos::Videos>>().open(dir.join("videos-v1"));
                    app.state::<Arc<history::History>>().open(dir.join("history-v1"));
                    // The small copies of before.
                    let _ = std::fs::remove_dir_all(dir.join("moving-v1"));
                }
                Err(why) => eprintln!("Songs are not kept on disk: the app's cache folder could not be found ({why})."),
            }
            match app.path().app_config_dir() {
                Ok(dir) => {
                    app.state::<picks::Picks>().open(dir.join("picks"));
                    app.state::<Arc<backup::Backup>>().open(&dir);
                }
                Err(why) => eprintln!("Nothing can be picked for artists: the app's settings folder could not be found ({why})."),
            }
            // The device chosen the last time the app ran, when one was.
            if let Some(text) = chosen_file(app.handle()).ok().and_then(|file| std::fs::read_to_string(file).ok()) {
                // A speaker stands in somebody's room: it is chosen again each time ATLAS is opened, and never by itself.
                app.state::<Chosen>().set(|now| *now = (sound::kept(&text).filter(|name| !name.ends_with(airplay::MARK)), now.1.map(|_| sound::kept_alone(&text))));
            }
            if let Some(kept) = app.path().app_config_dir().ok().and_then(|dir| std::fs::read_to_string(dir.join("airplay.json")).ok()) {
                airplay::air().had_volumes(&kept);
            }
            if let Some(text) = headphones_file(app.handle()).ok().and_then(|file| std::fs::read_to_string(file).ok()) {
                let kept = correct::Chosen::read(&text);
                app.state::<Arc<Deck>>().correct(kept.clone());
                *app.state::<Corrected>().0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = kept;
            }
            // Autoplay as it was set the last time the app ran. A new app starts with it on.
            if let Some(text) = autoplay_file(app.handle()).ok().and_then(|file| std::fs::read_to_string(file).ok()) {
                app.state::<Auto>().set(Setting::read(&text));
            }
            if let Some(text) = room_file(app.handle()).ok().and_then(|file| std::fs::read_to_string(file).ok()) {
                app.state::<Across>().room().setting = room::Setting::read(&text);
            }
            if let Some(text) = mini_file(app.handle()).ok().and_then(|file| std::fs::read_to_string(file).ok()) {
                *app.state::<Mini>().left() = mini::Left::read(&text);
            }
            // Songs are mixed only when that was switched on.
            if let Some(text) = mix_file(app.handle()).ok().and_then(|file| std::fs::read_to_string(file).ok()) {
                app.state::<Lined>().queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).set_mixed(mixing::read(&text));
            }
            app.state::<Arc<Deck>>().mix_with(Box::new(mixing::Mixer(Here(app.handle().clone()))));
            // Shuffle goes by the same fit.
            app.state::<Lined>().set_fit(app.state::<Auto>().now().strength);
            // The engine asks what plays after a song, to have it follow with no gap: the queue says
            // which song, and the store hands out its bytes, as for a song that is pressed.
            let handle = app.handle().clone();
            app.state::<Arc<Deck>>().follow_with(Box::new(move |now| {
                let (id, joined) = handle.state::<Lined>().follows(now)?;
                let server = handle.state::<Session>().server().ok()?;
                let stop = Arc::new(AtomicBool::new(false));
                let desk = handle.state::<Arc<media::Desk>>();
                if !server.line().up && !desk.song_on_disk(&server, &id) {
                    return None;
                }
                let reader = desk.reader(&server, &id, stop.clone());
                Some(Follower { name: id, reader: Box::new(reader), stop, joined })
            }));
            // The engine says what was heard of each song it plays, and Navidrome is told from a thread
            // of its own: playing now, and listened to once enough of it went to the device.
            let (signed, record) = (app.handle().clone(), app.handle().clone());
            let heard = listens::follow(
                app.state::<Arc<Listens>>().inner().clone(),
                move || signed.state::<Session>().server().ok(),
                || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |now| u64::try_from(now.as_millis()).unwrap_or(0)),
                move |line| record.state::<Arc<Deck>>().say(line),
            );
            let engines = heard.clone();
            app.state::<Arc<Deck>>().tell_with(Box::new(move |played| {
                let _ = engines.send(played);
            }));
            // The player is there before the page can ask for it: nothing is answered until this is through.
            let playing: Playing = playing::Playing::new(Here(app.handle().clone()), app.state::<Arc<Deck>>().inner().clone(), heard);
            // As loud as it was when ATLAS was last open.
            match app.path().app_config_dir() {
                Ok(dir) => {
                    let loud = Loud::open(dir.join("volume.json"));
                    playing.volume(loud.at_start());
                    app.manage(loud);
                }
                Err(why) => eprintln!("How loud it is can't be kept: the app's settings folder could not be found ({why})."),
            }
            app.manage(playing.clone());
            playing.start();
            if let Err(why) = start_connect(app.handle(), &playing) {
                eprintln!("The other devices can't be seen: {why}");
            }
            keep_queue(app.handle().clone());
            update::follow(app.handle());
            system_controls(app);
            #[cfg(target_os = "windows")]
            calls.answer({
                let app = app.handle().clone();
                move || to_front(&app)
            });
            #[cfg(target_os = "windows")]
            if let Some(window) = app.get_webview_window("main") {
                pc::follow(&window);
                pc::icons(&window);
                // The taskbar shows it, and there may be two: ATLAS and ATLAS Canary.
                window.set_title(app.config().product_name.as_deref().unwrap_or("ATLAS"))?;
            }
            #[cfg(target_os = "macos")]
            hides_and_comes(app.handle());
            #[cfg(target_os = "macos")]
            if let Some(window) = app.get_webview_window("main") {
                row::follow(&window);
            }
            #[cfg(target_os = "macos")]
            if let Err(why) = menu_bar(app) {
                eprintln!("The menu bar has no Settings: {why}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            about,
            session,
            sign_in,
            artists,
            artist,
            albums,
            albums_again,
            songs,
            song_keys,
            waveform,
            orbit_library,
            explore,
            playlists,
            playlist,
            playlist_make,
            playlist_rename,
            playlist_delete,
            playlist_pin,
            imports,
            imports_one,
            imports_bring,
            imports_delete,
            imports_back,
            month_played,
            month_make,
            vibe_ready,
            vibe,
            rules_open,
            rules_try,
            rules_offer,
            rules_save,
            favorites,
            library,
            love_mark,
            playlist_add,
            playlist_remove,
            playlist_move,
            playlist_cover,
            playlist_put,
            folder_make,
            folder_rename,
            folder_move,
            folder_delete,
            album,
            search,
            song,
            lyrics,
            available,
            line,
            look,
            cover_bytes,
            artist_look,
            artist_photos,
            look_bring,
            video_songs,
            video_of,
            video_beside,
            artist_videos,
            video_wrong,
            video_shown,
            connect,
            connect_send,
            connect_here,
            connect_there,
            connect_name,
            connect_again,
            video_trouble,
            moving_cover,
            moving_far,
            moving_anew,
            moving_albums,
            moving_small,
            history,
            history_more,
            history_look,
            history_songs,
            song_past,
            this_day,
            this_day_songs,
            artist_pick,
            pick_fonts,
            pick_font_drop,
            pick_file,
            pick_bytes,
            album_story,
            who_made,
            person,
            connected,
            chain,
            chain_ends,
            wishes,
            inbox,
            inbox_count,
            inbox_review,
            inbox_tell,
            fixes,
            fixes_count,
            fixes_tell,
            fixes_song,
            search_lines,
            soulseek_search,
            soulseek_found,
            soulseek_folder,
            soulseek_take,
            soulseek_change,
            soulseek_clear,
            badge,
            artist_missing,
            want_add,
            want_remove,
            want_all,
            want_none,
            want_hand_over,
            want_again,
            release_ignore,
            releases_look,
            artist_story,
            queue,
            queue_play,
            song_radio,
            queue_add,
            queue_jump,
            queue_ended,
            queue_hear,
            player_press,
            player_shuffle,
            player_other,
            player_switch,
            player_lines,
            love,
            love_song,
            queue_remove,
            queue_clear,
            queue_clear_rest,
            queue_undo_clear,
            queue_move,
            queue_sleep,
            autoplay,
            autoplay_set,
            queue_mix,
            sound_out,
            sound_pick,
            airplay_volume,
            headphones,
            headphones_pick,
            backup,
            backup_folder,
            backup_later,
            backup_pick,
            backup_remind,
            backup_start,
            backup_stop,
            backup_videos,
            sound_alone,
            update::update,
            update::update_show,
            update::update_alive,
            update::update_check,
            update::update_key,
            update::update_restart,
            room,
            room_set,
            room_ask,
            room_whole,
            row::window_row,
            row::window_drag,
            row::window_twice,
            row::window_keys,
            row::window_key,
            row::window_snaps,
            mini,
            mini_toggle,
            mini_turn,
            mini_pinned,
            mini_pin,
            mini_back,
        ])
        // Coming back to the app is a good moment to look for something new.
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Focused(true)) {
                window.state::<update::Watch>().look_now();
            }
            windows_go(window, event);
        })
        // A page's picture or player asks for `media://localhost/cover/<id>` or `media://localhost/song/<id>`
        // (on Windows, `http://media.localhost/...`). Each is answered on a thread of its own, since the
        // answer waits on Navidrome.
        .register_asynchronous_uri_scheme_protocol("media", |context, request, responder| {
            let server = context.app_handle().state::<Session>().server();
            let desk = context.app_handle().state::<Arc<media::Desk>>().inner().clone();
            let looks = context.app_handle().state::<Arc<looks::Looks>>().inner().clone();
            let moving = context.app_handle().state::<Arc<moving::Moving>>().inner().clone();
            let credits = context.app_handle().state::<Arc<credits::Credits>>().inner().clone();
            let sleeves = context.app_handle().state::<Arc<wishes::Sleeves>>().inner().clone();
            let videos = context.app_handle().state::<Arc<videos::Videos>>().inner().clone();
            let path = request.uri().path().to_string();
            if picks::is_pick(&path) {
                responder.respond(respond(context.app_handle().state::<picks::Picks>().answer(&path)));
                return;
            }
            let range = request.headers().get(http::header::RANGE).and_then(|value| value.to_str().ok()).map(str::to_string);
            std::thread::spawn(move || {
                // The desk has covers take turns behind the sound, and keeps the ones it has fetched. It
                // fetches a song ahead of the player and keeps that too, so a line that drops does not stop it.
                let answer = match server {
                    Ok(_) if moving::is_moving(&path) => moving.answer(&path, range.as_deref()),
                    Ok(server) if videos::is_video(&path) => videos.answer(&server, &desk, &path, range.as_deref()),
                    Ok(server) if looks::is_look(&path) => looks.answer(&server, &desk, &path, range.as_deref()),
                    Ok(server) if credits::is_face(&path) => credits.answer(&server, &desk, &path),
                    Ok(server) if wishes::is_sleeve(&path) => sleeves.answer(&server, &path),
                    Ok(server) => desk.answer_ahead(&server, &path, range.as_deref()),
                    Err(why) => media::Answer {
                        status: 401,
                        headers: vec![("Content-Type", "text/plain; charset=utf-8".to_string())],
                        body: why.into_bytes(),
                    },
                };
                responder.respond(respond(answer));
            });
        });
    let app = app.build(context).unwrap_or_else(|why| {
        eprintln!("Atlas could not start: {why}");
        std::process::exit(1);
    });
    app.run(|app, event| {
        if matches!(event, tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit) {
            let lined = app.state::<Lined>();
            if let Err(why) = lined.saved.save(&lined.queue) {
                eprintln!("The final queue could not be saved: {why}");
            }
            if let Err(why) = keep_loud(app) {
                eprintln!("How loud it is could not be kept for next time: {why}");
            }
        }
        // A press on the app in the Dock, with the large window closed and the mini player open.
        #[cfg(target_os = "macos")]
        if matches!(event, tauri::RunEvent::Reopen { .. }) && app.get_webview_window("main").is_some_and(|window| !window.is_visible().unwrap_or(true)) {
            to_front(app);
        }
        if matches!(event, tauri::RunEvent::Exit) {
            if let Some(connect) = app.try_state::<Connected>() {
                connect.bye();
            }
            if app.get_webview_window(MINI).is_some() {
                keep_mini(app);
            }
            update::close(app);
        }
    });
}
