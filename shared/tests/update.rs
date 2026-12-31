//! The Mac's app puts a new one in its own place, and the one before comes back when the new one does not work. The apps are
//! small ones made here, GitHub is a pretend one on this machine, and the key that signs is made for the test.
#![cfg(target_os = "macos")]

#[path = "../../engine/tests/common/mod.rs"]
mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use atlas_shared::update::{Itself, goes_back};
use atlas_shared::{Home, Locker, Places};
use audio_probe::updates::sum;
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use common::{FakeNavidrome, Reply};
use serde_json::json;

#[derive(Default)]
struct Chain(Mutex<BTreeMap<String, String>>);

impl Locker for Chain {
    fn peek(&self, account: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(account).cloned())
    }
    fn read(&self, account: &str) -> Result<Option<String>, String> {
        self.peek(account)
    }
    fn write(&self, account: &str, secret: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(account.into(), secret.into());
        Ok(())
    }
    fn remove(&self, account: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(account);
        Ok(())
    }
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(program: &str, arguments: &[&str]) {
    let done = Command::new(program).args(arguments).output().unwrap();
    assert!(done.status.success(), "{program}: {}", String::from_utf8_lossy(&done.stderr));
}

/// An app that does nothing, and ends with `ends` when it is only asked whether it starts.
fn an_app(at: &Path, identifier: &str, commit: &str, ends: i32) {
    let inside = at.join("Contents");
    fs::create_dir_all(inside.join("MacOS")).unwrap();
    fs::create_dir_all(inside.join("Resources")).unwrap();
    fs::write(inside.join("Resources/commit.txt"), format!("{commit}\n")).unwrap();
    fs::write(inside.join("Info.plist"), format!(r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>{identifier}</string><key>CFBundleExecutable</key><string>ATLAS</string><key>CFBundleShortVersionString</key><string>0.{}</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>"#, commit.trim_start_matches("c-"))).unwrap();
    let code = inside.join("one.c");
    fs::write(&code, format!("int main(void) {{ return {ends}; }}")).unwrap();
    run("/usr/bin/cc", &["-o", inside.join("MacOS/ATLAS").to_str().unwrap(), code.to_str().unwrap()]);
    fs::remove_file(code).unwrap();
    run("/usr/bin/codesign", &["--force", "--sign", "-", at.to_str().unwrap()]);
}

fn commit(at: &Path) -> String {
    fs::read_to_string(at.join("Contents/Resources/commit.txt")).unwrap().trim().to_string()
}

struct World {
    folder: Folder,
    files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    github: FakeNavidrome,
    pair: Ed25519KeyPair,
}

const APP: &str = "local.atlas.swift";

impl World {
    fn new(name: &str) -> World {
        let folder = Folder(std::env::temp_dir().join(format!("atlas-update-{name}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&folder.0);
        let files = Arc::new(Mutex::new(BTreeMap::<String, Vec<u8>>::new()));
        let held = files.clone();
        let github = FakeNavidrome::start(move |call| {
            let path = format!("{}/{}", call.param("ref").unwrap(), call.path.strip_prefix("/repos/joekia/atlas/contents/").unwrap());
            held.lock().unwrap().get(&path).map_or_else(|| Reply::page(404, "application/json", b"{}"), |bytes| Reply::page(200, "application/octet-stream", bytes))
        });
        let world = World { folder, files, github, pair: Ed25519KeyPair::generate().unwrap() };
        an_app(&world.place(), APP, "c-1", 0);
        world
    }

    fn place(&self) -> PathBuf {
        self.folder.0.join("Applications/ATLAS.app")
    }

    fn settings(&self) -> PathBuf {
        self.folder.0.join("settings")
    }

    /// Publishes a new app: what the NAS says it is, and what it is.
    fn publish(&self, number: u64, says: &str, identifier: &str, is: &str, ends: i32) {
        let (made, zip) = (self.folder.0.join(format!("made-{number}/ATLAS.app")), self.folder.0.join(format!("{number}.zip")));
        an_app(&made, identifier, is, ends);
        run("/usr/bin/ditto", &["-c", "-k", "--norsrc", "--noextattr", "--noacl", "--keepParent", made.to_str().unwrap(), zip.to_str().unwrap()]);
        let bytes = fs::read(zip).unwrap();
        let update = json!({"app": APP, "format": 1, "number": number, "made": "2026-12-28T12:00:00-05:00", "commit": says, "title": "", "native": says, "pages": {},
            "mac": {"branch": "mac", "path": "ATLAS.zip", "sha256": sum(&bytes)}})
        .to_string();
        let hex = |bytes: &[u8]| bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        let envelope = json!({"update": update, "signature": hex(self.pair.sign(update.as_bytes()).as_ref())}).to_string();
        let mut files = self.files.lock().unwrap();
        files.insert("mac/ATLAS.zip".into(), bytes);
        files.insert("mac/update.json".into(), envelope.into_bytes());
    }

    /// The app that stands in place, opened.
    fn open(&self) -> Arc<Home> {
        let places = Places { settings: self.settings(), cache: self.folder.0.join("cache"), client: "Atlas Swift".into(), version: "0.1".into() };
        let home = Home::silent(places, Box::new(Chain::default()), Box::new(|_, _| {}));
        let key: String = self.pair.public_key().as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        home.keep_itself(Itself { app: APP.into(), commit: commit(&self.place()), written: None, bundle: self.place(), github: self.github.base.clone(), signed_by: key });
        home.ask("update_key", json!({"key": "github_pat_11AB_x"})).unwrap();
        home
    }
}

fn until(home: &Arc<Home>, state: &str) -> serde_json::Value {
    let began = Instant::now();
    loop {
        let told = home.ask("update", json!({})).unwrap();
        // "current" is what it says before the first look too.
        if told["state"] == state && (state != "current" || !told["looked"].is_null()) {
            return told;
        }
        assert!(began.elapsed() < Duration::from_secs(20), "waited for {state}: {told}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_new_app_takes_this_ones_place_when_it_closes_and_gives_it_back_when_it_does_not_work() {
    let world = World::new("place");
    world.publish(1, "c-2", APP, "c-2", 0);
    let home = world.open();
    let told = until(&home, "app");
    assert_eq!((&told["version"], &told["newest"]["number"], &told["commit"]), (&json!("0.2"), &json!(1), &json!("c-1")));
    assert_eq!(commit(&world.place()), "c-1", "nothing changes while the app is open");
    home.update_close(false);
    home.update_close(false);
    assert_eq!(commit(&world.place()), "c-2");
    run("/usr/bin/codesign", &["--verify", "--deep", "--strict", world.place().to_str().unwrap()]);
    drop(home);

    // It starts and says that it works: from then on it may start as often as it likes.
    assert!(!goes_back(&world.settings(), "c-2", &world.place()));
    let home = world.open();
    home.update_alive();
    until(&home, "current");
    for _ in 0..5 {
        assert!(!goes_back(&world.settings(), "c-2", &world.place()));
    }

    // The next one never gets that far.
    world.publish(2, "c-3", APP, "c-3", 0);
    home.ask("update_check", json!({})).unwrap();
    until(&home, "app");
    home.update_close(false);
    assert_eq!(commit(&world.place()), "c-3");
    drop(home);
    assert_eq!([(); 2].map(|()| goes_back(&world.settings(), "c-3", &world.place())), [false, false]);
    // What opens the app again waits for this program to end, and then finds nothing: the folder is gone by then.
    assert!(goes_back(&world.settings(), "c-3", &world.place()));
    assert_eq!(commit(&world.place()), "c-2");
    // And it is not fetched again.
    let home = world.open();
    until(&home, "current");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(home.ask("update", json!({})).unwrap()["state"], "current");
    home.update_close(false);
    assert_eq!(commit(&world.place()), "c-2");
}

#[test]
fn an_app_that_is_not_what_was_published_or_does_not_start_is_left_out() {
    for (name, identifier, is, ends, why) in [
        ("other", "local.other", "c-2", 0, "not ours"),
        ("commit", APP, "c-9", 0, "not the one that was published"),
        ("broken", APP, "c-2", 3, "does not start on this Mac"),
    ] {
        let world = World::new(name);
        world.publish(1, "c-2", identifier, is, ends);
        let home = world.open();
        let told = until(&home, "trouble");
        assert!(told["why"].as_str().unwrap().contains(why), "{name}: {told}");
        home.update_close(false);
        assert_eq!(commit(&world.place()), "c-1", "{name}");
    }
}

#[test]
fn an_app_that_was_replaced_by_hand_while_it_was_open_does_not_touch_the_new_one() {
    let world = World::new("by-hand");
    world.publish(1, "c-2", APP, "c-2", 0);
    let home = world.open();
    until(&home, "app");
    fs::write(world.place().join("Contents/Resources/commit.txt"), "c-5").unwrap();
    home.update_close(false);
    assert_eq!(commit(&world.place()), "c-5");
}
