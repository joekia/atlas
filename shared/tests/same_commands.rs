//! The two versions of ATLAS are asked by the same names, with the same words beside them. This holds what is answered
//! here against `app/src/main.rs`, so that a command that is added or changed there is noticed here.

use std::collections::{BTreeMap, BTreeSet};

use atlas_shared::{ELSEWHERE, NAMES, UPDATES, WRITES};

/// Answered here and not by the Tauri app, whose pages ask for none of them.
const FIRST_HERE: [&str; 6] = ["artist_top", "connect_app", "download_add", "download_remove", "download_way", "downloads"];

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|why| panic!("{path}: {why}"))
}

/// The names the Tauri app answers to.
fn theirs(main: &str) -> BTreeSet<String> {
    let list = main.split("tauri::generate_handler![").nth(1).and_then(|rest| rest.split(']').next()).expect("the list of commands");
    list.split(',').map(|name| name.trim().rsplit("::").next().unwrap_or_default().to_string()).filter(|name| !name.is_empty()).collect()
}

/// What comes with each command there: the words that are not Tauri's own.
fn with_them(main: &str) -> BTreeMap<String, Vec<String>> {
    let mut found = BTreeMap::new();
    for part in main.split("#[tauri::command]").skip(1) {
        let from = part.find("fn ").expect("a function") + 3;
        let (name, rest) = part[from..].split_once('(').expect("its words");
        // Up to the bracket that closes the list.
        let mut deep = 1;
        let end = rest.find(|letter| {
            deep += i32::from(letter == '(') - i32::from(letter == ')');
            deep == 0
        });
        let words = rest[..end.expect("an end")].split(',').filter_map(|word| word.trim().split_once(": "));
        let words = words.filter(|(_, kind)| !["tauri::", "'_", "Arc<"].iter().any(|theirs| kind.starts_with(theirs)));
        found.insert(name.to_string(), words.map(|(word, _)| word.trim().to_string()).collect());
    }
    found
}

#[test]
fn every_command_of_the_other_app_is_answered_here_or_said_to_be_elsewhere() {
    let theirs = theirs(&read("../app/src/main.rs"));
    assert!(theirs.len() > 130, "the list was read: {}", theirs.len());
    let ours: BTreeSet<String> = NAMES.iter().chain(&UPDATES).chain(ELSEWHERE.iter().map(|(name, _)| name)).map(ToString::to_string).collect();
    assert_eq!(theirs.difference(&ours).collect::<Vec<_>>(), Vec::<&String>::new(), "asked there and not known here");
    let first: BTreeSet<String> = FIRST_HERE.iter().map(ToString::to_string).collect();
    assert_eq!(ours.difference(&theirs).cloned().collect::<BTreeSet<_>>(), first, "known here and not asked there");
    assert_eq!(NAMES.len() + UPDATES.len() + ELSEWHERE.len(), ours.len(), "none is in both lists, or twice");
}

#[test]
fn each_is_asked_with_the_same_words() {
    let (main, here) = (read("../app/src/main.rs"), read("src/commands.rs"));
    // Read by name in one place for several.
    let shared = [
        ("question(with)", vec!["typed", "now", "zone", "year"]),
        ("day()", vec!["now", "ahead"]),
        ("ids()", vec!["ids"]),
        ("songs()", vec!["songs"]),
        ("self.artist_look(", vec!["id", "name", "albums"]),
    ];
    let with = with_them(&main);
    let mut wrong = Vec::new();
    for name in NAMES {
        let Some((_, arm)) = here.split_once(&format!("            \"{name}\" => ")) else {
            wrong.push(format!("{name}: no answer"));
            continue;
        };
        // An answer ends where the next one begins.
        let arm = arm.split("\n            \"").next().unwrap_or_default();
        for word in with.get(*name).into_iter().flatten().filter(|word| *word != "have") {
            let by_name = arm.contains(&format!("\"{word}\""));
            let by_other = shared.iter().any(|(call, words)| arm.contains(call) && words.contains(&word.as_str()));
            if !by_name && !by_other {
                wrong.push(format!("{name}: \"{word}\" is not read"));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn what_changes_the_library_is_among_the_names() {
    assert_eq!(WRITES.iter().filter(|name| !NAMES.contains(name)).collect::<Vec<_>>(), Vec::<&&str>::new());
}
