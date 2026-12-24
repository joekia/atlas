//! The favourite: Navidrome's own star on a song, set and taken off by one button.
//!
//! Other systems call it loved, liked or starred. Here it is one thing, kept in one place: Navidrome.
//! The queue's songs carry `loved`, as Navidrome said when they were fetched, and this file keeps that in
//! step when the button is pressed.
//!
//! What a song carries can be out of date: a list on a page keeps what it knew when it was fetched, and
//! the star can be set from Navidrome's own page or from another player. So when a song starts, Navidrome
//! is asked (`refresh`), and what it says is what the button shows.
//!
//! An album and an artist can have the star too: a key on their own page sets it (`mark`). Everything that has
//! one is on the Favorites page (`page`).

use std::sync::Mutex;

use serde_json::{Value as Json, json};

use crate::browse::{a_song, an_album, an_artist, in_words};
use crate::queue::Queue;
use crate::subsonic::{Server, Starry};

/// A press on the favourite button: the song that is current in the queue gets Navidrome's star, or
/// loses it when it has one. Gives the queue as a page is told it, with the song's new standing. When
/// Navidrome could not be told, the queue stays as it was and the reason comes back.
pub fn toggle(server: &Server, queue: &Mutex<Queue>) -> Result<Json, String> {
    let lock = || queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (id, loved) = lock().loved().ok_or_else(|| "Nothing is playing.".to_string())?;
    // Navidrome is asked with the queue let go, so that a slow answer holds nothing up.
    server.star(Starry::Song, &id, !loved).map_err(in_words)?;
    let mut queue = lock();
    let then = queue.set_loved(&id, !loved);
    Ok(queue.told(then))
}

/// Asks Navidrome whether the song that is current in the queue has its star, and marks the queue's song
/// as Navidrome says. Gives the queue as a page is told it, and the player stays as it is. When Navidrome
/// could not be asked, the queue stays as it was and the reason comes back.
pub fn refresh(server: &Server, queue: &Mutex<Queue>) -> Result<Json, String> {
    let lock = || queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (id, _) = lock().loved().ok_or_else(|| "Nothing is playing.".to_string())?;
    let starred = server.song(&id).map_err(in_words)?.starred;
    let mut queue = lock();
    let then = queue.set_loved(&id, starred);
    Ok(queue.told(then))
}

/// Gives any song Navidrome's star, or takes it off: the heart of a row in a list. Gives the queue as a page is told it,
/// in which the song says so wherever it is. The player stays as it is.
pub fn song(server: &Server, queue: &Mutex<Queue>, id: &str, on: bool) -> Result<Json, String> {
    server.star(Starry::Song, id, on).map_err(in_words)?;
    let mut queue = queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let then = queue.set_loved(id, on);
    Ok(queue.told(then))
}

/// Gives an album or an artist Navidrome's star, or takes it off: `{loved}`, how it stands now.
pub fn mark(server: &Server, kind: &str, id: &str, on: bool) -> Result<Json, String> {
    let what = match kind {
        "album" => Starry::Album,
        "artist" => Starry::Artist,
        _ => return Err("Only an album or an artist can be loved here.".to_string()),
    };
    server.star(what, id, on).map_err(in_words)?;
    Ok(json!({"loved": on}))
}

/// Everything that has Navidrome's star, what got it last first: `{songs, seconds, albums, artists}`. `seconds` is
/// how long the songs play together.
pub fn page(server: &Server) -> Result<Json, String> {
    let found = server.starred().map_err(in_words)?;
    Ok(json!({
        "songs": found.songs.iter().map(a_song).collect::<Vec<_>>(),
        "seconds": found.songs.iter().filter_map(|song| song.duration).sum::<u64>(),
        "albums": found.albums.iter().map(an_album).collect::<Vec<_>>(),
        "artists": found.artists.iter().map(an_artist).collect::<Vec<_>>(),
    }))
}
