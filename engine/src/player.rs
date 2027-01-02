//! The player: which song plays, who plays it, what each key does, and what is told of it. It is the same for every
//! version of ATLAS.
//!
//! A song is played by the engine (`deck`), or by a second player that the app brings: the web view's own on today's Mac
//! and Windows app. That one gets the songs the engine does not play, and all of them while the engine is switched off.
//! It is told what to do in one place (`other` in what `shown` gives), and says how it stands (`other_says`).
//!
//! This file holds the rules and does nothing itself: each call gives back what is to be done (`Do`). Whoever does it, and
//! looks at the engine now and then, is `playing`. So all of it is tested without a sound, a window or a wait.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use crate::bar::{self, By, Keys, clock};
use crate::deck::HEARD_EVERY;
use crate::queue::{Queue, Then};

/// Songs that follow each other faster than this wait until no other one follows: only the one landed on is fetched.
pub const SETTLE: Duration = Duration::from_millis(300);
/// How many lines of the record are kept for whoever has not asked yet.
const LINES_KEPT: usize = 400;
/// How long a line that asks for nothing stays on the bar.
const STAYS: Duration = Duration::from_secs(3);
const STAYS_LONG: Duration = Duration::from_secs(5);
/// The plays of the other player are numbered from here on, so that none has the number of one of the engine's.
pub const OTHERS: u64 = 1 << 32;

/// Something that is to be done now, in this order.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// The engine plays this song from this place, in seconds. What it answers goes to `answered`, with the number.
    Play { asked: u64, id: String, from: f64 },
    /// The engine stops, pauses, goes on, or jumps to this place.
    Stop,
    Pause,
    GoOn,
    Jump(f64),
    /// The queue moves on as after a song that ended (`Queue::ended`), or as after one the engine went on from by itself
    /// (`Queue::followed`). What comes of it goes to `took`.
    Ended,
    Followed,
    /// The queue starts with its first song.
    First,
    /// Navidrome is asked whether the current song is loved.
    AskLoved,
    /// The other player has a song now, or has been heard this long with it: Navidrome is told, as for the engine's.
    Started { play: u64, id: String, length: Option<f64> },
    Heard { play: u64, seconds: f64 },
    /// The same song starts in the other of the two players next, from where it was, and that is no new play.
    GoesOn,
    /// The other player could not play this song. The desk is asked why, and its answer goes to `looked_at`.
    LookAt { number: u64, id: String },
}

/// What is known around the player when something happens.
pub struct Here<'a> {
    pub now: Instant,
    pub queue: &'a Queue,
    /// Whether a song can be had: it is on this computer, or Navidrome can be reached.
    pub reach: &'a dyn Fn(&str) -> bool,
}

impl Here<'_> {
    fn song(&self) -> Option<&Json> {
        self.queue.current()
    }

    fn id(&self) -> &str {
        self.song().and_then(|song| song["id"].as_str()).unwrap_or("")
    }
}

/// How the engine stands with the song it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Stands {
    #[default]
    Idle,
    Opening,
    Playing,
    Paused,
    Ended,
    Stopped,
    Failed,
}

impl Stands {
    /// By the deck's word for it.
    fn named(word: &str) -> Stands {
        match word {
            "opening" => Stands::Opening,
            "playing" => Stands::Playing,
            "paused" => Stands::Paused,
            "ended" => Stands::Ended,
            "stopped" => Stands::Stopped,
            "failed" => Stands::Failed,
            _ => Stands::Idle,
        }
    }
}

/// The engine, as it last said.
#[derive(Debug, Default)]
struct Engine {
    /// The song it was asked for last, or "" when it has none.
    song: String,
    /// Its number for that play, once it has answered.
    play: u64,
    stands: Stands,
    at: f64,
    length: f64,
    /// What it does with the song, in a line, and whether that leaves it untouched.
    readout: String,
    exact: bool,
    corrected: bool,
    mix: Json,
}

impl Engine {
    fn goes(&self) -> bool {
        !self.song.is_empty() && matches!(self.stands, Stands::Opening | Stands::Playing)
    }

    /// It holds a song that is not over.
    fn lives(&self) -> bool {
        self.goes() || (!self.song.is_empty() && self.stands == Stands::Paused)
    }
}

/// What the other player says of itself: `{number, stands, at, length, why}`.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
pub struct Said {
    /// Which song it speaks of, by the number it was given with it.
    pub number: u64,
    /// "plays", "waits" for more of the song, "paused" by somebody else, "jumped", "ended", "failed", or "refused" to
    /// start.
    pub stands: String,
    #[serde(default)]
    pub at: f64,
    pub length: Option<f64>,
    pub why: Option<String>,
}

/// The other player: what it is to do, and how it said it stands.
#[derive(Debug, Default)]
struct Other {
    song: String,
    /// Goes up with each song that is put in.
    number: u64,
    from: f64,
    /// Whether it is to play. One that is not has its song wait where it is.
    on: bool,
    /// How many jumps it was asked for with this song, and where the last one goes.
    jumps: u64,
    to: f64,
    at: f64,
    length: f64,
    /// Whether it has said anything of this song, sound comes out of it, the song is over, and it can't play it.
    ready: bool,
    moves: bool,
    over: bool,
    failed: bool,
    /// Why it can't.
    why: String,
    /// How much of this play was heard, how much of that was told, and when it was last looked at. None without a song.
    ears: Option<Ears>,
}

#[derive(Debug)]
struct Ears {
    /// Whether it was told that this song has started.
    began: bool,
    heard: f64,
    told: f64,
    looked: Instant,
}

impl Other {
    fn holds(&self) -> bool {
        !self.song.is_empty()
    }

    fn goes(&self) -> bool {
        self.holds() && self.on && !self.over && !self.failed
    }

    fn play(&self) -> u64 {
        OTHERS + self.number
    }
}

/// A line on the bar.
#[derive(Debug, Default, Clone, PartialEq)]
struct Line {
    /// Goes up with each line, so that the same words said twice are seen twice.
    number: u64,
    words: String,
    wrong: bool,
    /// How long it stays. None for one that stands until something else is said.
    stays: Option<Duration>,
}

/// See the top of this file.
#[derive(Debug)]
pub struct Player {
    /// Whether songs go to the engine.
    by_engine: bool,
    /// Whether the other player is as loud as the engine at the same place of the dial.
    other_by_cube: bool,
    engine: Engine,
    other: Other,
    /// Counts what the engine is asked for, so that an answer for a song left behind is known.
    asked: u64,
    /// While the current song waits for another one to follow it: until when.
    waits: Option<Instant>,
    /// When a song was last asked for.
    last: Option<Instant>,
    /// Where the current song is to start: the place it was left at, or a jump made before it is in a player.
    resume: f64,
    /// True when it was heard up to there in the other of the two players: where it starts next, that is the same play still.
    goes_on: bool,
    percent: u32,
    line: Line,
    /// True once it was said that the other player plays, until the engine has played one.
    other_is_told: bool,
    /// True while Navidrome is told of a heart.
    loving: bool,
    /// The place in whole seconds that was last written into the queue.
    kept: Option<u64>,
    record: VecDeque<(u64, String)>,
    written: u64,
}

impl Default for Player {
    fn default() -> Player {
        Player {
            by_engine: true,
            other_by_cube: false,
            engine: Engine::default(),
            other: Other::default(),
            asked: 0,
            waits: None,
            last: None,
            resume: 0.0,
            goes_on: false,
            percent: 100,
            line: Line::default(),
            other_is_told: false,
            loving: false,
            kept: None,
            record: VecDeque::new(),
            written: 0,
        }
    }
}

impl Player {
    // ---- How it stands

    /// True while the sound goes, or is about to: Play is "Pause" then.
    pub fn goes(&self) -> bool {
        self.waits.is_some() || self.engine.goes() || self.other.goes()
    }

    /// A player has the song, and it stands because somebody pressed Pause.
    pub fn is_paused(&self) -> bool {
        if self.engine.song.is_empty() { self.other.holds() && !self.other.on && !self.other.over && !self.other.failed && !self.line.wrong } else { self.engine.stands == Stands::Paused }
    }

    /// Where the sound is, in seconds.
    pub fn at(&self) -> f64 {
        if self.waits.is_some() || self.resume > 0.0 {
            self.resume
        } else if !self.engine.song.is_empty() {
            self.engine.at
        } else if self.other.holds() {
            self.other.at
        } else {
            0.0
        }
    }

    /// How long the current song is: what its player says once it knows, and Navidrome's word until then.
    fn length(&self, here: &Here) -> f64 {
        let theirs = here.song().and_then(|song| song["seconds"].as_f64()).unwrap_or(0.0);
        // While one waits its turn the players still know the one before.
        if self.waits.is_some() {
            theirs
        } else if !self.engine.song.is_empty() {
            if self.engine.length > 0.0 { self.engine.length } else { theirs }
        } else if self.other.length > 0.0 {
            self.other.length
        } else {
            theirs
        }
    }

    /// The id of the song that a player has, or "".
    fn sounds(&self) -> &str {
        if self.engine.song.is_empty() { &self.other.song } else { &self.engine.song }
    }

    /// When it has to be looked at again. A song that waits its turn has a time. What plays is looked at four times a
    /// second, and the rest hardly ever.
    pub fn looks_in(&self, now: Instant) -> Duration {
        match self.waits {
            Some(until) => until.saturating_duration_since(now),
            None if self.engine.goes() => Duration::from_millis(250),
            None => Duration::from_secs(1),
        }
    }

    // ---- What is said

    /// A line for the record. One that begins with four dashes starts a song.
    pub fn note(&mut self, text: impl Into<String>) {
        self.written += 1;
        self.record.push_back((self.written, text.into()));
        while self.record.len() > LINES_KEPT {
            self.record.pop_front();
        }
    }

    /// The lines after the one with this number, and the number of the newest: `{lines, upto}`.
    pub fn lines(&self, since: u64) -> Json {
        json!({"lines": self.record.iter().filter(|(number, _)| *number > since).map(|(_, line)| line).collect::<Vec<_>>(), "upto": self.written})
    }

    /// Without words the bar is to be empty. That is a line of its own, also when the last one had none: what a page has
    /// written there itself goes with it.
    fn says(&mut self, words: &str, wrong: bool, stays: Option<Duration>) {
        self.line = Line { number: self.line.number + 1, words: words.to_string(), wrong, stays };
    }

    /// Something did not work, and the bar says why.
    pub fn complains(&mut self, words: &str) {
        self.says(words, true, None);
    }

    /// Says that the other player plays, once: not for every song, until the engine has played one again.
    fn says_other(&mut self) {
        if self.other_is_told { self.says("", false, None) } else { self.says(bar::BY_OTHER, false, Some(STAYS)) }
        self.other_is_told = true;
    }

    // ---- The queue has changed

    /// The queue was changed, and says what the player does now. `before` is the number its current song had.
    pub fn took(&mut self, here: &Here, then: Then, before: Option<u64>) -> Vec<Do> {
        let other_song = here.queue.serial() != before;
        if then != Then::Stay || other_song {
            (self.resume, self.goes_on, self.kept) = (0.0, false, None);
        }
        match then {
            Then::Play if here.song().is_some() => self.play(here),
            Then::Stop => {
                let mut todo = Vec::new();
                (self.waits, self.other.on) = (None, false);
                if self.engine.lives() {
                    self.stop_engine(&mut todo);
                } else {
                    // An answer that is on its way is for a song that is not to start any more.
                    self.asked += 1;
                }
                if here.song().is_none() || other_song {
                    self.empty(&mut todo);
                }
                if here.song().is_some() && other_song {
                    // The sleep timer was up. The song after it waits, from its start.
                    todo.push(Do::AskLoved);
                }
                todo
            }
            _ => Vec::new(),
        }
    }

    /// The queue of the last run is back. Its song waits where it was left, unless something plays already.
    pub fn brought_back(&mut self, here: &Here) -> Vec<Do> {
        let Some(song) = here.song().filter(|_| self.sounds().is_empty() && self.waits.is_none()) else { return Vec::new() };
        let title = song["title"].as_str().unwrap_or("").to_string();
        self.resume = here.queue.position() as f64;
        self.note(format!("queue: {} songs brought back from the last run, at \"{title}\"", here.queue.len()));
        vec![Do::AskLoved]
    }

    /// The current song is another one, and waits at this place, in seconds, for a press on Play.
    pub fn waits_at(&mut self, seconds: f64) -> Vec<Do> {
        let mut todo = self.quiet();
        self.resume = seconds.max(0.0);
        todo.push(Do::AskLoved);
        todo
    }

    /// Nobody is signed in any more: nothing plays, and nothing is held.
    pub fn quiet(&mut self) -> Vec<Do> {
        let mut todo = Vec::new();
        self.waits = None;
        if self.engine.lives() {
            self.stop_engine(&mut todo);
        } else {
            self.asked += 1;
        }
        self.empty(&mut todo);
        todo
    }

    // ---- A song starts

    /// The current song plays from its start. One that is asked for by itself starts at once. When songs follow each other
    /// quickly, as when Next is pressed again and again, the sound stops and only the one landed on is fetched: the
    /// others would fill the line, and hold up the one that is wanted.
    fn play(&mut self, here: &Here) -> Vec<Do> {
        let quick = self.last.is_some_and(|last| here.now.saturating_duration_since(last) < SETTLE);
        (self.last, self.waits) = (Some(here.now), None);
        if !quick {
            return self.load(here);
        }
        let mut todo = Vec::new();
        self.waits = Some(here.now + SETTLE);
        self.other.on = false;
        if self.engine.lives() {
            self.stop_engine(&mut todo);
        }
        todo
    }

    /// The current song plays from this place on, in seconds: a jump when it plays already.
    pub fn play_from(&mut self, here: &Here, seconds: f64) -> Vec<Do> {
        if self.sounds() == here.id() && self.goes() && self.waits.is_none() {
            return self.jump(here, seconds);
        }
        self.resume = seconds.max(0.0);
        (self.last, self.waits) = (Some(here.now), None);
        self.load(here)
    }

    /// Puts the current song in a player, and starts it where it is to start.
    fn load(&mut self, here: &Here) -> Vec<Do> {
        let mut todo = Vec::new();
        self.waits = None;
        let Some(song) = here.song() else { return todo };
        let id = here.id().to_string();
        if !(here.reach)(&id) {
            if self.engine.lives() {
                self.stop_engine(&mut todo);
            }
            // Where it was to start stands: Play starts it there once there is a line.
            let (from, goes_on) = (self.resume, self.goes_on);
            self.empty(&mut todo);
            (self.resume, self.goes_on) = (from, goes_on);
            self.says(bar::NEEDS_LINE, false, None);
            return todo;
        }
        let from = std::mem::take(&mut self.resume);
        self.begins(song, &mut todo);
        if std::mem::take(&mut self.goes_on) {
            todo.push(Do::GoesOn);
        }
        if self.by_engine {
            self.leave(&mut todo);
            self.asked += 1;
            self.engine = Engine { song: id.clone(), stands: Stands::Opening, at: from, ..Engine::default() };
            todo.push(Do::Play { asked: self.asked, id, from });
        } else {
            if !self.engine.song.is_empty() {
                self.stop_engine(&mut todo);
                self.engine.song.clear();
            }
            self.give(song, from, here.now, &mut todo);
        }
        todo
    }

    /// A song begins: it has a line of its own in the record, and Navidrome is asked whether it is loved.
    fn begins(&mut self, song: &Json, todo: &mut Vec<Do>) {
        let text = |field: &str| song[field].as_str().unwrap_or("").to_string();
        let kind = song["readout"].as_str().filter(|kind| !kind.is_empty()).unwrap_or("kind of file not known");
        self.note(format!("---- song: \"{}\" by {}, {kind}", text("title"), text("artist")));
        self.says("", false, None);
        self.kept = None;
        todo.push(Do::AskLoved);
    }

    /// Gives the song to the other player.
    fn give(&mut self, song: &Json, from: f64, now: Instant, todo: &mut Vec<Do>) {
        self.leave(todo);
        let (id, length) = (song["id"].as_str().unwrap_or("").to_string(), song["seconds"].as_f64());
        // A song counts once half of it is heard. When Navidrome does not know how long it is, the player says so in a moment.
        let began = length.is_some();
        let ears = Some(Ears { began, heard: 0.0, told: 0.0, looked: now });
        self.other = Other { song: id.clone(), number: self.other.number + 1, from, at: from, on: true, ears, ..Other::default() };
        if began {
            todo.push(Do::Started { play: self.other.play(), id, length });
        }
    }

    /// The other player lets go of its song. What was heard of it is told for the last time.
    fn leave(&mut self, todo: &mut Vec<Do>) {
        self.tell_heard(0.01, todo);
        self.other = Other { number: self.other.number, ..Other::default() };
    }

    /// No player has a song.
    fn empty(&mut self, todo: &mut Vec<Do>) {
        self.leave(todo);
        (self.engine.song, self.waits, self.resume, self.goes_on) = (String::new(), None, 0.0, false);
        self.says("", false, None);
    }

    fn stop_engine(&mut self, todo: &mut Vec<Do>) {
        self.asked += 1;
        // What the deck says of that play from here on is not followed.
        (self.engine.play, self.engine.stands) = (0, Stands::Stopped);
        todo.push(Do::Stop);
    }

    // ---- What the engine says

    /// The engine's answer to `Do::Play` (`Deck::play`).
    pub fn answered(&mut self, here: &Here, asked: u64, answer: &Json) -> Vec<Do> {
        let mut todo = Vec::new();
        if asked != self.asked {
            return todo;
        }
        match answer["then"].as_str() {
            Some("engine") => {
                self.engine.play = answer["play"].as_u64().unwrap_or(0);
                // One that was paused while it was opened stays paused: the last press holds.
                if self.engine.stands != Stands::Paused {
                    self.engine.stands = Stands::Playing;
                }
                self.other_is_told = false;
                self.says("", false, None);
            }
            Some("web") => match here.song() {
                Some(song) => self.declined(here, song, &mut todo),
                None => self.engine = Engine::default(),
            },
            Some("waits") => self.waits_for(answer["waits_for"].as_str().unwrap_or_default(), &mut todo),
            _ => self.engine.stands = Stands::Stopped,
        }
        todo
    }

    /// The engine does not play this one, and the other player does. A jump made while it was opened holds, and so does a
    /// pause.
    fn declined(&mut self, here: &Here, song: &Json, todo: &mut Vec<Do>) {
        let (from, held) = (self.engine.at, self.engine.stands == Stands::Paused);
        self.engine = Engine::default();
        self.says_other();
        self.give(song, from, here.now, todo);
        self.other.on = !held;
    }

    /// The speaker in another room can't be played to, or not any more. The song waits at its place, and Play starts it from there.
    /// Nothing else plays it on: out of the computer, a room further and as loud as that is, nobody has asked for it.
    fn waits_for(&mut self, speaker: &str, todo: &mut Vec<Do>) {
        let from = self.engine.at;
        self.note(format!("sound: {speaker} can't be played to. The song waits at {}", clock(from)));
        self.engine = Engine::default();
        self.empty(todo);
        self.resume = from;
        self.complains(&bar::speaker_gone(speaker));
    }

    /// One look at the engine, as its deck stands now (`Deck::told`), and at the clock.
    pub fn look(&mut self, here: &Here, deck: &Json) -> Vec<Do> {
        if self.waits.is_some_and(|until| here.now >= until) {
            return self.load(here);
        }
        let mut todo = Vec::new();
        let play = deck["play"].as_u64().unwrap_or(0);
        if self.engine.play == 0 || self.engine.song.is_empty() {
            return todo;
        }
        // It is on a later play than was asked for: one that followed by itself.
        if deck["follows"].is_u64() && play > self.engine.play {
            self.note("sound: played to its end");
            self.engine = Engine { song: deck["song"].as_str().unwrap_or("").to_string(), play, stands: Stands::Opening, ..Engine::default() };
            return vec![Do::Followed];
        }
        if play != self.engine.play {
            return todo;
        }
        if deck["state"] == "declined" {
            // It followed by itself, and the engine has seen by now that it does not play this one.
            if let Some(song) = here.song().filter(|_| here.id() == self.engine.song) {
                self.declined(here, song, &mut todo);
            }
            return todo;
        }
        self.hear(deck);
        let (was, is) = (self.engine.stands, Stands::named(deck["state"].as_str().unwrap_or("")));
        if was == is {
            return todo;
        }
        self.engine.stands = is;
        match is {
            Stands::Ended => {
                self.note("sound: played to its end");
                todo.push(Do::Ended);
            }
            Stands::Failed if deck["waits_for"].is_string() && here.id() == self.engine.song => self.waits_for(deck["waits_for"].as_str().unwrap_or_default(), &mut todo),
            Stands::Failed if deck["device_lost"] == true && here.id() == self.engine.song => {
                // The device went away. The song is not at fault: the other player plays it on from where it was, as the same
                // play. One that is paused stays paused.
                let from = self.engine.at;
                self.note(format!("sound: the device was lost at {}. The web player plays the song on", clock(from)));
                self.engine = Engine::default();
                self.says(bar::DEVICE_LOST, false, Some(STAYS_LONG));
                self.other_is_told = true;
                if let Some(song) = here.song() {
                    todo.push(Do::GoesOn);
                    self.give(song, from, here.now, &mut todo);
                    self.other.on = was != Stands::Paused;
                }
            }
            Stands::Failed => self.complains(bar::BROKE_OFF),
            _ => {}
        }
        todo
    }

    /// Where the engine's song is, and what the engine does with it.
    fn hear(&mut self, deck: &Json) {
        if let Some(at) = deck["at"].as_f64() {
            self.engine.at = at;
        }
        if let Some(length) = deck["length"].as_f64() {
            self.engine.length = length;
        }
        self.engine.readout = deck["short"].as_str().unwrap_or("").to_string();
        self.engine.exact = deck["exact"] == true;
        self.engine.corrected = deck["corrected"].is_string();
        self.engine.mix = deck["mix"].clone();
    }

    /// The engine went on to the next song by itself, and the queue was moved on for it (`Do::Followed`), with this answer.
    pub fn followed(&mut self, here: &Here, then: Then, deck: &Json) -> Vec<Do> {
        (self.resume, self.goes_on, self.kept) = (0.0, false, None);
        if then == Then::Stop {
            // The queue says that nothing follows: it was changed in the song's last moments.
            return self.took(here, then, None);
        }
        let mut todo = Vec::new();
        let Some(song) = here.song().filter(|_| here.id() == self.engine.song) else {
            if let Some(short) = here.song().filter(|_| here.queue.follows().is_some_and(|next| next["id"] == self.engine.song.as_str())) {
                // This one was so short that it was over between two looks.
                self.begins(short, &mut todo);
                return vec![Do::Followed];
            }
            // The queue was changed in the song's last moments. The queue is right.
            if here.song().is_some() {
                return self.play(here);
            }
            self.stop_engine(&mut todo);
            return todo;
        };
        self.begins(song, &mut todo);
        if deck["state"] == "declined" {
            self.declined(here, song, &mut todo);
        } else {
            self.engine.stands = match Stands::named(deck["state"].as_str().unwrap_or("")) {
                // Broken off already. What is to be done about it is seen at the next look.
                Stands::Failed => Stands::Opening,
                stands => stands,
            };
            self.hear(deck);
            if self.engine.stands == Stands::Ended {
                // It was that short.
                self.note("sound: played to its end");
                todo.push(Do::Ended);
            }
        }
        todo
    }

    // ---- What the other player says

    pub fn other_says(&mut self, here: &Here, said: &Said) -> Vec<Do> {
        let mut todo = Vec::new();
        if said.number != self.other.number || !self.other.holds() {
            return todo;
        }
        if let Some(length) = said.length.filter(|length| length.is_finite() && *length > 0.0) {
            self.other.length = length;
        }
        let was = std::mem::replace(&mut self.other.at, if said.at.is_finite() { said.at.max(0.0) } else { 0.0 });
        let moved = self.other.moves && said.stands != "jumped";
        if let Some(ears) = self.other.ears.as_mut() {
            // What was heard is how far the song has moved, and never more than the time that has passed: a jump forward is
            // no listening.
            let passed = here.now.saturating_duration_since(std::mem::replace(&mut ears.looked, here.now)).as_secs_f64();
            if moved {
                ears.heard += (self.other.at - was).clamp(0.0, passed);
            }
        }
        if said.stands == "plays" && self.other.ears.as_mut().is_some_and(|ears| !std::mem::replace(&mut ears.began, true)) {
            let length = Some(self.other.length).filter(|length| *length > 0.0);
            todo.push(Do::Started { play: self.other.play(), id: self.other.song.clone(), length });
        }
        self.other.ready = true;
        if said.stands != "jumped" {
            self.other.moves = said.stands == "plays" && self.other.on;
        }
        match said.stands.as_str() {
            "plays" | "jumped" => (self.other.over, self.other.failed) = (false, false),
            // Somebody else paused it, such as the system when headphones are taken off.
            "paused" => self.other.on = false,
            "ended" if !self.other.over => {
                self.other.over = true;
                self.note("sound: played to its end");
                self.tell_heard(0.01, &mut todo);
                todo.push(Do::Ended);
            }
            "refused" => {
                self.other.on = false;
                let why = said.why.clone().unwrap_or_default();
                self.note(format!("sound: could not start, {why}"));
                self.complains(&format!("The song could not start: {why}"));
            }
            "failed" if !self.other.failed => {
                self.other.failed = true;
                let why = said.why.clone().unwrap_or_else(|| "no reason given".to_string());
                self.note(format!("sound: FAILED, {why}"));
                self.complains(&format!("This song did not play: {why}. Press Play to try again, or Next."));
                self.other.why = why;
                // It says "not supported" of a song that could not be fetched as much as of a file it can't play.
                todo.push(Do::LookAt { number: self.other.number, id: self.other.song.clone() });
            }
            _ => {}
        }
        self.tell_heard(HEARD_EVERY, &mut todo);
        todo
    }

    /// Tells what was heard, once that is this many seconds more than was told.
    fn tell_heard(&mut self, more: f64, todo: &mut Vec<Do>) {
        let play = self.other.play();
        if let Some(ears) = self.other.ears.as_mut().filter(|ears| ears.heard - ears.told >= more) {
            ears.told = ears.heard;
            todo.push(Do::Heard { play, seconds: ears.heard });
        }
    }

    /// The song's start was asked for once more, to know why the other player failed: whether it arrived, and in words.
    pub fn looked_at(&mut self, number: u64, arrived: bool, said: &str) {
        self.note(format!("sound: the app asked for the song's start itself: {}. {said}", if arrived { "it arrived" } else { "it did not arrive" }));
        if number != self.other.number || !self.other.failed {
            return;
        }
        if arrived {
            self.complains(&format!("The song is here, but the player would not play it ({}). Press Play to try again, or Next.", self.other.why));
        } else {
            self.complains(&format!("This song could not be fetched. {said} Press Play to try again, or Next."));
        }
    }

    // ---- The keys

    /// Play and Pause: the queue starts when nothing is current, a song that is in no player is put in one, and
    /// otherwise the sound stops or goes on.
    pub fn press_play(&mut self, here: &Here) -> Vec<Do> {
        let id = here.id();
        if here.song().is_none() {
            return if here.queue.is_empty() { Vec::new() } else { vec![Do::First] };
        }
        if self.waits.take().is_some() {
            // One was about to start. The press holds it back.
            return Vec::new();
        }
        if self.engine.song == id {
            return match self.engine.stands {
                Stands::Paused => {
                    self.note(format!("sound: going on from {}", clock(self.engine.at)));
                    self.engine.stands = if self.engine.play > 0 { Stands::Playing } else { Stands::Opening };
                    vec![Do::GoOn]
                }
                Stands::Opening | Stands::Playing => {
                    self.note(format!("sound: paused at {}", clock(self.engine.at)));
                    self.engine.stands = Stands::Paused;
                    vec![Do::Pause]
                }
                _ => self.play(here),
            };
        }
        if self.other.song != id || self.other.failed {
            return self.play(here);
        }
        if self.other.over {
            // The queue ran out, and the last song is played once more. That is a play of its own.
            return self.load(here);
        }
        self.other.on = !self.other.on;
        if !self.other.on {
            self.other.moves = false;
        }
        Vec::new()
    }

    /// Makes the sound go, or stop, whichever way it stands now.
    pub fn set_going(&mut self, here: &Here, on: bool) -> Vec<Do> {
        if on == self.goes() { Vec::new() } else { self.press_play(here) }
    }

    /// Jumps to a place in the song, in seconds.
    pub fn jump(&mut self, here: &Here, seconds: f64) -> Vec<Do> {
        if !seconds.is_finite() {
            return Vec::new();
        }
        let length = self.length(here);
        let to = if length > 0.0 { seconds.min(length) } else { seconds }.max(0.0);
        if self.waits.is_some() {
            // It goes with the play that is about to be asked for.
            self.resume = to;
        } else if self.engine.lives() {
            self.engine.at = to;
            self.note(format!("sound: jumping to {}", clock(to)));
            return vec![Do::Jump(to)];
        } else if self.other.holds() {
            (self.other.at, self.other.to) = (to, to);
            self.other.jumps += 1;
        }
        Vec::new()
    }

    /// The engine's song is still on its way, and is to begin at another place than `was`. See `Playing::opens_at`.
    pub fn opens_at(&mut self, was: f64, seconds: f64) -> Vec<Do> {
        if self.waits.is_some() || self.engine.song.is_empty() || self.engine.stands != Stands::Opening || self.engine.at != was || !seconds.is_finite() {
            return Vec::new();
        }
        self.engine.at = seconds.max(0.0);
        vec![Do::Jump(self.engine.at)]
    }

    /// The switch in the settings: who plays from now on. A song that goes is started again by the other of the two.
    pub fn switch(&mut self, here: &Here, by_engine: bool) -> Vec<Do> {
        let mut todo = Vec::new();
        if by_engine == self.by_engine {
            return todo;
        }
        self.by_engine = by_engine;
        self.note(format!("sound: played through {} from now on", if by_engine { "the engine" } else { "the web view" }));
        if self.waits.is_some() {
            // It is put in a player in a moment: the one chosen now.
        } else if here.song().is_some() && self.goes() {
            return self.load(here);
        } else if !by_engine && !self.engine.song.is_empty() {
            self.stop_engine(&mut todo);
            self.engine.song.clear();
        } else if by_engine && self.other.holds() {
            // It holds a song that is paused. Play starts it in the engine then.
            self.leave(&mut todo);
        }
        todo
    }

    /// The same for a song that is to go on where it is: `seconds` is where that will be. One that is paused stays paused, and
    /// Play starts it there. For a version whose other player takes a song at any place (AirPlay on the Mac).
    pub fn switch_at(&mut self, here: &Here, by_engine: bool, seconds: f64) -> Vec<Do> {
        if by_engine == self.by_engine || self.waits.is_some() || here.song().is_none() || self.sounds() != here.id() {
            return self.switch(here, by_engine);
        }
        let (goes, paused) = (self.goes(), self.is_paused());
        self.by_engine = by_engine;
        self.note(format!("sound: played through {} from now on, from {}", if by_engine { "the engine" } else { "the other player" }, clock(seconds)));
        if goes {
            (self.resume, self.goes_on) = (seconds.max(0.0), true);
            return self.load(here);
        }
        let todo = self.quiet();
        (self.resume, self.goes_on) = (seconds.max(0.0), paused);
        todo
    }

    /// The other player's volume goes by the cube of the dial, as the engine's does, so a song that goes over to it stays as loud.
    pub fn other_goes_by_the_cube(&mut self) {
        self.other_by_cube = true;
    }

    pub fn by_engine(&self) -> bool {
        self.by_engine
    }

    /// How loud, from 0 to 100. The engine is told by whoever calls this.
    pub fn set_volume(&mut self, percent: u32) -> u32 {
        self.percent = percent.min(100);
        self.percent
    }

    pub fn percent(&self) -> u32 {
        self.percent
    }

    /// Navidrome is being told of a heart, or has been.
    pub fn loves(&mut self, on: bool) {
        self.loving = on;
    }

    pub fn is_loving(&self) -> bool {
        self.loving
    }

    /// The place to write into the queue, when it is another second now: the song's id, its number, and the place.
    /// Nothing is written of a song that is still opening, or over: the place would be the one before's.
    pub fn keeps(&mut self, here: &Here) -> Option<(String, u64, u64)> {
        let (id, serial) = (here.id(), here.queue.serial()?);
        let engine = self.engine.song == id && self.engine.play > 0 && self.engine.lives();
        let other = self.engine.song.is_empty() && self.other.song == id && self.other.ready && !self.other.over && !self.other.failed;
        if self.waits.is_some() || !(engine || other) {
            return None;
        }
        let seconds = self.at() as u64;
        (self.kept.replace(seconds) != Some(seconds)).then(|| (id.to_string(), serial, seconds))
    }

    // ---- What is shown

    /// Everything a version of ATLAS shows of the player, and what its other player is to do:
    ///
    /// - `song`: the current song as the queue has it, or null, and `serial`, its number there
    /// - `goes`: whether the sound goes or is about to, `moves`: whether it comes out right now, `opening`: whether the
    ///   engine is still getting the song ready, `settles`: whether the song waits for another one to follow it. Nothing is
    ///   fetched for it until then, and its cover is not either. `arrives`: whether the song is on its way, in either player
    /// - `at`, `length`: where in how long a song, in seconds, `can_jump`: whether the slider can be moved
    /// - `sound`: the id of the song that is in a player, `by`: "engine", "other" or null, `play`: another number for each play
    /// - `signal`, `keys`, `mix`: what the bar says (`bar`), `volume`: `{percent, words}`
    /// - `says`: a line for the bar, `{number, words, wrong, stays}`: `stays` is for how many ms, or null for good
    /// - `other`: what the other player is to do, `{number, song, from, on, jumps, to}`: with another number another song,
    ///   from `from` on, with another count of jumps a jump to `to`, and it plays or not as `on` says. Null when it is to
    ///   have none
    /// - `engine`: whether songs go to the engine, `upto`: how many lines the record has (`lines`)
    pub fn shown(&self, here: &Here, line_up: bool) -> Json {
        let (song, queue) = (here.song(), here.queue);
        let engine = !self.engine.song.is_empty() && self.engine.song == here.id();
        let by = if engine && !self.engine.readout.is_empty() {
            By::Engine { exact: self.engine.exact, mixing: self.engine.mix["on"] == true, corrected: self.engine.corrected }
        } else if self.other.holds() {
            By::Other
        } else {
            By::Nobody
        };
        let length = self.length(here);
        let next = queue.at().and_then(|at| queue.songs().get(at + 1).or_else(|| queue.songs().first())).and_then(|song| song["id"].as_str());
        let holds = !self.engine.song.is_empty() || self.other.holds();
        json!({
            "song": song,
            "serial": queue.serial(),
            "goes": self.goes(),
            "moves": self.waits.is_none() && if self.engine.song.is_empty() { self.other.goes() && self.other.moves } else { self.engine.stands == Stands::Playing },
            "opening": self.waits.is_some() || self.engine.stands == Stands::Opening,
            "settles": self.waits.is_some(),
            "arrives": self.waits.is_some() || self.engine.stands == Stands::Opening || self.other.goes() && !self.other.ready,
            "at": self.at(),
            "length": length,
            "can_jump": length > 0.0 && (self.waits.is_some() || self.other.holds() || self.engine.lives()),
            "sound": self.sounds(),
            "by": if !self.engine.song.is_empty() { Some("engine") } else if holds { Some("other") } else { None },
            "play": if self.engine.song.is_empty() { self.other.play() } else { self.engine.play },
            "signal": bar::signal(by, &self.engine.readout, song.and_then(|song| song["readout"].as_str())),
            "keys": bar::keys(&Keys {
                song: song.is_some(),
                songs: queue.len(),
                going: self.goes(),
                loved: song.is_some_and(|song| song["loved"] == true),
                can_love: line_up && !self.loving,
                shuffle: queue.is_shuffled(),
                repeat: queue.repeats(),
            }),
            "mix": if song.is_some() { bar::mixes(queue.mix_word(), self.other.holds(), if engine { &self.engine.mix } else { &Json::Null }, next) } else { Json::Null },
            "volume": {"percent": self.percent, "words": bar::loudness(self.percent, self.other.holds() && !self.other_by_cube)},
            "says": {"number": self.line.number, "words": self.line.words, "wrong": self.line.wrong, "stays": self.line.stays.map(|stays| stays.as_millis() as u64)},
            "other": self.other.holds().then(|| json!({"number": self.other.number, "song": self.other.song, "from": self.other.from, "on": self.other.on, "jumps": self.other.jumps, "to": self.other.to})),
            "engine": self.by_engine,
            "upto": self.written,
        })
    }
}
