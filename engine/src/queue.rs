//! The queue: the songs lined up to play, which one is playing, and what comes after it.
//!
//! The page plays the sound for now and this decides what it plays. Each change answers with what the player
//! should do next (`Then`), so no rule about order lives in a page. Later the engine plays from the same
//! queue.
//!
//! A song is kept as the page was told it by `browse` (`{id, title, artist, …}`), with only those fields.
//! Nothing here talks to Navidrome or knows about Tauri: it is tested on the NAS.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Map, Value as Json, json};

use crate::album::Moved;
use crate::smart::{self, Facts, key_of, roll};

mod file;
pub use file::SavedQueue;

/// The most songs a queue holds.
pub const MOST: usize = 10_000;
/// A press on Previous this many seconds into a song, or later, starts the same song again.
pub const AGAIN_AFTER: f64 = 3.0;
/// With fewer songs than this lined up after the current one, autoplay lines up more (`autoplay`). Two, and
/// not one: the engine asks what follows a song well before it ends, and the songs take a moment to come.
pub const AHEAD: usize = 2;

/// The fields of a song that are kept, as `browse` tells them.
const FIELDS: [&str; 11] = ["id", "title", "artist", "album", "album_id", "artist_id", "cover", "seconds", "readout", "track", "disc"];
/// The longest text kept in one field.
const LONGEST_TEXT: usize = 1000;
/// The most genres kept of one song, and the longest name of one.
const MOST_GENRES: usize = 20;
const LONGEST_GENRE: usize = 100;
/// Smart shuffle picks each next song from this many, drawn by chance from those not yet placed. So the
/// order is still a shuffle, and a long queue is mixed in no time.
const HANDFUL: usize = 24;
/// And from this many while songs are mixed into each other: tempo and key have to go together then.
const HANDFUL_TO_MIX: usize = 60;
/// The kinds of places songs come from, as a page names them (`Queue::come_from`).
const PLACES: [&str; 16] = ["album", "artist", "person", "playlist", "month", "mix", "favorites", "songs", "search", "map", "song", "history", "thisday", "vibe", "chain", "radio"];
/// The longest a sleep timer runs, in minutes: a day.
const LONGEST_SLEEP: u64 = 24 * 60;
/// Goes up when what `Queue::keep` writes changes shape.
const KEPT_SHAPE: u64 = 1;

/// What happens when the last song ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Repeat {
    /// The sound stops.
    #[default]
    Off,
    /// The queue starts again from its first song.
    All,
    /// The song that ended plays again.
    One,
}

impl Repeat {
    fn word(self) -> &'static str {
        match self {
            Repeat::Off => "off",
            Repeat::All => "all",
            Repeat::One => "one",
        }
    }

    fn named(word: &str) -> Option<Repeat> {
        [Repeat::Off, Repeat::All, Repeat::One].into_iter().find(|one| one.word() == word)
    }
}

/// What the player should do after a change to the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    /// Play the queue's current song from its start.
    Play,
    /// Stop: there is nothing to play next.
    Stop,
    /// Carry on as it is. What is playing has not changed.
    Stay,
}

impl Then {
    fn word(self) -> &'static str {
        match self {
            Then::Play => "play",
            Then::Stop => "stop",
            Then::Stay => "stay",
        }
    }
}

/// The songs lined up, and which one is current.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Queue {
    /// Position of this occurrence only, in whole seconds.
    position: u64,
    songs: Vec<Json>,
    /// Where the current song is in `songs`. None when nothing is: an empty queue, or one whose current song
    /// was taken out with nothing to follow it.
    at: Option<usize>,
    repeat: Repeat,
    /// A number for each song in `songs`, in the same order, given when the song came in and never given
    /// twice. It tells two places of the same song apart, which the song's id does not.
    serials: Vec<u64>,
    /// The next number to give.
    serial: u64,
    /// The first number of the songs that were lined up last. What was taken out of the queue before them does not come back (`put_back`).
    since: u64,
    /// While the songs are shuffled: their numbers in the order they were lined up in, to go back to.
    /// None when they are not shuffled.
    straight: Option<Vec<u64>>,
    /// Where the shuffling has got to in its run of numbers.
    luck: u64,
    /// Which songs are favourites, by id, as far as it was learnt while the app ran: from a press on the
    /// favourite key, and from asking Navidrome. A song that comes in from a page is marked by this, where
    /// it is known: the page's word can be older.
    known: HashMap<String, bool>,
    /// How much the fit of one song after another counts when the songs are shuffled, 0 to 100
    /// (`smart::next`). At 0 a shuffle is by chance alone.
    fit: u32,
    /// True while songs are mixed into each other.
    mixed: bool,
    /// The songs' keys by id, as Atlas names them ("F#m 11A"), for the fit. Empty until they are given.
    keys: BTreeMap<String, String>,
    /// Where the songs were played from: `{kind, id, name, cover}`, or nothing when that is not known.
    from: Json,
    /// The sleep timer, when it is set.
    sleep: Option<Sleep>,
    /// What `clear_rest` took out last, for `undo_clear`.
    cleared: Option<Cleared>,
    /// How often what it says of its songs changed while they stayed (`follow`).
    followed: u64,
}

/// When the sound is to stop: at the end of a song, always. A time that is up lets the song that plays then
/// play to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sleep {
    /// At the end of the song that plays when this time comes, in seconds of the clock.
    At(u64),
    /// At the end of the song that plays now.
    AfterSong,
}

/// Songs that were cleared, each with its number, and the straight order as it was with them in it.
#[derive(Debug, Clone, PartialEq)]
struct Cleared {
    songs: Vec<(u64, Json)>,
    straight: Option<Vec<u64>>,
}

/// Where songs come from, as the queue keeps it: a kind it knows, and texts that are not too long. Nothing
/// when it is anything else.
fn a_place(given: &Json) -> Json {
    let text = |field: &str| given[field].as_str().filter(|text| !text.is_empty() && text.chars().count() <= LONGEST_TEXT);
    match text("kind").filter(|kind| PLACES.contains(kind)) {
        Some(kind) => json!({"kind": kind, "id": text("id"), "name": text("name"), "cover": text("cover")}),
        None => Json::Null,
    }
}

/// A song as the queue keeps it: the known fields only, each a text, a whole number or nothing, and
/// `loved`, which is true or false.
fn a_song(given: &Json) -> Result<Json, String> {
    let wrong = || "That is not a song the queue can hold.".to_string();
    let given = given.as_object().ok_or_else(wrong)?;
    // The id ends up in an address, so it is held to what an id can be.
    let id = given.get("id").and_then(Json::as_str).filter(|id| !id.is_empty() && id.len() <= 200 && !id.chars().any(char::is_control)).ok_or_else(wrong)?;
    let mut song = Map::new();
    for field in FIELDS {
        let kept = match given.get(field) {
            Some(Json::String(text)) if text.chars().count() <= LONGEST_TEXT => json!(text),
            Some(Json::String(text)) => json!(text.chars().take(LONGEST_TEXT).collect::<String>()),
            Some(Json::Number(number)) if number.is_u64() => json!(number),
            _ => Json::Null,
        };
        song.insert(field.to_string(), kept);
    }
    song.insert("id".to_string(), json!(id));
    // True only when the page says so in so many words.
    song.insert("loved".to_string(), json!(given.get("loved") == Some(&Json::Bool(true))));
    // The tempo and the genres, when the page knows them: smart shuffle goes by these. A song without
    // them has no such fields, and is fitted by what is known of it.
    if let Some(bpm) = given.get("bpm").and_then(Json::as_u64).filter(|bpm| (1..=1000).contains(bpm)) {
        song.insert("bpm".to_string(), json!(bpm));
    }
    if let Some(genres) = given.get("genres").and_then(Json::as_array) {
        let genres: Vec<&str> = genres.iter().filter_map(Json::as_str).filter(|genre| !genre.is_empty() && genre.chars().count() <= LONGEST_GENRE).take(MOST_GENRES).collect();
        if !genres.is_empty() {
            song.insert("genres".to_string(), json!(genres));
        }
    }
    // A song autoplay lined up says so, and a page can show that. Any other song has no such field.
    // So does one that was added by hand to what was playing.
    for mark in ["auto", "added"] {
        if given.get(mark) == Some(&Json::Bool(true)) {
            song.insert(mark.to_string(), json!(true));
        }
    }
    Ok(Json::Object(song))
}

/// A list of songs from a page, each checked. An empty list is refused.
fn the_songs(given: &Json) -> Result<Vec<Json>, String> {
    let given = given.as_array().filter(|songs| !songs.is_empty()).ok_or_else(|| "There are no songs in that.".to_string())?;
    if given.len() > MOST {
        return Err(full());
    }
    given.iter().map(a_song).collect()
}

fn full() -> String {
    "The queue is full. It holds 10,000 songs.".to_string()
}

fn not_there() -> String {
    "That song is not in the queue.".to_string()
}

/// The queue that `Queue::keep` wrote down, for the same person. None for another person's, for a queue
/// with nothing in it, and for anything that can't be read or does not hold together: the app then starts
/// with an empty queue, as it did before. Every song is checked as if a page had handed it over. Which
/// songs are favourites may be old news: the app asks Navidrome about the current one.
pub fn kept(text: &str, who: &str) -> Option<Queue> {
    restore(text, who).filter(|queue| !queue.is_empty())
}

// A saved empty queue is a deliberate clear, distinct from a broken file.
fn restore(text: &str, who: &str) -> Option<Queue> {
    let held: Json = serde_json::from_str(text).ok()?;
    if held["shape"] != KEPT_SHAPE || held["who"] != who {
        return None;
    }
    let songs = if held["songs"].as_array()?.is_empty() { Vec::new() } else { the_songs(&held["songs"]).ok()? };
    let at = match &held["at"] {
        Json::Null => None,
        at => Some(usize::try_from(at.as_u64()?).ok().filter(|at| *at < songs.len())?),
    };
    let repeat = Repeat::named(held["repeat"].as_str()?)?;
    let numbers = |list: &Json| -> Option<Vec<u64>> { list.as_array()?.iter().map(Json::as_u64).collect() };
    let serials = numbers(&held["serials"])?;
    let mut sorted = serials.clone();
    sorted.sort_unstable();
    // Leave room for the next numbers even if the file was damaged.
    if sorted.last().is_some_and(|&last| last > i64::MAX as u64) {
        return None;
    }
    // A number for each song, and none twice.
    if serials.len() != songs.len() || sorted.windows(2).any(|pair| pair[0] == pair[1]) {
        return None;
    }
    // The order to go back to must name the same songs. One that does not is let go: the songs stay as
    // they stand, with shuffle off.
    let straight = numbers(&held["straight"]).filter(|straight| {
        let mut straight = straight.clone();
        straight.sort_unstable();
        straight == sorted
    });
    let position = at.and_then(|i| {
        let seconds = held["position"].as_u64()?;
        let length = songs[i]["seconds"].as_u64()?;
        (seconds < length).then_some(seconds)
    }).unwrap_or_default();
    Some(Queue {
        position,
        songs,
        at,
        repeat,
        serial: sorted.last().map_or(0, |last| last + 1),
        serials,
        straight,
        luck: held["luck"].as_u64().unwrap_or(1) | 1,
        from: a_place(&held["from"]),
        ..Queue::default()
    })
}

impl Queue {
    pub fn new() -> Queue {
        Queue::default()
    }

    /// The queue as it is written down between runs of the app, for `who` (the server and the user): the
    /// songs, which one is current, how it repeats, and the order to go back to when it is shuffled.
    /// `kept` reads it back.
    pub fn keep(&self, who: &str) -> String {
        // The straight order can still name songs that were taken out. They are not worth keeping.
        let here: HashSet<u64> = self.serials.iter().copied().collect();
        let straight: Option<Vec<u64>> = self.straight.as_ref().map(|straight| straight.iter().copied().filter(|number| here.contains(number)).collect());
        json!({"shape": KEPT_SHAPE, "who": who, "position": self.position, "songs": self.songs, "at": self.at, "repeat": self.repeat.word(), "serials": self.serials, "straight": straight, "luck": self.luck, "from": self.from}).to_string()
    }

    /// Ignore late player updates, including the same song elsewhere in the queue.
    pub fn progress(&mut self, id: &str, serial: u64, seconds: u64) {
        let Some(at) = self.at else { return };
        let song = &self.songs[at];
        if self.serials[at] == serial && song["id"] == id {
            self.position = if seconds < song["seconds"].as_u64().unwrap_or(0) { seconds } else { 0 };
        }
    }

    /// A number that is another one whenever the songs, their order, the current song, the repeat or the
    /// shuffle has changed. The app writes the queue down when this has moved.
    pub fn standing(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (&self.serials, self.at, self.repeat.word(), &self.straight, self.followed).hash(&mut hasher);
        hasher.finish()
    }

    /// An album has another number now, another name or another cover: so have its songs that are lined up, whose place and order
    /// stay as they are. `album` is its page (`browse::album`). True when something here changed.
    pub fn follow(&mut self, moved: &Moved, album: &Json) -> bool {
        let mut changed = moved.follow(&mut self.from);
        if self.from["kind"] == "album" && self.from["id"] == moved.id && self.from["name"] != album["name"] {
            (self.from["name"], changed) = (album["name"].clone(), true);
        }
        let now: HashMap<&str, &Json> = album["tracks"].as_array().into_iter().flatten().filter_map(|song| Some((song["id"].as_str()?, song))).collect();
        let cleared = self.cleared.iter_mut().flat_map(|cleared| cleared.songs.iter_mut().map(|(_, song)| song));
        for song in self.songs.iter_mut().chain(cleared) {
            let Some(new) = song["id"].as_str().and_then(|id| now.get(id)) else {
                changed |= moved.follow(song);
                continue;
            };
            for field in ["title", "artist", "album", "album_id", "artist_id", "cover", "track", "disc"] {
                if song[field] != new[field] {
                    (song[field], changed) = (new[field].clone(), true);
                }
            }
        }
        self.followed += u64::from(changed);
        changed
    }

    /// How many songs are lined up.
    pub fn len(&self) -> usize {
        self.songs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
    }

    /// Where the current song is in the queue, counted from 0.
    pub fn at(&self) -> Option<usize> {
        self.at
    }

    /// The number the current song has for as long as it is in the queue.
    pub fn serial(&self) -> Option<u64> {
        self.at.map(|at| self.serials[at])
    }

    /// Where the current song was when that was last written down, in whole seconds (`progress`).
    pub fn position(&self) -> u64 {
        self.position
    }

    /// How it repeats: "off", "all" or "one".
    pub fn repeats(&self) -> &'static str {
        self.repeat.word()
    }

    /// What becomes of mixing for the current song, or None while songs are not mixed: "next" when it is mixed into the
    /// one that follows, "joined" when that is the next track of its album, "none" when there is nothing to mix it into.
    pub fn mix_word(&self) -> Option<&'static str> {
        self.mixed.then(|| match self.follows() {
            Some(_) if self.joined() => "joined",
            Some(next) if self.current().is_some_and(|song| song["id"] != next["id"]) => "next",
            _ => "none",
        })
    }

    /// The current song.
    pub fn current(&self) -> Option<&Json> {
        self.at.and_then(|at| self.songs.get(at))
    }

    /// The songs lined up, in the order they play.
    pub fn songs(&self) -> &[Json] {
        &self.songs
    }

    /// True when the queue is about to run out, so that autoplay should line up more: a song is current,
    /// fewer than `AHEAD` come after it, nothing repeats, and there is room. A queue that repeats never runs
    /// out, and one with no current song is not playing.
    pub fn wants_more(&self) -> bool {
        match self.at {
            Some(at) => self.repeat == Repeat::Off && self.songs.len() < MOST && self.songs.len() - (at + 1).min(self.songs.len()) < AHEAD,
            None => false,
        }
    }

    /// What tells one line-up of songs from another: the number of each song, in order. It is the same
    /// after a change only when the same songs stand in the same places. Which song is current is not in it.
    pub fn stamp(&self) -> Vec<u64> {
        self.serials.clone()
    }

    /// The current song's id, and whether it is marked as a favourite.
    pub fn loved(&self) -> Option<(String, bool)> {
        let song = self.current()?;
        Some((song["id"].as_str()?.to_string(), song["loved"] == true))
    }

    /// The song with this id is a favourite now, or is none any more: every place it has in the queue
    /// says so, and so does every place it gets later, whatever the page that brings it says. The player
    /// stays as it is.
    pub fn set_loved(&mut self, id: &str, loved: bool) -> Then {
        self.known.insert(id.to_string(), loved);
        for song in self.songs.iter_mut().filter(|song| song["id"] == id) {
            song["loved"] = json!(loved);
        }
        Then::Stay
    }

    /// Songs that come in, each marked as a favourite or not by what is known of it.
    fn marked(&self, mut songs: Vec<Json>) -> Vec<Json> {
        for song in &mut songs {
            if let Some(loved) = song["id"].as_str().and_then(|id| self.known.get(id)) {
                song["loved"] = json!(loved);
            }
        }
        songs
    }

    /// The queue for a page: `{songs: [song], at, repeat, shuffle, then}`. `shuffle` is true while the songs
    /// are shuffled: `songs` is then in the order they will play. `at` is where the current song is in
    /// `songs`, or null. `repeat` is "off", "all" or "one". `then` is what the player should do now: "play"
    /// the current song from its start, "stop", or "stay" as it is.
    ///
    /// `serials` has a number for each song, the same one for as long as it is in the queue. `from` is where
    /// the songs were played from, or null (`come_from`). `sleep` is null, "song" when the sound stops after
    /// the current song, or the moment the timer is up, in seconds of the clock. `cleared` is how many songs
    /// `undo_clear` would bring back. `mix` is `mix_word`.
    pub fn told(&self, then: Then) -> Json {
        let sleep = match self.sleep {
            None => Json::Null,
            Some(Sleep::AfterSong) => json!("song"),
            Some(Sleep::At(due)) => json!(due),
        };
        let mut answer = json!({"songs": self.songs, "at": self.at, "repeat": self.repeat.word(), "shuffle": self.straight.is_some(), "then": then.word(),
            "serials": self.serials, "from": self.from, "sleep": sleep, "mix": self.mix_word(), "cleared": self.cleared.as_ref().map_or(0, |cleared| cleared.songs.len())});
        if let Some(at) = self.at {
            answer["serial"] = self.serials[at].into();
            answer["position"] = self.position.into();
        }
        answer
    }

    /// The current song and the one after it, as far as the rule for the system's media controls looks at them (`system::shown`), in
    /// the words of `told`. It is asked for twice a second, and a queue can have thousands of songs.
    pub fn for_controls(&self) -> Json {
        let near = self.at.map_or(&[][..], |at| &self.songs[at..(at + 2).min(self.songs.len())]);
        json!({"songs": near, "at": self.at.map(|_| 0), "repeat": self.repeat.word(), "shuffle": self.straight.is_some()})
    }

    /// These songs take the queue's place, and the one at `at` plays. Refused, with the queue left as it was,
    /// when the list is empty, too long or holds something that is not a song, or when `at` is past its end.
    pub fn play(&mut self, songs: &Json, at: usize) -> Result<Then, String> {
        let songs = self.marked(the_songs(songs)?);
        if at >= songs.len() {
            return Err("That song is not in the list.".to_string());
        }
        self.position = 0;
        self.since = self.serial;
        self.serials = self.numbers(songs.len());
        self.songs = songs;
        self.at = Some(at);
        self.from = Json::Null;
        self.cleared = None;
        // With shuffle on, the song pressed plays and the rest of the list follows in a new order.
        if self.straight.is_some() {
            self.mix();
        }
        Ok(Then::Play)
    }

    /// Song Radio (`radio`): the first of these songs plays and the others follow. When it is the one that plays
    /// already it plays on from where it is, and only what is lined up changes.
    pub fn radio(&mut self, songs: &Json) -> Result<Then, String> {
        let playing = self.at.filter(|at| self.songs[*at]["id"] == songs[0]["id"]).map(|at| (self.serials[at], self.position));
        let then = self.play(songs, 0)?;
        let (Some((serial, position)), Some(at)) = (playing, self.at) else { return Ok(then) };
        let new = std::mem::replace(&mut self.serials[at], serial);
        self.straight.iter_mut().flatten().filter(|number| **number == new).for_each(|number| *number = serial);
        self.position = position;
        Ok(Then::Stay)
    }

    /// What tells the songs that were lined up last from those before them (`goes_on`).
    pub fn since(&self) -> u64 {
        self.since
    }

    /// The rest of a list that is longer than what a page had of it: `play` was handed what was on show, and these songs follow at
    /// its end. Only while that line-up is still the one there is (`since`) and was not cleared. Songs that are in the queue already
    /// are left out, and what autoplay lined up because the list seemed to end goes. While the songs are shuffled, all of them are
    /// shuffled anew with these among them (`seed`). The player stays as it is. True when there are more now.
    pub fn goes_on(&mut self, songs: &[Json], since: u64, seed: u64) -> bool {
        if self.since != since || self.cleared.is_some() || self.at.is_none() {
            return false;
        }
        let here: HashSet<&str> = self.songs.iter().filter_map(|song| song["id"].as_str()).collect();
        let mut more: Vec<Json> = songs.iter().filter_map(|song| a_song(song).ok()).filter(|song| song["id"].as_str().is_some_and(|id| !here.contains(id))).collect();
        more.truncate(MOST.saturating_sub(self.songs.len()));
        if more.is_empty() {
            return false;
        }
        let shuffled = self.is_shuffled();
        self.shuffle(false, seed);
        let after = self.at.map_or(0, |at| at + 1);
        let (serials, songs): (Vec<u64>, Vec<Json>) = self.serials.drain(after..).zip(self.songs.drain(after..)).filter(|(_, song)| song["auto"] != true).unzip();
        self.serials.extend(serials);
        self.songs.extend(songs);
        let numbers = self.numbers(more.len());
        self.serials.extend(numbers);
        let more = self.marked(more);
        self.songs.extend(more);
        self.shuffle(shuffled, seed);
        true
    }

    /// Where the songs were played from, or null (`come_from`).
    pub fn from(&self) -> &Json {
        &self.from
    }

    /// Says where the songs that were just played come from: `{kind, id, name, cover}`, with a kind from
    /// `PLACES`. Anything else is taken as not known.
    pub fn come_from(&mut self, place: &Json) {
        self.from = a_place(place);
    }

    /// Adds songs: right after the current one (`next`), or at the end. With no current song, `next` puts
    /// them first. What is playing does not change. While the songs are shuffled they are not mixed in: they
    /// go where they were asked to, and in the straight order they go to the same place. Each is marked as
    /// added by hand, unless autoplay lines it up.
    pub fn add(&mut self, songs: &Json, next: bool) -> Result<Then, String> {
        let mut songs = self.marked(the_songs(songs)?);
        for song in songs.iter_mut().filter(|song| song["auto"] != true) {
            song["added"] = json!(true);
        }
        if self.songs.len() + songs.len() > MOST {
            return Err(full());
        }
        let place = match (next, self.at) {
            (true, Some(at)) => at + 1,
            (true, None) => 0,
            (false, _) => self.songs.len(),
        };
        let numbers = self.numbers(songs.len());
        if let Some(straight) = self.straight.as_mut() {
            let spot = match (next, self.at) {
                (true, Some(at)) => straight.iter().position(|number| *number == self.serials[at]).map_or(straight.len(), |spot| spot + 1),
                (true, None) => 0,
                (false, _) => straight.len(),
            };
            straight.splice(spot..spot, numbers.iter().copied());
        }
        self.serials.splice(place..place, numbers);
        self.songs.splice(place..place, songs);
        Ok(Then::Stay)
    }

    /// Plays the song at `at`.
    pub fn jump(&mut self, at: usize) -> Result<Then, String> {
        if at >= self.songs.len() {
            return Err(not_there());
        }
        Ok(self.go(at))
    }

    /// A press on Next. After the last song it goes to the first when all repeat, and stays put otherwise.
    /// With no current song it starts the queue.
    pub fn next(&mut self) -> Then {
        match self.at {
            None if self.songs.is_empty() => Then::Stay,
            None => self.go(0),
            Some(at) if at + 1 < self.songs.len() => self.go(at + 1),
            Some(_) if self.repeat == Repeat::All => self.go(0),
            Some(_) => Then::Stay,
        }
    }

    /// The song that plays when the current one has played to its end, when that is another song: the next
    /// in line, or the first after the last when all repeat. None when the sound would stop, when one song
    /// repeats, and when nothing is current. The queue stays as it is.
    pub fn after(&self) -> Option<&Json> {
        let at = self.at?;
        match self.repeat {
            Repeat::One => None,
            _ if at + 1 < self.songs.len() => self.songs.get(at + 1),
            Repeat::All if at > 0 => self.songs.first(),
            _ => None,
        }
    }

    /// The song that `ended` would play, were the current one to end now. None when it would stop the
    /// sound. The engine asks this ahead of a song's end, to have the next one follow with no gap. Not the
    /// same as `after`: this one names the same song again when one repeats, or when it is alone and all
    /// repeat.
    pub fn follows(&self) -> Option<&Json> {
        self.songs.get(self.next_of(self.at?)?)
    }

    fn next_of(&self, at: usize) -> Option<usize> {
        if self.sleep == Some(Sleep::AfterSong) {
            return None;
        }
        match self.repeat {
            Repeat::One => Some(at),
            _ if at + 1 < self.songs.len() => Some(at + 1),
            Repeat::All => Some(0),
            Repeat::Off => None,
        }
    }

    /// What follows the song with this id, which the engine plays now, and whether the two belong together (`joined`). The
    /// engine can be a song ahead: it has gone on by itself, and the queue has not been told yet. A song of a second or two
    /// is decoded whole by then, and asked for what follows it.
    pub fn follows_on(&self, now: &str) -> Option<(&Json, bool)> {
        let is_now = |at: &usize| self.songs.get(*at).is_some_and(|song| song["id"] == now);
        let at = self.at.filter(is_now).or_else(|| self.next_of(self.at?).filter(is_now))?;
        let next = self.next_of(at)?;
        Some((&self.songs[next], self.belong(&self.songs[at], &self.songs[next])))
    }

    /// The engine has gone on to the song that follows, by itself. The queue moves as for `ended`, and
    /// the player is told to stay as it is: the song is playing already.
    pub fn followed(&mut self) -> Then {
        match self.ended() {
            Then::Play => Then::Stay,
            then => then,
        }
    }

    /// A song played to its end. The same again when one repeats. Otherwise the next, or the first after the
    /// last when all repeat, or a stop. With the sleep timer up the sound stops, with the song that would
    /// have played as the current one, and the timer is off.
    pub fn ended(&mut self) -> Then {
        self.position = 0;
        if self.sleep == Some(Sleep::AfterSong) {
            self.sleep = None;
            self.ended();
            return Then::Stop;
        }
        match self.at {
            None => Then::Stop,
            Some(_) if self.repeat == Repeat::One => Then::Play,
            Some(at) if at + 1 < self.songs.len() => self.go(at + 1),
            Some(_) if self.repeat == Repeat::All => self.go(0),
            Some(_) => Then::Stop,
        }
    }

    /// A press on Previous, `played` seconds into the song. Three seconds in or later, the same song starts
    /// again. Before that it goes to the song before. From the first song it goes to the last when all
    /// repeat, and starts the first again otherwise.
    pub fn previous(&mut self, played: f64) -> Then {
        match self.at {
            None => Then::Stay,
            Some(at) if played >= AGAIN_AFTER => self.go(at),
            Some(0) if self.repeat == Repeat::All => self.go(self.songs.len() - 1),
            Some(at) => self.go(at.saturating_sub(1)),
        }
    }

    /// Takes the song at `at` out. When it is the current one, the song after it plays. When it was the last,
    /// the first plays if all repeat, and otherwise the sound stops with no song current.
    pub fn remove(&mut self, at: usize) -> Result<Then, String> {
        if at >= self.songs.len() {
            return Err(not_there());
        }
        self.songs.remove(at);
        // Its number may stay in the straight order: a number with no song is passed over there.
        self.serials.remove(at);
        let Some(current) = self.at else { return Ok(Then::Stay) };
        if at < current {
            self.at = Some(current - 1);
            return Ok(Then::Stay);
        }
        if at > current {
            return Ok(Then::Stay);
        }
        self.position = 0;
        // The current song went. The one after it has moved into its place.
        if current < self.songs.len() {
            return Ok(Then::Play);
        }
        if self.repeat == Repeat::All && !self.songs.is_empty() {
            return Ok(self.go(0));
        }
        self.at = None;
        Ok(Then::Stop)
    }

    /// Puts a song back that was taken out, as it was, with the number it had: at `at`, or right after the current song when that
    /// stands later. In the straight order it still has its place. A number that is in the queue, was never given or is of the queue
    /// before this one is refused.
    pub fn put_back(&mut self, song: &Json, serial: u64, at: usize) -> Result<Then, String> {
        if !(self.since..self.serial).contains(&serial) || self.serials.contains(&serial) {
            return Err("That song can't be put back.".to_string());
        }
        if self.songs.len() >= MOST {
            return Err(full());
        }
        let song = self.marked(vec![a_song(song)?]);
        let place = at.max(self.at.map_or(0, |at| at + 1)).min(self.songs.len());
        if let Some(straight) = self.straight.as_mut().filter(|straight| !straight.contains(&serial)) {
            straight.push(serial);
        }
        self.serials.insert(place, serial);
        self.songs.splice(place..place, song);
        Ok(Then::Stay)
    }

    /// Moves the song at `at` so that it stands at `to`, counted with it taken out. The current song stays
    /// current and plays on. While the songs are shuffled, the order to go back to stays as it was.
    pub fn shift(&mut self, at: usize, to: usize) -> Result<Then, String> {
        if at >= self.songs.len() || to >= self.songs.len() {
            return Err(not_there());
        }
        let current = self.at.map(|at| self.serials[at]);
        let (song, number) = (self.songs.remove(at), self.serials.remove(at));
        self.songs.insert(to, song);
        self.serials.insert(to, number);
        self.at = current.and_then(|current| self.serials.iter().position(|number| *number == current));
        Ok(Then::Stay)
    }

    /// Takes out every song after the current one, which plays on. `undo_clear` brings them back. With no
    /// song current, all of them go. An error when there is nothing to take out.
    pub fn clear_rest(&mut self) -> Result<Then, String> {
        let from = self.at.map_or(0, |at| at + 1);
        if from >= self.songs.len() {
            return Err("Nothing is lined up after this song.".to_string());
        }
        let songs = self.serials.drain(from..).zip(self.songs.drain(from..)).collect();
        // The numbers of songs that are gone may stay in the straight order: they are passed over there.
        self.cleared = Some(Cleared { songs, straight: self.straight.clone() });
        Ok(Then::Stay)
    }

    /// Puts back what `clear_rest` took out, right after the current song, before anything lined up since.
    pub fn undo_clear(&mut self) -> Result<Then, String> {
        let cleared = self.cleared.take().ok_or_else(|| "There is nothing to bring back.".to_string())?;
        if self.songs.len() + cleared.songs.len() > MOST {
            return Err(full());
        }
        // Back in the straight order too: as it was, and then whatever came in since. When shuffle was
        // switched on or off meanwhile there is no such order to go back to, and they go at its end.
        if let Some(straight) = self.straight.as_mut() {
            let mut whole = cleared.straight.unwrap_or_default();
            let known: HashSet<u64> = whole.iter().copied().collect();
            whole.extend(straight.iter().filter(|number| !known.contains(number)));
            let known: HashSet<u64> = whole.iter().copied().collect();
            whole.extend(cleared.songs.iter().map(|(number, _)| *number).filter(|number| !known.contains(number)));
            *straight = whole;
        }
        let place = self.at.map_or(0, |at| at + 1);
        let (numbers, songs): (Vec<u64>, Vec<Json>) = cleared.songs.into_iter().unzip();
        self.serials.splice(place..place, numbers);
        self.songs.splice(place..place, songs);
        Ok(Then::Stay)
    }

    /// Sets the sleep timer: `after` minutes from `now` (seconds of the clock), 0 for the end of the current
    /// song, None to switch it off. The song that plays when the time is up plays to its end.
    pub fn sleep(&mut self, after: Option<u64>, now: u64) -> Result<Then, String> {
        self.sleep = match after {
            None => None,
            Some(_) if self.at.is_none() => return Err("Nothing is playing.".to_string()),
            Some(0) => Some(Sleep::AfterSong),
            Some(minutes) if minutes <= LONGEST_SLEEP => Some(Sleep::At(now + minutes * 60)),
            Some(_) => return Err("That is longer than a day.".to_string()),
        };
        Ok(Then::Stay)
    }

    /// Looks at the clock. True when the sleep timer is up just now: the current song is then the last one.
    pub fn look_at_clock(&mut self, now: u64) -> bool {
        let up = matches!(self.sleep, Some(Sleep::At(due)) if due <= now);
        if up {
            self.sleep = Some(Sleep::AfterSong);
        }
        up
    }

    /// Sets what happens after the last song: "off", "all" or "one".
    pub fn repeat(&mut self, mode: &str) -> Result<Then, String> {
        self.repeat = Repeat::named(mode).ok_or("That is not a way to repeat.")?;
        Ok(Then::Stay)
    }

    /// Sets how much the fit counts when songs are shuffled, 0 to 100. From the next shuffle on: an order
    /// already made stays.
    pub fn set_fit(&mut self, strength: u32) {
        self.fit = strength.min(100);
    }

    /// Sets whether songs are mixed into each other (`mixing`). Songs that mix come sooner then, from the next shuffle
    /// on, and in what autoplay picks.
    pub fn set_mixed(&mut self, on: bool) {
        self.mixed = on;
    }

    /// True while songs are mixed into each other.
    pub fn is_mixed(&self) -> bool {
        self.mixed
    }

    /// What the song with this id is to be mixed into: the id of the song that follows it, and what is known of the
    /// two. None when they are to meet as they are: songs are not mixed, this one is not the current one, nothing
    /// follows, it plays again, or the two belong together (`joined`).
    pub fn mixes_into(&self, now: &str) -> Option<(String, (Facts, Facts))> {
        let (current, next) = (self.current()?, self.follows()?);
        let id = next["id"].as_str()?;
        (self.mixed && current["id"] == now && id != now && !self.joined()).then(|| (id.to_string(), (self.facts(current), self.facts(next))))
    }

    /// True when what follows the current song is the next track of its album. Those meet as the album has them.
    pub fn joined(&self) -> bool {
        self.current().zip(self.follows()).is_some_and(|(one, other)| self.belong(one, other))
    }

    fn belong(&self, one: &Json, other: &Json) -> bool {
        let number = |song: &Json, field: &str| song[field].as_u64();
        let same_album = one["album_id"].as_str().is_some_and(|album| !album.is_empty() && other["album_id"] == album);
        same_album
            && match (number(one, "track"), number(other, "track")) {
                (Some(track), Some(next)) if next == track + 1 => number(one, "disc") == number(other, "disc"),
                // The next disc starts at 1.
                (Some(_), Some(1)) => number(one, "disc").zip(number(other, "disc")).is_some_and(|(disc, next)| next == disc + 1),
                (Some(_), Some(_)) => false,
                // With no numbers there is only the order they stand in.
                _ => !self.is_shuffled(),
            }
    }

    /// How much the fit counts when songs are shuffled.
    pub fn fit(&self) -> u32 {
        self.fit
    }

    /// Gives the songs' keys, by id, as Atlas names them. They count in the fit from the next shuffle on.
    pub fn set_keys(&mut self, keys: BTreeMap<String, String>) {
        self.keys = keys;
    }

    /// True once keys were given.
    pub fn has_keys(&self) -> bool {
        !self.keys.is_empty()
    }

    /// What is known of a song in the queue for fitting it to others.
    fn facts(&self, song: &Json) -> Facts {
        Facts {
            bpm: song["bpm"].as_f64(),
            genres: song["genres"].as_array().map(|genres| genres.iter().filter_map(Json::as_str).map(str::to_string).collect()).unwrap_or_default(),
            key: key_of(song["id"].as_str().and_then(|id| self.keys.get(id))),
        }
    }

    /// Turns shuffle on or off. On: the current song stays where it is in its playing, and every other song
    /// is put in a new order after it. With a fit set (`set_fit`) the order is a smart one: each song is
    /// picked, from a handful drawn by chance, by how well it follows the ones before it, and not the same
    /// artist twice running where that can be helped. `seed` sets that order: the app gives the clock. Off: the songs go
    /// back to the order they were lined up in, with the current song still current. The player stays as
    /// it is either way. Turning on what is on, or off what is off, changes nothing.
    pub fn shuffle(&mut self, on: bool, seed: u64) -> Then {
        if on == self.straight.is_some() {
            return Then::Stay;
        }
        if on {
            // The run of numbers must not start at nothing.
            self.luck = seed | 1;
            self.mix();
            return Then::Stay;
        }
        let straight = self.straight.take().unwrap_or_default();
        let current = self.at.map(|at| self.serials[at]);
        // Where each song stood, looked up and not searched for: a long queue goes back at once.
        let stood: HashMap<u64, usize> = straight.iter().enumerate().map(|(place, number)| (*number, place)).collect();
        let place = |number: &u64| stood.get(number).copied().unwrap_or(usize::MAX);
        let mut lined: Vec<(u64, Json)> = self.serials.drain(..).zip(self.songs.drain(..)).collect();
        lined.sort_by_key(|(number, _)| place(number));
        (self.serials, self.songs) = lined.into_iter().unzip();
        self.at = current.and_then(|current| self.serials.iter().position(|number| *number == current));
        Then::Stay
    }

    /// True while the songs are shuffled.
    pub fn is_shuffled(&self) -> bool {
        self.straight.is_some()
    }

    /// So many new numbers for songs that come in.
    fn numbers(&mut self, count: usize) -> Vec<u64> {
        let first = self.serial;
        self.serial += count as u64;
        (first..self.serial).collect()
    }

    /// The next number in the run that the shuffling goes by.
    fn chance(&mut self) -> u64 {
        roll(&mut self.luck)
    }

    /// Shuffles the songs as they stand now, and keeps the order they were in to go back to. The current
    /// song goes first and stays current, and the others follow in a new order.
    fn mix(&mut self) {
        self.straight = Some(self.serials.clone());
        let from = match self.at {
            Some(at) => {
                self.songs.swap(0, at);
                self.serials.swap(0, at);
                self.at = Some(0);
                1
            }
            None => 0,
        };
        if self.fit > 0 {
            return self.mix_by_fit(from);
        }
        // Each place from the last down takes a song drawn from those not yet placed.
        for place in (from + 1..self.songs.len()).rev() {
            let drawn = from + (self.chance() % (place - from + 1) as u64) as usize;
            self.songs.swap(place, drawn);
            self.serials.swap(place, drawn);
        }
    }

    /// The smart order, for the songs from `from` on: place by place, a handful of those not yet placed is
    /// drawn by chance, and one of them is picked by how well it follows the songs before it
    /// (`smart::next`). A song by the artist of the one before is passed over while the handful holds
    /// another. The current song, when there is one, stands before `from` and is what the first follows.
    fn mix_by_fit(&mut self, from: usize) {
        // What is known of each song and who plays it, worked out once. They move with their songs.
        let mut known: Vec<Facts> = self.songs.iter().map(|song| self.facts(song)).collect();
        let mut artists: Vec<String> = self.songs.iter().map(|song| song["artist"].as_str().unwrap_or_default().to_lowercase()).collect();
        for place in from..self.songs.len() {
            let left = self.songs.len() - place;
            let handful = left.min(if self.mixed { HANDFUL_TO_MIX } else { HANDFUL });
            for nth in 0..handful {
                let drawn = place + nth + (self.chance() % (left - nth) as u64) as usize;
                self.swap(place + nth, drawn);
                known.swap(place + nth, drawn);
                artists.swap(place + nth, drawn);
            }
            let before = if place > 0 { artists[place - 1].as_str() } else { "" };
            let others: Vec<usize> = (place..place + handful).filter(|at| before.is_empty() || artists[*at] != before).collect();
            let offered: Vec<usize> = if others.is_empty() { (place..place + handful).collect() } else { others };
            let on_offer: Vec<Facts> = offered.iter().map(|at| known[*at].clone()).collect();
            // The songs before this place, three at most, are what the pick follows.
            let mut luck = self.chance();
            let pick = if self.mixed { smart::next_to_mix } else { smart::next };
            let picked = pick(&on_offer, &known[place.saturating_sub(3)..place], self.fit, &mut luck).unwrap_or(0);
            self.swap(place, offered[picked]);
            known.swap(place, offered[picked]);
            artists.swap(place, offered[picked]);
        }
    }

    /// Two songs change places, each with its number.
    fn swap(&mut self, one: usize, other: usize) {
        self.songs.swap(one, other);
        self.serials.swap(one, other);
    }

    fn go(&mut self, at: usize) -> Then {
        self.position = 0;
        self.at = Some(at);
        Then::Play
    }
}
