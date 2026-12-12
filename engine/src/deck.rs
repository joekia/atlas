//! The engine's player, as the app drives it (Phase 2, step 3): one song at a time, from its start, to a
//! sound device, at the file's own rate.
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
//!   (`then: "nothing"`). The engine never changes a sample to make a song fit: a kind of file it does not
//!   read, a rate the device does not offer, more channels than the device has, all go to the web player.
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
//! - **A jump** (`Deck::jump`): the queue to the device is emptied at once (`Feed::flush`), so nothing
//!   from the old place goes out, and the playing thread has the decoder go to the new place and fills
//!   the queue from there. The song is read through `source::jumpable`. A song whose length Navidrome
//!   does not say is read front to back as before, and can't be jumped in.
//!
//! Not yet (later steps): the next song with no gap, counting plays.
//!
//! Nothing here knows about Tauri or about a real device: it is tested on the NAS against a pretend one.

use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use crate::account::sentence;
use crate::decode::{Checksum, DecodeError, Decoder};
use crate::play::{self, Feed, JUMPED, Output, Verdict};
use crate::source::{self, Song};

/// What each line for the page's record starts with.
const MARK: &str = "engine";
/// How many lines are kept for a page that has not asked yet.
const LINES_KEPT: usize = 200;
/// How often the playing thread looks at the queue while the device plays out a song's end.
const LOOK: Duration = Duration::from_millis(10);
/// How long a device may take nothing before it is given up on, unless `Deck::gives_up_after` says.
const STALLED: Duration = Duration::from_secs(10);

/// Makes the device to play to, on the playing thread. The second part is a line to tell the person, when
/// the choice is one they may not expect. An error is a sentence without its full stop.
pub type Devices = Box<dyn Fn() -> Result<(Box<dyn Output>, Option<String>), String> + Send>;

/// The engine's player. See the top of this file.
pub struct Deck {
    songs: Sender<Asked>,
    shared: Arc<Shared>,
}

struct Shared {
    told: Mutex<Told>,
    /// How long a device may take nothing before it is given up on, in thousandths of a second.
    stalled: AtomicU64,
}

/// How things stand, as a page is told.
struct Told {
    state: State,
    /// The play that `state` is about. Plays are numbered from 1 in the order they were asked for.
    play: u64,
    /// The readout of the song that plays, once the device is open.
    readout: Option<String>,
    /// The lines for the record, each with its number. The oldest go when there are too many.
    lines: VecDeque<(u64, String)>,
    /// How many lines there have ever been: the number of the newest.
    said: u64,
    /// How many plays have been asked for: the number of the newest.
    asked: u64,
    /// What stops the newest play: its reader's flag, and the queue to the device once there is one.
    stop: Option<Arc<AtomicBool>>,
    feed: Option<Arc<Feed>>,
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
    /// A jump that was asked for and is not made yet: the place, in seconds.
    jump: Option<f64>,
    /// True when the song that plays can be jumped in.
    jumpable: bool,
}

impl Told {
    /// Where the song is, in seconds, by the samples the device has taken from this queue.
    fn place(&self, feed: &Feed) -> f64 {
        self.base + feed.handed_over().saturating_sub(self.base_handed) as f64 / self.per_second as f64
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

/// One song that was asked for.
struct Asked {
    number: u64,
    reader: Box<dyn Song>,
    /// Set when this play is no longer wanted. The song's reader looks at it too, where it has one.
    stop: Arc<AtomicBool>,
    reply: Sender<Json>,
}

impl Shared {
    fn told(&self) -> MutexGuard<'_, Told> {
        self.told.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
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
}

impl Deck {
    /// Starts the player, with nothing playing. `devices` is asked for a device each time a song starts.
    pub fn new(devices: Devices) -> Deck {
        let (songs, inbox) = mpsc::channel();
        let shared = Arc::new(Shared {
            told: Mutex::new(Told {
                state: State::Idle,
                play: 0,
                readout: None,
                lines: VecDeque::new(),
                said: 0,
                asked: 0,
                stop: None,
                feed: None,
                held: false,
                per_second: 1,
                length: None,
                at_end: None,
                base: 0.0,
                base_handed: 0,
                jump: None,
                jumpable: false,
            }),
            stalled: AtomicU64::new(STALLED.as_millis() as u64),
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

    /// Plays a song from its start, in the place of whatever plays now. `reader` gives the song's bytes.
    /// `stop` is set when the song is no longer wanted: a reader that can wait for bytes should look at it.
    ///
    /// Waits until the engine has the device open and playing, or has found that it can't play the song.
    /// Answers `{then, play, said}`: `then` is "engine" when the engine plays it, "web" when the web view's
    /// player should, and "nothing" when another song was asked for meanwhile. `play` is this play's number
    /// and `said` a sentence. With "engine" comes `paused`: true when the song was paused while it was
    /// being opened, and so starts paused.
    pub fn play(&self, reader: Box<dyn Song>, stop: Arc<AtomicBool>) -> Json {
        let (reply, answer) = mpsc::channel();
        let number = {
            let mut told = self.shared.told();
            told.asked += 1;
            // The play before this one is over, wherever it has got to.
            if let Some(old) = told.stop.replace(stop.clone()) {
                old.store(true, Ordering::SeqCst);
            }
            if let Some(feed) = told.feed.take() {
                feed.cut();
            }
            // The new song starts unpaused, at its start, and its length is not known yet.
            (told.held, told.length, told.at_end) = (false, None, None);
            // Sent before the lock is let go, so that songs reach the playing thread in the order of their
            // numbers.
            let sent = self.songs.send(Asked { number: told.asked, reader, stop, reply });
            (told.asked, sent)
        };
        let (number, sent) = number;
        match sent.ok().and_then(|()| answer.recv().ok()) {
            Some(answer) => answer,
            None => json!({"then": "web", "play": number, "said": "The engine has stopped working. The web player plays the song."}),
        }
    }

    /// Stops what plays. The sound stops at once.
    pub fn stop(&self) {
        let mut told = self.shared.told();
        if let Some(stop) = told.stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
        if let Some(feed) = told.feed.take() {
            // Where the song was is kept, for whoever asks after the stop.
            told.at_end = Some(told.place(&feed));
            feed.cut();
        }
    }

    /// Pauses the song that plays: the sound stops at once, and the place is kept. A song that is still
    /// being opened starts paused. With nothing playing, nothing happens: the next song starts unpaused.
    pub fn pause(&self) {
        let mut told = self.shared.told();
        told.held = true;
        if let Some(feed) = &told.feed {
            feed.hold();
        }
    }

    /// Goes on after a pause, from the sample that was next.
    pub fn go_on(&self) {
        let mut told = self.shared.told();
        told.held = false;
        if let Some(feed) = &told.feed {
            feed.go_on();
        }
    }

    /// Jumps to a place in the song that plays, in seconds from its start. The sound of the old place
    /// stops at once, and the place said is the new one from now on. A place past the song's end ends
    /// the song. With no song playing, nothing happens. A song that can't be jumped in plays on, and the
    /// record says so.
    pub fn jump(&self, seconds: f64) {
        let mut told = self.shared.told();
        let Some(feed) = told.feed.clone() else { return };
        if !told.jumpable {
            drop(told);
            self.shared.say("no jump: this song is read front to back, because Navidrome does not say how long its file is.");
            return;
        }
        // A place before the start is the start, and so is one that is no number at all.
        let place = seconds.max(0.0);
        feed.flush();
        (told.jump, told.base, told.base_handed) = (Some(place), place, feed.handed_over());
    }

    /// What a page is told: `{state, play, readout, at, length, lines, upto}`. `state` is "idle", "opening",
    /// "playing", "paused", "ended", "stopped", "declined" or "failed", and is about the play numbered
    /// `play`. `at` is the place in the song in seconds, by the samples the device has taken, and `length`
    /// how long the song is: each is null when it is not known. `lines` are the lines for the record after
    /// the one numbered `since`, and `upto` is the number to ask from next time.
    pub fn told(&self, since: u64) -> Json {
        let told = self.shared.told();
        let lines: Vec<&str> = told.lines.iter().filter(|(number, _)| *number > since).map(|(_, line)| line.as_str()).collect();
        let state = if told.state == State::Playing && told.held { "paused" } else { told.state.word() };
        let at = match &told.feed {
            Some(feed) => Some(told.place(feed)),
            None => told.at_end,
        };
        json!({"state": state, "play": told.play, "readout": told.readout, "at": at, "length": told.length, "lines": lines, "upto": told.said})
    }
}

/// A deck that is let go stops its song.
impl Drop for Deck {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The playing thread: one song after another, as they are asked for, until the deck is gone.
fn run(inbox: Receiver<Asked>, shared: Arc<Shared>, devices: Devices) {
    while let Ok(asked) = inbox.recv() {
        play_one(asked, &shared, &devices);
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

/// Plays one song: to its end, or until it is stopped.
fn play_one(asked: Asked, shared: &Shared, devices: &Devices) {
    let Asked { number, reader, stop, reply } = asked;
    let passed_over = |reply: &Sender<Json>| {
        shared.stands(number, State::Stopped);
        let _ = reply.send(json!({"then": "nothing", "play": number, "said": "Another song was asked for meanwhile."}));
    };
    // The engine does not play it, and why. The web view's player does.
    let decline = |reply: &Sender<Json>, why: &str| {
        let said = format!("Not played by the engine: {} The web player plays it.", sentence(why));
        shared.say(&said);
        shared.stands(number, State::Declined);
        let _ = reply.send(json!({"then": "web", "play": number, "said": said}));
    };
    shared.stands(number, State::Opening);

    let failure: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    // What the reader last said went wrong, when a read of the song has failed.
    let unreadable = || failure.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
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
    // Why the bytes stopped coming, when they did: the decoder only says that it could not read on.
    let unread = || format!("the song could not be read: {}", unreadable().unwrap_or_else(|| "its bytes stopped coming".to_string()));
    let mut decoder = match Decoder::open(source, None) {
        Ok(decoder) => decoder,
        Err(_) if stop.load(Ordering::SeqCst) => {
            passed_over(&reply);
            return;
        }
        Err(_) if unreadable().is_some() => {
            decline(&reply, &unread());
            return;
        }
        Err(DecodeError::Unsupported(why)) => {
            decline(&reply, &format!("this build's decoder does not read the song: {why}"));
            return;
        }
        Err(why) => {
            decline(&reply, &format!("the song could not be opened: {why}"));
            return;
        }
    };
    let format = decoder.format().clone();
    // The device is left alone until the song gives its first samples: a file with no audio in it must not
    // open a device, or change its rate, for nothing.
    let mut block = Vec::new();
    match decoder.next_block(&mut block) {
        Ok(true) => {}
        Ok(false) => {
            decline(&reply, &format!("{}: no audio came out of it", format.readout()));
            return;
        }
        Err(_) if stop.load(Ordering::SeqCst) => {
            passed_over(&reply);
            return;
        }
        Err(_) if unreadable().is_some() => {
            decline(&reply, &unread());
            return;
        }
        Err(why) => {
            decline(&reply, &format!("the song would not decode: {why}"));
            return;
        }
    }

    // A song that was stopped while it was being opened does not open the device, or change its rate. Its
    // reader may not have said so: with the song's start in hand it had no need to ask the store again.
    if stop.load(Ordering::SeqCst) {
        passed_over(&reply);
        return;
    }
    let (mut output, note) = match devices() {
        Ok(found) => found,
        Err(why) => {
            decline(&reply, &why);
            return;
        }
    };
    let offers = output.offers().map_err(|why| format!("what the device offers could not be read: {why}"));
    let plan = match offers.and_then(|offers| play::plan(&format, &offers)) {
        Ok(plan) => plan,
        Err(why) => {
            decline(&reply, &format!("{}, to {}: {why}", format.readout(), output.name()));
            return;
        }
    };
    let before = output.rate_now();
    let stalled = Duration::from_millis(shared.stalled.load(Ordering::SeqCst));
    let feed = Feed::with_patience(plan.rate, plan.device_channels, stalled);
    let device_rate = match output.start(&plan, feed.clone()) {
        Ok(rate) => rate,
        Err(why) => {
            decline(&reply, &format!("{}: the device, {}, could not be opened: {why}", format.readout(), output.name()));
            return;
        }
    };
    // From here on a stop, or a newer song, cuts the queue to the device, and a pause holds it. A song
    // that was paused while it was being opened starts held.
    let per_second = u64::from(plan.rate) * u64::from(plan.device_channels);
    let (superseded, paused) = {
        let mut told = shared.told();
        let superseded = told.asked != number || stop.load(Ordering::SeqCst);
        if !superseded {
            if told.held {
                feed.hold();
            }
            told.feed = Some(feed.clone());
            (told.base, told.base_handed, told.jump, told.jumpable) = (0.0, 0, None, jumpable);
            told.per_second = per_second;
            told.length = format.frames.map(|frames| frames as f64 / f64::from(format.sample_rate));
        }
        (superseded, told.held)
    };
    if superseded {
        feed.cut();
        output.stop();
        passed_over(&reply);
        return;
    }

    let verdict = play::verdict(&format, &plan, device_rate, output.never_exact());
    let readout = play::readout(&format, &output.name(), device_rate, &verdict);
    if let Some(note) = note {
        shared.say(&note);
    }
    shared.say(&readout);
    // What the device was asked, and what it says: the one part of this that only a real device can show.
    let rate = |rate: Option<u32>| rate.map_or("a rate that could not be read".to_string(), |rate| format!("{rate} Hz"));
    shared.say(&format!("the device was at {} before, was asked for {} Hz, and reports {} now.", rate(before), plan.rate, rate(device_rate)));
    {
        let mut told = shared.told();
        (told.play, told.state, told.readout) = (number, State::Playing, Some(readout.clone()));
    }
    let _ = reply.send(json!({"then": "engine", "play": number, "said": readout, "bit_perfect": matches!(verdict, Verdict::BitPerfect(_)), "paused": paused}));

    // Decode into the queue, which makes this wait whenever it is full. A queue that was cut, or a device
    // that went away, says so here. Then wait for the song's end to play out. A jump can come at any time
    // until it has.
    let rate = f64::from(format.sample_rate);
    let mut laid_out = Vec::new();
    // True once the decoder has given its last block and the end was called.
    let mut ended = false;
    let (mut taken, mut moved) = (0, Instant::now());
    let mut outcome = loop {
        // A jump. The queue was emptied when it was asked for, and takes nothing until it is filled from
        // the new place.
        let jump = shared.told().jump;
        if let Some(place) = jump {
            let frame = (place * rate).round() as u64;
            // A place past the song's end is its end.
            let past_end = format.frames.is_some_and(|frames| frame >= frames);
            let landed = if past_end {
                decoder.leave_the_rest();
                Ok(false)
            } else {
                decoder.seek(frame).and_then(|()| decoder.next_block(&mut block))
            };
            // False when the place is the song's end: there is no block from there.
            let more = match landed {
                Ok(more) => more,
                Err(_) if unreadable().is_some() => break Outcome::Failed(unread()),
                Err(why) => break Outcome::Failed(format!("the jump could not be made: {why}")),
            };
            let mut told = shared.told();
            if told.jump != jump {
                // Another jump was asked for meanwhile. That one is made, and this one's samples are let go.
                continue;
            }
            // The place is counted on from where the first block from here really starts.
            let start = if more { decoder.block_start() } else { format.frames.unwrap_or(frame) };
            (told.jump, told.base, told.base_handed) = (None, start as f64 / rate, feed.refill());
            drop(told);
            // A jump to the song's end, or past it: nothing more is coming.
            ended = !more;
            if ended {
                feed.end();
                (taken, moved) = (feed.handed_over(), Instant::now());
            }
        }
        if ended {
            if let Some(why) = feed.failure() {
                break Outcome::Failed(why);
            }
            if feed.is_played_out() {
                break Outcome::Ended;
            }
            std::thread::sleep(LOOK);
            let now = feed.handed_over();
            // A device that is given silence in a pause takes nothing, and is not stuck.
            if now != taken || feed.is_held() {
                (taken, moved) = (now, Instant::now());
            } else if moved.elapsed() >= stalled {
                break Outcome::Failed("the device stopped taking samples".to_string());
            }
            continue;
        }
        play::spread(&block, &plan, &mut laid_out);
        match feed.push(&laid_out) {
            Ok(()) => {}
            // A jump was asked for while this block waited. It is made at the top.
            Err(why) if why == JUMPED => continue,
            Err(why) => break Outcome::Failed(why),
        }
        match decoder.next_block(&mut block) {
            Ok(true) => {}
            Ok(false) => {
                // The end of the song is still on its way to the device.
                feed.end();
                ended = true;
                (taken, moved) = (feed.handed_over(), Instant::now());
            }
            Err(_) if unreadable().is_some() => break Outcome::Failed(unread()),
            Err(why) => break Outcome::Failed(format!("the song stopped decoding part way: {why}")),
        }
    };
    // A stop shows as a queue that was cut, or as a reader that gave up. Either way the flag is set, and
    // that is what tells a stop from something going wrong.
    if stop.load(Ordering::SeqCst) && matches!(outcome, Outcome::Failed(_)) {
        outcome = Outcome::Stopped;
    }
    if !matches!(outcome, Outcome::Ended) {
        feed.cut();
    }
    output.stop();
    {
        let mut told = shared.told();
        if told.feed.as_ref().is_some_and(|theirs| Arc::ptr_eq(theirs, &feed)) {
            // Where the song got to is kept, for whoever asks after its end.
            told.at_end = Some(told.place(&feed));
            told.feed = None;
        }
    }

    match outcome {
        Outcome::Ended => {
            let found = decoder.finish();
            // After a jump the count of frames decoded is not the song's length, and says nothing.
            let short = !found.jumped && format.frames.is_some_and(|said| said != found.frames);
            if found.damaged_blocks > 0 || found.checksum == Checksum::Mismatch || short {
                shared.say("this song did not decode cleanly, so what was played is not all of it or not all right.");
            }
            shared.say(&format!("played to its end. {}", sound_was(&feed)));
            shared.stands(number, State::Ended);
        }
        Outcome::Stopped => {
            shared.say("stopped.");
            shared.stands(number, State::Stopped);
        }
        Outcome::Failed(why) => {
            shared.say(&format!("playing broke off: {}", sentence(&why)));
            shared.stands(number, State::Failed);
        }
    }
}

/// What the queue to the device counted while a song played, in sentences: gaps, the device falling behind,
/// the device not asking for a while.
fn sound_was(feed: &Feed) -> String {
    let mut said = Vec::new();
    match feed.gaps() {
        0 => {}
        1 => said.push("The device was left waiting for samples once: a gap in the sound.".to_string()),
        gaps => said.push(format!("The device was left waiting for samples {gaps} times: each is a gap in the sound.")),
    }
    match feed.overloads() {
        0 => {}
        1 => said.push("The device said once that it fell behind: that can be a click.".to_string()),
        times => said.push(format!("The device said {times} times that it fell behind: each can be a click.")),
    }
    match feed.pauses() {
        (0, _) => {}
        (1, longest) => said.push(format!("The device stopped asking for samples once, for {:.1} s.", longest.as_secs_f64())),
        (times, longest) => said.push(format!("The device stopped asking for samples {times} times, the longest for {:.1} s.", longest.as_secs_f64())),
    }
    if said.is_empty() {
        said.push("The device was never left waiting for samples: no gaps.".to_string());
    }
    said.join(" ")
}
