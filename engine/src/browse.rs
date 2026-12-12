//! What the app's pages are told about the library: artists, albums, an album's songs, what a search finds.
//!
//! Each function asks Navidrome and hands back JSON for a page to draw, with only what a page needs. No
//! address is in it and nothing that could sign anyone in: a page makes its `media:` addresses from the ids.
//! A failure is a sentence for the screen.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use serde_json::json;

/// JSON, as the app's commands hand it to a page.
pub use serde_json::Value as Json;

use crate::account::sentence;
use crate::subsonic::{Album, AlbumOrder, Artist, Server, Song, SubsonicError};

/// How many albums a list of albums is asked for at a time.
pub const PAGE: usize = 60;
/// The most a search shows of each kind.
pub const FOUND_ARTISTS: usize = 12;
pub const FOUND_ALBUMS: usize = 24;
pub const FOUND_SONGS: usize = 50;
/// The most characters a search may be.
pub const LONGEST_SEARCH: usize = 100;

/// Why a call failed, in words for the screen.
fn in_words(why: SubsonicError) -> String {
    match why {
        // The audio test's words for this name its settings. And once signed in, a refusal is most likely
        // Navidrome's block after wrong tries (see `account`), which passes by itself.
        SubsonicError::Refused { code: 40, .. } => "Navidrome refused the sign-in just now. After several wrong passwords, from this app or another, \
                                                    it turns every call away for up to 20 seconds. Try again in a moment."
            .to_string(),
        other => sentence(&other.to_string()),
    }
}

fn an_artist(artist: &Artist) -> Json {
    json!({"id": artist.id, "name": artist.name, "albums": artist.album_count})
}

fn an_album(album: &Album) -> Json {
    json!({
        "id": album.id,
        "name": album.name,
        "artist": album.artist,
        "artist_id": album.artist_id,
        "year": album.year,
        "songs": album.song_count,
        "seconds": album.duration,
        "cover": album.cover_art,
    })
}

fn a_song(song: &Song) -> Json {
    json!({
        "id": song.id,
        "title": song.title,
        "artist": song.artist,
        "album": song.album,
        "album_id": song.album_id,
        "artist_id": song.artist_id,
        "cover": song.cover_art,
        "seconds": song.duration,
        "readout": song.readout(),
        "track": song.track,
        "disc": song.disc,
    })
}

/// One song: `{id, title, artist, album, album_id, artist_id, cover, seconds, readout, track, disc}`.
pub fn song(server: &Server, id: &str) -> Result<Json, String> {
    server.song(id).map(|song| a_song(&song)).map_err(in_words)
}

/// Every artist, filed by letter: `[{letter, artists: [{id, name, albums}]}]`.
pub fn artists(server: &Server) -> Result<Json, String> {
    let letters = server.artists().map_err(in_words)?;
    Ok(letters
        .iter()
        .map(|letter| {
            let artists: Vec<Json> = letter.artists.iter().map(an_artist).collect();
            json!({"letter": letter.name, "artists": artists})
        })
        .collect())
}

/// One artist and the artist's albums: `{id, name, albums: [album]}`.
pub fn artist(server: &Server, id: &str) -> Result<Json, String> {
    let (artist, albums) = server.artist(id).map_err(in_words)?;
    Ok(json!({"id": artist.id, "name": artist.name, "albums": albums.iter().map(an_album).collect::<Vec<_>>()}))
}

/// The next `PAGE` albums of the library, leaving out the first `from`: `{albums: [album], next}`. `order` is
/// "newest" (added last, first), "name" or "artist". `next` is what to pass as `from` for the ones after
/// these, or null when the list has run out.
pub fn albums(server: &Server, order: &str, from: usize) -> Result<Json, String> {
    let order = match order {
        "newest" => AlbumOrder::Newest,
        "name" => AlbumOrder::ByName,
        "artist" => AlbumOrder::ByArtist,
        _ => return Err("That is not an order albums can be listed in.".to_string()),
    };
    let albums = server.albums(order, PAGE, from).map_err(in_words)?;
    // A full page means there may be more. A short one is the end.
    let next = (albums.len() >= PAGE).then(|| from + albums.len());
    Ok(json!({"albums": albums.iter().map(an_album).collect::<Vec<_>>(), "next": next}))
}

/// One album and its songs: an album's fields, and `discs` (how many discs its songs are on) and
/// `tracks: [song]`.
pub fn album(server: &Server, id: &str) -> Result<Json, String> {
    let (album, songs) = server.album(id).map_err(in_words)?;
    let mut discs: Vec<Option<u32>> = songs.iter().map(|song| song.disc).collect();
    discs.sort_unstable();
    discs.dedup();
    let mut page = an_album(&album);
    page["discs"] = json!(discs.len().max(1));
    page["tracks"] = songs.iter().map(a_song).collect();
    Ok(page)
}

/// What a search for `words` finds: `{words, artists: [{id, name, albums}], albums: [album], songs: [song],
/// more: {artists, albums, songs}}`. `words` is what was searched for, tidied: no space at either end and one
/// space between words. Each list is cut at what a search shows (`FOUND_ARTISTS` and so on), and `more` says
/// which lists were cut. With no words, Navidrome is not asked and nothing is found.
pub fn search(server: &Server, words: &str) -> Result<Json, String> {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() {
        return Ok(json!({"words": "", "artists": [], "albums": [], "songs": [], "more": {"artists": false, "albums": false, "songs": false}}));
    }
    if words.chars().count() > LONGEST_SEARCH {
        return Err(format!("That is too long to search for. Use {LONGEST_SEARCH} characters or fewer."));
    }
    // One more of each is asked for than is shown. When it comes, there is more than is shown.
    let mut found = server.search(&words, FOUND_ARTISTS + 1, FOUND_ALBUMS + 1, FOUND_SONGS + 1).map_err(in_words)?;
    let more = json!({"artists": found.artists.len() > FOUND_ARTISTS, "albums": found.albums.len() > FOUND_ALBUMS, "songs": found.songs.len() > FOUND_SONGS});
    found.artists.truncate(FOUND_ARTISTS);
    found.albums.truncate(FOUND_ALBUMS);
    found.songs.truncate(FOUND_SONGS);
    Ok(json!({
        "words": words,
        "artists": found.artists.iter().map(an_artist).collect::<Vec<_>>(),
        "albums": found.albums.iter().map(an_album).collect::<Vec<_>>(),
        "songs": found.songs.iter().map(a_song).collect::<Vec<_>>(),
        "more": more,
    }))
}
