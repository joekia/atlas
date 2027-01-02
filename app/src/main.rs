//! The Atlas desktop client: the app's window, and what its pages ask of it.
//!
//! The pages in `ui/` are plain HTML, CSS and JavaScript. They never talk to Navidrome, Atlas or Doctor
//! themselves, and they are never given a sign-in to keep. They ask this side in two ways:
//!
//! - **Commands**. Nearly all of them are answered by `atlas_shared::Home`, which the Swift app runs on too: signing in, the
//!   library, the queue and the player, the settings (`shared/src/commands.rs` has their names, `answers` passes them on). What
//!   changes by itself comes as an event: `player`, `connect`, `autoplay-failed`. The others are here: what a window needs, bytes,
//!   and the updates (update.rs). The `mini` commands are for the mini player, the small window over all others. Its page plays
//!   nothing: the large window's page tells it how things stand, and does what is pressed there.
//! - **Addresses that start `media:`**, for a cover in a picture and a song in a player. This side answers
//!   them by asking Navidrome itself.
//!
//! What is decided here is little. Who is signed in, what plays after what, what a page is told and what a `media:` address is
//! answered with is in `shared/` and the engine, and tested there. This file has the windows, the system's media controls, and the
//! one part that can't be tested off a Mac or a Windows machine: the system's keychain.

// On Windows, a release build opens no console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
mod pc;
mod row;
mod update;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use atlas_shared::{Home, NAMES, Places};
use audio_probe::browse::Json;
use audio_probe::keys::Locker;
use audio_probe::media;
use audio_probe::mini;
use audio_probe::picks;
#[cfg(target_os = "windows")]
use audio_probe::place::Place;
use audio_probe::system;
use tauri::{Manager, http};

/// The name Navidrome lists the app under in its Players list. Atlas's Lyrics page shows it too.
const CLIENT: &str = "Atlas";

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

/// What is behind the pages: who is signed in, the queue, the player, and an answer to nearly everything a page asks.
fn make_home(app: &tauri::App) -> Arc<Home> {
    use tauri::Emitter;
    let or_for_now = |found: tauri::Result<PathBuf>, what: &str| {
        found.unwrap_or_else(|why| {
            eprintln!("The app's {what} folder could not be found ({why}), so nothing in it is kept for next time.");
            std::env::temp_dir().join(&app.config().identifier)
        })
    };
    let places = Places {
        settings: or_for_now(app.path().app_config_dir(), "settings"),
        cache: or_for_now(app.path().app_cache_dir(), "cache"),
        client: CLIENT.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    };
    // The small copies of before.
    let _ = std::fs::remove_dir_all(places.cache.join("moving-v1"));
    let pages = app.handle().clone();
    let tells = move |name: &str, news: &Json| {
        // What another device presses for a video, the page takes as it does a press on the keyboard.
        let _ = pages.emit(if name == "video-press" { "system-press" } else { name }, news);
    };
    let home = Home::with_pages(places, Box::new(Keychain { service: app.config().identifier.clone() }), update::packaged(), Box::new(tells));
    home.report(true);
    home
}

/// What `Home` answers right where it is asked, one after the other: what is pressed twice is done in that order. None of it waits
/// for the network. Everything else is asked on a thread of its own.
const AT_ONCE: [&str; 28] = [
    "about", "artist_pick", "autoplay", "autoplay_set", "moving_far", "pick_font_drop", "pick_fonts", "player_lines", "player_other", "player_press", "player_switch", "playlist_pin", "queue",
    "queue_add", "queue_clear_rest", "queue_ended", "queue_hear", "queue_jump", "queue_mix", "queue_move", "queue_play", "queue_remove", "queue_sleep", "queue_undo_clear", "room",
    "room_ask", "room_set", "video_trouble",
];

/// Has `Home` answer what a page asks (`atlas_shared::NAMES`). An error is a sentence for the page to show.
fn answers(invoke: tauri::ipc::Invoke) {
    let tauri::ipc::Invoke { message, resolver, .. } = invoke;
    let (page, what) = (message.webview_ref(), message.command().to_string());
    let home = page.state::<Arc<Home>>().inner().clone();
    let mut with = match message.payload() {
        tauri::ipc::InvokeBody::Json(with) => with.clone(),
        tauri::ipc::InvokeBody::Raw(_) => Json::Null,
    };
    if what == "room_ask" {
        // Whether the window is in front is this side's to know.
        with["front"] = page.get_webview_window(page.label()).is_some_and(|window| row::front(&window) && !window.is_minimized().unwrap_or(false)).into();
    }
    if what == "connect_send" {
        // Each goes out on a thread of its own, and the other device is to have them in the order in which they were pressed.
        with["place"] = home.connect_joins().into();
    }
    if AT_ONCE.contains(&what.as_str()) {
        return resolver.respond(home.ask(&what, with).map_err(Into::into));
    }
    resolver.respond_async(async move {
        let answer = tauri::async_runtime::spawn_blocking(move || home.ask(&what, with)).await;
        answer.unwrap_or_else(|_| Err("ATLAS stopped part way.".to_string())).map_err(Into::into)
    });
}

/// Starts ATLAS Connect (`audio_probe::connect`) beside the player. Without it ATLAS plays as ever, and the page's Devices key stays away.
fn start_connect(app: &tauri::App, home: &Home) -> Result<(), String> {
    let mut computer = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default();
    // Two on one computer are two devices.
    if app.config().identifier.ends_with(".canary") {
        computer = format!("{computer} Canary");
    }
    home.connect(if cfg!(target_os = "windows") { "windows" } else { "mac" }, &computer)
}

/// Across the room: whether it was the picture that gave the window the whole screen.
#[derive(Default)]
struct Across {
    whole: AtomicBool,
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

/// The bytes of a cover, for the page to work out its colours from (`Home::cover_bytes`).
#[tauri::command]
async fn cover_bytes(home: tauri::State<'_, Arc<Home>>, path: String) -> Result<tauri::ipc::Response, String> {
    let home = home.inner().clone();
    let bytes = tauri::async_runtime::spawn_blocking(move || home.cover_bytes(&path)).await;
    bytes.map_err(|_| "Reading the cover stopped part way.".to_string())?.map(tauri::ipc::Response::new)
}

/// Keeps a file that was chosen on a page. Its bytes are the whole message. The headers say whether it is a font or
/// a picture (`part`), and what it was called (`name`, written as in an address: a header takes no other letters).
#[tauri::command]
fn pick_file(home: tauri::State<'_, Arc<Home>>, request: tauri::ipc::Request<'_>) -> Result<Json, String> {
    let said = |name: &str| request.headers().get(name).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => std::borrow::Cow::Borrowed(bytes),
        // Tauri's second way to Rust, taken when the first fails, sends bytes as a list of numbers.
        tauri::ipc::InvokeBody::Json(list) => std::borrow::Cow::Owned(serde::Deserialize::deserialize(list).map_err(|_| "The file did not arrive.".to_string())?),
    };
    home.keep_pick(said("part") == "font", said("name"), &bytes)
}

/// The bytes of a file added by hand (`picks::Picks::bytes`).
#[tauri::command]
fn pick_bytes(home: tauri::State<'_, Arc<Home>>, file: String) -> Result<tauri::ipc::Response, String> {
    home.picks.bytes(&file).map(tauri::ipc::Response::new)
}

/// Whether the music video on show goes, for the keys in the taskbar.
#[cfg(target_os = "windows")]
static FILM_GOES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a music video is on show, and whether it goes. While one is, the system's media keys are the page's, which gives
/// them to the video. Once none is, nothing more of it is fetched.
#[tauri::command]
fn video_shown(home: tauri::State<'_, Arc<Home>>, on: bool, goes: bool) {
    home.video_on(on);
    #[cfg(target_os = "windows")]
    FILM_GOES.store(goes, std::sync::atomic::Ordering::SeqCst);
    #[cfg(not(target_os = "windows"))]
    let _ = goes;
    // The web view plays its sound, which it can't as long as a paused song has the device to itself.
    #[cfg(target_os = "windows")]
    audio_probe::exclusive::wanted(on);
    if !on {
        home.video_over();
    }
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

/// Whether this is the first run since the computer was started. Known once for each run (`audio_probe::started`).
struct FirstRun(bool);

#[tauri::command]
fn first_run(first: tauri::State<'_, FirstRun>) -> bool {
    first.0
}

/// Asks for the folder with Windows' own panel. Closed without one, everything stays as it is.
#[tauri::command]
async fn backup_pick(app: tauri::AppHandle) -> Result<Json, String> {
    #[cfg(target_os = "windows")]
    let over = app.get_webview_window("main").and_then(|window| window.hwnd().ok()).map_or(0, |window| window.0 as isize);
    let home = app.state::<Arc<Home>>().inner().clone();
    // A drive that sleeps takes seconds to answer.
    let done = tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "windows")]
        if let Some(folder) = pc::pick_folder(over, "Choose where the backup goes")? {
            home.backup.choose(Some(&folder))?;
        }
        Ok(home.backup.told())
    });
    done.await.map_err(|_| "The backup stopped part way.".to_string())?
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
    // The keys under ATLAS's picture in the taskbar do what those of a keyboard do.
    #[cfg(target_os = "windows")]
    pc::when_pressed({
        let press = press.clone();
        move |pressed| {
            let _ = press.send((pressed, std::time::Instant::now()));
        }
    });
    let there = app.handle().clone();
    std::thread::spawn(move || {
        for (pressed, came) in presses {
            let home = there.state::<Arc<Home>>();
            #[cfg(not(target_os = "windows"))]
            let _ = came;
            #[cfg(target_os = "windows")]
            let Some(pressed) = hears.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).meant(pressed, home.playing.goes(), came) else { continue };
            // Under a video Windows was told that the song stands, so of its one key for Play and Pause it always makes Play.
            #[cfg(target_os = "windows")]
            let pressed = if pressed == system::Press::Play && home.is_video_on() { system::Press::Toggle } else { pressed };
            // The song stands still under a video, and is to stay so.
            if let Some(words) = pressed.for_video().filter(|_| home.is_video_on()) {
                let _ = there.emit("system-press", words);
                continue;
            }
            home.playing.pressed(pressed);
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
    // Windows' taskbar has keys of its own, so there the rest goes on without them.
    let mut controls = match controls {
        Ok(controls) => Some(controls),
        Err(why) => {
            eprintln!("The system's media controls could not be had, so the app runs without them: {why}");
            if !cfg!(target_os = "windows") {
                return;
            }
            None
        }
    };
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        let mut watch = system::Watch::new();
        // When the cover is fetched, and the one the controls were last given: the address of the file it is in, and the file.
        let (mut asks, mut cover) = (system::Cover::default(), (String::new(), None::<PathBuf>));
        // The song whose cover Windows' panel was last given, which takes it from here and not from the library.
        #[cfg(target_os = "windows")]
        let mut told = None;
        // The keys in the taskbar, as they are.
        #[cfg(target_os = "windows")]
        let mut keys = None;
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
            #[cfg(target_os = "windows")]
            {
                let home = handle.state::<Arc<Home>>();
                let now = audio_probe::taskbar::keys(&home.playing.stands(), home.is_video_on().then(|| FILM_GOES.load(std::sync::atomic::Ordering::SeqCst)));
                if keys.as_ref() != Some(&now) {
                    if let Some(window) = handle.get_webview_window("main") {
                        pc::keys(&window, now.clone());
                    }
                    keys = Some(now);
                }
            }
            let Some(controls) = controls.as_mut() else { continue };
            let (queue, deck) = handle.state::<Arc<Home>>().for_controls();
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
                    if asks.asks(&song, handle.state::<Arc<Home>>().is_line_up(), std::time::Instant::now()) {
                        let file = cover_file(&handle, &song.cover);
                        asks.came(file.is_some(), std::time::Instant::now());
                        cover = (file.as_deref().and_then(address).unwrap_or_default(), file);
                    }
                    #[cfg(target_os = "windows")]
                    {
                        pictured = Some((song.title.clone(), song.artist.clone(), song.album.clone(), song.id.clone(), song.length, cover.1.clone()));
                    }
                    let seconds = |seconds: f64| std::time::Duration::try_from_secs_f64(seconds).unwrap_or_default();
                    playwire::PlaybackState {
                        track: Some(playwire::Track {
                            id: song.id,
                            title: song.title,
                            artists: if song.artist.is_empty() { Vec::new() } else { vec![song.artist] },
                            album: song.album,
                            artwork_url: cover.0.clone(),
                            url: String::new(),
                        }),
                        // For Windows as a press finds it: it makes Play or Pause of its one key by this.
                        playing: if cfg!(target_os = "windows") { handle.state::<Arc<Home>>().playing.goes() } else { song.playing },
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
                            let shown = told.as_ref().map(|(title, artist, album, ..)| pc::Shown { title, artist, album, cover: cover.1.as_deref() });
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
    // The id as it stands in an address: every mark that means something there is written out of the way.
    let id: String = cover.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect();
    let answer = app.state::<Arc<Home>>().media(&format!("/cover/{id}/400"), None);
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

/// The file in which it is kept how a window was left, for the next time the app runs.
fn window_file(app: &tauri::AppHandle, name: &str) -> Result<PathBuf, String> {
    let folder = app.path().app_config_dir().map_err(|why| format!("The app's settings folder could not be found: {why}."))?;
    Ok(folder.join(name))
}

fn keep_window(app: &tauri::AppHandle, name: &str, words: &str) {
    let kept = window_file(app, name).and_then(|file| {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
        }
        std::fs::write(&file, words).map_err(|why| why.to_string())
    });
    if let Err(why) = kept {
        eprintln!("Where a window stands could not be kept for next time, in {name}: {why}");
    }
}

fn kept_window(app: &tauri::AppHandle, name: &str) -> Option<String> {
    window_file(app, name).ok().and_then(|file| std::fs::read_to_string(file).ok())
}

const MINI_LEFT: &str = "mini.json";

fn keep_mini(app: &tauri::AppHandle) {
    let left = *app.state::<Mini>().left();
    keep_window(app, MINI_LEFT, &left.keep());
}

/// The large window on Windows: how it stands, and how that was last kept (`audio_probe::place`).
#[cfg(target_os = "windows")]
#[derive(Default)]
struct Large(Mutex<(Option<Place>, Option<Place>)>);

#[cfg(target_os = "windows")]
impl Large {
    fn lock(&self) -> std::sync::MutexGuard<'_, (Option<Place>, Option<Place>)> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(target_os = "windows")]
const LARGE_LEFT: &str = "window.json";

/// Opens it where it was left. It is not on show yet.
#[cfg(target_os = "windows")]
fn open_large(app: &tauri::App) -> tauri::Result<()> {
    let app = app.handle();
    let Some(config) = app.config().app.windows.iter().find(|window| window.label == "main") else { return Ok(()) };
    let place = kept_window(app, LARGE_LEFT).and_then(|words| Place::read(&words));
    *app.state::<Large>().lock() = (place, place);
    let screens: Vec<mini::Screen> = app.available_monitors().unwrap_or_default().iter().map(screen).collect();
    let usual = app.primary_monitor().ok().flatten().map(|monitor| screen(&monitor)).and_then(|usual| screens.iter().position(|one| *one == usual));
    let window = tauri::WebviewWindowBuilder::from_config(app, config)?.visible(false);
    // Made in the corner of the screen it goes to, for that one's scale, and then put in its place in dots, as the mini player is.
    let window = match place.and_then(|place| place.opens(&screens, usual)) {
        Some((on, (x, y), (wide, high))) => {
            let window = window.position(on.corner().0, on.corner().1).inner_size(wide, high).build()?;
            let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
            let _ = window.set_size(tauri::LogicalSize::new(wide, high));
            window
        }
        None => window.build()?,
    };
    if place.is_some_and(|place| place.large) {
        let _ = window.maximize();
    }
    Ok(())
}

/// It was moved, or is as large as it is now. Not while it is shrunk to the taskbar, has the whole screen or is out of sight: it
/// comes back from that as it was.
#[cfg(target_os = "windows")]
fn large_stands(window: &tauri::Window) {
    if !window.is_visible().unwrap_or(false) || window.is_minimized().unwrap_or(true) || window.is_fullscreen().unwrap_or(true) {
        return;
    }
    let (fills, on) = (pc::fills(window), window.current_monitor().ok().flatten().map(|monitor| screen(&monitor)));
    let (Ok(at), Ok(size), Ok(scale)) = (window.outer_position(), window.inner_size(), window.scale_factor()) else { return };
    let large = window.app_handle().state::<Large>();
    let now = &mut large.lock().0;
    if !fills {
        *now = Some(Place { at: at.to_logical::<f64>(1.0).into(), size: size.to_logical::<f64>(scale).into(), large: false });
    } else if let (Some(place), Some(on)) = (now, on) {
        place.fills(&on);
    }
}

/// Keeps how it stands when that is news: at the end, and each time another window comes to the front or this one does. Windows
/// may be shut down without asking.
#[cfg(target_os = "windows")]
fn keep_large(app: &tauri::AppHandle) {
    let large = app.state::<Large>();
    let now = {
        let mut large = large.lock();
        if large.0 == large.1 {
            return;
        }
        large.1 = large.0;
        large.0
    };
    if let Some(now) = now {
        keep_window(app, LARGE_LEFT, &now.keep());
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
        // The browser's own keys stay off, as on the large one: F5 would load the page anew.
        let mut window = window.scroll_bar_style(tauri::webview::ScrollBarStyle::FluentOverlay).browser_accelerator_keys(false).shadow(false);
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
    {
        pc::round_corners(&window);
        pc::stands_up(&window);
    }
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
    #[cfg(target_os = "windows")]
    if window.label() == "main" {
        match event {
            tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => large_stands(window),
            tauri::WindowEvent::Focused(_) => keep_large(app),
            _ => {}
        }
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
    // the system's buttons stay. And the window is made further down, where it was left (`open_large`).
    #[cfg(target_os = "windows")]
    for window in &mut context.config_mut().app.windows {
        (window.decorations, window.create) = (false, false);
    }
    let first = audio_probe::started::first(&context.config().identifier);
    let watch = update::serve(&mut context);
    let app = tauri::Builder::default()
        .manage(watch)
        .manage(Across::default())
        .manage(FirstRun(first))
        .manage(Mini::default());
    #[cfg(target_os = "windows")]
    let app = app.manage(Large::default());
    let app = app
        .setup(|app| {
            // It is there before the page can ask for it: nothing is answered until this is through. It opens no device until a song
            // is played.
            let home = make_home(app);
            app.manage(home.clone());
            if let Some(words) = kept_window(app.handle(), MINI_LEFT) {
                *app.state::<Mini>().left() = mini::Left::read(&words);
            }
            #[cfg(target_os = "windows")]
            open_large(app)?;
            if let Err(why) = start_connect(app, &home) {
                eprintln!("The other devices can't be seen: {why}");
            }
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
                pc::stands_up(&window);
                // The taskbar shows it, and there may be two: ATLAS and ATLAS Canary.
                window.set_title(app.config().product_name.as_deref().unwrap_or("ATLAS"))?;
                window.show()?;
                let _ = window.set_focus();
                let page: &tauri::Webview = window.as_ref();
                let _ = page.set_focus();
                large_stands(&page.window());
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
        .invoke_handler(|invoke| {
            if NAMES.contains(&invoke.message.command()) {
                answers(invoke);
                return true;
            }
            let own: fn(tauri::ipc::Invoke) -> bool = tauri::generate_handler![
                cover_bytes,
                video_shown,
                pick_file,
                pick_bytes,
                badge,
                first_run,
                backup_pick,
                update::update,
                update::update_show,
                update::update_alive,
                update::update_check,
                update::update_key,
                update::update_restart,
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
            ];
            own(invoke)
        })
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
            let home = context.app_handle().state::<Arc<Home>>().inner().clone();
            let path = request.uri().path().to_string();
            if picks::is_pick(&path) {
                responder.respond(respond(home.picks.answer(&path)));
                return;
            }
            let range = request.headers().get(http::header::RANGE).and_then(|value| value.to_str().ok()).map(str::to_string);
            std::thread::spawn(move || responder.respond(respond(home.media(&path, range.as_deref()))));
        });
    let app = app.build(context).unwrap_or_else(|why| {
        eprintln!("Atlas could not start: {why}");
        std::process::exit(1);
    });
    app.run(|app, event| {
        if matches!(event, tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit) {
            if let Err(why) = app.state::<Arc<Home>>().save() {
                eprintln!("{why}");
            }
        }
        // A press on the app in the Dock, with the large window closed and the mini player open.
        #[cfg(target_os = "macos")]
        if matches!(event, tauri::RunEvent::Reopen { .. }) && app.get_webview_window("main").is_some_and(|window| !window.is_visible().unwrap_or(true)) {
            to_front(app);
        }
        if matches!(event, tauri::RunEvent::Exit) {
            app.state::<Arc<Home>>().connect_bye();
            if app.get_webview_window(MINI).is_some() {
                keep_mini(app);
            }
            #[cfg(target_os = "windows")]
            keep_large(app);
            update::close(app);
        }
    });
}
