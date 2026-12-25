//! The Library page: a row of the albums that came last, a row of the artists who are played most, and the songs that are,
//! each with how many there are in all. The whole lists are pages of their own (`browse`).

use std::cmp::Reverse;
use std::collections::HashMap;
use std::thread;

use serde_json::json;

use crate::browse::{Json, a_song, an_album, an_artist, in_words};
use crate::subsonic::{Album, Artist, Server, SongOrder};

/// How many of each the page gets. It shows one row of the albums and the artists, as many as fit in the window.
pub const ALBUMS: usize = 14;
pub const ARTISTS: usize = 14;
pub const SONGS: usize = 8;

/// `{albums: {count, newest: [album]}, artists: {count, often: [artist]}, songs: {count, most: [song]}}`, each as in
/// `browse`. The count of the songs is null when Navidrome does not say.
pub fn page(server: &Server) -> Result<Json, String> {
    let (albums, artists, songs) = thread::scope(|all| {
        let (artists, songs) = (all.spawn(|| server.artists().map_err(in_words)), all.spawn(|| server.songs(SongOrder::MostPlayed, SONGS, 0).map_err(in_words)));
        let albums = server.every_album().map_err(in_words);
        let stopped = || "Asking stopped part way.".to_string();
        (albums, artists.join().unwrap_or_else(|_| Err(stopped())), songs.join().unwrap_or_else(|_| Err(stopped())))
    });
    let (albums, songs) = (albums?, songs?);
    let artists: Vec<Artist> = artists?.into_iter().flat_map(|letter| letter.artists).collect();
    Ok(json!({
        "albums": {"count": albums.len(), "newest": albums.iter().take(ALBUMS).map(an_album).collect::<Vec<_>>()},
        "artists": {"count": artists.len(), "often": often(&artists, &albums).into_iter().map(an_artist).collect::<Vec<_>>()},
        "songs": {"count": songs.total, "most": songs.songs.iter().map(a_song).collect::<Vec<_>>()},
    }))
}

/// Who is played most: by the plays of all their albums, and an album by two of them counts for both. Among those who were
/// never played, the ones with the most albums come first. "Various Artists" is nobody.
fn often<'a>(artists: &'a [Artist], albums: &[Album]) -> Vec<&'a Artist> {
    let mut plays: HashMap<&str, u64> = HashMap::new();
    for album in albums {
        for id in &album.artist_ids {
            *plays.entry(id).or_default() += album.plays;
        }
    }
    let mut all: Vec<&Artist> = artists.iter().filter(|artist| !artist.name.eq_ignore_ascii_case("various artists")).collect();
    all.sort_by_key(|artist| Reverse((plays.get(artist.id.as_str()).copied().unwrap_or(0), artist.album_count.unwrap_or(0))));
    all.truncate(ARTISTS);
    all
}
