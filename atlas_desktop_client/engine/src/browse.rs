//! What the app's pages are told about the library: artists, albums, an album's songs, what a search finds.
//!
//! Each function asks Navidrome and hands back JSON for a page to draw, with only what a page needs. No
//! address is in it and nothing that could sign anyone in: a page makes its `media:` addresses from the ids.
//! A failure is a sentence for the screen.
//!
//! A page that asks again for what it has on show (a refresh, or a press on the place it is at already) is not
//! handed the same thing twice. Each answer goes out with a mark, made from all that is in it. The page
//! sends the mark back when it asks again, and when the new answer has the same mark the page is told
//! `{same: true}` and leaves what it shows alone. Navidrome is asked every time: a mark only says whether
//! what it answered has changed. A mark means nothing once the app has closed.
//!
//! Nothing here knows about Tauri: it is tested on the NAS against a pretend Navidrome.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use md5::{Digest, Md5};
use serde_json::json;

/// JSON, as the app's commands hand it to a page.
pub use serde_json::Value as Json;

use crate::account::sentence;
use crate::queue::MOST;
use crate::source::hex;
use crate::sounds;
use crate::subsonic::{Album, AlbumOrder, Artist, Found, Server, Song, SongOrder, SubsonicError};

/// How many albums a list of albums is asked for at a time.
pub const PAGE: usize = 60;
/// How many songs a list of songs is asked for at a time.
pub const SONGS_PAGE: usize = 100;
/// And at a time when all that follow are lined up (`songs_after`): a library of 5,000 takes six calls.
const SONGS_AT_ONCE: usize = 1000;
/// The most a search shows of each kind.
pub const FOUND_ARTISTS: usize = 12;
pub const FOUND_ALBUMS: usize = 24;
pub const FOUND_SONGS: usize = 50;
/// The most characters a search may be.
pub const LONGEST_SEARCH: usize = 100;

/// The most pages of albums on show that are checked, one call to Navidrome each, when a page asks again.
/// With more on show than this, the list starts again from its first page.
pub const MOST_CHECKED: usize = 20;

/// How old what is known of the line to Navidrome may be before a page that asks has it checked: 10 s
/// while the line is up, 3 s while it is down, so that its coming back shows soon.
pub const LINE_OLD_UP: Duration = Duration::from_secs(10);
pub const LINE_OLD_DOWN: Duration = Duration::from_secs(3);

/// How long Navidrome has to refuse the sign-in before it counts as changed. After some wrong tries, from wherever, it turns
/// the right password away too, for 20 s (`account::COUNTED_FOR`).
pub const REFUSED_FOR: Duration = Duration::from_secs(25);

/// How the line to Navidrome stands, for a notice at the top of the page: `{up, why, seconds}`. `why` is a
/// sentence for the screen while the line is down, and null while it is up. `seconds` is how long it has
/// stood this way. Navidrome is asked only when what the other calls have shown is old news.
///
/// `refused` is there, and true, once Navidrome takes the sign-in no more: then the page asks who is signed in again.
pub fn line(server: &Server) -> Json {
    line_checked(server, LINE_OLD_UP, LINE_OLD_DOWN)
}

/// The same, with how old the news may be said by the caller.
pub fn line_checked(server: &Server, old_up: Duration, old_down: Duration) -> Json {
    let line = server.check_line(old_up, old_down);
    let mut told = json!({"up": line.up, "why": line.why.as_deref().map(sentence), "seconds": line.lasted.as_secs()});
    if line.refused.is_some_and(|lasted| lasted >= REFUSED_FOR) {
        told["refused"] = true.into();
    }
    told
}

/// The mark of an answer: the same for the same answer, another for any other.
pub(crate) fn mark_of(answer: &Json) -> String {
    hex(&Md5::digest(answer.to_string().as_bytes()))
}

/// What a page is handed when it has the answer already.
fn same() -> Json {
    json!({"same": true})
}

/// An answer with its mark, the way a page gets it: `{mark, page}`.
pub(crate) fn marked(answer: Json) -> Json {
    json!({"mark": mark_of(&answer), "page": answer})
}

/// An answer for a page that may have it already. `have` is the mark that came with what the page has on
/// show, when it has something. Hands back `{same: true}` when the answer is the one with that mark, and
/// `{mark, page}` when it is not. A failure is handed on as it is.
pub fn unless_had(answer: Result<Json, String>, have: Option<&str>) -> Result<Json, String> {
    let answer = answer?;
    Ok(if have == Some(mark_of(&answer).as_str()) { same() } else { marked(answer) })
}

/// Why a call failed, in words for the screen.
pub(crate) fn in_words(why: SubsonicError) -> String {
    match why {
        // The audio test's words for this name its settings. And once signed in, a refusal is most likely
        // Navidrome's block after wrong tries (see `account`), which passes by itself.
        SubsonicError::Refused { code: 40, .. } => "Navidrome refused the sign-in just now. After several wrong passwords, from this app or another, \
                                                    it turns every call away for up to 20 seconds. Try again in a moment."
            .to_string(),
        other => sentence(&other.to_string()),
    }
}

pub(crate) fn an_artist(artist: &Artist) -> Json {
    json!({"id": artist.id, "name": artist.name, "albums": artist.album_count})
}

/// An album's title, and what tells it from others of the same title, which Navidrome puts behind the name in brackets:
/// "Weezer (Blue Album)". An English name behind one in another script stands there the same way, and stays part of the name.
pub(crate) fn title_of(album: &Album) -> (&str, Option<&str>) {
    let Some(version) = album.version.as_deref() else { return (&album.name, None) };
    let title = album.name.strip_suffix(')').and_then(|name| name.strip_suffix(version)?.strip_suffix(" (")).unwrap_or(&album.name);
    if sounds::in_another_script(title) && !sounds::in_another_script(version) { (&album.name, None) } else { (title, Some(version)) }
}

/// `name` is all of it, for a place with one line, and `title` and `disambig` are its two parts: `disambig` is null for most.
pub(crate) fn an_album(album: &Album) -> Json {
    let (title, disambig) = title_of(album);
    json!({
        "id": album.id,
        "name": album.name,
        "title": title,
        "disambig": disambig,
        "artist": album.artist,
        "artist_id": album.artist_id,
        "year": album.year,
        "songs": album.song_count,
        "seconds": album.duration,
        "cover": album.cover_art,
        "loved": album.starred,
        "facts": facts([
            ("genres", album.genres.join(", ")),
            ("plays", counted(album.plays, "play", "plays")),
            ("songs", album.song_count.map(|count| counted(count, "song", "songs")).unwrap_or_default()),
        ]),
    })
}

/// What a list can show of a song or an album beside its name, each worded for the screen. What is not known
/// is left out. Which of them are on show is the page's to choose.
fn facts<const N: usize>(all: [(&str, String); N]) -> Json {
    all.into_iter().filter(|(_, said)| !said.is_empty()).map(|(name, said)| (name.to_string(), Json::from(said))).collect::<serde_json::Map<_, _>>().into()
}

/// "1 play", "12 plays".
pub(crate) fn counted(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// A file's size as the Mac counts it, a thousand to the next: "24.1 MB", "812 KB".
pub(crate) fn a_size(bytes: u64) -> String {
    if bytes >= 1_000_000 { format!("{:.1} MB", bytes as f64 / 1e6) } else { format!("{} KB", bytes.div_ceil(1000)) }
}

pub(crate) fn a_song(song: &Song) -> Json {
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
        // How long its file is. By this a download knows that the file is another one now.
        "bytes": song.size,
        "track": song.track,
        "disc": song.disc,
        "loved": song.starred,
        // For the queue: what smart shuffle goes by (`queue`). Shown through `facts`.
        "bpm": song.bpm,
        "genres": song.genres,
        "facts": facts([
            ("genres", song.genres.join(", ")),
            ("tempo", song.bpm.map(|bpm| format!("{bpm} BPM")).unwrap_or_default()),
            ("bitrate", song.bit_rate.map(|rate| format!("{rate} kbps")).unwrap_or_default()),
            ("plays", counted(song.plays, "play", "plays")),
            ("size", song.size.map(a_size).unwrap_or_default()),
            ("year", song.year.map(|year| year.to_string()).unwrap_or_default()),
        ]),
    })
}

/// One song: `{id, title, artist, album, album_id, artist_id, cover, seconds, readout, track, disc, loved,
/// facts}`. `loved` is true when the song has Navidrome's star. `facts` is what a list can show beside it.
pub fn song(server: &Server, id: &str) -> Result<Json, String> {
    server.song(id).map(|song| a_song(&song)).map_err(in_words)
}

/// The same, or None when the library has the song no more. Any other failure says nothing about the song: it is asked for once
/// more, and then it is a failure.
pub(crate) fn song_if_there(server: &Server, id: &str) -> Result<Option<Json>, SubsonicError> {
    let ask = || match server.song(id) {
        Ok(song) => Ok(Some(a_song(&song))),
        Err(SubsonicError::Refused { code: 70, .. }) => Ok(None),
        Err(why) => Err(why),
    };
    ask().or_else(|_| ask())
}

/// How many albums are asked for at once (`songs_in`).
const AT_ONCE: usize = 4;

/// Asks for each of these at the same time, and hands back the answers in their order. `broke_off` is what stands for one whose
/// thread did not come back.
pub(crate) fn at_once<A: Sync, R: Send>(what: &[A], ask: impl Fn(&A) -> R + Sync, broke_off: impl Fn() -> R) -> Vec<R> {
    let ask = &ask;
    std::thread::scope(|scope| {
        let asked: Vec<_> = what.iter().map(|one| scope.spawn(move || ask(one))).collect();
        asked.into_iter().map(|one| one.join().unwrap_or_else(|_| broke_off())).collect()
    })
}

/// What Navidrome's answer counts as when asking for it broke off.
pub(crate) fn broke_off<T>() -> Result<T, SubsonicError> {
    Err(SubsonicError::BadAnswer("asking for it broke off".into()))
}

/// Every song of these albums by its id, whole, as a queue takes them. `album` hands over an album's page. One that
/// could not be had is left out, and why the last of them could not be is handed back beside the songs.
pub(crate) fn songs_in(ids: &[&str], album: &(dyn Fn(&str) -> Result<Json, String> + Sync)) -> (HashMap<String, Json>, Option<String>) {
    let mut songs: HashMap<String, Json> = HashMap::new();
    let mut why = None;
    for some in ids.chunks(AT_ONCE) {
        for one in at_once(some, |id| album(id), || Err("Asking for an album broke off.".to_string())) {
            match one {
                Ok(album) => {
                    for song in album["tracks"].as_array().into_iter().flatten() {
                        let mut song = song.clone();
                        for (what, instead) in [("cover", &album["cover"]), ("album", &album["name"])] {
                            if song[what].as_str().unwrap_or_default().is_empty() {
                                song[what] = instead.clone();
                            }
                        }
                        songs.insert(song["id"].as_str().unwrap_or_default().to_string(), song);
                    }
                }
                Err(because) => why = Some(because),
            }
        }
    }
    (songs, why)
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

/// One artist and the artist's albums: `{id, name, loved, albums: [album], groups, newest, genre}`. `newest` is the place in `albums`
/// of the release of the last year, and `genre` the one that most of them have first. Each is null when nobody can say.
pub fn artist(server: &Server, id: &str) -> Result<Json, String> {
    server.artist(id).map(|(artist, albums)| artist_page(&artist, &albums)).map_err(in_words)
}

pub(crate) fn artist_page(artist: &Artist, albums: &[Album]) -> Json {
    let groups = groups(albums);
    // Of several of one year it is the one that the page has first.
    let years = groups.iter().filter_map(|set| set["newest"][0].as_u64()).map(|at| at as usize).filter(|at| albums[*at].year.is_some());
    let newest = years.reduce(|one, other| if albums[other].year > albums[one].year { other } else { one });
    json!({"id": artist.id, "name": artist.name, "loved": artist.starred, "albums": albums.iter().map(an_album).collect::<Vec<_>>(), "groups": groups, "newest": newest, "genre": genre(albums)})
}

/// The genre that most of these albums have first. Of two with as many, the one that comes first.
fn genre(albums: &[Album]) -> Option<&str> {
    let mut many: Vec<(&str, usize)> = Vec::new();
    for genre in albums.iter().filter_map(|album| album.genres.first()).map(String::as_str) {
        match many.iter_mut().find(|(name, _)| *name == genre) {
            Some((_, count)) => *count += 1,
            None => many.push((genre, 1)),
        }
    }
    many.into_iter().reduce(|one, other| if other.1 > one.1 { other } else { one }).map(|(genre, _)| genre)
}

/// How many of an artist's songs are told that were played most (`most_played`), and how many albums are asked for at a time.
const MOST_PLAYED: usize = 20;
const ALBUMS_AT_ONCE: usize = 3;

/// The songs of an artist that were played most here, for where nobody can say which are the best known (`wishes::top`, and told
/// as there): `{songs: [{song}]}`. A song that is on an album and on a single is there once.
pub fn most_played(server: &Server, id: &str) -> Result<Json, String> {
    let mut albums: Vec<Album> = server.artist(id).map_err(in_words)?.1.into_iter().filter(|album| album.plays > 0).collect();
    albums.sort_by_key(|album| std::cmp::Reverse(album.plays));
    let (mut all, mut found): (Vec<Song>, Vec<Song>) = (Vec::new(), Vec::new());
    for few in albums.chunks(ALBUMS_AT_ONCE) {
        // Each play of a song is one of its album too: an album that was played less than the last of these has none that belongs here.
        if found.get(MOST_PLAYED - 1).is_some_and(|last| last.plays >= few[0].plays) {
            break;
        }
        let told = std::thread::scope(|scope| few.iter().map(|album| scope.spawn(|| server.album(&album.id))).collect::<Vec<_>>().into_iter().map(|one| one.join()).collect::<Vec<_>>());
        for one in told {
            all.extend(one.map_err(|_| "ATLAS stopped part way.".to_string())?.map_err(in_words)?.1);
        }
        found = all.iter().filter(|song| song.plays > 0 && is_by(song, id)).cloned().collect();
        found.sort_by_key(|song| std::cmp::Reverse(song.plays));
        let mut titles = HashSet::new();
        found.retain(|song| titles.insert(song.title.to_lowercase()));
    }
    found.truncate(MOST_PLAYED);
    Ok(json!({"songs": found.iter().map(|song| json!({"song": a_song(song)})).collect::<Vec<_>>()}))
}

/// True when a song is by this artist, as far as anybody says whose it is: an album of theirs can have songs by others.
fn is_by(song: &Song, id: &str) -> bool {
    song.artist_ids.iter().chain(&song.artist_id).any(|one| one == id) || (song.artist_ids.is_empty() && song.artist_id.is_none())
}

/// The kinds of release an artist's page is set out in, in the order they are shown, each with its
/// heading.
const KINDS: [(&str, &str); 11] = [
    ("album", "Albums"),
    ("ep", "EPs"),
    ("single", "Singles"),
    ("mixtape", "Mixtapes"),
    ("live", "Live"),
    ("compilation", "Compilations"),
    ("soundtrack", "Soundtracks"),
    ("remix", "Remixes"),
    ("dj-mix", "DJ mixes"),
    ("demo", "Demos"),
    ("other", "Other releases"),
];

/// Which kind an album is shown under, from what its files say it is (MusicBrainz's release types, as
/// Navidrome passes them on) and whether Navidrome marks it as a compilation.
///
/// MusicBrainz gives a release one main type (album, EP, single) and any number of others beside it
/// (live, compilation, soundtrack, remix, mixtape/street, DJ-mix, demo). One of the others wins: a live
/// album is shown under Live, not among the studio albums. A type not named here, or none, is "other".
pub fn kind(types: &[String], compilation: bool) -> &'static str {
    let has = |wanted: &str| types.iter().any(|kind| kind == wanted);
    if has("mixtape/street") || has("mixtape") {
        "mixtape"
    } else if let Some(beside) = ["live", "compilation", "soundtrack", "remix", "dj-mix", "demo"].into_iter().find(|kind| has(kind)) {
        beside
    } else if let Some(main) = ["album", "ep", "single"].into_iter().find(|kind| has(kind)) {
        main
    } else if compilation {
        "compilation"
    } else {
        "other"
    }
}

/// An artist's albums by kind: `[{kind, label, at, newest, oldest, name}]`. `at` are places in the list of
/// albums, in the order Navidrome gave them. `newest` and `oldest` are the same places by year (see
/// `by_year`), and `name` by the albums' names, whatever their capitals. A kind with no album is left out. When Navidrome says of no album what kind it is, they
/// are one group with no kind and no label: the page then shows them as one list. No albums, no groups.
fn groups(albums: &[Album]) -> Vec<Json> {
    let group = |kind: Option<&str>, label: &str, at: Vec<usize>| json!({"kind": kind, "label": label, "newest": by_year(albums, &at, true), "oldest": by_year(albums, &at, false), "name": by_name(albums, &at), "at": at});
    if albums.is_empty() {
        return Vec::new();
    }
    if albums.iter().all(|album| album.release_types.is_empty() && !album.compilation) {
        return vec![group(None, "", (0..albums.len()).collect())];
    }
    KINDS
        .iter()
        .filter_map(|(wanted, name)| {
            let at: Vec<usize> = albums.iter().enumerate().filter(|(_, album)| kind(&album.release_types, album.compilation) == *wanted).map(|(at, _)| at).collect();
            (!at.is_empty()).then(|| group(Some(wanted), name, at))
        })
        .collect()
}

/// These places in the list of albums, by the albums' names. Capitals count for nothing.
fn by_name(albums: &[Album], at: &[usize]) -> Vec<usize> {
    let mut sorted = at.to_vec();
    sorted.sort_by_key(|&at| albums[at].name.to_lowercase());
    sorted
}

/// These places in the list of albums, by year: the newest first, or the oldest first. Albums of one year
/// stay in the order they were in. An album with no year comes last either way: nothing is known of it.
fn by_year(albums: &[Album], at: &[usize], newest: bool) -> Vec<usize> {
    let mut sorted = at.to_vec();
    sorted.sort_by_key(|&at| match albums[at].year {
        Some(year) => (0, if newest { -i64::from(year) } else { i64::from(year) }),
        None => (1, 0),
    });
    sorted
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

fn song_order(name: &str) -> Result<SongOrder, String> {
    match name {
        "title" => Ok(SongOrder::ByTitle),
        "artist" => Ok(SongOrder::ByArtist),
        "newest" => Ok(SongOrder::Newest),
        "plays" => Ok(SongOrder::MostPlayed),
        _ => Err("That is not an order songs can be listed in.".to_string()),
    }
}

/// The next `SONGS_PAGE` songs of the library, leaving out the first `from`: `{songs: [song], next, total}`.
/// `order` is "title", "artist", "newest" (added last, first) or "plays" (played most, first). `next` is as in
/// `albums`. `total` is how many songs there are in all, or null.
pub fn songs(server: &Server, order: &str, from: usize) -> Result<Json, String> {
    let found = server.songs(song_order(order)?, SONGS_PAGE, from).map_err(in_words)?;
    let next = (found.taken >= SONGS_PAGE).then(|| from + found.taken);
    Ok(json!({"songs": found.songs.iter().map(a_song).collect::<Vec<_>>(), "next": next, "total": found.total}))
}

/// Albums asked for again by a page that has some on show. `have` is the marks of the pages it has, in
/// order from the first. Each of those pages is asked for again, until one is not what the page has. Hands
/// back `{same: true}` when every one is, and the page then leaves what it shows alone. When one is not, or
/// the page has none, or more than `MOST_CHECKED`, hands back the first page as `{mark, page}`, and the
/// list starts again from there.
pub fn albums_again(server: &Server, order: &str, have: &[String]) -> Result<Json, String> {
    check_albums(have, |from| albums(server, order, from))
}

/// Check each visible page with the same loader used by the More button.
pub fn check_albums(have: &[String], load: impl Fn(usize) -> Result<Json, String>) -> Result<Json, String> {
    let mut first = None;
    if !have.is_empty() && have.len() <= MOST_CHECKED {
        let mut all = true;
        for (at, mark) in have.iter().enumerate() {
            // Every page before the last one on show is a full one, so the page at `at` starts here.
            let page = load(at * PAGE)?;
            let is_it = mark_of(&page) == *mark;
            if at == 0 {
                first = Some(page);
            }
            if !is_it {
                all = false;
                break;
            }
        }
        if all {
            return Ok(same());
        }
    }
    // The first page was asked for a moment ago, when any was. It is not asked for twice.
    let first = match first {
        Some(page) => page,
        None => load(0)?,
    };
    Ok(marked(first))
}

/// A whole list asked for again by a page that has some parts of it on show. `have` is the marks of those parts, in order from
/// the first. Each is asked for again with what `load` asks, as More does. Hands back `{same: true}` when nothing on show has
/// changed, and otherwise `{parts: [part]}`: as many as the page has, for as long as the list goes on, each `{same: true}` or
/// `{mark, page}`. So the list on show stays as long as it was, and only what is another is drawn again.
pub fn check_parts(have: &[String], load: impl Fn(usize) -> Result<Json, String>) -> Result<Json, String> {
    let (mut parts, mut next) = (Vec::new(), Some(0));
    for mark in have {
        let Some(from) = next else { break };
        let page = load(from)?;
        next = page["next"].as_u64().and_then(|next| usize::try_from(next).ok());
        parts.push(unless_had(Ok(page), Some(mark))?);
    }
    if parts.len() == have.len() && parts.iter().all(|part| *part == same()) {
        return Ok(same());
    }
    Ok(json!({"parts": parts}))
}

/// Every song of the library in an order of `songs`, leaving out the first `from`, as far as a queue holds them.
pub fn songs_after(server: &Server, order: &str, from: usize) -> Result<Vec<Json>, String> {
    let order = song_order(order)?;
    let (mut all, mut from) = (Vec::new(), from);
    while all.len() < MOST {
        let found = server.songs(order, SONGS_AT_ONCE, from).map_err(in_words)?;
        all.extend(found.songs.iter().map(a_song));
        from += found.taken;
        if found.taken < SONGS_AT_ONCE {
            break;
        }
    }
    Ok(all)
}

/// One album and its songs: an album's fields, and `discs` (how many discs its songs are on) and
/// `tracks: [song]`.
pub fn album(server: &Server, id: &str) -> Result<Json, String> {
    server.album(id).map(|(album, songs)| album_page(&album, &songs)).map_err(in_words)
}

pub(crate) fn album_page(album: &Album, songs: &[Song]) -> Json {
    let mut discs: Vec<Option<u32>> = songs.iter().map(|song| song.disc).collect();
    discs.sort_unstable();
    discs.dedup();
    let mut page = an_album(album);
    page["discs"] = json!(discs.len().max(1));
    page["tracks"] = songs.iter().map(a_song).collect();
    page
}

/// What a search for `words` finds: `{words, artists: [{id, name, albums}], albums: [album], songs: [song],
/// more: {artists, albums, songs}}`. `words` is what was searched for, tidied: no space at either end and one
/// space between words. Each list is cut at what a search shows (`FOUND_ARTISTS` and so on), and `more` says
/// which lists were cut. With no words, Navidrome is not asked and nothing is found.
pub fn search(server: &Server, words: &str) -> Result<Json, String> {
    let words = asked_for(words)?;
    if words.is_empty() {
        return Ok(found_page(&words, Found::default()));
    }
    // One more of each is asked for than is shown. When it comes, there is more than is shown.
    let found = server.search(&words, FOUND_ARTISTS + 1, FOUND_ALBUMS + 1, FOUND_SONGS + 1).map_err(in_words)?;
    Ok(found_page(&words, found))
}

/// The words of a search, tidied.
pub(crate) fn asked_for(words: &str) -> Result<String, String> {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() > LONGEST_SEARCH {
        return Err(format!("That is too long to search for. Use {LONGEST_SEARCH} characters or fewer."));
    }
    Ok(words)
}

/// The page of what was found: of each kind one more than is shown, when there is more.
pub(crate) fn found_page(words: &str, mut found: Found) -> Json {
    let more = json!({"artists": found.artists.len() > FOUND_ARTISTS, "albums": found.albums.len() > FOUND_ALBUMS, "songs": found.songs.len() > FOUND_SONGS});
    found.artists.truncate(FOUND_ARTISTS);
    found.albums.truncate(FOUND_ALBUMS);
    found.songs.truncate(FOUND_SONGS);
    json!({
        "words": words,
        "artists": found.artists.iter().map(an_artist).collect::<Vec<_>>(),
        "albums": found.albums.iter().map(an_album).collect::<Vec<_>>(),
        "songs": found.songs.iter().map(a_song).collect::<Vec<_>>(),
        "more": more,
    })
}
