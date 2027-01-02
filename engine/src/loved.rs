//! The favourites: everything that has Navidrome's own star.
//!
//! Other systems call it loved, liked or starred. Here it is one thing, kept in one place: Navidrome. The heart of a song
//! is the player's (`playing::Playing::love`), since the queue's songs carry it. An album and an artist have a key on their
//! own page (`mark`). Everything that has a star is on the Favorites page (`page`).

use std::collections::HashSet;

use serde_json::{Value as Json, json};

use crate::browse::{a_song, an_album, an_artist, in_words};
use crate::subsonic::{Server, Starry};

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

/// The ids of every song and album that has it, for what is told out of the list of the library (`catalogue`): there the hearts
/// are as old as the list.
pub fn ids(server: &Server) -> Option<HashSet<String>> {
    let found = server.starred().ok()?;
    Some(found.songs.into_iter().map(|song| song.id).chain(found.albums.into_iter().map(|album| album.id)).collect())
}
