//! The Mac's app gets its own updates (`audio_probe::updates` finds, checks and keeps them). Here is what the Mac has to do
//! with them: unpack a new app, see that it is whole, ours and starts, and put it in this one's place when this one closes.
//!
//! - What is new was signed on the NAS, and says which commit it was built from. The app also has to be signed by the team
//!   that signed this one, so that the keychain takes it for the same app.
//! - A new app that starts twice and never says that it works gives way to the one before it (`goes_back`), and is not
//!   fetched again.
//!
//! An iPhone's app can't do any of this, and never calls `Home::keep_itself`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use audio_probe::account::Vault;
use audio_probe::updates::{self, Channel, Feed, Spare, Trouble, Updates};
use serde_json::{Value as Json, json};

use crate::home::{Home, lock};

pub const GITHUB: &str = "https://api.github.com";
const REPOSITORY: &str = "joekia/atlas";
/// The entry in the keychain with the key that reads that repository.
const KEY: &str = "GitHub updates";
/// The public half of the key that signs updates on the NAS.
pub const SIGNED_BY: &str = include_str!("../../app/update-key.pub");
/// A new app that is started with this ends at once: so it is known that it starts.
pub const STARTS: &str = "--starts";
const STARTING: Duration = Duration::from_secs(30);
/// How long it is from one look to the next. A look also comes when the app comes to the front.
const REST: Duration = Duration::from_secs(15 * 60);
const AFTER_TROUBLE: Duration = Duration::from_secs(5 * 60);

/// The app that is to be kept up to date.
#[derive(Debug, Clone)]
pub struct Itself {
    /// "local.atlas.swift", or Canary's.
    pub app: String,
    /// The commit it was built from, and when that was written, in milliseconds since 1970.
    pub commit: String,
    pub written: Option<u64>,
    /// Where it stands: "/Applications/ATLAS.app".
    pub bundle: PathBuf,
    /// Where updates are, and who signs them. A trial has its own.
    pub github: String,
    pub signed_by: String,
}

pub(crate) struct Upkeep {
    itself: Itself,
    updates: Updates,
    dir: PathBuf,
    key: Mutex<Option<String>>,
    wanted: Mutex<bool>,
    wake: Condvar,
    closed: AtomicBool,
}

fn folder(settings: &Path) -> PathBuf {
    settings.join("updates")
}

/// The commit an app was built from, as `swift/build-app.sh` writes it into it.
fn commit_of(bundle: &Path) -> Option<String> {
    fs::read_to_string(bundle.join("Contents/Resources/commit.txt")).ok().map(|text| text.trim().to_string())
}

/// Called first thing when the app starts. True when this app was put in place by an update and never got as far as saying that
/// it works: the one before it stands in its place again and opens once this one is gone, which is to end now.
pub fn goes_back(settings: &Path, commit: &str, bundle: &Path) -> bool {
    let dir = folder(settings);
    if !updates::first_runs(&dir, commit) {
        return false;
    }
    Updates::give_up_app(&dir, commit);
    match updates::exchange(bundle, &updates::spare(&dir, Spare::Before), &updates::spare(&dir, Spare::Broken)) {
        Ok(()) => {
            open_after_this(bundle);
            true
        }
        Err(why) => {
            eprintln!("update: {why}");
            false
        }
    }
}

/// Runs one of the Mac's own tools, and gives what it said.
fn tool(program: &str, arguments: &[&std::ffi::OsStr]) -> Result<String, String> {
    let done = Command::new(program).args(arguments).output().map_err(|why| format!("{program} could not be run: {why}"))?;
    if done.status.success() { Ok(String::from_utf8_lossy(&done.stdout).trim().to_string()) } else { Err(String::from_utf8_lossy(&done.stderr).trim().to_string()) }
}

/// What an app's Info.plist says by this name.
fn about(bundle: &Path, name: &str) -> Result<String, String> {
    tool("/usr/bin/plutil", &["-extract".as_ref(), name.as_ref(), "raw".as_ref(), "-o".as_ref(), "-".as_ref(), bundle.join("Contents/Info.plist").as_ref()])
}

/// The team that signed an app. None when it is signed with no name.
fn team(bundle: &Path) -> Option<String> {
    let done = Command::new("/usr/bin/codesign").arg("-dv").arg(bundle).output().ok()?;
    let said = String::from_utf8_lossy(&done.stderr).to_string();
    let team = said.lines().find_map(|line| line.strip_prefix("TeamIdentifier="))?.trim();
    (!team.is_empty() && team.bytes().all(|byte| byte.is_ascii_alphanumeric())).then(|| team.to_string())
}

/// Whether an app starts at all on this Mac. One that does not could never bring back the one before it.
fn starts(bundle: &Path) -> Result<(), String> {
    let not = "A new version is here, but it does not start on this Mac. ATLAS stays as it is.";
    let program = bundle.join("Contents/MacOS").join(about(bundle, "CFBundleExecutable")?);
    let mut new = Command::new(program).arg(STARTS).spawn().map_err(|_| not.to_string())?;
    let began = Instant::now();
    loop {
        match new.try_wait() {
            Ok(Some(how)) => return if how.success() { Ok(()) } else { Err(not.to_string()) },
            Ok(None) if began.elapsed() < STARTING => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = new.kill();
                let _ = new.wait();
                return Err(not.to_string());
            }
        }
    }
}

/// Opens the app at `bundle` once this one is gone.
fn open_after_this(bundle: &Path) {
    let waits = "while /bin/kill -0 \"$1\" 2>/dev/null; do /bin/sleep 0.1; done; /usr/bin/open \"$2\"";
    if let Err(why) = Command::new("/bin/sh").args(["-c", waits, "sh", &std::process::id().to_string()]).arg(bundle).spawn() {
        eprintln!("update: the app could not be opened again: {why}");
    }
}

impl Upkeep {
    /// Unpacks a new app beside this one's updates, and has the Mac look it over.
    fn unpack(&self, zip: &Path, commit: &str) -> Result<PathBuf, String> {
        let bundle = &self.itself.bundle;
        if bundle.to_string_lossy().contains("/AppTranslocation/") {
            return Err("A new version is here. Close ATLAS, move it to the Applications folder in Finder and open it there. Then it can be updated.".to_string());
        }
        let ready = updates::spare(&self.dir, Spare::New);
        let folder = ready.with_file_name("unpacked");
        let not_unpacked = |why: std::io::Error| format!("The new version could not be unpacked: {}.", why.kind());
        for old in [&ready, &folder] {
            let _ = fs::remove_dir_all(old);
        }
        fs::create_dir_all(&folder).map_err(not_unpacked)?;
        tool("/usr/bin/ditto", &["-x".as_ref(), "-k".as_ref(), zip.as_ref(), folder.as_ref()]).map_err(|why| format!("The new version could not be unpacked: {why}"))?;
        let app = fs::read_dir(&folder).map_err(not_unpacked)?.flatten().map(|one| one.path()).find(|path| path.extension().is_some_and(|kind| kind == "app"));
        let app = app.ok_or("The new version is not whole, and was left out.")?;
        let whose = format!("=identifier \"{}\"{}", self.itself.app, team(bundle).map(|team| format!(" and anchor apple generic and certificate leaf[subject.OU] = \"{team}\"")).unwrap_or_default());
        tool("/usr/bin/codesign", &["--verify".as_ref(), "--deep".as_ref(), "--strict".as_ref(), "-R".as_ref(), whose.as_ref(), app.as_ref()])
            .map_err(|why| format!("The new version is not whole or not ours, and was left out: {why}"))?;
        if commit_of(&app).as_deref() != Some(commit) {
            return Err("The new version is not the one that was published, and was left out.".to_string());
        }
        starts(&app)?;
        // Looked at under its own name, and kept under one that nobody can open.
        fs::rename(&app, &ready).map_err(not_unpacked)?;
        let _ = fs::remove_dir_all(&folder);
        Ok(ready)
    }

    fn told(&self) -> Json {
        let mut told = self.updates.told(lock(&self.key).is_some());
        told["commit"] = self.itself.commit.as_str().into();
        // Which version the new app is, for one that is ready.
        told["version"] = self.updates.ready().and_then(|(app, _)| about(&app, "CFBundleShortVersionString").ok()).into();
        told
    }

    fn look_now(&self) {
        *lock(&self.wanted) = true;
        self.wake.notify_all();
    }

    fn rest(&self, time: Duration) {
        let mut wanted = self.wake.wait_timeout_while(lock(&self.wanted), time, |wanted| !*wanted).map_or_else(|poisoned| poisoned.into_inner().0, |woken| woken.0);
        *wanted = false;
    }

    /// One look, with all that follows from it. Gives how long to rest, and whether a press may cut that short.
    fn look(&self, tell: &dyn Fn()) -> (Duration, bool) {
        let feed = lock(&self.key).clone().and_then(|key| Feed::new(&self.itself.github, REPOSITORY, &key));
        let looked = feed.map(|feed| self.updates.look(&feed, tell));
        if let Some(arrived) = self.updates.arrived() {
            let unpacked = self.unpack(&arrived.zip, &arrived.native);
            let failed = unpacked.is_err();
            self.updates.unpacked(unpacked);
            tell();
            if failed {
                // The disk may be full. It is said until it is tried again.
                self.updates.ask_anew();
                return (AFTER_TROUBLE, true);
            }
        }
        match looked {
            Some(Err(Trouble::Busy(seconds))) => (updates::rest(false, Some(&Trouble::Busy(seconds))), false),
            Some(Err(_)) => (AFTER_TROUBLE, true),
            _ => {
                tell();
                (REST, true)
            }
        }
    }
}

impl Home {
    /// Has the app keep itself up to date from now on. For an installed app: a run from the source code has no commit.
    pub fn keep_itself(self: &Arc<Self>, itself: Itself) {
        let dir = folder(&self.parts.places.settings);
        let key = updates::public_key(&itself.signed_by).unwrap_or_default();
        let updates = Updates::open(Channel::of(&itself.app), Some(&itself.commit), &key, &dir, Box::new(|_| None)).written_at(itself.written);
        if self.upkeep.set(Upkeep { itself, updates, dir, key: Mutex::default(), wanted: Mutex::default(), wake: Condvar::new(), closed: AtomicBool::new(false) }).is_err() {
            return;
        }
        let weak = Arc::downgrade(self);
        std::thread::spawn(move || {
            // The Mac may ask the person whether the app may read this, and waits here for the answer.
            if let Some(home) = weak.upgrade()
                && let Some(upkeep) = home.upkeep.get()
            {
                match home.keys.password(KEY) {
                    Ok(key) => *lock(&upkeep.key) = key,
                    Err(why) => eprintln!("update: the key for GitHub could not be read from the keychain: {why}"),
                }
            }
            loop {
                let Some(home) = weak.upgrade() else { return };
                let Some(upkeep) = home.upkeep.get() else { return };
                if upkeep.closed.load(Ordering::SeqCst) {
                    return;
                }
                let (time, may_be_cut_short) = upkeep.look(&|| home.parts.tell("update", &upkeep.told()));
                if may_be_cut_short {
                    upkeep.rest(time);
                } else {
                    std::thread::sleep(time);
                }
            }
        });
    }

    /// How updates stand (`Updates::told`), for the settings.
    pub(crate) fn update_told(&self) -> Json {
        self.upkeep.get().map_or_else(|| json!({"state": "source"}), Upkeep::told)
    }

    pub(crate) fn update_check(&self) -> Json {
        if let Some(upkeep) = self.upkeep.get() {
            upkeep.look_now();
        }
        Json::Null
    }

    /// Keeps the key for GitHub in the keychain, or with nothing in it removes the one that is there. Nobody gets it back.
    pub(crate) fn update_key(&self, key: &str) -> Result<Json, String> {
        let upkeep = self.upkeep.get().ok_or("This copy of ATLAS does not update itself.")?;
        let key = key.trim();
        if key.is_empty() {
            self.keys.forget(KEY)?;
            *lock(&upkeep.key) = None;
        } else {
            Feed::new(&upkeep.itself.github, REPOSITORY, key).ok_or("That is not a GitHub key. It starts with github_pat_ and has no spaces.")?;
            self.keys.keep(KEY, key).map_err(|why| format!("The key could not be put in the keychain: {why}"))?;
            *lock(&upkeep.key) = Some(key.to_string());
        }
        // What the last look came to was with another key.
        upkeep.updates.ask_anew();
        upkeep.look_now();
        Ok(upkeep.told())
    }

    /// This app works: it is far enough to show its window. The one before it is no longer waited for.
    pub fn update_alive(&self) {
        if let Some(upkeep) = self.upkeep.get() {
            upkeep.updates.alive();
        }
    }

    /// The last thing the app does. A new app that is ready takes its place, and with `again` the app that is there then opens.
    pub fn update_close(&self, again: bool) {
        let Some(upkeep) = self.upkeep.get() else { return };
        if upkeep.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        let bundle = &upkeep.itself.bundle;
        // Only this very app gives up its place: another may have been put there by hand since.
        if let Some((new, commit)) = upkeep.updates.ready().filter(|_| commit_of(bundle).as_deref() == Some(&upkeep.itself.commit)) {
            match updates::exchange(bundle, &new, &updates::spare(&upkeep.dir, Spare::Before)) {
                Ok(()) => updates::watch_first_runs(&upkeep.dir, &commit),
                Err(why) => updates::note_failure(&upkeep.dir, &why),
            }
        }
        if again {
            open_after_this(bundle);
        }
    }
}
