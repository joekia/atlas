//! The playlists that are pinned: their ids, in the order they were pinned in, in a file in the app's settings
//! folder. Navidrome has no such thing, so they are this computer's.
//!
//! A pin whose playlist can't be seen just now is kept: AudioMuse's can be switched off and on again, and a
//! playlist that was deleted is taken out when that is done here (`set`).

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// The pinned ones, the first pinned first. No file means none.
pub fn read(file: &Path) -> Result<Vec<String>, String> {
    let text = match fs::read(file) {
        Ok(text) => text,
        Err(why) if why.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(why) => return Err(format!("The pinned playlists could not be read: {}.", why.kind())),
    };
    serde_json::from_slice(&text).map_err(|_| "The pinned playlists could not be read: their file is damaged.".to_string())
}

/// Pins a playlist, after the others, or takes its pin out. A file that is there but can't be read is left as it
/// is: written over, all the others would be lost.
pub fn set(file: &Path, id: &str, on: bool) -> Result<(), String> {
    let was = read(file)?;
    if was.iter().any(|one| one == id) == on {
        return Ok(());
    }
    let mut now: Vec<&str> = was.iter().map(String::as_str).filter(|one| *one != id).collect();
    if on {
        now.push(id);
    }
    let words = serde_json::to_vec(&now).map_err(|why| why.to_string())?;
    file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| crate::shelf::put(file, &words)).map_err(|why| format!("The pin could not be kept: {}.", why.kind()))
}
