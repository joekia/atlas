//! Pinned playlists: kept in a file, in the order they were pinned in.

// The JSON library comes with the Navidrome client: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

use std::path::PathBuf;

use audio_probe::pins;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("atlas-pins-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_playlist_is_pinned_after_the_others_and_unpinned() {
    let folder = Folder::new("order");
    // The settings folder is not there yet the first time.
    let file = folder.0.join("pins.json");
    assert_eq!(pins::read(&file).unwrap(), Vec::<String>::new());
    for id in ["b", "a", "c", "a"] {
        pins::set(&file, id, true).unwrap();
    }
    assert_eq!(pins::read(&file).unwrap(), ["b", "a", "c"]);
    pins::set(&file, "b", false).unwrap();
    pins::set(&file, "nobody", false).unwrap();
    assert_eq!(pins::read(&file).unwrap(), ["a", "c"]);
    // Pinned again, it is the last one.
    pins::set(&file, "b", true).unwrap();
    assert_eq!(pins::read(&file).unwrap(), ["a", "c", "b"]);
}

#[test]
fn a_file_that_cant_be_read_is_not_written_over() {
    let folder = Folder::new("damaged");
    std::fs::create_dir_all(&folder.0).unwrap();
    let file = folder.0.join("pins.json");
    std::fs::write(&file, b"[\"a\", ").unwrap();
    assert!(pins::read(&file).unwrap_err().contains("damaged"));
    assert!(pins::set(&file, "b", true).unwrap_err().contains("damaged"));
    assert_eq!(std::fs::read(&file).unwrap(), b"[\"a\", ");
}
