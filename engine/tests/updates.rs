//! Updates from GitHub: what is taken, what is left alone, and what comes back when something new is broken.
//! GitHub is a pretend one on this machine, and the key that signs is made for each test.
#![cfg(feature = "navidrome")]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio_probe::updates::{self, Bell, Channel, Computer, Feed, Spare, Trouble, Updates, exchange, first_runs, hide_spares, public_key, spare, sum, watch_first_runs, way_back};
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use common::{FakeNavidrome, Reply};
use serde_json::{Value, json};

/// Signed by the openssl program, as tools/publish.py has it done. The key was thrown away.
const OPENSSL_KEY: &str = "d2ccb8ed9417ae1b6c806bc19d8a014e25aafb9c982692f117c1a1b148d50076";
const OPENSSL_SIGNATURE: &str = "bec17806558bf3bf6b029f525e14cd2360d3d92e1d08f7b27f748d9ac76ae535f75c1d158f5cab02381825fadb37c44e3a8f3a8020a1d49daa94c1135cab330f";
const OPENSSL_UPDATE: &str = r#"{"app":"local.atlas.desktop","format":1,"number":7,"made":"2026-12-21T20:15:00-05:00","commit":"abc1234","title":"Made with openssl","native":"n1","pages":{"index.html":"fe26c59e91ac8de694b2531dc3bdc1b7faf471d3d7e4e00870af60f5f22897cb"},"mac":null}"#;

/// A repository on GitHub: its branches' files, and what goes wrong with it.
#[derive(Default)]
struct Repo {
    files: BTreeMap<(String, String), Vec<u8>>,
    /// Answers every call with this status, and these header lines.
    fails: Option<(u16, Vec<(&'static str, String)>)>,
    /// Breaks the line off in the middle of this file.
    drops: Option<String>,
}

struct World {
    repo: Arc<Mutex<Repo>>,
    github: FakeNavidrome,
    pair: Ed25519KeyPair,
    dir: PathBuf,
}

const NATIVE: &str = "native-1";

/// The pages that came with the app.
fn own(name: &str) -> Option<Vec<u8>> {
    let text = match name {
        "index.html" => "<!doctype html>",
        "app.js" => "own app",
        "app.css" => "own sheet",
        _ => return None,
    };
    Some(text.into())
}

impl World {
    fn new(name: &str) -> World {
        let dir = std::env::temp_dir().join(format!("atlas-updates-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let repo = Arc::new(Mutex::new(Repo::default()));
        let held = repo.clone();
        let github = FakeNavidrome::start(move |call| {
            let repo = held.lock().unwrap();
            if let Some((status, more)) = &repo.fails {
                return Reply { more: more.clone(), ..Reply::page(*status, "application/json", b"{}") };
            }
            assert_eq!(call.header("authorization"), Some("Bearer github_pat_11AB_x"));
            assert_eq!(call.header("accept"), Some("application/vnd.github.raw+json"));
            let path = call.path.strip_prefix("/repos/joekia/atlas/contents/").expect("another repository");
            let Some(bytes) = repo.files.get(&(call.param("ref").unwrap().to_string(), path.to_string())) else { return Reply::page(404, "application/json", b"{}") };
            if repo.drops.as_deref() == Some(path) {
                return Reply::audio_cut_off("application/octet-stream", bytes, bytes.len() / 2);
            }
            let mark = format!("\"{}\"", sum(bytes));
            if call.header("if-none-match") == Some(&mark) {
                return Reply::page(304, "text/plain", b"");
            }
            Reply { more: vec![("ETag", mark)], ..Reply::page(200, "application/octet-stream", bytes) }
        });
        World { repo, github, pair: Ed25519KeyPair::generate().unwrap(), dir }
    }

    fn key(&self) -> Vec<u8> {
        self.pair.public_key().as_ref().to_vec()
    }

    /// The app, opened.
    fn open(&self) -> Updates {
        Updates::open(Channel::Release, Some(NATIVE), &self.key(), &self.dir, Box::new(own))
    }

    fn open_on(&self, computer: Computer) -> Updates {
        Updates::open_on(computer, Channel::Release, Some(NATIVE), &self.key(), &self.dir, Box::new(own))
    }

    fn feed(&self) -> Feed {
        Feed::new(&self.github.base, "joekia/atlas", "github_pat_11AB_x\n").unwrap()
    }

    fn put(&self, branch: &str, path: &str, bytes: &[u8]) {
        self.repo.lock().unwrap().files.insert((branch.into(), path.into()), bytes.to_vec());
    }

    fn envelope(&self, update: &Value) -> Vec<u8> {
        let update = update.to_string();
        let signature: String = self.pair.sign(update.as_bytes()).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        json!({"update": update, "signature": signature}).to_string().into_bytes()
    }

    fn update(&self, number: u64, native: &str, pages: &[(&str, &str)]) -> Value {
        for (_, text) in pages {
            self.put("updates", &format!("files/{}", sum(text.as_bytes())), text.as_bytes());
        }
        let pages: BTreeMap<&str, String> = pages.iter().map(|(name, text)| (*name, sum(text.as_bytes()))).collect();
        json!({"app": Channel::Release.app(), "format": 1, "number": number, "made": "2026-12-21T20:15:00-05:00", "commit": "abc1234", "title": format!("Update {number}"), "native": native, "pages": pages})
    }

    fn publish(&self, number: u64, pages: &[(&str, &str)]) {
        self.put("updates", "update.json", &self.envelope(&self.update(number, NATIVE, pages)));
    }

    /// Publishes a new app, built or not.
    fn publish_app(&self, number: u64, native: &str, zip: Option<&[u8]>) {
        let mut update = self.update(number, native, &[("index.html", "<!doctype html>")]);
        if let Some(zip) = zip {
            self.put("mac-build", "ATLAS.zip", zip);
            update["mac"] = json!({"branch": "mac-build", "path": "ATLAS.zip", "sha256": sum(zip)});
        }
        self.put("updates", "update.json", &self.envelope(&update));
    }

    fn asked(&self) -> Vec<String> {
        self.github.calls().iter().map(|call| call.path.rsplit("contents/").next().unwrap().to_string()).collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn quiet() {}

fn text(updates: &Updates, name: &str) -> Option<String> {
    updates.page(name).map(|bytes| String::from_utf8(bytes).unwrap())
}

const NEW: [(&str, &str); 3] = [("index.html", "<!doctype html>"), ("app.js", "new app"), ("app.css", "own sheet")];

#[test]
fn a_signature_made_by_openssl_is_read() {
    let key = public_key(&format!("{OPENSSL_KEY}\n")).unwrap();
    let envelope = json!({"update": OPENSSL_UPDATE, "signature": OPENSSL_SIGNATURE}).to_string();
    let update = updates::read(envelope.as_bytes(), &key, Channel::Release).unwrap();
    assert_eq!((update.number, update.title.as_str(), update.native.as_str()), (7, "Made with openssl", "n1"));
    // One letter changed after it was signed.
    let changed = json!({"update": OPENSSL_UPDATE.replace("Made", "Mode"), "signature": OPENSSL_SIGNATURE}).to_string();
    assert!(updates::read(changed.as_bytes(), &key, Channel::Release).unwrap_err().contains("not signed by the NAS"));
}

#[test]
fn new_pages_are_fetched_shown_and_there_again_the_next_time() {
    let world = World::new("shown");
    world.publish(1, &NEW);
    let app = world.open();
    assert_eq!(app.told(true)["state"], "current");
    let told = Mutex::new(0);
    assert_eq!(app.look(&world.feed(), &|| *told.lock().unwrap() += 1), Ok(true));
    assert_eq!(*told.lock().unwrap(), 1, "the page hears that something is being fetched");
    // Only what the app does not have was asked for.
    assert_eq!(world.asked(), ["update.json".to_string(), format!("files/{}", sum(b"new app"))]);
    assert_eq!(app.told(true)["state"], "pages");
    assert_eq!(app.told(true)["newest"]["title"], "Update 1");
    // Nothing on show changes until the page asks.
    assert_eq!(text(&app, "/app.js"), None);
    assert_eq!(app.show(), json!({"reload": true, "sheets": []}));
    assert_eq!(text(&app, "/app.js").as_deref(), Some("new app"));
    assert_eq!(app.told(true)["on_show"]["number"], 1);
    assert_eq!(app.show(), Value::Null, "once is enough");
    app.alive();
    assert!(!app.overdue(Duration::ZERO));

    let next_time = world.open();
    assert_eq!(text(&next_time, "/app.js").as_deref(), Some("new app"));
    let before = world.asked().len();
    assert_eq!(next_time.look(&world.feed(), &quiet), Ok(true));
    assert_eq!(world.asked().len(), before + 1, "nothing is fetched twice");
    assert_eq!(next_time.told(true)["state"], "current");
}

#[test]
fn a_look_that_finds_nothing_new_costs_one_small_question() {
    let world = World::new("nothing");
    world.publish(1, &NEW);
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.look(&world.feed(), &quiet), Ok(false));
    assert_eq!(app.told(true)["state"], "pages", "what waits still waits");
    app.show();
    app.alive();
    assert_eq!(app.look(&world.feed(), &quiet), Ok(false));
    assert_eq!(app.told(true)["state"], "current");
    let last = world.github.calls().pop().unwrap();
    assert!(last.header("if-none-match").is_some());
}

#[test]
fn a_change_of_stylesheets_alone_needs_no_reload() {
    let world = World::new("sheets");
    world.publish(1, &[("index.html", "<!doctype html>"), ("app.js", "own app"), ("app.css", "new sheet")]);
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.show(), json!({"reload": false, "sheets": ["app.css"]}));
    assert_eq!(text(&app, "/app.css").as_deref(), Some("new sheet"));
    assert_eq!(text(&world.open(), "/app.css").as_deref(), Some("new sheet"), "kept for the next time");
}

#[test]
fn an_update_that_is_what_the_app_came_with_changes_nothing() {
    let world = World::new("same");
    world.publish(1, &[("index.html", "<!doctype html>"), ("app.js", "own app"), ("app.css", "own sheet")]);
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.told(true)["state"], "current");
    assert_eq!(app.show(), Value::Null);
}

#[test]
fn pages_that_never_say_they_work_go_and_do_not_come_back() {
    let world = World::new("broken");
    world.publish(1, &NEW);
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    app.show();
    app.alive();
    world.publish(2, &[("index.html", "<!doctype html>"), ("app.js", "broken"), ("app.css", "own sheet")]);
    app.look(&world.feed(), &quiet).unwrap();
    app.show();
    assert_eq!(text(&app, "/app.js").as_deref(), Some("broken"));
    assert!(!app.overdue(Duration::from_secs(60)), "they are given their time");
    assert!(app.overdue(Duration::ZERO));
    assert_eq!(text(&app, "/app.js").as_deref(), Some("new app"), "the ones before are back");
    assert!(!app.overdue(Duration::ZERO), "and stay");

    let next_time = world.open();
    assert_eq!(text(&next_time, "/app.js").as_deref(), Some("new app"));
    next_time.alive();
    next_time.look(&world.feed(), &quiet).unwrap();
    assert_eq!(next_time.show(), Value::Null, "the broken ones are not tried again");
    world.publish(3, &[("index.html", "<!doctype html>"), ("app.js", "mended"), ("app.css", "own sheet")]);
    next_time.look(&world.feed(), &quiet).unwrap();
    assert_eq!(next_time.show()["reload"], true, "the next update is");
}

#[test]
fn kept_pages_that_stop_working_give_way_to_the_apps_own() {
    let world = World::new("kept-broken");
    world.publish(1, &NEW);
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    app.show();
    app.alive();
    let next_time = world.open();
    assert!(next_time.overdue(Duration::ZERO));
    assert_eq!(text(&next_time, "/app.js"), None);
    assert_eq!(text(&world.open(), "/app.js"), None);
    // They worked before, so they get one more go. The second time is enough.
    next_time.look(&world.feed(), &quiet).unwrap();
    assert_eq!(next_time.show()["reload"], true);
    assert_eq!(text(&next_time, "/app.js").as_deref(), Some("new app"));
    assert!(next_time.overdue(Duration::ZERO));
    next_time.look(&world.feed(), &quiet).unwrap();
    assert_eq!((next_time.show(), text(&world.open(), "/app.js")), (Value::Null, None));
}

#[test]
fn pages_that_arrived_before_the_app_was_closed_are_there_when_it_opens() {
    let world = World::new("waiting");
    world.publish(1, &NEW);
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    app.show();
    app.alive();
    world.publish(2, &[("index.html", "<!doctype html>"), ("app.js", "newer app"), ("app.css", "own sheet")]);
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(text(&app, "/app.js").as_deref(), Some("new app"), "never taken by the page");

    let next_time = world.open();
    assert_eq!(text(&next_time, "/app.js").as_deref(), Some("newer app"));
    assert!(next_time.overdue(Duration::ZERO));
    assert_eq!(text(&next_time, "/app.js").as_deref(), Some("new app"), "and if they do not work, the ones before");
    assert_eq!(text(&world.open(), "/app.js").as_deref(), Some("new app"));
}

#[test]
fn the_pages_of_the_windows_name_their_files_anew_with_each_update() {
    let world = World::new("names-anew");
    let html = r#"<link rel="stylesheet" href="app.css"><script src="app.js"></script>"#;
    world.publish(3, &[("index.html", html), ("mini.html", html), ("app.js", "new app"), ("app.css", "own sheet")]);
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    app.show();
    for page in ["index.html", "mini.html"] {
        assert_eq!(text(&app, page).unwrap(), r#"<link rel="stylesheet" href="app.css?3"><script src="app.js?3"></script>"#);
    }
    app.alive();
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.told(true)["state"], "current", "they are still the same files");
}

#[test]
fn an_app_that_could_not_be_put_in_place_is_said_once() {
    let world = World::new("said-once");
    updates::note_failure(&world.dir, "The new app could not be put in place.");
    assert_eq!(world.open().told(true)["last_time"], "The new app could not be put in place.");
    assert_eq!(world.open().told(true)["last_time"], Value::Null);
}

#[test]
fn what_the_nas_did_not_sign_is_left_alone() {
    let world = World::new("signature");
    let stranger = World::new("stranger");
    world.put("updates", "update.json", &stranger.envelope(&world.update(1, NATIVE, &NEW)));
    let app = world.open();
    let why = app.look(&world.feed(), &quiet).unwrap_err();
    assert!(matches!(&why, Trouble::Wrong(said) if said.contains("not signed by the NAS")), "{why:?}");
    assert_eq!(app.told(true)["state"], "trouble");
    assert_eq!(app.show(), Value::Null);
}

#[test]
fn a_file_that_is_not_the_one_named_is_not_shown() {
    let world = World::new("tampered");
    world.publish(1, &NEW);
    world.put("updates", &format!("files/{}", sum(b"new app")), b"something else");
    let app = world.open();
    assert!(matches!(app.look(&world.feed(), &quiet), Err(Trouble::Wrong(_))));
    assert_eq!(app.show(), Value::Null);
}

#[test]
fn a_file_changed_on_this_computers_disk_is_not_shown() {
    let world = World::new("disk");
    world.publish(1, &NEW);
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    app.show();
    app.alive();
    fs::write(world.dir.join("files").join(sum(b"new app")), "something else").unwrap();
    assert_eq!(text(&world.open(), "/app.js"), None);
}

#[test]
fn an_older_update_put_back_on_github_is_left_alone() {
    let world = World::new("older");
    world.publish(5, &NEW);
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    app.show();
    app.alive();
    world.publish(4, &[("index.html", "<!doctype html>"), ("app.js", "old app"), ("app.css", "own sheet")]);
    for app in [app, world.open()] {
        assert!(matches!(app.look(&world.feed(), &quiet), Err(Trouble::Wrong(said)) if said.contains("older than update 5")));
        assert_eq!(app.show(), Value::Null);
    }
}

#[test]
fn a_line_that_drops_changes_nothing_and_the_next_look_finishes() {
    let world = World::new("drops");
    world.publish(1, &NEW);
    world.repo.lock().unwrap().drops = Some(format!("files/{}", sum(b"new app")));
    let app = world.open();
    assert_eq!(app.look(&world.feed(), &quiet), Err(Trouble::Offline));
    assert_eq!((app.told(true)["state"].clone(), app.show()), (json!("trouble"), Value::Null));
    world.repo.lock().unwrap().drops = None;
    assert_eq!(app.look(&world.feed(), &quiet), Ok(true));
    assert_eq!(app.show()["reload"], true);
}

#[test]
fn a_line_that_is_back_is_told_when_there_is_nothing_new_too() {
    let world = World::new("back");
    world.publish(1, &[("index.html", "<!doctype html>")]);
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    let told = Mutex::new(0);
    let look = || {
        let _ = app.look(&world.feed(), &|| *told.lock().unwrap() += 1);
        (app.told(true)["state"].clone(), *told.lock().unwrap())
    };
    assert_eq!(look(), (json!("current"), 0));
    world.repo.lock().unwrap().drops = Some("update.json".to_string());
    assert_eq!(look(), (json!("trouble"), 1));
    assert_eq!(look(), (json!("trouble"), 1), "the same trouble is told once");
    world.repo.lock().unwrap().drops = None;
    assert_eq!(look(), (json!("current"), 2));
}

#[test]
fn a_press_ends_the_rest_and_is_answered_while_github_wants_to_be_left_alone() {
    let (bell, answers) = (Bell::default(), Mutex::new(0));
    assert!(!bell.rest(Duration::from_millis(20), None), "nobody rang");
    bell.ring();
    assert!(bell.rest(Duration::from_secs(60), None), "rung while it looked");
    let from = Instant::now();
    std::thread::scope(|all| {
        all.spawn(|| {
            for _ in 0..2 {
                std::thread::sleep(Duration::from_millis(60));
                bell.ring();
            }
        });
        assert!(!bell.rest(Duration::from_millis(400), Some(&|| *answers.lock().unwrap() += 1)));
    });
    assert!(from.elapsed() >= Duration::from_millis(400), "the rest is as long as GitHub asked for");
    assert_eq!(*answers.lock().unwrap(), 2);
}

#[test]
fn file_names_that_lead_out_of_the_folder_are_refused() {
    let world = World::new("names");
    for name in ["../app.js", "/etc/passwd", "a//b.js", "fonts/../../x", ".hidden", "a\\b.js"] {
        let update = world.update(1, NATIVE, &[("index.html", "<!doctype html>"), (name, "x")]);
        assert!(updates::read(&world.envelope(&update), &world.key(), Channel::Release).unwrap_err().contains("not whole"), "{name}");
    }
    let mut update = world.update(1, NATIVE, &NEW);
    update["mac"] = json!({"branch": "mac-build", "path": "ATLAS.zip", "sha256": "../../x"});
    assert!(updates::read(&world.envelope(&update), &world.key(), Channel::Release).is_err());
}

#[test]
fn atlas_and_canary_never_take_each_others_updates() {
    assert_eq!((Channel::of("local.atlas.desktop"), Channel::of("local.atlas.canary")), (Channel::Release, Channel::Canary));
    assert_ne!((Channel::Release.app(), Channel::Release.branch()), (Channel::Canary.app(), Channel::Canary.branch()));
    let world = World::new("channels");
    let canary = Updates::open(Channel::Canary, Some(NATIVE), &world.key(), &world.dir.join("canary"), Box::new(own));
    // ATLAS's is out, and Canary's not yet: it does not see it.
    world.publish(1, &NEW);
    assert!(canary.look(&world.feed(), &quiet).is_err());
    assert_eq!(canary.show(), Value::Null);
    // Its own, on its own branch.
    let mut update = world.update(7, NATIVE, &NEW);
    for (_, text) in NEW {
        world.put("canary", &format!("files/{}", sum(text.as_bytes())), text.as_bytes());
    }
    update["app"] = json!(Channel::Canary.app());
    world.put("canary", "update.json", &world.envelope(&update));
    assert!(canary.look(&world.feed(), &quiet).unwrap());
    assert_eq!((canary.told(true)["newest"]["number"].clone(), canary.show()["reload"].clone()), (json!(7), json!(true)));
    // Should one land on the other's branch, signed and whole, its name gives it away.
    let ours = world.envelope(&world.update(8, NATIVE, &NEW));
    assert!(updates::read(&ours, &world.key(), Channel::Canary).unwrap_err().contains("another app"));
    assert!(updates::read(&world.envelope(&update), &world.key(), Channel::Release).unwrap_err().contains("another app"));
}

/// What is published for the Mac's app in Swift: no pages, and an app that goes by its commit.
fn swift(world: &World, number: u64, commit: &str, made: &str, zip: &[u8]) -> Value {
    world.put("mac", "ATLAS.zip", zip);
    json!({"app": "local.atlas.swift", "format": 1, "number": number, "made": made, "commit": commit, "title": "", "native": commit, "pages": {},
        "mac": {"branch": "mac", "path": "ATLAS.zip", "sha256": sum(zip)}})
}

#[test]
fn the_macs_app_in_swift_takes_whole_apps_from_a_branch_of_its_own() {
    assert_eq!((Channel::of("local.atlas.swift"), Channel::of("local.atlas.swift.canary")), (Channel::Mac, Channel::MacCanary));
    let world = World::new("swift");
    let open = |written| Updates::open_on(Computer::Mac, Channel::Mac, Some("c-1"), &world.key(), &world.dir, Box::new(|_| None)).written_at(written);
    let app = open(None);
    // The commit it is: nothing to do.
    world.put("mac", "update.json", &world.envelope(&swift(&world, 1, "c-1", "2026-12-28T10:00:00-05:00", b"one")));
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!((app.told(true)["state"].clone(), app.arrived()), (json!("current"), None));
    let next = world.envelope(&swift(&world, 2, "c-2", "2026-12-28T12:00:00-05:00", b"two"));
    world.put("mac", "update.json", &next);
    app.look(&world.feed(), &quiet).unwrap();
    let arrived = app.arrived().unwrap();
    assert_eq!((fs::read(&arrived.zip).unwrap(), arrived.native.as_str()), (b"two".to_vec(), "c-2"));
    // One that was put in place by hand and written after that was published stays. One written before it does not.
    let by_hand = open(updates_moment("2026-12-28T12:00:01-05:00"));
    by_hand.look(&world.feed(), &quiet).unwrap();
    assert_eq!((by_hand.arrived(), by_hand.told(true)["state"].clone()), (None, json!("current")));
    let older = open(updates_moment("2026-12-28T11:59:59-05:00"));
    older.look(&world.feed(), &quiet).unwrap();
    assert!(older.arrived().is_some());
    // The others want pages, and this one takes none. Nor does Canary take it.
    assert!(updates::read(&next, &world.key(), Channel::MacCanary).unwrap_err().contains("another app"));
    let mut with_pages = swift(&world, 3, "c-3", "2026-12-28T13:00:00-05:00", b"three");
    with_pages["pages"] = json!({"index.html": sum(b"x")});
    assert!(updates::read(&world.envelope(&with_pages), &world.key(), Channel::Mac).unwrap_err().contains("not whole"));
    let mut without = world.update(4, NATIVE, &[]);
    without["mac"] = Value::Null;
    assert!(updates::read(&world.envelope(&without), &world.key(), Channel::Release).unwrap_err().contains("not whole"));
}

fn updates_moment(words: &str) -> Option<u64> {
    let time = audio_probe::days::moment(words);
    assert!(time.is_some());
    time
}

#[test]
fn an_update_for_another_app_or_written_another_way_is_refused() {
    let world = World::new("format");
    let mut update = world.update(1, NATIVE, &NEW);
    update["app"] = json!("local.other");
    assert!(updates::read(&world.envelope(&update), &world.key(), Channel::Release).unwrap_err().contains("another app"));
    let update = json!({"app": Channel::Release.app(), "format": 2});
    assert!(updates::read(&world.envelope(&update), &world.key(), Channel::Release).unwrap_err().contains("by hand"));
}

#[test]
fn a_new_app_is_waited_for_and_then_fetched() {
    let world = World::new("app");
    let app = world.open();
    world.publish_app(1, "native-2", None);
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.told(true)["state"], "building");
    assert_eq!(app.show(), Value::Null, "pages for another Rust side are not shown");

    world.publish_app(2, "native-2", Some(b"a new app"));
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.told(true)["state"], "fetching", "it still has to be unpacked");
    let arrived = app.arrived().unwrap();
    assert_eq!((fs::read(&arrived.zip).unwrap(), arrived.native.as_str()), (b"a new app".to_vec(), "native-2"));
    app.unpacked(Ok(PathBuf::from("/somewhere/ATLAS.app")));
    assert_eq!((app.told(true)["state"].clone(), app.arrived()), (json!("app"), None));
    assert_eq!(app.ready().unwrap(), (PathBuf::from("/somewhere/ATLAS.app"), "native-2".to_string()));

    // Newer still, and not built yet: the one that is ready is still good to have.
    world.publish_app(3, "native-3", None);
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.told(true)["state"], "app");
    world.publish_app(4, "native-3", Some(b"a newer app"));
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.ready(), None);
    let newer = app.arrived().unwrap();
    assert_eq!(fs::read(&newer.zip).unwrap(), b"a newer app");
    assert!(!arrived.zip.exists(), "one app at a time is kept");

    // Closed before it was put in place: it is on the disk, and not fetched again.
    let before = world.asked().len();
    let next_time = world.open();
    next_time.look(&world.feed(), &quiet).unwrap();
    assert_eq!((next_time.arrived(), world.asked().len()), (Some(newer), before + 1));
}

/// What the note about a new version shows: which one is ready, and which one this is.
#[test]
fn the_new_version_and_this_one_are_named() {
    let world = World::new("named");
    let publish = |number: u64, native: &str, version: Option<&str>, zip: Option<&[u8]>| {
        let mut update = world.update(number, native, &[("index.html", "<!doctype html>")]);
        if let Some(version) = version {
            update["version"] = version.into();
        }
        if let Some(zip) = zip {
            world.put("mac-build", "ATLAS.zip", zip);
            update["mac"] = json!({"branch": "mac-build", "path": "ATLAS.zip", "sha256": sum(zip)});
        }
        world.put("updates", "update.json", &world.envelope(&update));
    };
    let app = world.open();
    let told = app.told(true);
    assert_eq!((&told["running"], &told["ready"], &told["canary"]), (&Value::Null, &Value::Null, &json!(false)), "before the first look nothing is known");

    publish(7, NATIVE, None, None);
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!((app.told(true)["running"].clone(), app.told(true)["ready"].clone()), (json!(7), Value::Null));

    // Fetched is not ready: it is named once it can take this one's place.
    publish(8, "native-2", Some("0.5.0"), Some(b"a new app"));
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.told(true)["ready"], Value::Null);
    app.unpacked(Ok(PathBuf::from("/somewhere/ATLAS.app")));
    let told = app.told(true);
    assert_eq!((&told["state"], &told["running"], &told["ready"]), (&json!("app"), &json!(7), &json!({"number": 8, "version": "0.5.0"})));

    // The next one is not built yet. What Update puts in is still 8, and that is what is said.
    publish(9, "native-3", Some("0.6.0"), None);
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!((app.told(true)["ready"]["number"].clone(), app.told(true)["newest"]["number"].clone()), (json!(8), json!(9)));

    // Opened again without it, this app still knows its own number, though GitHub no longer names it.
    assert_eq!(world.open().told(true)["running"], 7);
}

#[test]
fn a_new_app_that_could_not_be_unpacked_is_tried_again_when_that_is_asked_for() {
    let world = World::new("app-again");
    world.publish_app(1, "native-2", Some(b"a new app"));
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    let arrived = app.arrived().unwrap();
    app.unpacked(Err("The disk is full.".to_string()));
    assert_eq!((app.told(true)["state"].clone(), app.told(true)["why"].clone(), app.arrived()), (json!("trouble"), json!("The disk is full."), None));
    // Nothing was published since, so a look by itself forgets it.
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!((app.told(true)["state"].clone(), app.arrived(), app.ready()), (json!("current"), None, None));

    app.ask_anew();
    let before = world.asked().len();
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.arrived(), Some(arrived.clone()));
    assert_eq!(world.asked()[before..], ["update.json"], "what is on the disk is not fetched a second time");
    app.unpacked(Ok(PathBuf::from("/somewhere/ATLAS.app")));
    assert_eq!(app.told(true)["state"], "app");
    // The zip was not kept: then it is fetched.
    fs::remove_file(&arrived.zip).unwrap();
    app.ask_anew();
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(fs::read(&arrived.zip).unwrap(), b"a new app");
}

#[test]
fn each_computer_takes_the_app_that_was_built_for_it() {
    let world = World::new("windows");
    let publish = |number: u64, windows: Option<&[u8]>| {
        let mut update = world.update(number, "native-2", &[("index.html", "<!doctype html>")]);
        world.put("mac-build", "ATLAS.zip", b"for the Mac");
        update["mac"] = json!({"branch": "mac-build", "path": "ATLAS.zip", "sha256": sum(b"for the Mac")});
        if let Some(windows) = windows {
            world.put("windows-build", "ATLAS-windows.zip", windows);
            update["windows"] = json!({"branch": "windows-build", "path": "ATLAS-windows.zip", "sha256": sum(windows)});
        }
        world.put("updates", "update.json", &world.envelope(&update));
    };
    // One was built for the Mac alone. On Windows it is waited for, and the Mac's is not touched.
    publish(1, None);
    let app = world.open_on(Computer::Windows);
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!((app.told(true)["state"].clone(), app.arrived(), world.asked()), (json!("building"), None, vec!["update.json".to_string()]));

    publish(2, Some(b"for Windows"));
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(fs::read(app.arrived().unwrap().zip).unwrap(), b"for Windows");
    let mac = world.open();
    mac.look(&world.feed(), &quiet).unwrap();
    assert_eq!(fs::read(mac.arrived().unwrap().zip).unwrap(), b"for the Mac");

    // Pages are the same for both: these are for the Rust side they have.
    world.publish(3, &NEW);
    let app = world.open_on(Computer::Windows);
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!(app.show()["reload"], true);

    let mut update = world.update(4, "native-2", &NEW);
    update["windows"] = json!({"branch": "windows-build", "path": "ATLAS-windows.zip", "sha256": "../../x"});
    assert!(updates::read(&world.envelope(&update), &world.key(), Channel::Release).is_err());
}

#[test]
fn a_new_app_that_did_not_work_is_not_fetched_again() {
    let world = World::new("app-bad");
    world.publish_app(1, "native-2", Some(b"a new app"));
    Updates::give_up_app(&world.dir, "native-2");
    let app = world.open();
    app.look(&world.feed(), &quiet).unwrap();
    assert_eq!((app.arrived(), app.told(true)["state"].clone()), (None, json!("current")));
    world.publish_app(2, "native-3", Some(b"a mended app"));
    app.look(&world.feed(), &quiet).unwrap();
    assert!(app.arrived().is_some());
}

#[test]
fn what_github_says_is_put_in_words() {
    let world = World::new("words");
    let app = world.open();
    for (status, more, trouble, said) in [
        (401, vec![], Trouble::Refused, "refused the key"),
        (404, vec![], Trouble::Missing, "may read the repository"),
        (403, vec![("Retry-After", "60".to_string())], Trouble::Busy(60), "60 seconds"),
        (403, vec![("X-RateLimit-Remaining", "0".to_string())], Trouble::Busy(900), "15 minutes"),
        (403, vec![], Trouble::Refused, "refused the key"),
        (502, vec![], Trouble::Offline, "can't be reached"),
        (302, vec![], Trouble::Wrong("GitHub answered with HTTP 302.".to_string()), "302"),
    ] {
        world.repo.lock().unwrap().fails = Some((status, more));
        assert_eq!(app.look(&world.feed(), &quiet), Err(trouble), "{status}");
        assert!(app.told(true)["why"].as_str().unwrap().contains(said), "{status}");
    }
    let nobody = Feed::new("http://127.0.0.1:1", "joekia/atlas", "k").unwrap();
    assert_eq!(app.look(&nobody, &quiet), Err(Trouble::Offline));
}

#[test]
fn a_key_with_other_characters_in_it_is_no_key() {
    for key in ["", "  ", "two words", "a\r\nX-Other: b"] {
        assert!(Feed::new("https://api.github.com", "joekia/atlas", key).is_none(), "{key:?}");
    }
}

#[test]
fn looks_are_close_together_only_while_the_window_is_on_show() {
    let seconds = |on_show, trouble: Option<Trouble>| updates::rest(on_show, trouble.as_ref()).as_secs();
    assert_eq!((seconds(true, None), seconds(false, None)), (10, 60));
    assert_eq!((seconds(true, Some(Trouble::Offline)), seconds(true, Some(Trouble::Refused))), (30, 300));
    assert_eq!((seconds(true, Some(Trouble::Busy(5))), seconds(true, Some(Trouble::Busy(900)))), (30, 900));
}

#[test]
fn a_run_from_the_source_code_takes_no_updates() {
    let world = World::new("source");
    world.publish(1, &NEW);
    let app = Updates::open(Channel::Release, None, &world.key(), &world.dir, Box::new(own));
    assert_eq!(app.look(&world.feed(), &quiet), Ok(false));
    assert!(world.asked().is_empty() && !app.takes_updates());
    assert_eq!(app.told(true)["state"], "source");
    assert_eq!(world.open().told(false)["state"], "key");
}

fn an_app(at: &Path, says: &str) {
    fs::create_dir_all(at.join("Contents")).unwrap();
    fs::write(at.join("Contents/says"), says).unwrap();
}

fn says(at: &Path) -> String {
    fs::read_to_string(at.join("Contents/says")).unwrap_or_default()
}

#[test]
fn one_app_takes_anothers_place() {
    let world = World::new("exchange");
    let (old, new, aside) = (world.dir.join("Applications/ATLAS.app"), spare(&world.dir, Spare::New), spare(&world.dir, Spare::Before));
    an_app(&old, "old");
    an_app(&new, "new");
    an_app(&aside, "older still");
    exchange(&old, &new, &aside).unwrap();
    assert_eq!((says(&old).as_str(), says(&aside).as_str(), new.exists()), ("new", "old", false));
    // The new one is gone: nothing is touched.
    assert!(exchange(&old, &new, &aside).is_err());
    assert_eq!((says(&old).as_str(), says(&aside).as_str()), ("new", "old"));
}

#[test]
fn on_windows_an_app_is_one_file() {
    let world = World::new("exchange-file");
    let (old, new, aside) = (world.dir.join("Programs/ATLAS/ATLAS.exe"), spare(&world.dir, Spare::New), spare(&world.dir, Spare::Before));
    for (at, says) in [(&old, "old"), (&new, "new"), (&aside, "older still")] {
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, says).unwrap();
    }
    exchange(&old, &new, &aside).unwrap();
    assert_eq!((fs::read_to_string(&old).unwrap().as_str(), fs::read_to_string(&aside).unwrap().as_str(), new.exists()), ("new", "old", false));
    // The way back.
    exchange(&old, &way_back(&world.dir), &spare(&world.dir, Spare::Broken)).unwrap();
    assert_eq!(fs::read_to_string(&old).unwrap(), "old");
}

#[cfg(unix)]
#[test]
fn an_exchange_that_fails_leaves_the_old_app_where_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let world = World::new("exchange-fails");
    let (old, new, aside) = (world.dir.join("Applications/ATLAS.app"), world.dir.join("locked/ATLAS.app"), world.dir.join("app/before/ATLAS.app"));
    an_app(&old, "old");
    an_app(&new, "new");
    // The new one can't be moved out of its folder.
    fs::set_permissions(new.parent().unwrap(), fs::Permissions::from_mode(0o555)).unwrap();
    let failed = exchange(&old, &new, &aside);
    fs::set_permissions(new.parent().unwrap(), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(failed.unwrap_err().contains("left where it was"));
    assert_eq!(says(&old), "old");
}

/// Everything under a folder that the Mac would take for an app.
fn apps_under(at: &Path) -> Vec<PathBuf> {
    let inside = fs::read_dir(at).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.is_dir());
    inside.flat_map(|path| if path.extension().is_some_and(|kind| kind == "app") { vec![path] } else { apps_under(&path) }).collect()
}

#[test]
fn the_app_before_is_hidden_and_still_the_way_back() {
    let world = World::new("spares");
    let used = world.dir.join("Applications/ATLAS.app");
    let kept = world.dir.join("updates");
    // Nothing is there yet: nothing is made either.
    hide_spares(&kept);
    assert!(!kept.exists());
    // As update 63 leaves it, which put this one in place.
    an_app(&used, "64");
    an_app(&kept.join("app/before/ATLAS.app"), "63");
    an_app(&kept.join("app/broken/ATLAS.app"), "50");
    fs::create_dir_all(kept.join("app/new")).unwrap();
    fs::write(kept.join("app/first-runs.json"), "{}").unwrap();
    hide_spares(&kept);
    assert_eq!(apps_under(&kept), Vec::<PathBuf>::new());
    assert_eq!(says(&spare(&kept, Spare::Before)), "63");
    let left: Vec<_> = ["before", "new", "broken", "first-runs.json"].into_iter().filter(|name| kept.join("app").join(name).exists()).collect();
    assert_eq!(left, ["first-runs.json"]);
    // A second start changes nothing.
    hide_spares(&kept);
    assert_eq!(says(&way_back(&kept)), "63");
    // 64 does not work: 63 comes back, and is an app again.
    exchange(&used, &way_back(&kept), &spare(&kept, Spare::Broken)).unwrap();
    assert_eq!((says(&used).as_str(), says(&spare(&kept, Spare::Broken)).as_str()), ("63", "64"));
    assert_eq!(apps_under(&kept), Vec::<PathBuf>::new());
    // 63 takes 65 the way it always did. What it leaves is newer than what is hidden.
    an_app(&spare(&kept, Spare::Before), "62");
    an_app(&kept.join("app/before/ATLAS.app"), "63 again");
    assert_eq!(says(&way_back(&kept)), "63 again", "also when it could not be hidden");
    hide_spares(&kept);
    assert_eq!(says(&way_back(&kept)), "63 again");
    assert_eq!(apps_under(&kept), Vec::<PathBuf>::new());
}

#[test]
fn a_new_app_gets_two_starts_to_show_a_page() {
    let world = World::new("first-runs");
    assert!(!first_runs(&world.dir, "native-2"), "nothing was put in place");
    watch_first_runs(&world.dir, "native-2");
    assert_eq!([(); 3].map(|()| first_runs(&world.dir, "native-2")), [false, false, true]);
    // It shows a page the first time.
    watch_first_runs(&world.dir, "native-2");
    assert!(!first_runs(&world.dir, "native-2"));
    Updates::open(Channel::Release, Some("native-2"), &world.key(), &world.dir, Box::new(own)).alive();
    assert_eq!([(); 3].map(|()| first_runs(&world.dir, "native-2")), [false; 3]);
    // Another app was installed by hand in between.
    watch_first_runs(&world.dir, "native-2");
    assert_eq!([(); 4].map(|()| first_runs(&world.dir, "native-9")), [false; 4]);
}

/// What tools/publish.py really made, read by the app's own code:
///   tools/publish.py --try engine/target/feed
///   tools/nas-cargo.sh --config 'env.ATLAS_FEED="/work/target/feed"' test --test updates published -- --ignored
#[test]
#[ignore = "needs a folder made by tools/publish.py"]
fn a_published_folder_is_taken_whole() {
    let folder = PathBuf::from(std::env::var("ATLAS_FEED").expect("ATLAS_FEED"));
    let world = World::new("published");
    let key = public_key(&fs::read_to_string(folder.join("key.pub")).unwrap()).unwrap();
    let envelope = fs::read(folder.join("update.json")).unwrap();
    let native = updates::read(&envelope, &key, Channel::Release).unwrap().native;
    world.put("updates", "update.json", &envelope);
    for file in fs::read_dir(folder.join("files")).unwrap().flatten() {
        world.put("updates", &format!("files/{}", file.file_name().to_string_lossy()), &fs::read(file.path()).unwrap());
    }
    let app = Updates::open(Channel::Release, Some(&native), &key, &world.dir, Box::new(|_| None));
    assert_eq!(app.look(&world.feed(), &quiet), Ok(true));
    assert_eq!(app.show()["reload"], true);
    assert!(text(&app, "/index.html").unwrap().contains("app.js"));
}
