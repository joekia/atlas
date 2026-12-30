//! The pages of the Tauri app ask by names. Most are answered here, for the Swift app too, and the others by `app/src/main.rs`
//! itself. This holds the three against each other, so that no page asks for something that nobody answers.

use std::collections::BTreeSet;
use std::path::Path;

use atlas_shared::{ELSEWHERE, NAMES, UPDATES, WRITES};

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|why| panic!("{path}: {why}"))
}

/// The names the app answers to itself.
fn its_own() -> BTreeSet<String> {
    let main = read("../app/src/main.rs");
    let list = main.split("tauri::generate_handler![").nth(1).and_then(|rest| rest.split(']').next()).expect("the list of commands");
    list.split(',').map(|name| name.trim().rsplit("::").next().unwrap_or_default().to_string()).filter(|name| !name.is_empty()).collect()
}

/// Every name the pages ask for in words, and what they hand to the functions of theirs that ask for it.
fn asked(folder: &Path, found: &mut BTreeSet<String>) {
    for one in std::fs::read_dir(folder).expect("the pages").map(|one| one.expect("a page").path()) {
        if one.is_dir() {
            asked(&one, found);
        } else if one.extension().is_some_and(|kind| kind == "js") {
            let script = std::fs::read_to_string(&one).expect("a script");
            for way in ["invoke(\"", "changeList(\"", "backupDoes(\"", "askCorrected(\""] {
                found.extend(script.split(way).skip(1).filter_map(|rest| rest.split('"').next()).map(str::to_string));
            }
        }
    }
}

fn names(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(ToString::to_string).collect()
}

#[test]
fn every_name_a_page_asks_for_is_answered_here_or_by_the_app_and_never_by_both() {
    let (own, here) = (its_own(), names(NAMES));
    let mut wanted = BTreeSet::new();
    asked(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/ui"), &mut wanted);
    assert!(wanted.len() > 130 && own.len() > 20, "the pages and the list were read: {}, {}", wanted.len(), own.len());
    assert_eq!(wanted.iter().filter(|name| !own.contains(*name) && !here.contains(*name)).collect::<Vec<_>>(), Vec::<&String>::new(), "asked for, and answered by nobody");
    assert_eq!(own.intersection(&here).collect::<Vec<_>>(), Vec::<&String>::new(), "answered twice");
    assert_eq!(here.len(), NAMES.len(), "none is in the list twice");
}

#[test]
fn what_the_app_answers_itself_is_said_here_with_why() {
    let elsewhere: Vec<&str> = ELSEWHERE.iter().map(|(name, _)| *name).chain(UPDATES).collect();
    assert_eq!(its_own(), names(&elsewhere));
}

/// What the app has answered in the order it is asked (`AT_ONCE`).
#[test]
fn what_is_answered_at_once_is_among_the_names() {
    let main = read("../app/src/main.rs");
    let list = main.split("const AT_ONCE").nth(1).and_then(|rest| rest.split("];").next()).expect("the list");
    let at_once: BTreeSet<String> = list.split('"').skip(1).step_by(2).map(str::to_string).collect();
    assert!(at_once.contains("player_press"), "the list was read: {at_once:?}");
    assert_eq!(at_once.difference(&names(NAMES)).collect::<Vec<_>>(), Vec::<&String>::new());
}

#[test]
fn what_changes_the_library_is_among_the_names() {
    assert_eq!(WRITES.iter().filter(|name| !NAMES.contains(name)).collect::<Vec<_>>(), Vec::<&&str>::new());
}
