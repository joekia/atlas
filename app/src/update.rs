//! Updates from GitHub, as far as they need the app, the keychain and the system. What an update is, whether it
//! is taken and what comes back when it is broken is in the engine (`audio_probe::updates`), and tested there.
//!
//! - The pages are served from here: the newest ones that were fetched, or the ones the app was built with.
//! - One thread looks for updates, and one minds that new pages say they work.
//! - A new app is unpacked with the system's own tools while this one runs, and takes its place as this one
//!   closes. Nothing here closes the app: that is a press on Restart, or the person.
//!
//! On the Mac the app is a folder, ATLAS.app. On Windows it is one file, ATLAS.exe, and "ATLAS Canary.exe" for the one that
//! gets what is new first (`Channel`).

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use audio_probe::account::Vault;
use audio_probe::browse::Json;
use audio_probe::keys;
use audio_probe::updates::{self, Channel, Feed, Spare, Trouble, Updates};
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};
use tauri::{Assets, Emitter, Manager, Wry};

const GITHUB: &str = "https://api.github.com";
const REPOSITORY: &str = "joekia/atlas";
/// The name the key is kept under in the keychain, beside the Navidrome password.
const KEY: &str = "GitHub updates";
/// The Rust side this app was built from. What packs the app sets it. A `cargo run` has none.
const NATIVE: Option<&str> = option_env!("ATLAS_NATIVE");
/// The public half of the key that signs updates. The other half is on the NAS and nowhere else.
const SIGNED_BY: &str = include_str!("../update-key.pub");

/// How long a page that is loaded again has to put back what was on show from what was saved.
const AGAIN: Duration = Duration::from_secs(10);

/// The app's pages: the ones that came with an update, or else the ones the app was built with.
struct Pages {
    built_in: Arc<dyn Assets<Wry>>,
    updates: Arc<Updates>,
}

impl Assets<Wry> for Pages {
    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        self.updates.page(key.as_ref()).map(Cow::Owned).or_else(|| self.built_in.get(key))
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        self.built_in.iter()
    }

    fn csp_hashes(&self, html_path: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        self.built_in.csp_hashes(html_path)
    }
}

/// Stands in for a moment while the real pages change hands.
struct Nothing;

impl Assets<Wry> for Nothing {
    fn get(&self, _: &AssetKey) -> Option<Cow<'_, [u8]>> {
        None
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        Box::new(std::iter::empty())
    }

    fn csp_hashes(&self, _: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        Box::new(std::iter::empty())
    }
}

/// What the app keeps of all this while it runs.
pub struct Watch {
    updates: Arc<Updates>,
    dir: PathBuf,
    key: Mutex<Option<String>>,
    /// True when a look is wanted now, and what wakes the thread that looks.
    wanted: Mutex<bool>,
    wake: Condvar,
    /// True when the app is to open again once it has closed.
    again: AtomicBool,
}

impl Watch {
    fn key(&self) -> Option<String> {
        self.key.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    fn set_key(&self, key: Option<String>) {
        *self.key.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = key;
    }

    /// Has the thread look now, and not when its rest is over.
    pub fn look_now(&self) {
        *self.wanted.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        self.wake.notify_all();
    }

    fn rest(&self, time: Duration) {
        let wanted = self.wanted.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut wanted = self.wake.wait_timeout_while(wanted, time, |wanted| !*wanted).map_or_else(|poisoned| poisoned.into_inner().0, |woken| woken.0);
        *wanted = false;
    }

    fn told(&self) -> Json {
        let mut told = self.updates.told(self.key().is_some());
        told["version"] = env!("CARGO_PKG_VERSION").into();
        told
    }
}

/// The folder updates are kept in. The window asks for its first page before Tauri can say where the app's
/// folders are, so this works it out the way Tauri does.
fn folder(identifier: &str) -> Option<PathBuf> {
    let home = if cfg!(target_os = "windows") { PathBuf::from(std::env::var_os("APPDATA")?) } else { PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support") };
    Some(home.join(identifier).join("updates"))
}

/// Has the app serve the newest pages it has. Called before the app is built.
pub fn serve(context: &mut tauri::Context<Wry>) -> Watch {
    let dir = folder(&context.config().identifier);
    let native = NATIVE.filter(|_| dir.is_some());
    let dir = dir.unwrap_or_default();
    // Not for a run from the source code: its updates folder is the installed app's.
    if native.is_some() {
        updates::hide_spares(&dir);
    }
    if native.is_some_and(|native| updates::first_runs(&dir, native)) {
        go_back(&dir, native.unwrap_or_default());
    }
    let built_in: Arc<dyn Assets<Wry>> = Arc::from(context.set_assets(Box::new(Nothing)));
    let own = built_in.clone();
    let updates = Arc::new(Updates::open(
        Channel::of(&context.config().identifier),
        native,
        &updates::public_key(SIGNED_BY).unwrap_or_default(),
        &dir,
        // Tauri adds marks of its own to the windows' pages as it builds them in. The update names a page as it is
        // in the repository, so that is the one to compare with.
        Box::new(move |name| match name {
            "index.html" => Some(include_bytes!("../ui/index.html").to_vec()),
            "mini.html" => Some(include_bytes!("../ui/mini.html").to_vec()),
            _ => own.get(&AssetKey::from(name)).map(Cow::into_owned),
        }),
    ));
    context.set_assets(Box::new(Pages { built_in, updates: updates.clone() }));
    Watch { updates, dir, key: Mutex::default(), wanted: Mutex::default(), wake: Condvar::new(), again: AtomicBool::new(false) }
}

fn tell(app: &tauri::AppHandle) {
    let _ = app.emit("update", app.state::<Watch>().told());
}

/// How long it is until a new app that could not be unpacked is tried again, on the Mac and on Windows.
const NEXT_TRY: Duration = Duration::from_secs(300);

/// Starts looking. A run from the source code does not: `git pull` brings its updates.
pub fn follow(app: &tauri::AppHandle) {
    if !app.state::<Watch>().updates.takes_updates() {
        return;
    }
    let minds = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if minds.state::<Watch>().updates.overdue(updates::PATIENCE) {
                eprintln!("update: the new pages did not say that they work. The ones before are back.");
                minds.state::<super::Session>().pages.saved_first(AGAIN);
                for window in minds.webview_windows().into_values() {
                    let _ = window.reload();
                }
            }
        }
    });
    let app = app.clone();
    std::thread::spawn(move || {
        let watch = app.state::<Watch>();
        // The Mac may ask the person whether the app may read this, and waits here for the answer.
        match keychain(&app).password(KEY) {
            Ok(key) => watch.set_key(key),
            Err(why) => eprintln!("update: the key for GitHub could not be read from the keychain: {why}"),
        }
        tell(&app);
        loop {
            let feed = watch.key().and_then(|key| Feed::new(GITHUB, REPOSITORY, &key));
            let looked = feed.map(|feed| watch.updates.look(&feed, &|| tell(&app)));
            if let Some(arrived) = watch.updates.arrived() {
                let unpacked = unpack(&watch.dir, &arrived.zip);
                // The disk may be full, or a virus scanner may hold a new file for a while. On both computers it is said until it
                // is tried again. Without that the next look would find nothing new, and this app would wait for its next start.
                let failed = unpacked.is_err();
                watch.updates.unpacked(unpacked);
                tell(&app);
                if failed {
                    watch.updates.ask_anew();
                    watch.rest(NEXT_TRY);
                    continue;
                }
            }
            if matches!(looked, Some(Ok(true))) {
                tell(&app);
            }
            let on_show = app.get_webview_window("main").is_some_and(|window| window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false));
            let trouble = looked.and_then(Result::err);
            let time = updates::rest(on_show, trouble.as_ref());
            if matches!(trouble, Some(Trouble::Busy(_))) {
                // GitHub asked to be left alone, so a press or a new window does not cut this short.
                std::thread::sleep(time);
            } else {
                watch.rest(time);
            }
        }
    });
}

fn keychain(app: &tauri::AppHandle) -> &'static super::Keys<super::Keychain> {
    super::keys(&app.config().identifier)
}

/// True for an app that was built to be installed, and not run from the source code.
pub fn packaged() -> bool {
    NATIVE.is_some()
}

/// How updates stand, for the settings.
#[tauri::command]
pub fn update(watch: tauri::State<'_, Watch>) -> Json {
    watch.told()
}

/// The page takes the new pages now: `{reload, sheets}`, or null when none wait. The mini player's is loaded again with
/// them, whatever is new: it has nothing to lose, and is told how things stand at once.
#[tauri::command]
pub fn update_show(app: tauri::AppHandle) -> Json {
    let shown = app.state::<Watch>().updates.show();
    if shown["reload"] == true {
        app.state::<super::Session>().pages.saved_first(AGAIN);
    }
    if let Some(mini) = app.get_webview_window(super::MINI).filter(|_| !shown.is_null()) {
        let _ = mini.reload();
    }
    shown
}

/// The page on show works.
#[tauri::command]
pub async fn update_alive(watch: tauri::State<'_, Watch>) -> Result<(), ()> {
    watch.updates.alive();
    Ok(())
}

#[tauri::command]
pub fn update_check(watch: tauri::State<'_, Watch>) {
    watch.look_now();
}

/// Keeps the key for GitHub in the keychain, or with nothing in it removes the one that is there. The page
/// never gets it back.
#[tauri::command]
pub async fn update_key(app: tauri::AppHandle, key: String) -> Result<Json, String> {
    let watch = app.state::<Watch>();
    let key = key.trim().to_string();
    let vault = keychain(&app);
    if key.is_empty() {
        vault.forget(KEY)?;
        watch.set_key(None);
    } else {
        Feed::new(GITHUB, REPOSITORY, &key).ok_or("That is not a GitHub key. It starts with github_pat_ and has no spaces.")?;
        vault.keep(KEY, &key).map_err(|why| format!("The key could not be put in {}: {why}", keys::KEPT_IN))?;
        watch.set_key(Some(key));
    }
    watch.look_now();
    Ok(watch.told())
}

/// Closes the app and opens it again, so that a new one that waits takes its place.
#[tauri::command]
pub fn update_restart(app: tauri::AppHandle) {
    app.state::<Watch>().again.store(true, Ordering::SeqCst);
    app.exit(0);
}

/// What the program is called on Windows, as ATLAS and as Canary. A new one of itself has the same name.
const PROGRAMS: [&str; 2] = ["ATLAS.exe", "ATLAS Canary.exe"];

/// The app itself, which another one can take the place of: /Applications/ATLAS.app, or ATLAS.exe where it was installed. None
/// when it does not run from there.
fn bundle() -> Option<PathBuf> {
    static BUNDLE: OnceLock<Option<PathBuf>> = OnceLock::new();
    // Asked once: after another app has taken its place, the path is no longer about this one.
    BUNDLE
        .get_or_init(|| {
            let program = std::env::current_exe().ok()?;
            if cfg!(target_os = "windows") {
                return PROGRAMS.iter().any(|name| program.file_name() == Some(name.as_ref())).then_some(program);
            }
            let bundle = program.ancestors().nth(3)?;
            (cfg!(target_os = "macos") && bundle.extension().is_some_and(|kind| kind == "app")).then(|| bundle.to_path_buf())
        })
        .clone()
}

/// Runs one of the Mac's own tools. The error is what it said.
#[cfg(not(target_os = "windows"))]
fn tool(program: &str, arguments: &[&std::ffi::OsStr]) -> Result<(), String> {
    let done = Command::new(program).args(arguments).output().map_err(|why| format!("{program} could not be run: {why}"))?;
    if done.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&done.stderr).trim().to_string()) }
}

/// Whether a new app starts at all on this PC. One that does not could never bring back the one before it. It is started as the
/// Mac's is when it is handed the keys (`hand_keys_to`), with none, and ends at once.
#[cfg(target_os = "windows")]
fn starts(app: &Path) -> bool {
    use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetErrorMode};
    // Windows would put a box on the screen when a part of it is missing, and wait for a press. What is started from here
    // has this from its start.
    let before = unsafe { SetErrorMode(SEM_FAILCRITICALERRORS) };
    let tried = keys::give(Command::new(app).arg(super::TAKE_KEYS), "{}", STARTING);
    unsafe { SetErrorMode(before) };
    tried.is_ok()
}

/// How long it gets for that. A virus scanner looks a new program over before its first run.
#[cfg(target_os = "windows")]
const STARTING: Duration = Duration::from_secs(30);

/// Unpacks a new app beside this one's updates, and sees whether it starts. What is in the file was signed on the NAS.
#[cfg(target_os = "windows")]
fn unpack(dir: &Path, zip: &Path) -> Result<PathBuf, String> {
    let own = bundle().ok_or("A new version is here, but this app does not run from an ATLAS.exe, so it can't be put in place.")?;
    let program = own.file_name().unwrap_or_default();
    let ready = updates::spare(dir, Spare::New);
    let folder = ready.with_file_name("unpacked");
    let not_unpacked = |why: std::io::Error| format!("The new version could not be unpacked: {}.", why.kind());
    let _ = std::fs::remove_file(&ready);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).map_err(not_unpacked)?;
    // Windows' own, which reads zip files too. By its full name: another "tar" may come first. It can't read every letter that
    // may be in a person's name, and so in a path: it is started in the folder, and finds the file beside it.
    let beside = folder.join("new.zip");
    std::fs::copy(zip, &beside).map_err(not_unpacked)?;
    let tar = Path::new(&std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\tar.exe");
    let mut asked = Command::new(&tar);
    // Windows would open a black window for it.
    std::os::windows::process::CommandExt::creation_flags(&mut asked, 0x0800_0000); // CREATE_NO_WINDOW
    // The program alone, for that is what takes this one's place. If it needs something beside it, it is to fail here.
    let done = asked.current_dir(&folder).args(["-xf", "new.zip"]).arg(program).output().map_err(|why| format!("The new version could not be unpacked: {} could not be run: {why}", tar.display()))?;
    if !done.status.success() {
        return Err(format!("The new version could not be unpacked: {}", String::from_utf8_lossy(&done.stderr).trim()));
    }
    let app = folder.join(program);
    let mut first = [0; 2];
    let read = std::fs::File::open(&app).and_then(|mut file| std::io::Read::read_exact(&mut file, &mut first));
    if read.is_err() || first != *b"MZ" {
        return Err("The new version is not whole, and was left out.".to_string());
    }
    if !starts(&app) {
        return Err("A new version is here, but it does not start on this PC. ATLAS stays as it is.".to_string());
    }
    std::fs::rename(&app, &ready).map_err(not_unpacked)?;
    let _ = std::fs::remove_dir_all(&folder);
    Ok(ready)
}

/// Unpacks a new app beside this one's updates, and has the Mac check that it is whole.
#[cfg(not(target_os = "windows"))]
fn unpack(dir: &Path, zip: &Path) -> Result<PathBuf, String> {
    let bundle = bundle().ok_or("A new version is here, but this app does not run from an ATLAS.app, so it can't be put in place.")?;
    if bundle.to_string_lossy().contains("/AppTranslocation/") {
        return Err("A new version is here. Close ATLAS, move it to the Applications folder in Finder and open it there. Then it can be updated.".to_string());
    }
    let ready = updates::spare(dir, Spare::New);
    let folder = ready.with_file_name("unpacked");
    let not_unpacked = |why: std::io::Error| format!("The new version could not be unpacked: {}.", why.kind());
    for old in [&ready, &folder] {
        let _ = std::fs::remove_dir_all(old);
    }
    std::fs::create_dir_all(&folder).map_err(not_unpacked)?;
    tool("/usr/bin/ditto", &["-x".as_ref(), "-k".as_ref(), zip.as_ref(), folder.as_ref()]).map_err(|why| format!("The new version could not be unpacked: {why}"))?;
    let app = folder.join("ATLAS.app");
    tool("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), app.as_ref()]).map_err(|why| format!("The new version is not whole, and was left out: {why}"))?;
    // Checked under its own name, and kept under one that nobody can open.
    std::fs::rename(&app, &ready).map_err(not_unpacked)?;
    let _ = std::fs::remove_dir_all(&folder);
    Ok(ready)
}

/// The last thing the app does. A new app that is ready takes its place, and opens when that was asked for.
pub fn close(app: &tauri::AppHandle) {
    let watch = app.state::<Watch>();
    let Some(bundle) = bundle() else { return };
    if let Some((new, native)) = watch.updates.ready() {
        match updates::exchange(&bundle, &new, &updates::spare(&watch.dir, Spare::Before)) {
            Ok(()) => {
                updates::watch_first_runs(&watch.dir, &native);
                if let Err(why) = hand_keys_to(&app.config().identifier, &bundle) {
                    eprintln!("update: the Mac will ask about the keychain, because {why}");
                }
            }
            Err(why) => updates::note_failure(&watch.dir, &why),
        }
    }
    if watch.again.load(Ordering::SeqCst) {
        open_after_this(&bundle);
    }
}

/// On Windows every app of the same person can read what this one kept, so there is nothing to hand over.
#[cfg(target_os = "windows")]
fn hand_keys_to(_: &str, _: &Path) -> Result<(), String> {
    Ok(())
}

/// How long the new app gets to file the sign-in as its own. The Mac looks a new program over before its first run.
#[cfg(not(target_os = "windows"))]
const FILING: Duration = Duration::from_secs(10);

/// Hands the sign-in and the key for GitHub to the new app, which is in its place but does not run yet. Without
/// this the Mac would ask for the login password at its first start (`audio_probe::keys` says why).
#[cfg(not(target_os = "windows"))]
fn hand_keys_to(service: &str, bundle: &Path) -> Result<(), String> {
    // An app that does not know the word would open its window.
    let about = std::fs::read_to_string(bundle.join("Contents/Info.plist")).unwrap_or_default();
    if !about.contains("<key>AtlasTakesKeys</key><true/>") {
        return Err("this version does not take it over".to_string());
    }
    super::keys(service).hand_on(|words| keys::give(Command::new(bundle.join("Contents/MacOS/ATLAS")).arg(super::TAKE_KEYS), words, FILING))
}

/// Opens the app at `bundle` once this one is gone. It waits for that itself (`pc::after`): two at once would share one
/// browser, and that refuses a second one that wants other switches.
#[cfg(target_os = "windows")]
fn open_after_this(bundle: &Path) {
    if let Err(why) = Command::new(bundle).args([super::pc::AFTER, &std::process::id().to_string()]).spawn() {
        eprintln!("update: the app could not be opened again: {why}");
    }
}

/// Opens the app at `bundle` once this one is gone.
#[cfg(not(target_os = "windows"))]
fn open_after_this(bundle: &Path) {
    let waits = "while /bin/kill -0 \"$1\" 2>/dev/null; do /bin/sleep 0.1; done; /usr/bin/open \"$2\"";
    let started = Command::new("/bin/sh").args(["-c", waits, "sh", &std::process::id().to_string()]).arg(bundle).spawn();
    if let Err(why) = started {
        eprintln!("update: the app could not be opened again: {why}");
    }
}

/// This app was put in place by an update and never got as far as a page that works. The one before it comes
/// back, and this one is not fetched again.
fn go_back(dir: &Path, native: &str) {
    let Some(bundle) = bundle() else { return };
    Updates::give_up_app(dir, native);
    match updates::exchange(&bundle, &updates::way_back(dir), &updates::spare(dir, Spare::Broken)) {
        Ok(()) => {
            open_after_this(&bundle);
            std::process::exit(0);
        }
        Err(why) => eprintln!("update: {why}"),
    }
}
