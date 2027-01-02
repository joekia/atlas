//! What carries out what the player decides (`player`): it joins the rules to the engine, the queue, the store and
//! Navidrome, looks at the engine four times a second while that plays, and says what has changed.
//!
//! A version of ATLAS starts one of these, hands it every press, and shows what comes back. Each call answers with what is
//! to be shown from then on: `{player}`, as `Player::shown` has it, and with it the queue (`Queue::told`) when that
//! changed. What changes by itself is told in the same shape (`House::tell`). Each `player` has a `turn`: one with a
//! smaller turn than was seen is old news.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Instant;

use serde_json::{Value as Json, json};

use crate::account::sentence;
use crate::atlas;
use crate::bar;
use crate::browse::in_words;
use crate::deck::{Deck, Played};
use crate::fixes;
use crate::mixing::Has;
use crate::player::{Do, Here, Player, Said};
use crate::queue::{Queue, Then};
use crate::repair;
use crate::subsonic::Starry;
use crate::system::Press;

/// The version of ATLAS the player is in.
pub trait House: Has + Sync {
    /// The queue was changed: what comes next is fetched ahead, and autoplay sees whether it is to line up more. Called with
    /// nothing held.
    fn lined_up(&self);
    /// Something changed by itself. The news has the shape of an answer.
    fn tell(&self, news: Json);
}

struct Held {
    player: Player,
    /// What was told last, without its turn.
    told: Json,
    turn: u64,
    /// The newest of the engine's lines that is in the record.
    lines: u64,
    /// Whether Navidrome could be reached at the last look.
    up: bool,
    /// Counts the hearts that were pressed: what Navidrome was asked before one is old news after it.
    hearts: u64,
}

/// The current song's title, its id, and whether it is loved.
fn titled(queue: &mut Queue) -> Option<(String, (String, bool))> {
    let title = queue.current()?["title"].as_str().unwrap_or("").to_string();
    Some((title, queue.loved()?))
}

/// See the top of this file.
pub struct Playing<T: House> {
    house: T,
    deck: Arc<Deck>,
    heard: Mutex<Sender<Played>>,
    held: Mutex<Held>,
    wake: Condvar,
    /// True once `start` was called.
    looks: AtomicBool,
}

impl<T: House> Playing<T> {
    /// `heard` is told what the other player played, as the engine tells what it played (`listens::follow`).
    pub fn new(house: T, deck: Arc<Deck>, heard: Sender<Played>) -> Arc<Playing<T>> {
        let held = Held { player: Player::default(), told: Json::Null, turn: 0, lines: 0, up: true, hearts: 0 };
        Arc::new(Playing { house, deck, heard: Mutex::new(heard), held: Mutex::new(held), wake: Condvar::new(), looks: AtomicBool::new(false) })
    }

    /// Looks at the engine from now on, on a thread of its own, for as long as somebody has this.
    pub fn start(self: &Arc<Self>) {
        if self.looks.swap(true, Ordering::SeqCst) {
            return;
        }
        let weak = Arc::downgrade(self);
        std::thread::spawn(move || {
            while let Some(this) = weak.upgrade() {
                let held = this.held();
                let wait = held.player.looks_in(Instant::now());
                drop(this.wake.wait_timeout(held, wait));
                this.look();
            }
        });
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Asks the rules something, with all they have to know.
    fn asks<R>(&self, player: &mut Player, what: impl FnOnce(&mut Player, &Here) -> R) -> R {
        let reach = |id: &str| self.house.server().is_none_or(|server| server.line().up || self.house.desk().song_on_disk(&server, id));
        self.house.queue(|queue| what(player, &Here { now: Instant::now(), queue, reach: &reach }))
    }

    /// Does what the rules said, and what comes of that. True when the queue was changed by it.
    fn does(self: &Arc<Self>, player: &mut Player, todo: Vec<Do>) -> bool {
        let mut todo = VecDeque::from(todo);
        let mut moved = false;
        while let Some(next) = todo.pop_front() {
            let more = match next {
                Do::Play { asked, id, from } => self.ask_engine(player, asked, &id, from),
                Do::Stop => {
                    self.deck.stop();
                    Vec::new()
                }
                Do::Pause => {
                    self.deck.pause();
                    Vec::new()
                }
                Do::GoOn => {
                    self.deck.go_on();
                    Vec::new()
                }
                Do::Jump(to) => {
                    self.deck.jump(to);
                    Vec::new()
                }
                Do::Ended | Do::First => {
                    moved = true;
                    let before = self.house.queue(|queue| queue.serial());
                    let then = self.house.queue(|queue| if next == Do::Ended { queue.ended() } else { queue.jump(0).unwrap_or(Then::Stay) });
                    self.asks(player, |player, here| player.took(here, then, before))
                }
                Do::Followed => {
                    moved = true;
                    let (then, deck) = (self.house.queue(Queue::followed), self.deck.told(u64::MAX));
                    self.asks(player, |player, here| player.followed(here, then, &deck))
                }
                Do::AskLoved => {
                    self.ask_loved();
                    Vec::new()
                }
                Do::Started { play, id, length } => {
                    self.hears(Played::Started { play, song: id, length });
                    Vec::new()
                }
                Do::Heard { play, seconds } => {
                    self.hears(Played::Heard { play, seconds });
                    Vec::new()
                }
                Do::GoesOn => {
                    self.hears(Played::GoesOn);
                    Vec::new()
                }
                Do::LookAt { number, id } => {
                    self.look_at(number, id);
                    Vec::new()
                }
            };
            todo.extend(more);
        }
        moved
    }

    fn hears(&self, played: Played) {
        // Without anybody who listens nothing is counted, and nothing else is wrong.
        let _ = self.heard.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).send(played);
    }

    /// Asks the engine for a song. The request stands at once, so that a jump that comes now belongs to it. The answer
    /// comes on a thread of its own.
    fn ask_engine(self: &Arc<Self>, player: &mut Player, asked: u64, id: &str, from: f64) -> Vec<Do> {
        let Some(server) = self.house.server() else {
            player.note("engine: FAILED, nobody is signed in");
            return self.asks(player, |player, here| player.answered(here, asked, &json!({"then": "web"})));
        };
        let stop = Arc::new(AtomicBool::new(false));
        let reader = self.house.desk().reader(&server, id, stop.clone());
        let answer = self.deck.request_play_from(id, Box::new(reader), stop, from);
        let this = self.clone();
        std::thread::spawn(move || {
            let answer = answer();
            this.happens(|player, here| player.answered(here, asked, &answer));
        });
        Vec::new()
    }

    /// Asks Navidrome whether the current song is loved. What it carried can be out of date.
    fn ask_loved(self: &Arc<Self>) {
        let Some(server) = self.house.server().filter(|server| server.line().up) else { return };
        let this = self.clone();
        std::thread::spawn(move || {
            let hearts = this.held().hearts;
            let Some((title, (id, _))) = this.house.queue(titled) else { return };
            let is = match server.song(&id) {
                Ok(song) => song.starred,
                Err(why) => return this.note(&format!("love: Navidrome could not be asked whether this song is loved. {}", sentence(&why.to_string()))),
            };
            let news = {
                let mut held = this.held();
                let was = this.house.queue(|queue| queue.loved()).filter(|(now, _)| *now == id);
                if held.hearts != hearts || held.player.is_loving() || was.is_none_or(|(_, was)| was == is) {
                    return;
                }
                this.house.queue(|queue| queue.set_loved(&id, is));
                held.player.note(format!("love: Navidrome says \"{title}\" is {}", if is { "loved" } else { "not loved" }));
                this.answer(&mut held, true)
            };
            this.house.tell(news);
        });
    }

    /// Asks for a song's start once more, to know why the other player could not play it.
    fn look_at(self: &Arc<Self>, number: u64, id: String) {
        let Some(server) = self.house.server() else { return };
        let this = self.clone();
        std::thread::spawn(move || {
            let (arrived, said) = this.house.desk().look_at_song(&server, &id);
            this.happens(|player, _| {
                player.looked_at(number, arrived, &said);
                Vec::new()
            });
        });
    }

    // ---- What is told

    fn shows(&self, held: &Held) -> Json {
        let up = self.house.server().is_none_or(|server| server.line().up);
        let mut shown = self.house.queue(|queue| held.player.shown(&Here { now: Instant::now(), queue, reach: &|_| true }, up));
        // Until the engine has said what it plays, the line says what will come, which is not always the file as it is.
        if shown["signal"]["mode"] == "Source" {
            if let (Some(server), Some(id)) = (self.house.server(), shown["song"]["id"].as_str()) {
                if self.house.desk().comes_small(&server, id) {
                    shown["signal"] = bar::signal_small(shown["song"]["readout"].as_str());
                }
            }
        }
        shown
    }

    /// An answer, or news: how the player stands, with the queue when that changed.
    fn answer(&self, held: &mut Held, with_queue: bool) -> Json {
        let shown = self.shows(held);
        held.turn += 1;
        held.told = shown.clone();
        let mut answer = if with_queue { self.house.queue(|queue| queue.told(Then::Stay)) } else { json!({}) };
        answer["player"] = shown;
        answer["player"]["turn"] = held.turn.into();
        answer
    }

    /// True while the sound goes, or is about to.
    pub fn goes(&self) -> bool {
        self.held().player.goes()
    }

    /// How things stand, queue and all: for a page that has just come.
    pub fn told(&self) -> Json {
        self.answer(&mut self.held(), true)
    }

    /// The player as it stands, for whoever only looks (`connect`). Nothing counts as told by it.
    pub fn stands(&self) -> Json {
        self.shows(&self.held())
    }

    pub(crate) fn house(&self) -> &T {
        &self.house
    }

    /// The lines of the record after the one with this number (`Player::lines`).
    pub fn lines(&self, since: u64) -> Json {
        self.held().player.lines(since)
    }

    /// One more line for the record.
    pub fn note(&self, line: &str) {
        self.held().player.note(line);
        self.wake.notify_one();
    }

    /// Something is pressed, or told by the other player. Answers with what is to be shown.
    pub fn act(self: &Arc<Self>, what: impl FnOnce(&mut Player, &Here) -> Vec<Do>) -> Json {
        let mut held = self.held();
        let todo = self.asks(&mut held.player, what);
        let moved = self.does(&mut held.player, todo);
        let answer = self.answer(&mut held, moved);
        self.after(held, moved);
        answer
    }

    /// The same for what nobody waits for: what changed is told as news.
    fn happens(self: &Arc<Self>, what: impl FnOnce(&mut Player, &Here) -> Vec<Do>) {
        let news = self.act(what);
        self.house.tell(news);
    }

    fn after(&self, held: MutexGuard<'_, Held>, moved: bool) {
        drop(held);
        if moved {
            self.house.lined_up();
        }
        self.wake.notify_one();
    }

    /// One look at the engine and at the clock.
    pub fn look(self: &Arc<Self>) {
        let mut held = self.held();
        let deck = self.deck.told(held.lines);
        for line in deck["lines"].as_array().into_iter().flatten().filter_map(Json::as_str) {
            held.player.note(line);
        }
        held.lines = deck["upto"].as_u64().unwrap_or(held.lines);
        let todo = self.asks(&mut held.player, |player, here| player.look(here, &deck));
        let moved = self.does(&mut held.player, todo);
        if let Some((id, serial, seconds)) = self.asks(&mut held.player, |player, here| player.keeps(here)) {
            self.house.queue(|queue| queue.progress(&id, serial, seconds));
        }
        let up = self.house.server().is_none_or(|server| server.line().up);
        let was_up = std::mem::replace(&mut held.up, up);
        let is_back = up && !was_up;
        if is_back {
            self.ask_loved();
        }
        let news = (moved || self.shows(&held) != held.told).then(|| self.answer(&mut held, moved));
        drop(held);
        // Without a line nothing was fetched ahead, and autoplay added nothing.
        if moved || is_back {
            self.house.lined_up();
        }
        if let Some(news) = news {
            self.house.tell(news);
        }
    }

    // ---- What changes the queue

    /// Changes the queue, and has the player do what comes of it.
    pub fn change(self: &Arc<Self>, what: impl FnOnce(&mut Queue) -> Result<Then, String>) -> Result<Json, String> {
        self.changes(self.held(), what)
    }

    fn changes(self: &Arc<Self>, mut held: MutexGuard<'_, Held>, what: impl FnOnce(&mut Queue) -> Result<Then, String>) -> Result<Json, String> {
        let before = self.house.queue(|queue| queue.serial());
        let then = self.house.queue(what)?;
        let todo = self.asks(&mut held.player, |player, here| player.took(here, then, before));
        self.does(&mut held.player, todo);
        let answer = self.answer(&mut held, true);
        self.after(held, true);
        Ok(answer)
    }

    /// Changes the queue without anybody having pressed anything, and tells of it when `what` says that it did. What plays
    /// stays as it is.
    pub fn lines_up(&self, what: impl FnOnce(&mut Queue) -> bool) -> bool {
        let mut held = self.held();
        if !self.house.queue(what) {
            return false;
        }
        let news = self.answer(&mut held, true);
        drop(held);
        self.house.tell(news);
        true
    }

    /// The queue of the last run is back, or the one of whoever signed in now.
    pub fn brought_back(self: &Arc<Self>) {
        self.tells_all(|player, here| player.brought_back(here));
    }

    /// For what no page has pressed: the news of it has the queue too.
    fn tells_all(self: &Arc<Self>, what: impl FnOnce(&mut Player, &Here) -> Vec<Do>) {
        let mut held = self.held();
        let todo = self.asks(&mut held.player, what);
        self.does(&mut held.player, todo);
        let news = self.answer(&mut held, true);
        drop(held);
        self.wake.notify_one();
        self.house.tell(news);
    }

    // ---- The keys

    /// A press, from the bar, the keyboard or the system's own controls. Shuffle can take a moment: Atlas is asked for the
    /// songs' keys the first time.
    pub fn press(self: &Arc<Self>, press: Press) -> Result<Json, String> {
        match press {
            Press::Play => Ok(self.act(|player, here| player.set_going(here, true))),
            Press::Pause | Press::Stop => Ok(self.act(|player, here| player.set_going(here, false))),
            Press::Toggle => Ok(self.act(Player::press_play)),
            Press::Jump(to) => Ok(self.act(|player, here| player.jump(here, to))),
            Press::Next => self.change(|queue| Ok(queue.next())),
            Press::Previous => {
                let held = self.held();
                let played = held.player.at();
                self.changes(held, |queue| Ok(queue.previous(played)))
            }
            Press::Repeat(mode) => self.change(|queue| queue.repeat(mode)),
            Press::Shuffle(on) => {
                if on && !self.house.queue(|queue| queue.has_keys()) && let Some(server) = self.house.server().filter(|server| server.line().up) {
                    let keys = atlas::keys(&server).unwrap_or_default();
                    self.house.queue(|queue| queue.set_keys(keys));
                }
                // The clock sets the order: another one each time.
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |now| now.as_nanos() as u64);
                self.held().player.note(format!("queue: shuffle {}", if on { "on" } else { "off" }));
                self.change(|queue| Ok(queue.shuffle(on, seed)))
            }
        }
    }

    /// A press by its name, for a page: "play" (Play and Pause), "go" and "stand" or "pause" for one of the two, "next",
    /// "previous", "repeat", and with a number "jump" to a place, "step" so many seconds on, and "volume" in percent. None of them waits
    /// for anything. Shuffle and the heart do, and have calls of their own.
    pub fn key(self: &Arc<Self>, what: &str, to: Option<f64>) -> Result<Json, String> {
        match (what, to) {
            ("play", _) => self.press(Press::Toggle),
            ("go", _) => self.press(Press::Play),
            ("stand" | "pause", _) => self.press(Press::Pause),
            ("next", _) => self.press(Press::Next),
            ("previous", _) => self.press(Press::Previous),
            ("repeat", _) => self.repeat_on(),
            ("jump", Some(to)) => self.press(Press::Jump(to)),
            ("step", Some(by)) => Ok(self.step(by)),
            ("volume", Some(percent)) => Ok(self.volume(percent.clamp(0.0, 100.0).round() as u32)),
            _ => Err(format!("The player has no key called \"{what}\".")),
        }
    }

    /// The same for a press that no page waits for: what comes of it is told as news.
    pub fn pressed(self: &Arc<Self>, press: Press) {
        self.note(&format!("keys: the system's controls, {}", press.word()));
        if let Ok(news) = self.press(press) {
            self.house.tell(news);
        }
    }

    /// The same for a press on another device (`connect`).
    pub fn from_afar(self: &Arc<Self>, press: Press) -> Result<(), String> {
        self.note(&format!("connect: another device, {}", press.word()));
        self.press(press).map(|news| self.house.tell(news))
    }

    /// The queue of another device takes this one's place, in the order it plays there, so with shuffle off. Its song goes on
    /// from this place, in seconds, or waits there. Refused, with everything left as it was, when the queue can't hold it.
    pub fn takes_over(self: &Arc<Self>, songs: &Json, at: usize, place: &Json, repeat: &str, seconds: f64, goes: bool) -> Result<(), String> {
        let mut held = self.held();
        let (before, was) = self.house.queue(|queue| (queue.serial(), queue.clone()));
        let taken = self.house.queue(|queue| {
            queue.shuffle(false, 1);
            let took = queue.play(songs, at).and_then(|_| queue.repeat(repeat));
            if took.is_err() {
                *queue = was;
                return took;
            }
            queue.come_from(place);
            Ok(Then::Stay)
        });
        taken?;
        held.player.note(format!("connect: the queue of another device is here, {} songs, from {seconds:.1} s", self.house.queue(|queue| queue.len())));
        let todo = self.asks(&mut held.player, |player, here| {
            player.took(here, Then::Stay, before);
            if goes { player.play_from(here, seconds) } else { player.waits_at(seconds) }
        });
        self.does(&mut held.player, todo);
        let news = self.answer(&mut held, true);
        self.after(held, true);
        self.house.tell(news);
        Ok(())
    }

    /// Whether the song stands because somebody pressed Pause.
    pub fn is_paused(&self) -> bool {
        self.held().player.is_paused()
    }

    /// A song that is still on its way is to begin at another place, in seconds. Only where it was to begin at `was`: a place that
    /// was chosen here meanwhile holds. Whether that was so.
    pub fn opens_at(self: &Arc<Self>, was: f64, seconds: f64) -> bool {
        let mut held = self.held();
        let todo = held.player.opens_at(was, seconds);
        let does = !todo.is_empty();
        self.does(&mut held.player, todo);
        does
    }

    /// Repeat goes round: off, all, one.
    pub fn repeat_on(self: &Arc<Self>) -> Result<Json, String> {
        self.change(|queue| queue.repeat(bar::repeat_after(queue.repeats())))
    }

    /// Shuffle on when it is off, and off when it is on.
    pub fn shuffle_on(self: &Arc<Self>) -> Result<Json, String> {
        let on = !self.house.queue(|queue| queue.is_shuffled());
        self.press(Press::Shuffle(on))
    }

    /// The heart: Navidrome's star on the current song, or none any more. A second press waits for the first. Asks
    /// Navidrome, so it takes a moment.
    pub fn love(self: &Arc<Self>) -> Result<Json, String> {
        let server = self.house.server().ok_or_else(|| "Nobody is signed in.".to_string())?;
        let (title, (id, loved)) = {
            let mut held = self.held();
            let song = self.house.queue(titled);
            let Some(song) = song.filter(|_| !held.player.is_loving() && server.line().up) else { return Ok(self.answer(&mut held, false)) };
            held.player.loves(true);
            held.hearts += 1;
            let news = self.answer(&mut held, false);
            drop(held);
            self.house.tell(news);
            song
        };
        let told = server.star(Starry::Song, &id, !loved).map_err(in_words);
        let mut held = self.held();
        held.player.loves(false);
        match &told {
            Ok(()) => {
                self.house.queue(|queue| queue.set_loved(&id, !loved));
                held.player.note(format!("love: \"{title}\" is {}. Navidrome was told", if loved { "not loved any more" } else { "loved now" }));
            }
            Err(why) => {
                held.player.note(format!("love: Navidrome could not be told. {why}"));
                held.player.complains(why);
            }
        }
        Ok(self.answer(&mut held, true))
    }

    /// The heart of any song, in a list or wherever it is: every place it has in the queue says so.
    pub fn love_song(self: &Arc<Self>, id: &str, on: bool) -> Result<Json, String> {
        self.house.server().ok_or_else(|| "Nobody is signed in.".to_string())?.star(Starry::Song, id, on).map_err(in_words)?;
        self.held().hearts += 1;
        self.change(|queue| Ok(queue.set_loved(id, on)))
    }

    /// How loud, from 0 to 100. At 100 the engine leaves the samples untouched.
    pub fn volume(self: &Arc<Self>, percent: u32) -> Json {
        self.act(|player, _| {
            self.deck.set_volume(player.set_volume(percent));
            Vec::new()
        })
    }

    /// How loud it is now, in percent: what is kept for the next start (`loud`).
    pub fn loud(&self) -> u32 {
        self.held().player.percent()
    }

    /// So many seconds on in the song, or back.
    pub fn step(self: &Arc<Self>, by: f64) -> Json {
        self.act(|player, here| {
            let to = player.at() + by;
            player.jump(here, to)
        })
    }

    /// Plays a song from somewhere in it. One that is not the current one goes into the queue as the next, and is gone to:
    /// what was lined up stays.
    pub fn hear(self: &Arc<Self>, song: &Json, seconds: f64) -> Result<Json, String> {
        let mut held = self.held();
        let (before, is_now) = self.house.queue(|queue| (queue.serial(), queue.current().is_some_and(|now| now["id"] == song["id"])));
        if !is_now {
            let one = json!([song]);
            self.house.queue(|queue| {
                let Some(at) = queue.at() else { return queue.play(&one, 0) };
                // Right beside the current one already, as when two are held against each other.
                let beside = [Some(at + 1), at.checked_sub(1)].into_iter().flatten().find(|at| queue.songs().get(*at).is_some_and(|other| other["id"] == song["id"]));
                match beside {
                    Some(at) => queue.jump(at),
                    None => queue.add(&one, true).and_then(|_| queue.jump(at + 1)),
                }
            })?;
        }
        let todo = self.asks(&mut held.player, |player, here| {
            player.took(here, Then::Stay, before);
            player.play_from(here, seconds)
        });
        let moved = self.does(&mut held.player, todo) || !is_now;
        let answer = self.answer(&mut held, moved);
        self.after(held, moved);
        Ok(answer)
    }

    /// A song's file is another one now, or the new file that waited for its place is gone (`fixes`): what is kept of the old
    /// one is of no use, and the new file is no song of its own any more. What plays now plays on.
    pub fn swapped(self: &Arc<Self>, swapped: &Json) {
        let Some(song) = swapped["song"].as_u64() else { return };
        self.lines_up(|queue| {
            let gone: Vec<usize> = queue.songs().iter().enumerate().filter(|(at, one)| Some(*at) != queue.at() && one["id"].as_str().is_some_and(|id| repair::is_the_new_one_of(id, song))).map(|(at, _)| at).collect();
            gone.iter().rev().filter(|at| queue.remove(**at).is_ok()).count() > 0
        });
        let Some(server) = self.house.server().filter(|_| swapped["at"].is_object()) else { return };
        match fixes::hear(&server, &swapped["at"]) {
            Ok(song) => self.house.desk().is_another(&server, song["id"].as_str().unwrap_or_default()),
            Err(why) => self.note(&format!("repair: what is kept of the old file stays. {why}")),
        }
    }

    /// Who plays from now on: the engine, or the other player.
    pub fn switch(self: &Arc<Self>, by_engine: bool) -> Json {
        self.act(|player, here| player.switch(here, by_engine))
    }

    /// The same for a song that goes on where it is (`Player::switch_at`).
    pub fn switch_at(self: &Arc<Self>, by_engine: bool, seconds: f64) -> Json {
        self.act(|player, here| player.switch_at(here, by_engine, seconds))
    }

    /// See `Player::other_goes_by_the_cube`.
    pub fn other_goes_by_the_cube(&self) {
        self.held().player.other_goes_by_the_cube();
    }

    /// What the other player says of itself.
    pub fn other_says(self: &Arc<Self>, said: &Said) -> Json {
        self.act(|player, here| player.other_says(here, said))
    }

    /// Nobody is signed in any more.
    pub fn quiet(self: &Arc<Self>) {
        self.tells_all(|player, _| player.quiet());
    }
}
