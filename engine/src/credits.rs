//! Who made a song: who sang and played on it, wrote it, produced it and recorded it, everything of theirs in the
//! library, which artists are connected through them, and the chain between any two (`chain`).
//!
//! Atlas reads the credits from MusicBrainz, Apple Music and the songs' own tags and lists them by Navidrome's ids
//! (`credits_rows` in its `server/atlas.py`). The list is kept, so all of it but the pages of people nobody opened yet
//! is there offline. A person's photo is fetched when it is first shown: `media://localhost/face/<file>`.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use crate::atlas::{self, Got};
use crate::browse::{Json, a_song, an_album, in_words};
use crate::looks::{piece, refused};
use crate::media::{Answer, Desk};
use crate::shelf::{self, Shelf, held};
use crate::subsonic::{Album, Server, Song, SubsonicError};

mod chain;
pub use chain::Ask;

/// The credits change when Atlas has gone through the library again, which it does once a day at most.
const GOOD: Duration = Duration::from_secs(6 * 3600);
/// No photo of a person weighs more. Atlas makes them 50 KB or so.
const MOST: u64 = 4 * 1024 * 1024;
/// How many albums are asked for at once for a person's page.
const AT_ONCE: usize = 4;
/// The people a person's page names, and the artists an artist's page does.
const OTHERS: usize = 12;
const CONNECTED: usize = 8;
/// Two artists are connected by someone who at least produced for both. A studio's engineer connects everyone.
const COUNTS: f64 = 1.5;

/// The parts a song's people are shown in.
const PARTS: [&str; 4] = ["Performed by", "Written by", "Produced by", "Recorded and mixed by"];
const PERFORMED: u8 = 0;
const WRITTEN: u8 = 1;
const PRODUCED: u8 = 2;
const RECORDED: u8 = 3;

pub struct Credits {
    shelf: Shelf,
    /// The list, read once.
    book: Mutex<Option<(Arc<Value>, Arc<Book>)>>,
}

impl Default for Credits {
    fn default() -> Credits {
        Credits { shelf: Shelf::new("/api/credits", "credits.json", &["webp"]).good_for(GOOD).with_names(is_a_face), book: Mutex::default() }
    }
}

struct Person {
    id: String,
    name: String,
    photo: Option<String>,
}

/// Atlas's list, with every place in it checked.
struct Book {
    people: Vec<Person>,
    what: Vec<Did>,
    /// Navidrome's id of each album, and Atlas's ids of the artists it is by.
    albums: Vec<(String, Vec<String>)>,
    /// The artists with albums of their own: their names by Atlas's id, which is also their id among the people.
    artists: HashMap<String, String>,
    /// A song's album, and who did what on it.
    songs: HashMap<String, (usize, Vec<(usize, usize)>)>,
    at: HashMap<String, usize>,
    /// The songs each of the people is on.
    of: Vec<Vec<String>>,
}

/// What somebody did, in words.
#[derive(Default)]
struct Did {
    /// The part it belongs to, its place among what one person did, and the words.
    words: Vec<(u8, u8, String)>,
    /// How much it says about an artist: a voice or a song more than a mix.
    weight: f64,
}

impl Credits {
    /// Keeps what is fetched in this folder. Without one, nobody is named.
    pub fn open(&self, dir: PathBuf) {
        self.shelf.open(dir);
    }

    /// Atlas's list, and the same as it was read.
    fn book(&self, server: &Server) -> Result<(Arc<Value>, Arc<Book>), String> {
        let list = self.shelf.list(server, |list, name| list["people"].as_array().is_some_and(|people| people.iter().any(|one| one[2] == name)))?;
        let mut kept = held(&self.book);
        if let Some((of, book)) = &*kept
            && Arc::ptr_eq(of, &list)
        {
            return Ok((list, book.clone()));
        }
        let book = Arc::new(read(&list));
        *kept = Some((list.clone(), book.clone()));
        Ok((list, book))
    }

    /// Who made a song: `{people, parts: [{name, people: [{id, name, photo, did, songs}]}]}`. Everyone is named once,
    /// in the first part they belong to, with all they did on it. `songs` is how many of the library's songs they are
    /// on. `people` is 0 when nobody is named for it.
    pub fn song(&self, server: &Server, id: &str) -> Result<Json, String> {
        let (_, book) = self.book(server)?;
        let Some((album, named)) = book.songs.get(id) else { return Ok(json!({"people": 0, "parts": []})) };
        let own = &book.albums[*album].1;
        let mut people: Vec<(usize, Vec<usize>)> = Vec::new();
        for (who, what) in named {
            match people.iter_mut().find(|(one, _)| one == who) {
                Some((_, all)) => all.push(*what),
                None => people.push((*who, vec![*what])),
            }
        }
        let mut told: Vec<_> = people
            .into_iter()
            .map(|(who, what)| {
                let words = words(what.iter().map(|what| &book.what[*what]));
                let first = words.first().map_or((RECORDED, u8::MAX), |(part, rank, _)| (*part, *rank));
                // The artist first, then by what they did, who did more of it first.
                ((first.0, !own.contains(&book.people[who].id), first.1, Reverse(words.len())), who, words)
            })
            .collect();
        told.sort_by_key(|(order, _, _)| *order);
        let parts: Vec<Json> = PARTS
            .iter()
            .enumerate()
            .filter_map(|(at, name)| {
                let people: Vec<Json> = told.iter().filter(|(order, _, _)| order.0 as usize == at).map(|(_, who, words)| a_person(&book, *who, json!({"did": sentence(words)}))).collect();
                (!people.is_empty()).then(|| json!({"name": name, "people": people}))
            })
            .collect();
        Ok(json!({"people": told.len(), "parts": parts}))
    }

    /// The artists with albums of their own, by MusicBrainz's ids: Navidrome's id of each, or null when it has none by
    /// that name.
    pub(crate) fn artists(&self, server: &Server) -> Result<serde_json::Map<String, Value>, String> {
        let (_, book) = self.book(server)?;
        let pages = pages(server)?;
        Ok(book.artists.iter().map(|(id, name)| (id.clone(), json!(pages.get(&letters(name))))).collect())
    }

    /// The id Atlas has for an artist with this name and these albums (Navidrome's ids). It is MusicBrainz's, where that
    /// knows the artist.
    pub(crate) fn id_of(&self, server: &Server, name: &str, albums: &[String]) -> Result<Option<String>, String> {
        let (list, _) = self.book(server)?;
        Ok(shelf::whose(&list, name, albums).and_then(|one| one["id"].as_str()).map(str::to_string))
    }

    /// Everything of one person in the library: `{id, name, photo, did, songs, artist, by, albums, with}`. `artist` is
    /// their own page's id when they are one of the library's artists, `by` whose songs these are, the most first, and
    /// `with` whom they made songs with. Each of `albums` is an album with only their songs on it as `tracks`, each
    /// with what they did on it (`did`), the newest album first.
    pub fn person(&self, server: &Server, id: &str) -> Result<Json, String> {
        let (_, book) = self.book(server)?;
        let who = *book.at.get(id).ok_or("Nobody by that name is in Atlas's credits any more.")?;
        let mut on: Vec<(usize, HashMap<&str, String>)> = Vec::new();
        let (mut did, mut by, mut with) = (BTreeMap::<(u8, u8, String), usize>::new(), BTreeMap::<&str, usize>::new(), HashMap::<usize, usize>::new());
        for song in &book.of[who] {
            let (album, named) = &book.songs[song];
            let words = words(named.iter().filter(|(one, _)| *one == who).map(|(_, what)| &book.what[*what]));
            for word in &words {
                *did.entry(word.clone()).or_default() += 1;
            }
            for artist in book.albums[*album].1.iter().filter_map(|artist| book.artists.get(artist)) {
                *by.entry(artist).or_default() += 1;
            }
            let others: HashSet<usize> = named.iter().filter(|(one, what)| *one != who && book.what[*what].weight >= COUNTS && !is_nobody(&book.people[*one].name)).map(|(one, _)| *one).collect();
            for other in others {
                *with.entry(other).or_default() += 1;
            }
            match on.iter_mut().find(|(one, _)| one == album) {
                Some((_, songs)) => _ = songs.insert(song, sentence(&words)),
                None => on.push((*album, HashMap::from([(song.as_str(), sentence(&words))]))),
            }
        }
        let ids: Vec<&str> = on.iter().map(|(album, _)| book.albums[*album].0.as_str()).collect();
        let mut found = albums(server, &ids)?;
        found.sort_by_key(|(album, _)| Reverse(album.year));
        let mut songs = 0;
        let mut told = Vec::new();
        for (album, tracks) in &found {
            let Some((_, theirs)) = on.iter().find(|(at, _)| book.albums[*at].0 == album.id) else { continue };
            let tracks: Vec<Json> = tracks
                .iter()
                .filter_map(|track| {
                    let mut song = a_song(track);
                    song["did"] = json!(theirs.get(track.id.as_str())?);
                    Some(song)
                })
                .collect();
            if tracks.is_empty() {
                continue;
            }
            songs += tracks.len();
            let mut page = an_album(album);
            page["tracks"] = json!(tracks);
            told.push(page);
        }
        // What they did most. The work at the desk comes after the rest.
        let mut most: Vec<((u8, u8, String), usize)> = did.into_iter().collect();
        most.sort_by_key(|((part, _, _), count)| (*part == RECORDED, Reverse(*count)));
        let most: Vec<_> = most.into_iter().take(4).map(|(word, _)| word).collect();
        let mut with: Vec<(usize, usize)> = with.into_iter().collect();
        with.sort_by_key(|(other, count)| (Reverse(*count), book.people[*other].name.to_lowercase()));
        let mut by: Vec<(&str, usize)> = by.into_iter().collect();
        by.sort_by_key(|(name, count)| (Reverse(*count), *name));
        let mut page = a_person(&book, who, json!({"did": sentence(&most)}));
        page["songs"] = json!(songs);
        page["artist"] = match book.artists.get(id) {
            Some(name) => json!(pages(server)?.get(&letters(name))),
            None => Value::Null,
        };
        page["by"] = json!(by.iter().map(|(name, _)| name).collect::<Vec<_>>());
        page["albums"] = json!(told);
        page["with"] = with.iter().take(OTHERS).map(|(other, count)| a_person(&book, *other, json!({"songs": count}))).collect();
        Ok(page)
    }

    /// The library's artists who are connected with this one (its name, and Navidrome's ids of its albums), the closest
    /// first: `[{id, name, through: [{id, name, photo, here, there}], more}]`. `through` is who connects them, with how
    /// many of the songs of each they are on. One of the two artists is among them when they are on the other's songs.
    pub fn connected(&self, server: &Server, name: &str, albums: &[String]) -> Result<Json, String> {
        let (list, book) = self.book(server)?;
        let Some(mine) = shelf::whose(&list, name, albums).and_then(|one| one["id"].as_str()) else { return Ok(json!([])) };
        let mut found: HashMap<&str, Vec<(f64, usize, usize, usize)>> = HashMap::new();
        for (who, person) in book.people.iter().enumerate().filter(|(_, person)| !is_nobody(&person.name)) {
            // On whose songs they are: how many, and the most they did on any of them.
            let mut on: HashMap<&str, (usize, f64)> = HashMap::new();
            for song in &book.of[who] {
                let (album, named) = &book.songs[song];
                let weight = named.iter().filter(|(one, _)| *one == who).map(|(_, what)| book.what[*what].weight).fold(0.0, f64::max);
                for artist in book.albums[*album].1.iter().filter(|artist| book.artists.contains_key(*artist)) {
                    let at = on.entry(artist).or_default();
                    *at = (at.0 + 1, at.1.max(weight));
                }
            }
            let is_mine = person.id == mine;
            let here = on.get(mine).copied();
            // Only an artist's own hand in the other's songs counts when it is one of the two.
            if let Some((id, _)) = book.artists.get_key_value(&person.id)
                && !is_mine
                && let Some((songs, weight)) = here
            {
                found.entry(id).or_default().push((1.5 * close(weight, songs), who, songs, 0));
            }
            for (artist, (songs, weight)) in on {
                if artist == mine || artist == person.id {
                    continue;
                }
                match (is_mine, here) {
                    (true, _) => found.entry(artist).or_default().push((1.5 * close(weight, songs), who, 0, songs)),
                    (false, Some((mine, other))) => found.entry(artist).or_default().push((close(weight.min(other), songs.min(mine)), who, mine, songs)),
                    _ => {}
                }
            }
        }
        let pages = pages(server)?;
        let mut told: Vec<(f64, &str, Json)> = Vec::new();
        for (artist, mut through) in found {
            through.retain(|(close, ..)| *close >= COUNTS);
            let (Some(name), false) = (book.artists.get(artist), through.is_empty()) else { continue };
            let Some(id) = pages.get(&letters(name)) else { continue };
            through.sort_by(|one, other| other.0.total_cmp(&one.0).then_with(|| book.people[one.1].name.cmp(&book.people[other.1].name)));
            let people: Vec<Json> = through.iter().take(3).map(|(_, who, here, there)| a_person(&book, *who, json!({"here": here, "there": there}))).collect();
            told.push((through.iter().map(|(close, ..)| close).sum(), name, json!({"id": id, "name": name, "more": through.len() - people.len(), "through": people})));
        }
        told.sort_by(|one, other| other.0.total_cmp(&one.0).then_with(|| one.1.cmp(other.1)));
        Ok(told.into_iter().take(CONNECTED).map(|(_, _, one)| one).collect())
    }

    /// Answers a page with the photo of a person: `/face/<file>`. One that is not here is fetched first.
    pub fn answer(&self, server: &Server, desk: &Desk, path: &str) -> Answer {
        let name = path.strip_prefix("/face/").unwrap_or_default();
        let Some(dir) = self.shelf.dir().ok().filter(|_| self.shelf.is_a_file(name)) else { return refused(404, "There is nothing at that address.") };
        let came = self.shelf.once(name, |path| {
            let part = path.with_extension("part");
            match atlas::bring(server, desk, &format!("/covers/{name}"), None, &part, MOST, &|| true)? {
                Got::New(_) => fs::rename(&part, path).map_err(|why| format!("The photo could not be kept: {why}.")),
                _ => Err("Atlas does not have that photo.".to_string()),
            }
        });
        match came {
            Ok(()) => piece(&dir.join(name), None).unwrap_or_else(|_| refused(404, "That photo is not here.")),
            Err(why) => refused(502, &why),
        }
    }
}

/// True for a path that is answered here.
pub fn is_face(path: &str) -> bool {
    path.starts_with("/face/")
}

/// Atlas names a person's photo "ph", sixteen hex digits and ".webp", and an artist's the same with "dz".
fn is_a_face(name: &str) -> bool {
    name.strip_prefix("ph").or_else(|| name.strip_prefix("dz")).and_then(|rest| rest.strip_suffix(".webp")).is_some_and(|stem| stem.len() == 16 && stem.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
}

/// How close somebody brings two artists: what they did, and for how many songs, where the tenth counts for less than
/// the second.
fn close(weight: f64, songs: usize) -> f64 {
    if weight < COUNTS { 0.0 } else { weight * (1.0 + (songs.max(1) as f64).ln()) }
}

/// MusicBrainz's names for nobody in particular: "[traditional]", "[unknown]".
fn is_nobody(name: &str) -> bool {
    name.starts_with('[')
}

fn letters(name: &str) -> String {
    shelf::letters(name)
}

/// The artists Navidrome has pages for: their ids by name.
fn pages(server: &Server) -> Result<HashMap<String, String>, String> {
    Ok(server.artists().map_err(in_words)?.into_iter().flat_map(|letter| letter.artists).map(|artist| (letters(&artist.name), artist.id)).collect())
}

/// These albums with their songs, a few asked for at a time. One that is gone since Atlas last looked is left out.
fn albums(server: &Server, ids: &[&str]) -> Result<Vec<(Album, Vec<Song>)>, String> {
    let mut all = Vec::new();
    for some in ids.chunks(AT_ONCE) {
        let came: Vec<_> = std::thread::scope(|scope| {
            let asked: Vec<_> = some.iter().map(|id| scope.spawn(|| server.album(id))).collect();
            asked.into_iter().map(|one| one.join().unwrap_or_else(|_| Err(SubsonicError::BadAnswer("asking for it broke off".into())))).collect()
        });
        for album in came {
            match album {
                Ok(album) => all.push(album),
                Err(SubsonicError::Refused { code: 70, .. }) => {}
                Err(why) => return Err(in_words(why)),
            }
        }
    }
    Ok(all)
}

/// `{id, name, photo, songs}` and what else is said of them here.
fn a_person(book: &Book, who: usize, more: Json) -> Json {
    let person = &book.people[who];
    let name = if is_nobody(&person.name) { capital(person.name.trim_matches(['[', ']'])) } else { person.name.clone() };
    let mut told = json!({"id": person.id, "name": name, "photo": person.photo, "songs": book.of[who].len()});
    if let (Some(told), Json::Object(more)) = (told.as_object_mut(), more) {
        told.extend(more);
    }
    told
}

fn read(list: &Value) -> Book {
    let rows = |of: &Value| of.as_array().cloned().unwrap_or_default();
    let text = |of: &Value| of.as_str().unwrap_or_default().to_string();
    let people: Vec<Person> =
        rows(&list["people"]).iter().map(|one| Person { id: text(&one[0]), name: text(&one[1]), photo: one[2].as_str().filter(|name| is_a_face(name)).map(str::to_string) }).collect();
    let what: Vec<Did> = rows(&list["what"]).iter().map(|one| in_other_words(one[0].as_str().unwrap_or_default(), one[1].as_str().unwrap_or_default())).collect();
    let albums: Vec<(String, Vec<String>)> = rows(&list["albums"]).iter().map(|one| (text(&one[0]), rows(&one[1]).iter().map(text).collect())).collect();
    let place = |of: &Value, len: usize| of.as_u64().map(|at| at as usize).filter(|at| *at < len);
    let mut songs = HashMap::new();
    let mut of = vec![Vec::new(); people.len()];
    for (id, row) in list["songs"].as_object().into_iter().flatten() {
        let Some(album) = place(&row[0], albums.len()) else { continue };
        let named: Vec<(usize, usize)> = rows(&row[1]).iter().filter_map(|pair| Some((place(&pair[0], people.len())?, place(&pair[1], what.len())?))).collect();
        for who in named.iter().map(|(who, _)| *who).collect::<HashSet<_>>() {
            of[who].push(id.clone());
        }
        songs.insert(id.clone(), (album, named));
    }
    let at = people.iter().enumerate().map(|(at, person)| (person.id.clone(), at)).collect();
    let artists = rows(&list["artists"]).iter().map(|one| (text(&one["id"]), text(&one["name"]))).collect();
    Book { people, what, albums, artists, songs, at, of }
}

/// What everyone knows an instrument by, the ones named first at the front.
const PLAYED: [&str; 14] =
    ["guitar", "electric guitar", "acoustic guitar", "lead guitar", "bass guitar", "electric bass guitar", "bass", "double bass", "drums", "percussion", "piano", "keyboards", "synthesizer", "organ"];

/// One of Atlas's roles and its detail in words a person would use: "Performer" of "drums (drum set)" is "drums".
fn in_other_words(role: &str, detail: &str) -> Did {
    let helps = matches!(detail, "assistant" | "associate");
    let details = || detail.split(", ").map(|one| one.split(" (").next().unwrap_or(one).trim()).filter(|one| !one.is_empty());
    let one = |part: u8, rank: u8, words: &str, weight: f64| Did { words: vec![(part, rank, words.to_string())], weight };
    match role {
        "Vocals" => {
            let words = details().map(|voice| match voice {
                "lead vocals" => (PERFORMED, 0, "lead vocals".to_string()),
                "vocal" | "vocals" | "other vocals" => (PERFORMED, 1, "vocals".to_string()),
                "choir vocals" => (PERFORMED, 3, "choir".to_string()),
                "spoken vocals" => (PERFORMED, 3, "spoken word".to_string()),
                other => (PERFORMED, 2, other.to_string()),
            });
            Did { words: words.collect(), weight: 3.0 }
        }
        "Performer" if details().next().is_none() => one(PERFORMED, 90, "performer", 3.0),
        "Performer" => {
            let words = details().map(|played| {
                let played = match played {
                    "keyboard" => "keyboards",
                    "membranophone" => "drums",
                    "electronic drum set" => "electronic drums",
                    other => other,
                };
                let rank = PLAYED.iter().position(|one| *one == played).unwrap_or(PLAYED.len());
                (PERFORMED, 10 + rank as u8, played.to_string())
            });
            Did { words: words.collect(), weight: 3.0 }
        }
        "Guest" => one(PERFORMED, 91, "guest", 3.0),
        "Conductor" => one(PERFORMED, 92, "conductor", 2.0),
        "Writer" => one(WRITTEN, 0, "writer", 3.0),
        "Composer" => one(WRITTEN, 1, "composer", 3.0),
        "Lyricist" => one(WRITTEN, 2, "lyricist", 3.0),
        "Producer" if helps => one(PRODUCED, 3, &format!("{detail} producer"), 1.0),
        "Producer" => one(PRODUCED, 0, "producer", 2.0),
        "Co-producer" => one(PRODUCED, 1, "co-producer", 2.0),
        "Executive producer" => one(PRODUCED, 9, "executive producer", 1.0),
        "Remixer" => one(PRODUCED, 2, "remix", 3.0),
        "Arranger" => match details().next() {
            None => one(PRODUCED, 5, "arranger", 2.0),
            Some(voice) if voice.contains("vocals") => one(PRODUCED, 5, "vocal arranger", 2.0),
            Some("wind instruments") => one(PRODUCED, 5, "wind arranger", 2.0),
            Some("strings") => one(PRODUCED, 5, "string arranger", 2.0),
            Some(played) => one(PRODUCED, 5, &format!("{played} arranger"), 2.0),
        },
        "Programming" => match details().next() {
            None => one(PRODUCED, 4, "programming", 2.0),
            Some("drums" | "electronic drum set" | "membranophone") => one(PRODUCED, 4, "drum programming", 2.0),
            Some(played) => one(PRODUCED, 4, &format!("{played} programming"), 2.0),
        },
        "Engineer" | "Recording" | "Mixer" if helps => one(RECORDED, 9, "assistant engineer", 0.0),
        "Engineer" => one(RECORDED, 0, "engineer", 0.5),
        "Recording" => one(RECORDED, 1, "recording", 0.5),
        "Mixer" => one(RECORDED, 2, "mixing", 0.5),
        "Mastering" if detail == "re" => one(RECORDED, 4, "remastering", 0.0),
        "Mastering" => one(RECORDED, 3, "mastering", 0.0),
        other => one(RECORDED, 8, &other.to_lowercase(), 0.0),
    }
}

/// All that one person did on a song, each thing once and in order, without what another one says already.
fn words<'a>(did: impl Iterator<Item = &'a Did>) -> Vec<(u8, u8, String)> {
    let mut all: Vec<(u8, u8, String)> = did.flat_map(|did| did.words.iter().cloned()).collect();
    all.sort();
    all.dedup();
    let has = |all: &[(u8, u8, String)], word: &str| all.iter().any(|(_, _, one)| one == word);
    // Music and words: that is the writer.
    if has(&all, "composer") && has(&all, "lyricist") && !has(&all, "writer") {
        all.push((WRITTEN, 0, "writer".to_string()));
        all.sort();
    }
    for (said, over) in [("writer", "composer"), ("writer", "lyricist"), ("lead vocals", "vocals"), ("producer", "co-producer"), ("engineer", "assistant engineer")] {
        if has(&all, said) {
            all.retain(|(_, _, one)| one != over);
        }
    }
    let played = all.iter().any(|(part, rank, _)| *part == PERFORMED && *rank < 90);
    all.retain(|(_, _, one)| !(played && matches!(one.as_str(), "performer" | "guest")));
    all
}

/// "Lead vocals, guitar, writer".
fn sentence(words: &[(u8, u8, String)]) -> String {
    capital(&words.iter().map(|(_, _, word)| word.as_str()).collect::<Vec<_>>().join(", "))
}

fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}
