//! How loud ATLAS was when it was last open.

// serde_json is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

use std::fs;
use std::path::PathBuf;

use audio_probe::loud::Loud;

fn file(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("atlas-loud-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder.join("settings").join("volume.json")
}

#[test]
fn a_start_is_as_loud_as_the_last_one_was() {
    let file = file("kept");
    let first = Loud::open(file.clone());
    assert_eq!(first.at_start(), 100, "nothing is kept yet: full, as ever");
    first.keep(100).unwrap();
    assert!(!file.exists(), "a volume that was never moved is not written down");
    for percent in [62, 61, 46] {
        first.keep(percent).unwrap();
    }
    assert_eq!(Loud::open(file.clone()).at_start(), 46);
    // Back to full is a choice as well, and so is silence.
    for percent in [100, 0] {
        Loud::open(file.clone()).keep(percent).unwrap();
        assert_eq!(Loud::open(file.clone()).at_start(), percent);
    }
}

#[test]
fn it_is_written_only_when_it_changed() {
    let file = file("once");
    let loud = Loud::open(file.clone());
    loud.keep(70).unwrap();
    fs::remove_file(&file).unwrap();
    loud.keep(70).unwrap();
    assert!(!file.exists());
    loud.keep(71).unwrap();
    assert!(file.exists());
}

#[test]
fn a_broken_file_is_full_and_mended_by_the_next_change() {
    let file = file("broken");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    for text in ["", "{", "{}", "62", r#"{"percent": -3}"#, r#"{"percent": 101}"#, r#"{"percent": "62"}"#, r#"{"percent": 4294967358}"#] {
        fs::write(&file, text).unwrap();
        assert_eq!(Loud::open(file.clone()).at_start(), 100, "{text}");
    }
    Loud::open(file.clone()).keep(30).unwrap();
    assert_eq!(Loud::open(file).at_start(), 30);
}
