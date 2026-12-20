//! The queue: the songs lined up to play, which one is playing, and what comes after it.
//!
//! The page plays the sound for now and this decides what it plays. Each change answers with what the player
//! should do next (`Then`), so no rule about order lives in a page. Later the engine plays from the same
//! queue.
//!
//! A song is kept as the page was told it by `browse` (`{id, title, artist, …}`), with only those fields.
//! Nothing here talks to Navidrome or knows about Tauri: it is tested on the NAS.

use std::collections::HashMap;

use serde_json::{Map, Value as Json, json};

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
    /// While the songs are shuffled: their numbers in the order they were lined up in, to go back to.
    /// None when they are not shuffled.
    straight: Option<Vec<u64>>,
    /// Where the shuffling has got to in its run of numbers.
    luck: u64,
    /// Which songs are favourites, by id, as far as it was learnt while the app ran: from a press on the
    /// favourite key, and from asking Navidrome. A song that comes in from a page is marked by this, where
    /// it is known: the page's word can be older.
    known: HashMap<String, bool>,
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
    // A song autoplay lined up says so, and a page can show that. Any other song has no such field.
    if given.get("auto") == Some(&Json::Bool(true)) {
        song.insert("auto".to_string(), json!(true));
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

impl Queue {
    pub fn new() -> Queue {
        Queue::default()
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

    /// Forgets which songs are favourites: on signing out. They are each user's own.
    pub fn forget_loved(&mut self) {
        self.known.clear();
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
    pub fn told(&self, then: Then) -> Json {
        json!({"songs": self.songs, "at": self.at, "repeat": self.repeat.word(), "shuffle": self.straight.is_some(), "then": then.word()})
    }

    /// These songs take the queue's place, and the one at `at` plays. Refused, with the queue left as it was,
    /// when the list is empty, too long or holds something that is not a song, or when `at` is past its end.
    pub fn play(&mut self, songs: &Json, at: usize) -> Result<Then, String> {
        let songs = self.marked(the_songs(songs)?);
        if at >= songs.len() {
            return Err("That song is not in the list.".to_string());
        }
        self.serials = self.numbers(songs.len());
        self.songs = songs;
        self.at = Some(at);
        // With shuffle on, the song pressed plays and the rest of the list follows in a new order.
        if self.straight.is_some() {
            self.mix();
        }
        Ok(Then::Play)
    }

    /// Adds songs: right after the current one (`next`), or at the end. With no current song, `next` puts
    /// them first. What is playing does not change. While the songs are shuffled they are not mixed in: they
    /// go where they were asked to, and in the straight order they go to the same place.
    pub fn add(&mut self, songs: &Json, next: bool) -> Result<Then, String> {
        let songs = self.marked(the_songs(songs)?);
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
        self.at = Some(at);
        Ok(Then::Play)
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
        let at = self.at?;
        match self.repeat {
            Repeat::One => self.songs.get(at),
            _ if at + 1 < self.songs.len() => self.songs.get(at + 1),
            Repeat::All => self.songs.first(),
            Repeat::Off => None,
        }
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
    /// last when all repeat, or a stop.
    pub fn ended(&mut self) -> Then {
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
            Some(_) if played >= AGAIN_AFTER => Then::Play,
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

    /// Empties the queue.
    pub fn clear(&mut self) -> Then {
        self.songs.clear();
        self.serials.clear();
        if let Some(straight) = self.straight.as_mut() {
            straight.clear();
        }
        self.at = None;
        Then::Stop
    }

    /// Sets what happens after the last song: "off", "all" or "one".
    pub fn repeat(&mut self, mode: &str) -> Result<Then, String> {
        self.repeat = match mode {
            "off" => Repeat::Off,
            "all" => Repeat::All,
            "one" => Repeat::One,
            _ => return Err("That is not a way to repeat.".to_string()),
        };
        Ok(Then::Stay)
    }

    /// Turns shuffle on or off. On: the current song stays where it is in its playing, and every other song
    /// is put in a new order after it. `seed` sets that order: the app gives the clock. Off: the songs go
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
        let place = |number: &u64| straight.iter().position(|other| other == number).unwrap_or(usize::MAX);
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

    /// The next number in the run that the shuffling goes by (xorshift).
    fn chance(&mut self) -> u64 {
        self.luck ^= self.luck << 13;
        self.luck ^= self.luck >> 7;
        self.luck ^= self.luck << 17;
        self.luck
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
        // Each place from the last down takes a song drawn from those not yet placed.
        for place in (from + 1..self.songs.len()).rev() {
            let drawn = from + (self.chance() % (place - from + 1) as u64) as usize;
            self.songs.swap(place, drawn);
            self.serials.swap(place, drawn);
        }
    }

    fn go(&mut self, at: usize) -> Then {
        self.at = Some(at);
        Then::Play
    }
}
