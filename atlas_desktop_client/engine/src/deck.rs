//! The engine's player, as the app drives it (Phase 2, step 3): one song at a time, from its start, to a
//! sound device, at the file's own rate when the device has it.
//!
//! `play.rs` has a player for the command line: it plays a list from its start to its end and can't be
//! told anything meanwhile. An app has to stop a song part way and start another, and has to be asked how
//! things stand. This is that player. It uses the same parts: `play::plan` decides what to ask the device
//! for, `play::verdict` whether the song goes out bit-perfect, and `play::Feed` is the queue between the
//! decoder and the device.
//!
//! - **One thread plays** (`run`). It makes the device, decodes, and fills the queue. The songs asked for
//!   reach it as messages. The device is made on that thread and never leaves it.
//! - **A song is stopped in one way,** whether by a stop or by a newer song: its flag is set, which its
//!   reader looks at, and the queue to the device is cut (`Feed::cut`), which throws away what is queued
//!   and tells whoever is filling it. The playing thread finds out at whichever of the two it is at.
//! - **`Deck::play` waits for an answer:** the engine plays the song (`then: "engine"`), or it does not and
//!   the web view's player should (`then: "web"`, with why), or another song was asked for meanwhile
//!   (`then: "nothing"`). A kind of file it does not read, and more channels than the device has, go to the web player.
//! - **A device that does not have the song's rate** gets the song at the nearest one it has (`play::rate_for`,
//!   `mix::Stream`), and the readout says so. AirPods only have 48 kHz: with them every other song used to go to the web
//!   player, which changes the rate as well, and can't mix (Joey, Dec 24: "Can we fix that?"). A device that has the
//!   song's rate is always asked for that one.
//! - **When the system plays to another device,** the song goes on there with the sample that was next. If that device
//!   can't go on at the same rate, it is opened anew and the song goes on from its place (`Outcome::Elsewhere`).
//! - **A newer song takes the place of the one playing.** What is queued for the device is thrown away, so
//!   the sound stops at once, and that is not a gap.
//! - **What a page is told** (`Deck::told`): how things stand, and the lines for its record that it has not
//!   seen yet. Every line is worded here.
//!
//! - **Pause** (`Deck::pause`, `Deck::go_on`): the queue to the device is held (`Feed::hold`). The device
//!   stays open and is given silence, and the music goes on from the very next sample. A song that is
//!   paused while it is still being opened starts paused.
//! - **The place in the song** is counted from the samples the device has taken, so it stands still in a
//!   pause and is never ahead of the sound by more than the device's own buffer.
//!
//! - **A jump** (`Deck::jump`): while opening, the latest target replaces any saved position before
//!   the first sample is queued. Once playing, the queue to the device is emptied at once (`Feed::flush`), so nothing
//!   from the old place goes out, and the playing thread has the decoder go to the new place and fills
//!   the queue from there. The song is read through `source::jumpable`. A song whose length Navidrome
//!   does not say is read front to back as before, and can't be jumped in.
//!
//! - **The song after** (`Deck::follow_with`): when a song's last block is decoded, the playing thread
//!   asks what plays after it. A song that the device takes as it is set now (the same rate, the same
//!   outputs) is decoded straight into the same queue, so its first sample follows the last one of the
//!   song before with nothing between. What a page is told changes to the new song when the device has
//!   taken the old one's last sample. Any other song starts when the old one has played out: the device
//!   is opened anew, at the new rate. Either way the page is told which play this one follows.
//!
//! - **Songs that mix into each other** (`Deck::mix_with`, `mix`): while a song plays, how it goes over into the next is
//!   worked out beside the playing thread, on readings of its own. What comes of it is samples. The song is played up to
//!   where they take over, they go into the queue like any others, and the next song goes on right after them. When the
//!   next song is another one by then, another mix is worked out, for the time that is left. A jump leaves what was
//!   worked out alone as long as it lies ahead. When nothing suits the two, or there is no time left, they meet as they
//!   always did, and the page is told which of the two it is.
//!
//! - **What was heard** (`Deck::tell_with`): the playing thread says when a song starts to play, and
//!   how many seconds of it the device has taken: now and then while it plays, and a last time when it
//!   is over. The seconds are counted from the samples the device took, so a jump adds nothing and a
//!   pause adds nothing. `listens::follow` takes these and tells Navidrome.
//!
//! Nothing here knows about Tauri or about a real device: it is tested on the NAS against a pretend one.

use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use crate::correct;
use crate::account::sentence;
use crate::decode::{Checksum, DecodeError, Decoder, Format, khz};
use crate::mix::{self, Blend, Found, Hints, Kind, Reached, Stream};
use crate::play::{self, Feed, JUMPED, Output, Verdict};
use crate::source::{self, Song};

/// What each line for the page's record starts with.
const MARK: &str = "engine";
const NO_JUMP: &str = "no jump: this song is read front to back, because Navidrome does not say how long its file is.";
/// How many lines are kept for a page that has not asked yet.
const LINES_KEPT: usize = 200;
/// How often the playing thread looks at the queue while the device plays out a song's end.
const LOOK: Duration = Duration::from_millis(10);
/// How long a device may take nothing before it is given up on, unless `Deck::gives_up_after` says.
const STALLED: Duration = Duration::from_secs(10);

/// Makes the device to play to, on the playing thread. The second part is a line to tell the person, when
/// the choice is one they may not expect. An error is a sentence without its full stop.
pub type Devices = Box<dyn Fn() -> Result<(Box<dyn Output>, Option<String>), String> + Send>;

/// A song that plays after another: a name for it (the app gives the song's id), its bytes, and the flag
/// that is set when it is no longer wanted.
pub struct Follower {
    pub name: String,
    pub reader: Box<dyn Song>,
    pub stop: Arc<AtomicBool>,
    /// True when the two belong together, as two songs in a row on an album: there may be no break between them.
    pub joined: bool,
}

/// Says what plays after the song with this name, which is playing now, when something does. Asked on the playing thread.
pub type Follows = Box<dyn Fn(&str) -> Option<Follower> + Send>;

/// Two songs that are to be mixed.
pub struct Pair {
    /// The bytes of the song that plays, to be read beside the player.
    pub now: Box<dyn Song>,
    pub next: Follower,
    /// What is known of the two. Asked on a thread where it can take its time.
    pub hints: Box<dyn FnOnce() -> Hints + Send>,
}

/// Says which songs are mixed. Asked on the playing thread, now and then, so it must not wait for anything.
pub trait Mixes: Send {
    /// What the song with this name is to be mixed into. None when it is not, or not yet: it is asked again soon.
    fn pair(&self, now: &str) -> Option<Pair>;
    /// True while the one is still to be mixed into the other.
    fn stands(&self, now: &str, next: &str) -> bool;
}

/// What the engine says of a song as it is heard.
#[derive(Debug, Clone, PartialEq)]
pub enum Played {
    /// The play with this number started: the device is being handed the song named `song`, which is
    /// `length` seconds long when that is known.
    Started { play: u64, song: String, length: Option<f64> },
    /// So many seconds of that play have gone to the device so far.
    Heard { play: u64, seconds: f64 },
    /// The song that plays is given to the other player, from its place on: when it starts there, that is the same play still
    /// (`Player` says this, and the deck never does).
    GoesOn,
}

/// Is told what is heard. Called on the playing thread, so it must not wait for anything.
pub type Tells = Box<dyn Fn(Played) + Send>;

/// While a song plays, what was heard of it is said again each time this many more seconds have gone out.
pub const HEARD_EVERY: f64 = 5.0;

/// A device that stops over news that changed nothing is started again, at most this often within this long. One
/// that goes on doing it is taken for lost, and the web view's player plays the song on.
const AGAIN_AT_MOST: u32 = 3;
/// How often a song that plays looks whether the system plays to another device now.
const FOLLOW: Duration = Duration::from_millis(500);
const AGAIN_WITHIN: Duration = Duration::from_secs(60);
/// How long before a song's end the way into the next one is worked out, in seconds.
const MIX_AHEAD: f64 = 150.0;
/// How long before it starts a mix has to be there, in seconds, the first time one is worked out for two songs. When it
/// came too late after all, another one is worked out that may take twice as long, and so on, this many times at most.
const MIX_LEAD: f64 = 2.0;
const MIX_TRIES: i32 = 4;
/// While less than this is left of the song, in seconds, a mix does without what is still being asked about the songs.
const MIX_HINTS: f64 = 15.0;
/// How many frames of a mix go into the queue at a time.
const MIX_BLOCK: usize = 4096;

/// The engine's player. See the top of this file.
pub struct Deck {
    songs: Sender<Asked>,
    shared: Arc<Shared>,
}

struct Shared {
    told: Mutex<Told>,
    /// How long a device may take nothing before it is given up on, in thousandths of a second.
    stalled: AtomicU64,
    /// Says what plays after a song, once the app has said how to find out.
    follows: Mutex<Option<Follows>>,
    /// Is told what is heard, once the app has said who to tell.
    tells: Mutex<Option<Tells>>,
    /// Says which songs are mixed, once the app has said how to find out.
    mixes: Mutex<Option<Box<dyn Mixes>>>,
    /// The volume, in percent. 100 is full: the samples go to the device untouched.
    percent: AtomicU32,
    /// The same as a gain (`play::gain`), which every song's queue reads as it plays.
    volume: Arc<AtomicU32>,
    /// Which headphones stand for which output, and the output the engine plays to, or played to last.
    chosen: Mutex<(correct::Chosen, String)>,
    /// The number of those for that output, or 0, which every song's queue reads as it plays.
    corrects: Arc<AtomicU32>,
    /// How often the way to a device was chosen anew (`Deck::chosen_anew`).
    choices: AtomicU64,
    /// How often that was to hold for the song that plays, too (`Deck::move_there`).
    moves: AtomicU64,
}

/// The last seconds of a song on the output it leaves, until it is heard on the next (`Deck::move_there`).
struct Tail {
    feed: Arc<Feed>,
    base: f64,
    base_handed: u64,
    per_second: u64,
    /// The place in the song from which it is heard on the next output.
    until: f64,
    /// Since when this output has all it gets.
    dry: Option<Instant>,
}

impl Tail {
    /// Where the song is to the ear.
    fn heard(&self) -> f64 {
        let late = self.feed.late().as_secs_f64();
        let at = match self.dry {
            Some(dry) => self.until - late + dry.elapsed().as_secs_f64(),
            None => self.base + self.feed.handed_over().saturating_sub(self.base_handed) as f64 / self.per_second as f64 - late,
        };
        at.clamp(0.0, self.until)
    }
}

/// The output that a song leaves. It plays its tail for as long as somebody has this.
struct Farewell {
    output: Box<dyn Output>,
    feed: Arc<Feed>,
    channels: u16,
}

impl Drop for Farewell {
    fn drop(&mut self) {
        self.feed.cut();
        self.output.stop();
    }
}

/// How much sooner than now, in seconds, the next output gets the song: so long it may take until it is decoded there.
const LEAD: f64 = 0.35;
/// How much of the song the output it leaves has to have in store, beyond what the next one is late, in seconds.
const IN_STORE: f64 = 1.2;

/// Has the next output begin at the moment from which the song goes on there without a gap, and lets the one before go once the
/// song is heard there. A pause, a jump or a stop meanwhile takes the tail, and this is over.
fn meet(shared: &Shared, feed: &Feed, old: &Arc<Feed>, late: f64) {
    let (began, mut begun) = (Instant::now(), false);
    loop {
        {
            let mut told = shared.told();
            let held = told.held;
            let Some(tail) = told.tail.as_mut().filter(|tail| Arc::ptr_eq(&tail.feed, old)) else { return };
            if tail.dry.is_none() && old.end_of_queue() == old.handed_over() {
                tail.dry = Some(Instant::now());
            }
            // The one before went away, or stands.
            let broke = old.failure().is_some() || began.elapsed() > Duration::from_secs(8);
            let (at, until) = (tail.heard(), tail.until);
            if !begun && (broke || at >= until - late) {
                begun = true;
                if !held {
                    feed.go_on();
                }
            }
            // To the last sample: what this output still has of the tail is not cut.
            if broke || at >= until {
                told.lets_go();
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(3));
    }
}

/// How things stand, as a page is told.
struct Told {
    state: State,
    /// The play that `state` is about. Plays are numbered from 1 in the order they were asked for.
    play: u64,
    /// The name that play's song was given.
    song: String,
    /// The play that one came after by itself, when it was not asked for by `Deck::play`.
    follows: Option<u64>,
    /// The readout of the song that plays, once the device is open.
    readout: Option<play::Shown>,
    /// True when the play that `state` is about broke off because of the device.
    device_lost: bool,
    /// The name of that device, when the song is to wait for it (`Output::waits_for`).
    waits_for: Option<String>,
    /// The lines for the record, each with its number. The oldest go when there are too many.
    lines: VecDeque<(u64, String)>,
    /// How many lines there have ever been: the number of the newest.
    said: u64,
    /// How many plays have been asked for: the number of the newest.
    asked: u64,
    /// What stops the newest play: its reader's flag, and the queue to the device once there is one.
    stop: Option<Arc<AtomicBool>>,
    feed: Option<Arc<Feed>>,
    /// What stops the song that is read ahead of its turn, and from which sample on the queue has that one: `u64::MAX` while it is
    /// opened. The playing thread reads it. While its bytes do not come, nothing that is pressed is seen to.
    ahead: Option<(Arc<AtomicBool>, u64)>,
    /// True while the newest play is paused, or is to start paused.
    held: bool,
    /// For the song whose queue `feed` is: how many samples the device takes in a second of it.
    per_second: u64,
    /// How long the newest play's song is, in seconds, once that is known and if the file says.
    length: Option<f64>,
    /// Where the newest play was when it ended or was stopped, in seconds.
    at_end: Option<f64>,
    /// The place in the song is counted on from here: a place in seconds, and how many samples the device
    /// had been handed when the song was there. The song's start, until a jump.
    base: f64,
    base_handed: u64,
    /// Latest explicit jump for the newest request, before it has a device queue.
    /// Separate from `jump` so a previous play still winding down cannot consume it.
    opening_jump: Option<f64>,
    /// A jump to make on the current device queue, in seconds.
    jump: Option<f64>,
    /// True when the song that plays can be jumped in.
    jumpable: bool,
    /// How the song that plays goes over into the next, once that is worked out, until it is over.
    mix: Option<Mixing>,
    /// The output the song leaves, for as long as it is heard there.
    tail: Option<Tail>,
}

/// How the current song goes over into the next, as far as that is decided.
#[derive(Clone, Copy)]
enum How {
    /// In this way, from this place in the song on, in seconds. The next one is played at this rate to its end, when that is
    /// not its own and the device has its own.
    Mixed(Kind, f64, Option<u32>),
    /// They meet as they are: nothing suits them.
    AsTheyAre,
    /// They meet as they are: there is no time left for a mix.
    Late,
}

/// What is told of a mix.
struct Mixing {
    next: String,
    how: How,
    /// Once it plays: the samples it changes, as the queue counts them.
    plays: Option<(u64, u64)>,
    /// Until the next song is the one that plays: where the song that ends is, in seconds, at some of the samples.
    course: Vec<(u64, f64)>,
}

impl Told {
    /// The next song is read ahead from now on, while the one that `now` stops plays. False when that one was stopped or jumped in
    /// by now: then the next one is not wanted.
    fn reads_ahead(&mut self, now: &AtomicBool, next: &Arc<AtomicBool>, from: u64) -> bool {
        self.ahead = Some((next.clone(), from));
        let wanted = !now.load(Ordering::SeqCst) && self.jump.is_none();
        if !wanted {
            self.drops_ahead();
        }
        wanted
    }

    /// The song that is read ahead is let go, and whoever waits for its bytes with it.
    fn drops_ahead(&mut self) {
        if let Some((stop, _)) = self.ahead.take() {
            stop.store(true, Ordering::SeqCst);
        }
    }

    /// Where the song is, in seconds, by the samples the device has taken from this queue.
    fn place(&self, feed: &Feed) -> f64 {
        self.place_at(feed.handed_over())
    }

    /// The output that the song leaves is silent from now on. Gives the place where the song was heard on it, when there was one.
    fn lets_go(&mut self) -> Option<f64> {
        let tail = self.tail.take()?;
        let heard = tail.heard();
        tail.feed.cut();
        Some(heard)
    }

    /// Where the song is to the ear: the device takes a while over what it is handed.
    fn heard(&self, feed: &Feed) -> f64 {
        let late = (feed.late().as_secs_f64() * self.per_second as f64) as u64;
        self.place_at(feed.handed_over().saturating_sub(late).max(self.base_handed))
    }

    /// Where the song is when the device has been handed so many samples.
    fn place_at(&self, handed: u64) -> f64 {
        // In a mix a song does not run at its own tempo.
        if let Some(course) = self.mix.as_ref().map(|mix| &mix.course).filter(|course| !course.is_empty()) {
            let nth = course.partition_point(|(at, _)| *at <= handed);
            match (nth.checked_sub(1).map(|nth| course[nth]), course.get(nth)) {
                (Some((a, from)), Some((b, to))) => return from + (to - from) * (handed - a) as f64 / (b - a).max(1) as f64,
                (Some((_, last)), None) => return last,
                _ => {}
            }
        }
        self.base + handed.saturating_sub(self.base_handed) as f64 / self.per_second as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Nothing has been asked for yet.
    Idle,
    /// The song is being opened: its first bytes are read and the device is made ready.
    Opening,
    Playing,
    /// The song played to its end.
    Ended,
    /// The song was stopped part way, or another took its place.
    Stopped,
    /// The engine does not play this song. The web view's player does.
    Declined,
    /// Playing broke off: the device went away, or the song stopped arriving.
    Failed,
}

impl State {
    fn word(self) -> &'static str {
        match self {
            State::Idle => "idle",
            State::Opening => "opening",
            State::Playing => "playing",
            State::Ended => "ended",
            State::Stopped => "stopped",
            State::Declined => "declined",
            State::Failed => "failed",
        }
    }
}

/// One song to play.
struct Asked {
    from: f64,
    number: u64,
    name: String,
    source: Source,
    /// Set when this play is no longer wanted. The song's reader looks at it too, where it has one.
    stop: Arc<AtomicBool>,
    /// Where `Deck::play` waits for the answer. None for a song that follows another by itself.
    reply: Option<Sender<Json>>,
    /// The play this one follows by itself.
    follows: Option<u64>,
}

/// What a song is played from.
enum Source {
    Bytes(Box<dyn Song>),
    /// The song as it was open already, and how many seconds of it were heard: it goes on, on another device.
    Open(Box<Opened>, f64),
}

impl Shared {
    fn told(&self) -> MutexGuard<'_, Told> {
        self.told.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The engine plays to this output, or others are chosen: which headphones it is corrected for from now on.
    fn correct_for(&self, change: impl FnOnce(&mut correct::Chosen, &mut String)) {
        let mut chosen = self.chosen.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let (kept, output) = &mut *chosen;
        change(kept, output);
        self.corrects.store(kept.number(output), Ordering::SeqCst);
    }

    /// The headphones it is corrected for.
    fn corrected(&self) -> Option<&'static correct::Headphones> {
        correct::numbered(self.corrects.load(Ordering::SeqCst))
    }

    /// Says, when a song starts with the volume below full or corrected, that it is not bit-perfect for that.
    fn say_volume(&self) {
        if let Some(headphones) = self.corrected() {
            self.say(&format!("corrected for the {}: NOT bit-perfect.", headphones.name));
        }
        let percent = self.percent.load(Ordering::SeqCst);
        if percent < 100 {
            self.say(&format!("the volume is at {percent} percent: NOT bit-perfect while it is below full."));
        }
    }

    /// One more line for the record.
    fn say(&self, text: &str) {
        let mut told = self.told();
        told.said += 1;
        let number = told.said;
        told.lines.push_back((number, format!("{MARK}: {text}")));
        while told.lines.len() > LINES_KEPT {
            told.lines.pop_front();
        }
    }

    /// How a play stands now. What is said of an older play than the one last asked for is still kept: the
    /// page tells plays apart by their number.
    fn stands(&self, play: u64, state: State) {
        let mut told = self.told();
        (told.play, told.state) = (play, state);
        if state != State::Playing {
            told.readout = None;
        }
    }

    /// A play begins to be opened: from here on what is told is about it.
    fn begins(&self, play: u64, name: &str, follows: Option<u64>) {
        let mut told = self.told();
        (told.play, told.state, told.song, told.follows, told.readout, told.device_lost) = (play, State::Opening, name.to_string(), follows, None, false);
        (told.mix, told.waits_for) = (None, None);
    }

    /// Says what is heard, to whoever the app named.
    fn tell(&self, played: Played) {
        if let Some(tells) = self.tells.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_ref() {
            tells(played);
        }
    }

    /// What the song with this name is to be mixed into, when there is something.
    fn pair(&self, now: &str) -> Option<Pair> {
        self.mixes.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_ref().and_then(|mixes| mixes.pair(now))
    }

    /// True while the one is still to be mixed into the other.
    fn stands_mixed(&self, now: &str, next: &str) -> bool {
        self.mixes.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).as_ref().is_some_and(|mixes| mixes.stands(now, next))
    }

    /// What plays after the song that is playing, when the app has said how to find out and something does.
    fn follower(&self, now: &str) -> Option<Follower> {
        let follows = self.follows.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        follows.as_ref().and_then(|follows| follows(now))
    }
}

impl Deck {
    /// Starts the player, with nothing playing. `devices` is asked for a device each time a song starts.
    pub fn new(devices: Devices) -> Deck {
        let (songs, inbox) = mpsc::channel();
        let shared = Arc::new(Shared {
            told: Mutex::new(Told {
                state: State::Idle,
                play: 0,
                song: String::new(),
                follows: None,
                readout: None,
                device_lost: false,
                waits_for: None,
                lines: VecDeque::new(),
                said: 0,
                asked: 0,
                stop: None,
                feed: None,
                ahead: None,
                held: false,
                per_second: 1,
                length: None,
                at_end: None,
                base: 0.0,
                base_handed: 0,
                opening_jump: None,
                jump: None,
                jumpable: false,
                mix: None,
                tail: None,
            }),
            stalled: AtomicU64::new(STALLED.as_millis() as u64),
            follows: Mutex::new(None),
            tells: Mutex::new(None),
            mixes: Mutex::new(None),
            percent: AtomicU32::new(100),
            volume: Arc::new(AtomicU32::new(play::FULL)),
            chosen: Mutex::default(),
            corrects: Arc::default(),
            choices: AtomicU64::new(0),
            moves: AtomicU64::new(0),
        });
        let theirs = shared.clone();
        std::thread::spawn(move || run(inbox, theirs, devices));
        Deck { songs, shared }
    }

    /// Says how long a device may take nothing before it is given up on. Ten seconds unless this is called.
    pub fn gives_up_after(self, stalled: Duration) -> Deck {
        self.shared.stalled.store(stalled.as_millis() as u64, Ordering::SeqCst);
        self
    }

    /// Says that `devices` may give another device from now on, or the same one another way. The next song asks for it, also
    /// when it could have gone into the queue of the one that plays. One that is in that queue already stays there.
    pub fn chosen_anew(&self) {
        self.shared.choices.fetch_add(1, Ordering::SeqCst);
    }

    /// The same, and it holds for the song that plays, too: that one goes on there from its place, playing or paused as it is, and
    /// just as loud. The output it leaves plays on until it is heard on the other, so there is no gap. A song that can't be jumped
    /// in, is nearly over or goes over into the next one stays, and the next one goes there.
    pub fn move_there(&self) {
        self.chosen_anew();
        self.shared.moves.fetch_add(1, Ordering::SeqCst);
        if let Some(feed) = &self.shared.told().feed {
            feed.holds_more();
        }
    }

    /// Says how to find out what plays after a song. Without it every song ends in silence.
    pub fn follow_with(&self, follows: Follows) {
        *self.shared.follows.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(follows);
    }

    /// Says who is told what is heard. See `Played`.
    pub fn tell_with(&self, tells: Tells) {
        *self.shared.tells.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(tells);
    }

    /// Says which songs are mixed into each other. Without it none are. See `Mixes`.
    pub fn mix_with(&self, mixes: Box<dyn Mixes>) {
        *self.shared.mixes.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(mixes);
    }

    /// One more line for the record, from whoever follows what the engine plays.
    pub fn say(&self, text: &str) {
        self.shared.say(text);
    }

    /// Plays a song from its start, in the place of whatever plays now. `name` is given back with what is
    /// told of the play (the app gives the song's id). `reader` gives the song's bytes.
    /// `stop` is set when the song is no longer wanted: a reader that can wait for bytes should look at it.
    ///
    /// Waits until the engine has the device open and playing, or has found that it can't play the song.
    /// Answers `{then, play, said}`: `then` is "engine" when the engine plays it, "web" when the web view's
    /// player should, and "nothing" when another song was asked for meanwhile. `play` is this play's number
    /// and `said` a sentence. With "engine" comes `paused`: true when the song was paused while it was
    /// being opened, and so starts paused.
    pub fn play(&self, name: &str, reader: Box<dyn Song>, stop: Arc<AtomicBool>) -> Json {
        self.play_from(name, reader, stop, 0.0)
    }

    /// Start at a saved position before any samples reach the output.
    pub fn play_from(&self, name: &str, reader: Box<dyn Song>, stop: Arc<AtomicBool>, from: f64) -> Json {
        self.request_play_from(name, reader, stop, from)()
    }

    /// Register the request immediately. Only waiting for the answer needs a blocking worker.
    pub fn request_play_from(&self, name: &str, reader: Box<dyn Song>, stop: Arc<AtomicBool>, from: f64)
        -> impl FnOnce() -> Json + Send + 'static + use<>
    {
        let (reply, answer) = mpsc::channel();
        let number = {
            let mut told = self.shared.told();
            told.asked += 1;
            // The play before this one is over, wherever it has got to.
            if let Some(old) = told.stop.replace(stop.clone()) {
                old.store(true, Ordering::SeqCst);
            }
            told.drops_ahead();
            told.lets_go();
            if let Some(feed) = told.feed.take() {
                feed.cut();
            }
            // The new song starts unpaused, at its start, and its length is not known yet.
            (told.held, told.length, told.at_end) = (false, None, None);
            told.opening_jump = None;
            // Sent before the lock is let go, so that songs reach the playing thread in the order of their
            // numbers.
            let sent = self.songs.send(Asked { from, number: told.asked, name: name.to_string(), source: Source::Bytes(reader), stop, reply: Some(reply), follows: None });
            (told.asked, sent)
        };
        let (number, sent) = number;
        move || match sent.ok().and_then(|()| answer.recv().ok()) {
            Some(answer) => answer,
            None => json!({"then": "web", "play": number, "said": "The engine has stopped working. The web player plays the song."}),
        }
    }

    /// Stops what plays. The sound stops at once.
    pub fn stop(&self) {
        let mut told = self.shared.told();
        told.opening_jump = None;
        if let Some(stop) = told.stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
        told.drops_ahead();
        if let Some(feed) = told.feed.take() {
            // Where the song was is kept, for whoever asks after the stop.
            told.at_end = Some(told.lets_go().unwrap_or_else(|| told.place(&feed)));
            feed.cut();
        }
    }

    /// Pauses the song that plays: the sound stops at once, and the place is kept. A song that is still
    /// being opened starts paused. With nothing playing, nothing happens: the next song starts unpaused.
    pub fn pause(&self) {
        let mut told = self.shared.told();
        told.held = true;
        if let Some(feed) = told.feed.clone() {
            // On its way to another output it stands where it is heard, and goes on from there.
            if let Some(place) = told.lets_go() {
                jump_to(&mut told, &feed, place);
            }
            feed.hold();
        }
    }

    /// Goes on after a pause, from the sample that was next.
    pub fn go_on(&self) {
        let mut told = self.shared.told();
        told.held = false;
        // One on its way to another output begins there in its own time.
        if let Some(feed) = told.feed.as_ref().filter(|_| told.tail.is_none()) {
            feed.go_on();
        }
    }

    /// Jumps to a place in the song that plays, in seconds from its start. The sound of the old place
    /// stops at once, and the place said is the new one from now on. A place past the song's end ends
    /// the song. With no song playing, nothing happens. A song that can't be jumped in plays on, and the
    /// record says so.
    pub fn jump(&self, seconds: f64) {
        let mut told = self.shared.told();
        let place = seconds.max(0.0);
        let Some(feed) = told.feed.clone() else {
            // The playing thread may still be finishing the previous request.
            if told.stop.is_some() && (told.asked != told.play || told.state == State::Opening) {
                told.opening_jump = Some(place);
            }
            return;
        };
        if !told.jumpable {
            drop(told);
            self.shared.say(NO_JUMP);
            return;
        }
        let moves = told.lets_go().is_some();
        jump_to(&mut told, &feed, place);
        if moves && !told.held {
            feed.go_on();
        }
    }

    /// Says which headphones stand for which output. It holds at once, for the song that plays and for those after it.
    pub fn correct(&self, chosen: correct::Chosen) {
        let before = self.shared.corrects.load(Ordering::SeqCst);
        self.shared.correct_for(|kept, _| *kept = chosen);
        let now = self.shared.corrected();
        let differs = before != self.shared.corrects.load(Ordering::SeqCst);
        if differs && self.shared.told().readout.is_some() {
            self.shared.say(&now.map_or("no longer corrected for headphones.".to_string(), |one| format!("corrected for the {}: NOT bit-perfect.", one.name)));
        }
    }

    /// Sets the volume, in percent: 100 is full, and more than that is 100. It holds at once, for the song
    /// that plays and for those after it. At full every sample goes to the device as it came. Below full
    /// the engine turns the samples down, and no song is bit-perfect: the record says so when the volume
    /// leaves full while a song plays, and when it comes back. Gives `{volume, db, full}`, where `db` is
    /// how far down it is, null when silent.
    pub fn set_volume(&self, percent: u32) -> Json {
        let percent = percent.min(100);
        // Under the lock, so that the record's lines come in the order the changes were made in.
        let told = self.shared.told();
        let before = self.shared.percent.swap(percent, Ordering::SeqCst);
        self.shared.volume.store(play::gain(percent), Ordering::SeqCst);
        let playing = told.readout.is_some();
        drop(told);
        if playing && (before == 100) != (percent == 100) {
            self.shared.say(if percent == 100 { "the volume is at full again: the samples go to the device untouched." } else { "the volume was turned down: NOT bit-perfect while it is below full." });
        }
        json!({"volume": percent, "db": play::decibels(percent), "full": percent == 100})
    }

    /// What a page is told: `{state, play, song, follows, readout, at, length, jumpable, mix, lines, upto}`. `state` is
    /// "idle", "opening", "playing", "paused", "ended", "stopped", "declined" or "failed", and is about
    /// the play numbered `play`, of the song named `song`. `follows` is the number of the play that one
    /// came after by itself, or null when it was asked for. `at` is the place in the song in seconds, by the samples the device has taken, and `length`
    /// how long the song is: each is null when it is not known. `lines` are the lines for the record after
    /// the one numbered `since`, and `upto` is the number to ask from next time.
    pub fn told(&self, since: u64) -> Json {
        let told = self.shared.told();
        let lines: Vec<&str> = told.lines.iter().filter(|(number, _)| *number > since).map(|(_, line)| line.as_str()).collect();
        let state = if told.state == State::Playing && told.held { "paused" } else { told.state.word() };
        let at = match &told.feed {
            Some(feed) => Some(told.tail.as_ref().map_or_else(|| told.heard(feed), Tail::heard)),
            None if told.state == State::Opening && told.asked == told.play => told.opening_jump,
            None => told.at_end,
        };
        let percent = self.shared.percent.load(Ordering::SeqCst);
        let handed = told.feed.as_ref().map_or(0, |feed| feed.handed_over());
        // A mix that has been played is over.
        let mix = told.mix.as_ref().filter(|mix| told.feed.is_some() && mix.plays.is_none_or(|(_, to)| handed < to));
        let mixing = mix.is_some_and(|mix| mix.plays.is_some_and(|(from, _)| handed >= from));
        let bar = told.readout.as_ref().map(|shown| match self.shared.corrected() {
            _ if mixing => shown.in_a_mix(),
            Some(headphones) => shown.corrected(headphones.name, percent),
            None => shown.at_volume(percent),
        });
        json!({
            "state": state,
            "play": told.play,
            "song": told.song,
            "follows": told.follows,
            "readout": told.readout.as_ref().map(|shown| shown.line.as_str()),
            // For the player bar: the readout as the design system sets it out, and whether the song
            // is bit-perfect. Both null when no song plays.
            // Below full volume no song is bit-perfect, and the line says so.
            "short": bar.as_ref().map(|(_, short)| short.as_str()),
            "exact": bar.as_ref().map(|(exact, _)| *exact),
            // The name of the headphones the sound is corrected for, or null.
            "corrected": self.shared.corrected().map(|one| one.name),
            // The volume in percent, and how many dB down that is: null when silent.
            "volume": percent,
            "db": play::decibels(percent),
            // True when the play broke off because of the device: it went away, its rate was changed, or
            // it stopped taking samples. The song itself was not at fault.
            "device_lost": told.device_lost,
            // Then the name of the device, when it is a speaker in another room: the song is to wait for it, and to be played by
            // nothing else.
            "waits_for": told.waits_for,
            "at": at,
            "length": told.length,
            // True while the song that plays can be jumped in.
            "jumpable": told.feed.is_some() && told.jumpable,
            // How the song goes over into the next one, once that is known: `{next, kind, from, to, beats, at, on}`.
            // `kind` is "beat", with the two tempos and over how many beats, "flow", "breath" when only the silence between
            // them is left out, "none" when nothing suits the two, or "late" when there is no time left for a mix. `at` is
            // where in the song it begins, and `on` is true while it is being heard. `rate` is the one that the next song is
            // played at to its end, when it could have its own: it is not bit-perfect then.
            "mix": mix.map(|mix| match mix.how {
                How::Mixed(Kind::Beat { from, to, beats }, at, rate) => json!({"next": mix.next, "kind": "beat", "from": from, "to": to, "beats": beats, "at": at, "on": mixing, "rate": rate}),
                How::Mixed(Kind::Flow, at, rate) => json!({"next": mix.next, "kind": "flow", "at": at, "on": mixing, "rate": rate}),
                How::Mixed(Kind::Breath, at, rate) => json!({"next": mix.next, "kind": "breath", "at": at, "on": mixing, "rate": rate}),
                How::AsTheyAre => json!({"next": mix.next, "kind": "none", "on": false}),
                How::Late => json!({"next": mix.next, "kind": "late", "on": false}),
            }),
            "lines": lines,
            "upto": told.said,
        })
    }
}

/// Asks the playing thread to go to a place in the song that plays, in seconds. The sound of the old place stops at once.
fn jump_to(told: &mut Told, feed: &Feed, place: f64) {
    feed.flush();
    // Once the device has begun the next song, it is a jump in that one.
    if told.ahead.as_ref().is_some_and(|(_, from)| feed.handed_over() < *from) {
        told.drops_ahead();
    }
    (told.jump, told.base, told.base_handed, told.mix) = (Some(place), place, feed.handed_over(), None);
}

/// A deck that is let go stops its song.
impl Drop for Deck {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The playing thread: one song after another, as they are asked for, until the deck is gone. A song that
/// follows another by itself is played before the next one that was asked for is looked at: if one was
/// asked for meanwhile, the follower's flag is set and it is passed over at once.
fn run(inbox: Receiver<Asked>, shared: Arc<Shared>, devices: Devices) {
    while let Ok(asked) = inbox.recv() {
        let mut next = Some(asked);
        let mut leaves = None;
        while let Some(asked) = next {
            let then = play_one(asked, leaves.take(), &shared, &devices);
            (next, leaves) = then.map_or((None, None), |(next, leaves)| (Some(next), leaves));
        }
    }
}

/// How the playing of a song came to its end.
enum Outcome {
    /// Every sample was queued and the device played them out.
    Ended,
    /// It was stopped, or a newer song took its place.
    Stopped,
    /// Why it broke off: a sentence without its full stop.
    Failed(String),
    /// It broke off because of the device, and why: the song itself was not at fault.
    Lost(String),
    /// The system plays to another device now, which needs another rate. The song goes on there from this place.
    Elsewhere(f64),
    /// Another output was chosen for it. This one plays on until the song is heard there. The place it has taken it to.
    Handed(f64),
}

/// A reader that keeps the words of its last failure, for whoever asks after the decoder has taken it.
/// An interrupted read is not one: it is asked again.
struct Noting {
    reader: Box<dyn Song>,
    failure: Arc<Mutex<Option<String>>>,
}

impl Noting {
    fn note<T>(&self, answer: io::Result<T>) -> io::Result<T> {
        answer.inspect_err(|why| {
            if why.kind() != io::ErrorKind::Interrupted {
                *self.failure.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(why.to_string());
            }
        })
    }
}

impl Read for Noting {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let answer = self.reader.read(out);
        self.note(answer)
    }
}

impl Seek for Noting {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let answer = self.reader.seek(to);
        self.note(answer)
    }
}

/// A song that is read front to back only.
struct Forward(Box<dyn Song>);

impl Read for Forward {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.0.read(out)
    }
}

/// A song opened as far as its first block of samples.
struct Opened {
    decoder: Stream,
    /// What the file is, at its own rate.
    format: Format,
    /// The first block, laid out as the file has it.
    block: Vec<i32>,
    /// True when the song can be jumped in.
    jumpable: bool,
    /// What the song's reader last said went wrong.
    failure: Arc<Mutex<Option<String>>>,
}

impl Opened {
    /// The format of the samples that go to the device: the file's, but for its rate when the song is played at another.
    fn sent(&self) -> Format {
        Format { sample_rate: self.decoder.rate(), ..self.format.clone() }
    }

    /// The same song at this rate, for a device that offers this. Only its first block may have been read.
    fn at_rate(mut self, rate: u32, offers: &[play::Offer]) -> Result<Opened, DecodeError> {
        if rate != self.decoder.rate() {
            self.decoder = self.decoder.at_rate_after(rate, &self.block);
            self.decoder.next_block(&mut self.block)?;
        }
        self.decoder.bind(play::rate_for(&self.format, offers) == Some(rate));
        Ok(self)
    }

    /// The same song from its start, at its own rate, wherever it has got to and whatever rate it was at.
    fn afresh(mut self) -> Result<Opened, DecodeError> {
        self.decoder = self.decoder.at_rate(self.format.sample_rate)?;
        self.decoder.seek(0)?;
        self.decoder.next_block(&mut self.block)?;
        Ok(self)
    }

    /// True when a device that offers this can go on with the song as it is being played now, and has nothing better.
    fn goes_on(&self, plan: &play::Plan, offers: &[play::Offer]) -> bool {
        let as_good = !self.decoder.is_bound() || play::rate_for(&self.format, offers) == Some(plan.rate);
        as_good && play::plan(&self.sent(), offers).is_ok_and(|theirs| theirs == *plan)
    }

    /// What the player bar shows of it.
    fn readout(&self, plan: &play::Plan, device: &str, device_rate: Option<u32>, never: Option<&str>) -> (Verdict, play::Shown) {
        let verdict = match play::verdict(&self.sent(), plan, device_rate, never) {
            Verdict::BitPerfect(_) if self.decoder.is_bound() => Verdict::Not(format!("the device does not run at {} kHz", khz(self.format.sample_rate))),
            Verdict::BitPerfect(_) if self.decoder.is_turned() => Verdict::Not(format!("it was mixed in, and is played at {} kHz to its end", khz(self.decoder.rate()))),
            verdict => verdict,
        };
        let shown = play::shown(&self.format, device, device_rate, &verdict);
        (verdict, shown)
    }

    /// What the reader last said went wrong, when a read of the song has failed.
    fn unreadable(&self) -> Option<String> {
        self.failure.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    /// Why the bytes stopped coming, when they did: the decoder only says that it could not read on.
    fn unread(&self) -> String {
        format!("the song could not be read: {}", self.unreadable().unwrap_or_else(|| "its bytes stopped coming".to_string()))
    }
}

/// Why a song was not opened.
enum NotOpened {
    /// It was stopped meanwhile.
    Stopped,
    /// The engine does not play it, and why: a sentence without its full stop.
    Declined(String),
}

/// Opens a song as far as its first block. No device is touched.
fn open_song(reader: Box<dyn Song>, stop: &AtomicBool) -> Result<Opened, NotOpened> {
    let failure: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    // The song is read through a source the decoder can jump in. That needs the length of the song's
    // file. A song whose length can't be had is read front to back, and can't be jumped in.
    let (source, jumpable) = match source::jumpable(Box::new(Noting { reader, failure: failure.clone() })) {
        Ok(source) => (source, true),
        Err((_, reader)) => {
            // Not being told the length is no failure to read the song.
            *failure.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            (source::counted(Box::new(Forward(reader))).0, false)
        }
    };
    let unreadable = || failure.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    let unread = || format!("the song could not be read: {}", unreadable().unwrap_or_else(|| "its bytes stopped coming".to_string()));
    let mut decoder = match Decoder::open(source, None) {
        Ok(decoder) => decoder,
        Err(_) if stop.load(Ordering::SeqCst) => return Err(NotOpened::Stopped),
        Err(_) if unreadable().is_some() => return Err(NotOpened::Declined(unread())),
        Err(DecodeError::Unsupported(why)) => return Err(NotOpened::Declined(format!("this build's decoder does not read the song: {why}"))),
        Err(why) => return Err(NotOpened::Declined(format!("the song could not be opened: {why}"))),
    };
    let format = decoder.format().clone();
    // The device is left alone until the song gives its first samples: a file with no audio in it must not
    // open a device, or change its rate, for nothing.
    let mut block = Vec::new();
    match decoder.next_block(&mut block) {
        Ok(true) => {}
        Ok(false) => return Err(NotOpened::Declined(format!("{}: no audio came out of it", format.readout()))),
        Err(_) if stop.load(Ordering::SeqCst) => return Err(NotOpened::Stopped),
        Err(_) if unreadable().is_some() => return Err(NotOpened::Declined(unread())),
        Err(why) => return Err(NotOpened::Declined(format!("the song would not decode: {why}"))),
    }
    // A song that was stopped while it was being opened does not open the device, or change its rate. Its
    // reader may not have said so: with the song's start in hand it had no need to ask the store again.
    if stop.load(Ordering::SeqCst) {
        return Err(NotOpened::Stopped);
    }
    Ok(Opened { decoder: Stream::new(decoder), format, block, jumpable, failure })
}

/// A song that is playing, or is decoded ahead to play next.
struct Playing {
    number: u64,
    name: String,
    stop: Arc<AtomicBool>,
    song: Opened,
    readout: play::Shown,
    /// Where in it, in seconds, it starts to be the one that plays, when it was mixed into.
    mixed_at: Option<f64>,
}

/// The way from the song that plays into the next one, being worked out or done.
struct Way {
    next: String,
    /// Stops the working out, and the next song's reader.
    stop: Arc<AtomicBool>,
    /// Told how far the song that ends has been taken.
    reached: Reached,
    /// How far that was when this was begun, and then when the answer came, in frames.
    since: u64,
    answer: Receiver<(Option<(Opened, Blend)>, How)>,
    /// The answer, once it is there.
    how: Option<How>,
    ready: Option<(Opened, Blend)>,
    /// True once the next song plays on: its reader is left alone then.
    taken: bool,
}

impl Drop for Way {
    fn drop(&mut self) {
        if !self.taken {
            self.stop.store(true, Ordering::SeqCst);
        }
    }
}

impl Way {
    /// Starts to work it out, for a device at this rate that offers this. The song that ends has been taken up to the
    /// frame `since`, and a mix has to be there `lead` seconds before it starts.
    fn find(pair: Pair, rate: u32, offers: Vec<play::Offer>, since: u64, lead: f64) -> Way {
        let Pair { now, next, hints } = pair;
        let (tell, answer) = mpsc::channel();
        let (name, stop, reached) = (next.name.clone(), next.stop.clone(), Reached::with_lead(lead));
        reached.at(since);
        // What is known of the songs is asked for while they are listened to: Atlas and the lyrics can take a while.
        let (ask, known) = mpsc::channel();
        std::thread::spawn(move || ask.send(hints()));
        let theirs = reached.clone();
        std::thread::spawn(move || {
            let hints = |left: f64| known.recv_timeout(Duration::from_secs_f64((left - MIX_HINTS).max(0.0))).unwrap_or_default();
            let find = || -> Option<(Opened, Found)> {
                let mut now = open_song(now, &next.stop).ok()?.decoder.at_rate(rate).ok()?;
                let mut song = open_song(next.reader, &next.stop).ok()?.at_rate(rate, &offers).ok()?;
                let found = mix::prepare(&mut now, &mut song.decoder, hints, &theirs, &next.stop).ok()?;
                song.block.clear();
                Some((song, found))
            };
            let found = match find() {
                Some((song, Found::Mix(blend))) => {
                    let other = (song.decoder.is_turned() && !song.decoder.is_bound()).then_some(rate);
                    let how = How::Mixed(blend.kind, blend.from as f64 / f64::from(rate), other);
                    (Some((song, blend)), how)
                }
                Some((_, Found::Late)) => (None, How::Late),
                _ => (None, How::AsTheyAre),
            };
            if found.0.is_none() {
                // The next song starts as it always did, with a reader of its own.
                next.stop.store(true, Ordering::SeqCst);
            }
            let _ = tell.send(found);
        });
        Way { next: name, stop, reached, since, answer, how: None, ready: None, taken: false }
    }

    /// True when it is still the way to go after a jump to this frame: the mix is still to come, and there is no more
    /// time for it now than there was when it was decided.
    fn stays(&self, frame: u64) -> bool {
        frame >= self.since && self.ready.as_ref().is_none_or(|(_, blend)| blend.from >= frame)
    }

    fn told(&self) -> Option<Mixing> {
        self.how.map(|how| Mixing { next: self.next.clone(), how, plays: None, course: Vec::new() })
    }
}

/// The samples of a mix, on their way into the queue.
struct Mix {
    way: Option<(Way, Opened)>,
    blend: Blend,
    /// How many of the samples are in the queue.
    at: usize,
}

/// What the queue has counted, at the moment a song starts in it.
fn counts(feed: &Feed) -> (u64, u64, u64) {
    (feed.gaps(), feed.overloads(), feed.pauses().0)
}

/// Plays one song: to its end, or until it is stopped. Gives back the song that follows it, when that one
/// has to start on a device opened anew.
///
/// `leaves` is the output that a song comes from when it was handed over to another: it still plays.
fn play_one(asked: Asked, mut leaves: Option<Farewell>, shared: &Arc<Shared>, devices: &Devices) -> Option<(Asked, Option<Farewell>)> {
    let Asked { from, number, name, source, stop, reply, follows } = asked;
    // A song that goes on, on another device, is the same play still.
    let goes_on = matches!(source, Source::Open(..));
    let answer = |answer: Json| {
        if let Some(reply) = &reply {
            let _ = reply.send(answer);
        }
    };
    let passed_over = || {
        shared.stands(number, State::Stopped);
        answer(json!({"then": "nothing", "play": number, "said": "Another song was asked for meanwhile."}));
    };
    // The engine does not play it, and why. The web view's player does.
    let decline = |why: &str| {
        if goes_on {
            shared.say(&format!("playing broke off: {}", sentence(why)));
            let mut told = shared.told();
            if let Some(old) = told.feed.take() {
                old.cut();
            }
            (told.play, told.state, told.readout, told.device_lost, told.at_end) = (number, State::Failed, None, true, Some(from));
            return;
        }
        let said = format!("Not played by the engine: {} The web player plays it.", sentence(why));
        shared.say(&said);
        shared.stands(number, State::Declined);
        answer(json!({"then": "web", "play": number, "said": said}));
    };
    // The speaker that it goes to can't be had. Nobody plays it: it waits for that one.
    let waits = |speaker: String, why: &str| {
        let said = format!("Not played: {} The song waits.", sentence(why));
        shared.say(&said);
        {
            let mut told = shared.told();
            // One that plays on another output until it is heard there is silent now.
            let at = told.feed.take().map_or(from, |old| {
                old.cut();
                told.heard(&old)
            });
            (told.play, told.state, told.readout, told.device_lost, told.at_end) = (number, State::Failed, None, true, Some(at));
            told.waits_for = Some(speaker.clone());
        }
        answer(json!({"then": "waits", "play": number, "waits_for": speaker, "said": said}));
    };
    // One that is handed over is heard all the while.
    if leaves.is_none() {
        shared.begins(number, &name, follows);
    }

    let opened = match source {
        Source::Bytes(reader) => open_song(reader, &stop).map(|song| (song, 0.0)),
        Source::Open(song, heard) => song.afresh().map(|song| (song, heard)).map_err(|why| NotOpened::Declined(format!("the song could not be read again: {why}"))),
    };
    let (song, heard_before) = match opened {
        Ok(opened) => opened,
        Err(_) if stop.load(Ordering::SeqCst) => {
            passed_over();
            return None;
        }
        Err(NotOpened::Stopped) => {
            passed_over();
            return None;
        }
        Err(NotOpened::Declined(why)) => {
            decline(&why);
            return None;
        }
    };
    let format = song.format.clone();
    let mut choice = shared.choices.load(Ordering::SeqCst);
    let mut moves = shared.moves.load(Ordering::SeqCst);
    // For which choice, and how late the output is that the song is to move to, once that is known.
    let mut there: Option<(u64, f64)> = None;
    let (mut output, note) = match devices() {
        Ok(found) => found,
        Err(why) => {
            decline(&why);
            return None;
        }
    };
    let stalled = Duration::from_millis(shared.stalled.load(Ordering::SeqCst));
    let mut unopened = song;
    // Once, or a second time when the device could not be had one way and there is another (`alone.rs`).
    let (mut song, plan, mut offers, before, feed, mut device_rate) = loop {
        let offers = output.offers().map_err(|why| format!("what the device offers could not be read: {why}"));
        // At its own rate, or at the nearest the device has.
        let rate = offers.as_ref().ok().and_then(|offers| play::rate_for(&format, offers)).unwrap_or(format.sample_rate);
        let song = match unopened.at_rate(rate, offers.as_deref().unwrap_or_default()) {
            Ok(song) => song,
            Err(_) if stop.load(Ordering::SeqCst) => {
                passed_over();
                return None;
            }
            Err(why) => {
                decline(&format!("the song would not decode: {why}"));
                return None;
            }
        };
        let plan = match offers.as_ref().map_err(String::clone).and_then(|offers| play::plan(&song.sent(), offers)) {
            Ok(plan) => plan,
            Err(why) => {
                decline(&format!("{}, to {}: {why}", format.readout(), output.name()));
                return None;
            }
        };
        let before = output.rate_now();
        shared.correct_for(|_, output_now| *output_now = output.name());
        let feed = Feed::with_volume(plan.rate, plan.device_channels, stalled, shared.volume.clone(), shared.corrects.clone());
        // It begins when the output before it has come so far.
        if leaves.is_some() {
            feed.hold();
        }
        match output.start(&plan, feed.clone()) {
            Ok(rate) => break (song, plan, offers.unwrap_or_default(), before, feed, rate),
            Err(why) if output.other_way() => {
                shared.say(&format!("ATLAS could not have {} to itself: {why}. It is shared with other programs.", output.name()));
                // Its first block may be at the rate the device was to have.
                unopened = match if song.decoder.rate() == format.sample_rate { Ok(song) } else { song.afresh() } {
                    Ok(song) => song,
                    Err(why) => {
                        decline(&format!("the song could not be read again: {why}"));
                        return None;
                    }
                };
            }
            Err(why) => {
                let why = format!("{}: the device, {}, could not be opened: {why}", format.readout(), output.name());
                match output.waits_for() {
                    Some(speaker) => waits(speaker, &why),
                    None => decline(&why),
                }
                return None;
            }
        }
    };
    // From here on a stop, or a newer song, cuts the queue to the device, and a pause holds it. A song
    // that was paused while it was being opened starts held.
    let per_second = u64::from(plan.rate) * u64::from(plan.device_channels);
    let mut skipped = 0.0;
    let (superseded, paused, refused_jump) = {
        let mut told = shared.told();
        // A song that follows another by itself is the newest only until another is asked for.
        let superseded = told.asked != number || stop.load(Ordering::SeqCst);
        let mut refused_jump = false;
        if !superseded {
            if told.held {
                feed.hold();
            }
            // From where it goes on here, when it was handed over: from a jump that was not made yet, from where it stands in a pause, or from
            // where the other output takes it to.
            let handed = leaves.take().map(|leaves| {
                let (old, late) = (leaves.feed.clone(), output.late().as_secs_f64());
                let heard = told.heard(&old);
                if let Some(place) = told.jump.take() {
                    return (place, None);
                }
                if told.held || old.failure().is_some() {
                    return (heard, None);
                }
                // (`meet` has it begin.)
                let until = (heard + late + LEAD).min(told.place_at(old.end_of_queue()));
                let place = told.place(&old);
                if until > place {
                    let wide = u64::from(leaves.channels);
                    old.ends_in(((until - place) * told.per_second as f64 / wide as f64).round() as u64 * wide);
                }
                (until, Some((leaves, Tail { feed: old, base: told.base, base_handed: told.base_handed, per_second: told.per_second, until, dry: None })))
            });
            let from_there = handed.as_ref().map(|(place, _)| *place);
            skipped = from_there.map_or(0.0, |place| (place - from).max(0.0));
            if let Some((_, Some((stays, tail)))) = handed {
                (leaves, told.tail) = (Some(stays), Some(tail));
            }
            if from_there.is_some() && leaves.is_none() && !told.held {
                feed.go_on();
            }
            told.feed = Some(feed.clone());
            (told.base, told.base_handed, told.jump, told.jumpable) = (0.0, 0, None, song.jumpable);
            told.per_second = per_second;
            told.length = format.frames.map(|frames| frames as f64 / f64::from(format.sample_rate));
            // A stale saved position past the end starts over. An explicit jump
            // to the end must instead finish the track, just as during playback.
            let target = told.opening_jump.take().or(from_there).or(goes_on.then_some(from));
            let start = target.unwrap_or(from);
            let valid = target.is_some() || told.length.is_some_and(|length| start < length);
            if song.jumpable && start > 0.0 && valid {
                feed.flush();
                told.base = start;
                told.jump = Some(start);
            }
            refused_jump = !song.jumpable && target.is_some() && start > 0.0;
        }
        (superseded, told.held, refused_jump)
    };
    if let Some(old) = leaves.as_ref().map(|leaves| leaves.feed.clone()) {
        let (shared, feed, late) = (shared.clone(), feed.clone(), output.late().as_secs_f64());
        std::thread::spawn(move || meet(&shared, &feed, &old, late));
    }
    if refused_jump {
        shared.say(NO_JUMP);
    }
    if superseded {
        feed.cut();
        output.stop();
        passed_over();
        return None;
    }

    let mut never = output.never_exact();
    let mut device = output.name();
    // An iPhone says only now which one it is.
    shared.correct_for(|_, output_now| output_now.clone_from(&device));
    let (verdict, readout) = song.readout(&plan, &device, device_rate, never);
    if let Some(note) = note {
        shared.say(&note);
    }
    shared.say(&readout.line);
    shared.say_volume();
    // What the device was asked, and what it says: the one part of this that only a real device can show.
    let rate = |rate: Option<u32>| rate.map_or("a rate that could not be read".to_string(), |rate| format!("{rate} Hz"));
    shared.say(&format!("the device was at {} before, was asked for {} Hz, and reports {} now.", rate(before), plan.rate, rate(device_rate)));
    {
        let mut told = shared.told();
        (told.play, told.state, told.readout) = (number, State::Playing, Some(readout.clone()));
    }
    answer(json!({"then": "engine", "play": number, "said": readout.line, "bit_perfect": matches!(verdict, Verdict::BitPerfect(_)) && shared.percent.load(Ordering::SeqCst) == 100 && shared.corrected().is_none(), "paused": paused}));
    let length_of = |format: &Format| format.frames.map(|frames| frames as f64 / f64::from(format.sample_rate));
    if !goes_on {
        shared.tell(Played::Started { play: number, song: name.clone(), length: length_of(&format) });
    }
    // How many seconds of the song that plays now the device has taken. Its first sample was the one
    // numbered `first` of all the device was handed. A jump adds nothing to this, and neither does a pause.
    // `carried` was heard of it on the device before this one.
    let heard = |first: u64| feed.handed_over().saturating_sub(first) as f64 / per_second as f64;
    let (mut first, mut carried, mut heard_told) = (0, heard_before + skipped, heard_before + skipped);

    // Decode into the queue, which makes this wait whenever it is full. A queue that was cut, or a device
    // that went away, says so here. Then wait for the song's end to play out. A jump can come at any time
    // until it has.
    let mut block = std::mem::take(&mut song.block);
    // The song the device is being handed now.
    let mut now = Playing { number, name, stop, song, readout, mixed_at: None };
    // The song after it, while that one is decoded into the queue ahead of its turn, and how many samples
    // the queue had been given when its first one went in.
    let mut ahead: Option<Playing> = None;
    let mut boundary = 0;
    // What the queue had counted when `now` started in it.
    let mut since = (0, 0, 0);
    // A block as the device takes it, and how much of it has been queued.
    let mut laid_out = Vec::new();
    let mut rest = 0;
    // True once the last block of the song that is being decoded has been queued.
    let mut decoded = false;
    // Why the song ahead can't be read on, when that is to wait for its turn.
    let mut broke: Option<String> = None;
    // True once something that could follow `now` has been looked for.
    let mut looked = false;
    // True once the end was called: nothing follows in this queue.
    let mut ended = false;
    let (mut taken, mut moved) = (0, Instant::now());
    // How often the device was started again lately, and since when that is counted.
    let mut again = (0, Instant::now());
    let mut followed = Instant::now();
    // How `now` goes over into the next song, once that is being worked out, and the samples of it once they play.
    let mut way: Option<Way> = None;
    let mut mix: Option<Mix> = None;
    // When that was looked for last, and how often a mix came too late. None: it is looked for at once.
    let (mut looked_for_a_mix, mut too_late) = (Some(Instant::now()), 0);
    // How far `now` has been decoded, in frames.
    let mut reached = now.song.decoder.block_start();
    let mut outcome = loop {
        if let Some(way) = &way {
            way.reached.at(reached);
        }
        if looked_for_a_mix.is_none_or(|looked| looked.elapsed() >= FOLLOW) {
            looked_for_a_mix = Some(Instant::now());
            // The next song may be another one by now, or mixing may have been switched off. Or it asks for the device anew.
            let anew = shared.choices.load(Ordering::SeqCst) != choice;
            if way.as_ref().is_some_and(|way| anew || !shared.stands_mixed(&now.name, &way.next)) {
                (way, too_late) = (None, 0);
                shared.told().mix = None;
            }
            // Also when the mix has begun. The song goes on from where it is then, at its own tempo.
            if let Some(next) = ahead.as_ref().filter(|next| next.mixed_at.is_some() && !shared.stands_mixed(&now.name, &next.name)) {
                next.stop.store(true, Ordering::SeqCst);
                let mut told = shared.told();
                if told.jump.is_none() && told.play == now.number && feed.handed_over() < boundary {
                    let place = told.place(&feed);
                    jump_to(&mut told, &feed, place);
                }
            }
            let left = now.song.decoder.frames().map(|frames| frames.saturating_sub(reached) as f64 / f64::from(plan.rate));
            if !anew && way.is_none() && mix.is_none() && ahead.is_none() && !decoded && now.song.jumpable && left.is_some_and(|left| left <= MIX_AHEAD) {
                way = shared.pair(&now.name).map(|pair| Way::find(pair, plan.rate, offers.clone(), reached, MIX_LEAD * f64::powi(2.0, too_late)));
            }
        }
        if let Some(way) = &mut way
            && way.how.is_none()
            && let Ok((ready, how)) = way.answer.try_recv()
        {
            (way.ready, way.how, way.since) = (ready, Some(how), reached);
            let mut told = shared.told();
            if told.play == now.number && told.jump.is_none() {
                told.mix = way.told();
            }
        }
        // Another device was made the system's own, as in the Mac's Sound menu, and this one was played to for
        // being that. The music goes there.
        if followed.elapsed() >= FOLLOW {
            followed = Instant::now();
            // Not in the moment in which the next song becomes the one that plays: that is seen to first, below.
            if feed.failure().is_none() && !(ahead.is_some() && feed.handed_over() >= boundary) && output.moved() {
                let chosen = shared.choices.load(Ordering::SeqCst);
                let goes_on = |offers: &[play::Offer]| [Some(&now), ahead.as_ref()].into_iter().flatten().all(|playing| playing.song.goes_on(&plan, offers));
                match move_over(&mut output, devices, &plan, goes_on, &feed) {
                    Ok(Moved::There(theirs, rate)) => (offers, device_rate, choice) = (theirs, rate, chosen),
                    Ok(Moved::Anew(name)) if now.song.jumpable => {
                        shared.say(&format!("The system's sound output is {name} now. The song goes on there."));
                        break Outcome::Elsewhere(shared.told().place(&feed));
                    }
                    Ok(Moved::Anew(name)) => break Outcome::Lost(format!("the system's sound output is {name} now, which does not take this song as it is")),
                    Err(why) => break Outcome::Lost(why),
                }
                (device, never) = (output.name(), output.never_exact());
                shared.correct_for(|_, output_now| output_now.clone_from(&device));
                for playing in [Some(&mut now), ahead.as_mut()].into_iter().flatten() {
                    playing.readout = playing.song.readout(&plan, &device, device_rate, never).1;
                }
                shared.say(&format!("The system's sound output is {device} now. The song goes on there."));
                shared.say(&now.readout.line);
                (taken, moved) = (feed.handed_over(), Instant::now());
                let mut told = shared.told();
                if told.play == now.number {
                    told.readout = Some(now.readout.clone());
                }
            }
        }
        // It is heard here now, and the output it came from is let go.
        if leaves.is_some() && shared.told().tail.is_none() {
            leaves = None;
        }
        // Another output was chosen for this song too (`Deck::move_there`). It leaves once this one has enough in store to play on until the
        // song is heard there. Not where the next song is on its way already: that one goes there.
        let asked = shared.moves.load(Ordering::SeqCst);
        if asked != moves && !now.song.jumpable {
            moves = asked;
        }
        if asked != moves && leaves.is_none() && ahead.is_none() && mix.is_none() && !decoded && feed.failure().is_none() && shared.told().jump.is_none() {
            if there.is_none_or(|(choice, _)| choice != asked) {
                there = None;
                match devices() {
                    Ok((other, _)) if other.name() != device => there = Some((asked, other.late().as_secs_f64())),
                    // The same one. The next song asks for it anew all the same.
                    Ok(_) => moves = asked,
                    Err(why) => {
                        shared.say(&format!("The song plays on where it is: {}", sentence(&why)));
                        moves = asked;
                    }
                }
            }
            let store = (feed.end_of_queue() - feed.handed_over()) as f64 / per_second as f64;
            if there.is_some_and(|(_, late)| feed.is_held() || store >= late + IN_STORE) {
                feed.leaves();
                break Outcome::Handed(shared.told().place(&feed));
            }
        }
        // The device stands still over news that changed nothing. It is started again, and goes on with the
        // sample that was next.
        if feed.stopped_for_nothing() {
            if again.1.elapsed() >= AGAIN_WITHIN {
                again = (0, Instant::now());
            }
            again.0 += 1;
            let news = feed.failure().unwrap_or_default();
            if again.0 > AGAIN_AT_MOST {
                break Outcome::Lost(news);
            }
            match output.start_again(&plan, feed.clone()) {
                Ok(rate) if rate == device_rate => {
                    feed.start_again();
                    shared.say(&format!("{} The device was started again, and the song goes on.", sentence(&news)));
                    (taken, moved) = (feed.handed_over(), Instant::now());
                }
                Ok(rate) => break Outcome::Lost(play::rate_news(plan.rate, rate)),
                Err(why) => break Outcome::Lost(format!("{news}. It could not be started again: {why}")),
            }
        }
        // The device has taken the last sample of the song before: from here on it is the next one.
        if ahead.is_some() && feed.handed_over() >= boundary {
            let next = ahead.take().expect("looked at a line ago");
            let before = std::mem::replace(&mut now, next);
            // All of the song before was heard, as far as it was not jumped over.
            shared.tell(Played::Heard { play: before.number, seconds: carried + boundary.saturating_sub(first) as f64 / per_second as f64 });
            (first, carried, heard_told) = (boundary, 0.0, 0.0);
            say_end(shared, before.song, &feed, since);
            since = counts(&feed);
            shared.say(&now.readout.line);
            shared.say_volume();
            let mut told = shared.told();
            // Not when a stop or another song has come since: the queue is cut then, and this ends below.
            if told.stop.as_ref().is_some_and(|theirs| Arc::ptr_eq(theirs, &before.stop)) {
                // The song gets its number now, when it becomes the one that plays.
                told.asked += 1;
                now.number = told.asked;
                told.stop = Some(now.stop.clone());
                (told.play, told.state, told.song, told.follows, told.readout) = (now.number, State::Playing, now.name.clone(), Some(before.number), Some(now.readout.clone()));
                (told.base, told.base_handed, told.jumpable) = (now.mixed_at.unwrap_or(0.0), boundary, now.song.jumpable);
                // From here on the place is the next song's own. A mix that never began is over with its song.
                told.mix = told.mix.take().filter(|mix| mix.plays.is_some()).map(|mix| Mixing { course: Vec::new(), ..mix });
                told.length = length_of(&now.song.format);
            }
            told.ahead = None;
            drop(told);
            if now.number != 0 {
                shared.tell(Played::Started { play: now.number, song: now.name.clone(), length: length_of(&now.song.format) });
            }
            if let Some(why) = broke.take() {
                break Outcome::Failed(why);
            }
            looked = false;
            (way, too_late, reached) = (None, 0, now.song.decoder.block_start());
        }
        // What was heard is said now and then, so that a song counts when enough of it has been heard
        // and not only at its end.
        if now.number != 0 && carried + heard(first) >= heard_told + HEARD_EVERY {
            heard_told = carried + heard(first);
            shared.tell(Played::Heard { play: now.number, seconds: heard_told });
        }
        // A jump. The queue was emptied when it was asked for, and takes nothing until it is filled from
        // the new place.
        let jump = shared.told().jump;
        if let Some(place) = jump {
            // It is a jump in the song the device has: one that was being decoded ahead is let go, with
            // what was queued of it.
            if ahead.take().is_some() {
                shared.told().drops_ahead();
            }
            (mix, broke) = (None, None);
            let rate = f64::from(now.song.decoder.rate());
            let frame = (place * rate).round() as u64;
            // A place past the song's end is its end.
            let frames = now.song.decoder.frames();
            let landed = if frames.is_some_and(|frames| frame >= frames) {
                now.song.decoder.leave_the_rest();
                Ok(false)
            } else {
                now.song.decoder.seek(frame).and_then(|()| now.song.decoder.next_block(&mut block))
            };
            // False when the place is the song's end: there is no block from there.
            let more = match landed {
                Ok(more) => more,
                Err(_) if now.song.unreadable().is_some() => break Outcome::Failed(now.song.unread()),
                Err(why) => break Outcome::Failed(format!("the jump could not be made: {why}")),
            };
            let mut told = shared.told();
            if told.jump != jump {
                // Another jump was asked for meanwhile. That one is made, and this one's samples are let go.
                continue;
            }
            // The place is counted on from where the first block from here really starts.
            let start = if more { now.song.decoder.block_start() } else { frames.unwrap_or(frame) };
            // What was worked out holds from there on too, as long as it lies ahead. Else it is worked out anew, at once.
            way = way.take().filter(|way| way.stays(start));
            (looked_for_a_mix, too_late, reached) = (None, 0, start);
            (told.jump, told.base, told.base_handed, told.mix) = (None, start as f64 / rate, feed.refill(), way.as_ref().and_then(Way::told));
            // What was left of a block from the old place is not wanted any more.
            rest = laid_out.len();
            drop(told);
            (decoded, looked, ended) = (!more, false, false);
        }
        if decoded && ahead.is_none() && !looked {
            // The song's last block is queued. What plays after it? A song the device takes as it is
            // set now goes into the same queue, with nothing between.
            looked = true;
            // Not when the device is to be asked for anew: then it is no song for this queue.
            let anew = shared.choices.load(Ordering::SeqCst) != choice;
            let next = if anew { None } else { shared.follower(&now.name) };
            // It was not worked out in time how the two go over into each other, or there is nothing to it.
            let how = way.as_ref().and_then(|way| way.how).filter(|how| matches!(how, How::AsTheyAre));
            let how = how.unwrap_or(if now.song.jumpable { How::Late } else { How::AsTheyAre });
            let after = way.take().map(|way| way.next.clone()).or_else(|| next.as_ref().map(|next| next.name.clone()));
            let after = after.filter(|after| !anew && shared.stands_mixed(&now.name, after));
            {
                let mut told = shared.told();
                if told.play == now.number && told.jump.is_none() {
                    told.mix = after.map(|next| Mixing { next, how, plays: None, course: Vec::new() });
                }
            }
            if let Some(next) = next {
                let fits = |song: &Opened| play::plan(&song.sent(), &offers).is_ok_and(|theirs| theirs == plan);
                let turned = next.joined && now.song.decoder.is_turned();
                let same = |song: &Opened| song.format.sample_rate == now.song.format.sample_rate;
                shared.told().reads_ahead(&now.stop, &next.stop, u64::MAX);
                let opened = open_song(next.reader, &next.stop).ok().and_then(|song| {
                    // This song is played at a rate that is not its own. The one that belongs to it stays with it.
                    let stays = turned && same(&song);
                    // Or the device has no better rate for the next one either.
                    let best = play::rate_for(&song.format, &offers) == Some(plan.rate);
                    if stays || best { song.at_rate(plan.rate, &offers).ok() } else { Some(song) }
                });
                let opened = opened.filter(fits).filter(|_| {
                    let mut told = shared.told();
                    // Not the count of all that was ever queued: a jump throws some of that away.
                    boundary = feed.end_of_queue();
                    told.reads_ahead(&now.stop, &next.stop, boundary)
                });
                match opened {
                    Some(song) => {
                        let readout = song.readout(&plan, &device, device_rate, never).1;
                        let mut song = song;
                        block = std::mem::take(&mut song.block);
                        ahead = Some(Playing { number: 0, name: next.name, stop: next.stop, song, readout, mixed_at: None });
                        decoded = false;
                    }
                    // Any other song starts when this one has played out, on a device opened anew.
                    None => shared.told().drops_ahead(),
                }
            }
        }
        if decoded {
            // Nothing more to queue: the next song is waiting its turn, or the end is playing out.
            if ahead.is_none() && !ended {
                feed.end();
                ended = true;
                (taken, moved) = (feed.handed_over(), Instant::now());
            }
            if feed.stopped_for_nothing() {
                continue;
            }
            if let Some(why) = feed.failure() {
                break lost(shared, &feed, now.song.jumpable, why);
            }
            // Not while its last seconds are still to be heard on the output it came from.
            if ended && feed.is_played_out() && shared.told().tail.is_none() {
                break Outcome::Ended;
            }
            // Nothing more can be queued until the device has taken the song before. So it is not kept
            // waiting for a head start that would never come.
            if ahead.is_some() {
                feed.flow_now();
            }
            std::thread::sleep(LOOK);
            let handed = feed.handed_over();
            // A device that is given silence in a pause takes nothing, and is not stuck.
            if handed != taken || feed.is_held() {
                (taken, moved) = (handed, Instant::now());
            } else if moved.elapsed() >= stalled {
                break Outcome::Lost("the device stopped taking samples".to_string());
            }
            continue;
        }
        // What the queue did not take of the last block, because the device had stopped, goes first.
        if rest == laid_out.len() {
            play::spread(&block, &plan, &mut laid_out);
            rest = 0;
        }
        let mut samples = &laid_out[rest..];
        let pushed = feed.push_from(&mut samples);
        rest = laid_out.len() - samples.len();
        match pushed {
            Ok(()) => {}
            Err(_) if feed.stopped_for_nothing() => continue,
            // A jump was asked for while this block waited. It is made at the top.
            Err(why) if why == JUMPED => continue,
            // The pause came as the next song began. That is seen to first: it is the one to go on with.
            Err(_) if (feed.is_given_away() || shared.told().held) && ahead.is_some() && feed.handed_over() >= boundary => continue,
            Err(why) => break lost(shared, &feed, now.song.jumpable, why),
        }
        // The song that ends is queued up to where the mix takes over. The mix is next, a piece at a time.
        if let Some(playing) = &mut mix {
            let (samples, wide) = (&playing.blend.samples, usize::from(plan.file_channels));
            if let Some((mut way, song)) = playing.way.take() {
                let queued = feed.end_of_queue();
                let at = |frame: usize| queued + frame as u64 * u64::from(plan.device_channels);
                let readout = song.readout(&plan, &device, device_rate, never).1;
                way.taken = true;
                boundary = at(playing.blend.turn);
                ahead = Some(Playing { number: 0, name: way.next.clone(), stop: way.stop.clone(), song, readout, mixed_at: Some(playing.blend.turn_at) });
                // The rest of the song that ends is in the mix, or left out.
                now.song.decoder.leave_the_rest();
                shared.say(&match playing.blend.kind {
                    Kind::Beat { from, to, beats } => format!("mixing into the next song on the beat: from {from:.1} to {to:.1} beats a minute, over {beats} beats. NOT bit-perfect meanwhile."),
                    Kind::Flow => "the next song starts as this one rings out. NOT bit-perfect meanwhile.".to_string(),
                    Kind::Breath => "the next song starts a breath after this one is over. The silence between them is left out.".to_string(),
                });
                let mut told = shared.told();
                // Not when a jump was asked for in this moment.
                if !told.reads_ahead(&now.stop, &way.stop, boundary) {
                    boundary = u64::MAX;
                } else if let Some(mix) = &mut told.mix {
                    mix.plays = Some((at(playing.blend.changed.0), at(playing.blend.changed.1)));
                    mix.course = playing.blend.course.iter().map(|(frame, seconds)| (at(*frame), *seconds)).collect();
                }
            }
            let to = (playing.at + MIX_BLOCK * wide).min(samples.len());
            if playing.at < to {
                block.clear();
                block.extend_from_slice(&samples[playing.at..to]);
                playing.at = to;
                continue;
            }
            mix = None;
        }
        let decoding = ahead.as_mut().unwrap_or(&mut now);
        match decoding.song.decoder.next_block(&mut block) {
            Ok(true) => {
                // Is this where the mix takes over?
                let ready = way.as_ref().filter(|_| ahead.is_none()).and_then(|way| way.ready.as_ref()).map(|(_, blend)| blend.from);
                let (start, wide) = (now.song.decoder.block_start(), usize::from(plan.file_channels));
                if ahead.is_none() {
                    reached = start + (block.len() / wide) as u64;
                }
                if let Some(from) = ready.filter(|from| *from < start + (block.len() / wide) as u64)
                    && let Some(mut found) = way.take()
                    && let Some((song, blend)) = found.ready.take()
                {
                    if from >= start && shared.stands_mixed(&now.name, &found.next) {
                        block.truncate((from - start) as usize * wide);
                        mix = Some(Mix { way: Some((found, song)), blend, at: 0 });
                    } else if from >= start || too_late + 1 < MIX_TRIES {
                        // The next song is another one, or this came too late. Something else is worked out, at once.
                        too_late += i32::from(from < start);
                        looked_for_a_mix = None;
                        shared.told().mix = None;
                    } else {
                        found.how = Some(How::Late);
                        found.stop.store(true, Ordering::SeqCst);
                        shared.told().mix = found.told();
                        way = Some(found);
                    }
                }
            }
            Ok(false) => {
                decoded = true;
                (taken, moved) = (feed.handed_over(), Instant::now());
            }
            Err(why) => {
                let why = if decoding.song.unreadable().is_some() { decoding.song.unread() } else { format!("the song stopped decoding part way: {why}") };
                let Some(next) = &ahead else { break Outcome::Failed(why) };
                // The song that plays is not at fault, and goes on to its end. The next one is opened anew after it, as a song of its
                // own: it may be right by then, and if not, it is the one that says so. Where the two are mixed already, or the device
                // has some of it, it breaks off in its turn.
                if next.mixed_at.is_none() && feed.take_back(boundary) {
                    if !next.stop.load(Ordering::SeqCst) {
                        shared.say(&format!("the next song could not be read ahead, and is opened anew after this one: {}", sentence(&why)));
                    }
                    ahead = None;
                    shared.told().drops_ahead();
                } else {
                    broke = Some(why);
                }
                decoded = true;
                (taken, moved) = (feed.handed_over(), Instant::now());
            }
        }
    };
    // A song that was being decoded ahead is let go.
    shared.told().drops_ahead();
    // In a pause nobody hears that the device is gone, and nothing is to start by itself for it. The song waits where it is. When
    // it goes on it asks for a device as a song that starts does: the same one may be back by then. Not one that was stopped in the
    // pause: that is no device that is gone, and nobody lets it go on any more. (When a jump was made in that moment, its queue
    // does not say that it was cut: `Feed::refill`.)
    let in_a_pause = {
        let told = shared.told();
        told.held && !now.stop.load(Ordering::SeqCst)
    };
    if let Outcome::Lost(why) = &outcome
        && in_a_pause
        && now.song.jumpable
    {
        shared.say(&format!("{} The song is paused, and goes on from there on the device there is then.", sentence(why)));
        output.stop();
        feed.waits_while_held();
        outcome = Outcome::Elsewhere(shared.told().place(&feed));
    }
    // A stop shows as a queue that was cut, or as a reader that gave up. Either way the flag is set, and
    // that is what tells a stop from something going wrong.
    if now.stop.load(Ordering::SeqCst) && matches!(outcome, Outcome::Failed(_) | Outcome::Lost(_) | Outcome::Elsewhere(_) | Outcome::Handed(_)) {
        outcome = Outcome::Stopped;
    }
    let handed = matches!(outcome, Outcome::Handed(_));
    if !matches!(outcome, Outcome::Ended | Outcome::Handed(_)) {
        feed.cut();
    }
    if !handed {
        output.stop();
    }
    // The last word on what was heard of it. A song that was let go before it got its number says nothing.
    if now.number != 0 {
        shared.tell(Played::Heard { play: now.number, seconds: carried + heard(first) });
    }
    let heard = carried + heard(first);
    {
        let mut told = shared.told();
        if !handed && told.feed.as_ref().is_some_and(|theirs| Arc::ptr_eq(theirs, &feed)) {
            told.lets_go();
            // Where the song got to is kept, for whoever asks after its end. What a speaker had of it and nobody heard is to come again.
            let waits = matches!(outcome, Outcome::Lost(_)) && output.waits_for().is_some();
            told.at_end = Some(if waits { told.heard(&feed) } else { told.place(&feed) });
            told.feed = None;
        }
    }

    let number = now.number;
    match outcome {
        Outcome::Ended => {
            say_end(shared, now.song, &feed, since);
            // What plays after it, if anything, starts now: it was no song for this queue.
            let next = shared.follower(&now.name).and_then(|next| {
                let mut told = shared.told();
                // Not when a stop or another song has come since.
                if !told.stop.as_ref().is_some_and(|theirs| Arc::ptr_eq(theirs, &now.stop)) {
                    next.stop.store(true, Ordering::SeqCst);
                    return None;
                }
                told.asked += 1;
                told.stop = Some(next.stop.clone());
                // A pause that came in this moment holds: the next song starts paused.
                (told.length, told.at_end, told.opening_jump) = (None, None, None);
                Some(Asked { from: 0.0, number: told.asked, name: next.name, source: Source::Bytes(next.reader), stop: next.stop, reply: None, follows: Some(number) })
            });
            if next.is_none() {
                shared.stands(number, State::Ended);
            }
            return next.map(|next| (next, None));
        }
        Outcome::Stopped => {
            shared.say("stopped.");
            shared.stands(number, State::Stopped);
        }
        Outcome::Failed(why) => {
            shared.say(&format!("playing broke off: {}", sentence(&why)));
            shared.stands(number, State::Failed);
        }
        Outcome::Elsewhere(from) => {
            let follows = shared.told().follows;
            return Some((Asked { from, number, name: now.name, source: Source::Open(Box::new(now.song), heard), stop: now.stop, reply: None, follows }, None));
        }
        Outcome::Handed(from) => {
            let follows = shared.told().follows;
            let asked = Asked { from, number, name: now.name, source: Source::Open(Box::new(now.song), heard), stop: now.stop, reply: None, follows };
            return Some((asked, Some(Farewell { output, feed, channels: plan.device_channels })));
        }
        Outcome::Lost(why) => {
            shared.say(&format!("playing broke off: {}", sentence(&why)));
            let mut told = shared.told();
            (told.play, told.state, told.readout, told.device_lost) = (number, State::Failed, None, true);
            told.waits_for = output.waits_for();
        }
    }
    None
}

/// What becomes of a song whose device can't go on. One that was given back in a pause is asked for anew, from the same place:
/// there may be another by now, or another way to have it (`alone.rs`).
fn lost(shared: &Shared, feed: &Feed, jumpable: bool, why: String) -> Outcome {
    if !feed.is_given_away() || !jumpable {
        return Outcome::Lost(why);
    }
    shared.say(&format!("{} It is asked for anew, and the song goes on.", sentence(&why)));
    Outcome::Elsewhere(shared.told().place(feed))
}

/// What came of moving the music to another device.
enum Moved {
    /// It goes on there with the sample that was next. What that device offers, and the rate it says it runs at.
    There(Vec<play::Offer>, Option<u32>),
    /// That device, which has this name, has to be opened in another way for these songs. Nothing was done yet.
    Anew(String),
}

/// Moves the music to the device that is to be played to now, when that device `goes_on` with it as it is. An error is
/// why it can't be played to: a sentence without its full stop.
fn move_over(output: &mut Box<dyn Output>, devices: &Devices, plan: &play::Plan, goes_on: impl Fn(&[play::Offer]) -> bool, feed: &Arc<Feed>) -> Result<Moved, String> {
    let (mut other, _) = devices()?;
    let name = other.name();
    let offers = other.offers().map_err(|why| format!("the system's sound output is {name} now, and what it offers could not be read: {why}"))?;
    if !goes_on(&offers) {
        return Ok(Moved::Anew(name));
    }
    feed.stand_by();
    output.stop();
    let rate = match other.start(plan, feed.clone()) {
        Ok(rate) => rate,
        // It can be had another way, which may want the song otherwise.
        Err(_) if other.other_way() => return Ok(Moved::Anew(name)),
        Err(why) => return Err(format!("the system's sound output is {name} now, and it could not be opened: {why}")),
    };
    feed.start_again();
    *output = other;
    Ok(Moved::There(offers, rate))
}

/// The lines for the record when a song has played to its end.
fn say_end(shared: &Shared, song: Opened, feed: &Feed, since: (u64, u64, u64)) {
    let frames = song.format.frames;
    let found = song.decoder.into_decoder().finish();
    // After a jump the count of frames decoded is not the song's length, and says nothing.
    let short = !found.jumped && frames.is_some_and(|said| said != found.frames);
    if found.damaged_blocks > 0 || found.checksum == Checksum::Mismatch || short {
        shared.say("this song did not decode cleanly, so what was played is not all of it or not all right.");
    }
    shared.say(&format!("played to its end. {}", sound_was(feed, since)));
}

/// What the queue to the device counted while a song played, in sentences: gaps, the device falling behind,
/// the device not asking for a while. `since` is what it had counted when the song started in it.
fn sound_was(feed: &Feed, since: (u64, u64, u64)) -> String {
    let mut said = Vec::new();
    match feed.gaps() - since.0 {
        0 => {}
        1 => said.push("The device was left waiting for samples once: a gap in the sound.".to_string()),
        gaps => said.push(format!("The device was left waiting for samples {gaps} times: each is a gap in the sound.")),
    }
    match feed.overloads() - since.1 {
        0 => {}
        1 => said.push("The device said once that it fell behind: that can be a click.".to_string()),
        times => said.push(format!("The device said {times} times that it fell behind: each can be a click.")),
    }
    let (pauses, longest) = feed.pauses();
    match (pauses - since.2, longest) {
        (0, _) => {}
        (1, longest) => said.push(format!("The device stopped asking for samples once, for {:.1} s.", longest.as_secs_f64())),
        (times, longest) => said.push(format!("The device stopped asking for samples {times} times, the longest for {:.1} s.", longest.as_secs_f64())),
    }
    if said.is_empty() {
        said.push("The device was never left waiting for samples: no gaps.".to_string());
    }
    said.join(" ")
}
