//! What the player decides: which song plays, who plays it, and what each key does. No sound, no window and no wait: the
//! clock and the engine's words are made up.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

use std::time::{Duration, Instant};

use audio_probe::player::{Do, Here, OTHERS, Player, SETTLE, Said};
use audio_probe::queue::{Queue, Then};
use serde_json::{Value as Json, json};

/// A player with a queue of songs, s-1 of 100 seconds, s-2 of 200 and so on, and a clock.
struct Table {
    player: Player,
    queue: Queue,
    now: Instant,
    /// False while no song can be had.
    reach: bool,
    /// The engine's newest play.
    play: u64,
}

fn song(n: u64) -> Json {
    json!({"id": format!("s-{n}"), "title": format!("Song {n}"), "artist": "Slowdive", "album": "Souvlaki", "seconds": n * 100, "readout": "FLAC 24/96.0"})
}

impl Table {
    /// With this many songs, none of them playing.
    fn new(songs: u64) -> Table {
        let mut table = Table { player: Player::default(), queue: Queue::new(), now: Instant::now(), reach: true, play: 0 };
        if songs > 0 {
            table.queue.play(&json!((1..=songs).map(song).collect::<Vec<_>>()), 0).unwrap();
        }
        table
    }

    fn asks<R>(&mut self, what: impl FnOnce(&mut Player, &Here) -> R) -> R {
        let reach = self.reach;
        what(&mut self.player, &Here { now: self.now, queue: &self.queue, reach: &|_| reach })
    }

    fn later(&mut self, ms: u64) -> &mut Table {
        self.now += Duration::from_millis(ms);
        self
    }

    /// Changes the queue, and hands the player what comes of it. What Navidrome is asked about hearts is left out.
    fn change(&mut self, what: impl FnOnce(&mut Queue) -> Then) -> Vec<Do> {
        let before = self.queue.serial();
        let then = what(&mut self.queue);
        bare(self.asks(|player, here| player.took(here, then, before)))
    }

    /// The song at this place is pressed, and the engine is asked for it: the number it was asked with.
    fn press_song(&mut self, at: usize, from: f64) -> u64 {
        let todo = self.change(|queue| queue.jump(at).unwrap());
        self.asked(&todo, &format!("s-{}", at + 1), from)
    }

    /// Checks that all there is to do is to ask the engine for this song, and gives the number it is asked with.
    fn asked(&self, todo: &[Do], id: &str, from: f64) -> u64 {
        match todo {
            [Do::Play { asked, id: theirs, from: start }] if theirs == id && *start == from => *asked,
            other => panic!("the engine should be asked for {id} from {from}, and not {other:?}"),
        }
    }

    /// The engine answers that it plays the song.
    fn engine_plays(&mut self, asked: u64) {
        self.play += 1;
        let answer = json!({"then": "engine", "play": self.play, "said": ""});
        assert_eq!(self.asks(|player, here| player.answered(here, asked, &answer)), []);
    }

    /// A song that plays in the engine, from its start.
    fn playing(songs: u64) -> Table {
        let mut table = Table::new(songs);
        let asked = table.press_song(0, 0.0);
        table.engine_plays(asked);
        table.later(1000);
        table
    }

    /// A song that plays in the other player, from its start.
    fn in_other(songs: u64) -> Table {
        let mut table = Table::new(songs);
        table.asks(|player, here| player.switch(here, false));
        table.change(|queue| queue.jump(0).unwrap());
        table.other("plays", 0.0);
        table.later(1000);
        table
    }

    /// What the deck says of the newest play.
    fn deck(&self, state: &str, at: f64) -> Json {
        json!({"state": state, "play": self.play, "song": self.queue.current().unwrap()["id"], "follows": null, "at": at, "length": 100.4, "short": "FLAC 24/96 → Scarlett Solo 96 kHz", "exact": true, "mix": null, "device_lost": false})
    }

    fn look(&mut self, deck: &Json) -> Vec<Do> {
        bare(self.asks(|player, here| player.look(here, deck)))
    }

    fn other(&mut self, stands: &str, at: f64) -> Vec<Do> {
        let number = self.shown()["other"]["number"].as_u64().unwrap();
        self.asks(|player, here| player.other_says(here, &Said { number, stands: stands.to_string(), at, length: None, why: None }))
    }

    fn shown(&self) -> Json {
        self.player.shown(&Here { now: self.now, queue: &self.queue, reach: &|_| true }, true)
    }

    fn says(&self) -> String {
        self.shown()["says"]["words"].as_str().unwrap().to_string()
    }

    fn sign(&self) -> String {
        self.shown()["keys"]["play"]["sign"].as_str().unwrap().to_string()
    }

    fn lines(&self) -> Vec<String> {
        self.player.lines(0)["lines"].as_array().unwrap().iter().map(|line| line.as_str().unwrap().to_string()).collect()
    }
}

/// Without the questions about hearts, which come with every song.
fn bare(todo: Vec<Do>) -> Vec<Do> {
    todo.into_iter().filter(|one| *one != Do::AskLoved).collect()
}

// ---- A song starts

#[test]
fn a_song_that_is_pressed_is_asked_of_the_engine_and_shown_at_once() {
    let mut table = Table::new(3);
    assert_eq!((table.sign(), table.shown()["sound"].clone(), table.shown()["can_jump"].clone()), ("play".to_string(), json!(""), json!(false)));
    let before = table.queue.serial();
    let then = table.queue.jump(1).unwrap();
    let todo = table.asks(|player, here| player.took(here, then, before));
    assert_eq!(todo[0], Do::AskLoved, "a song that starts has Navidrome asked for its heart");
    let asked = table.asked(&bare(todo), "s-2", 0.0);
    let shown = table.shown();
    assert_eq!((&shown["goes"], &shown["moves"], &shown["opening"], &shown["by"], &shown["sound"]), (&json!(true), &json!(false), &json!(true), &json!("engine"), &json!("s-2")));
    // The length is Navidrome's until the engine knows better.
    assert_eq!((&shown["length"], &shown["can_jump"], &shown["signal"]["mode"], &shown["signal"]["format"]), (&json!(200.0), &json!(true), &json!("Source"), &json!("FLAC 24/96.0")));
    table.engine_plays(asked);
    table.look(&table.deck("playing", 12.5));
    let shown = table.shown();
    assert_eq!((&shown["goes"], &shown["moves"], &shown["opening"], &shown["at"], &shown["length"]), (&json!(true), &json!(true), &json!(false), &json!(12.5), &json!(100.4)));
    assert_eq!(shown["signal"], json!({"format": "FLAC 24/96", "mode": "Bit-perfect", "tone": "exact", "more": "FLAC 24/96 → Scarlett Solo 96 kHz"}));
    assert_eq!(table.lines()[0], "---- song: \"Song 2\" by Slowdive, FLAC 24/96.0");
}

#[test]
fn when_songs_follow_each_other_quickly_only_the_one_landed_on_is_asked_for() {
    let mut table = Table::playing(5);
    table.press_song(1, 0.0);
    // Next, and Next again, each a moment later: the sound stops, and nothing is fetched.
    table.later(100);
    assert_eq!(table.change(|queue| queue.next()), [Do::Stop]);
    let shown = table.shown();
    assert_eq!((&shown["goes"], &shown["moves"], &shown["at"], &shown["length"], &shown["can_jump"]), (&json!(true), &json!(false), &json!(0.0), &json!(300.0), &json!(true)));
    table.later(100);
    assert_eq!(table.change(|queue| queue.next()), []);
    let idle = json!({"state": "stopped", "play": 1, "follows": null});
    table.later(SETTLE.as_millis() as u64 - 1);
    assert_eq!(table.look(&idle), []);
    assert_eq!(table.player.looks_in(table.now), Duration::from_millis(1));
    table.later(1);
    let todo = table.look(&idle);
    table.asked(&todo, "s-4", 0.0);
    // One that comes long after starts at once.
    table.later(1000);
    table.press_song(0, 0.0);
}

#[test]
fn a_press_on_play_holds_back_a_song_that_was_about_to_start() {
    let mut table = Table::playing(3);
    table.change(|queue| queue.next());
    table.later(50).change(|queue| queue.next());
    assert_eq!(table.sign(), "pause");
    assert_eq!(table.asks(Player::press_play), []);
    assert_eq!(table.sign(), "play");
    table.later(1000);
    assert_eq!(table.look(&json!({"state": "stopped", "play": 1})), []);
    // Pressed again, it plays.
    let todo = bare(table.asks(Player::press_play));
    table.asked(&todo, "s-3", 0.0);
}

#[test]
fn an_answer_for_a_song_left_behind_is_not_followed() {
    let mut table = Table::new(3);
    let first = table.press_song(0, 0.0);
    let second = table.later(1000).press_song(1, 0.0);
    // The first one's answer comes late, and says that the other player is to play it.
    let late = json!({"then": "web", "play": 1, "said": "no"});
    assert_eq!(table.asks(|player, here| player.answered(here, first, &late)), []);
    assert_eq!((table.shown()["other"].clone(), table.shown()["sound"].clone()), (Json::Null, json!("s-2")));
    table.engine_plays(second);
    assert_eq!(table.shown()["play"], 1);
}

#[test]
fn a_song_that_cant_be_had_says_so_and_nothing_plays() {
    let mut table = Table::playing(3);
    table.reach = false;
    assert_eq!(table.change(|queue| queue.next()), [Do::Stop]);
    assert_eq!((table.says(), table.sign()), ("This song needs a connection. Choose a song marked ↓.".to_string(), "play".to_string()));
    assert_eq!((table.shown()["sound"].clone(), table.shown()["other"].clone()), (json!(""), Json::Null));
}

#[test]
fn a_song_that_waits_where_it_was_left_still_does_after_a_press_without_a_line() {
    let mut table = Table::new(2);
    let serial = table.queue.serial().unwrap();
    table.queue.progress("s-1", serial, 25);
    table.asks(|player, here| player.brought_back(here));
    table.reach = false;
    assert_eq!(bare(table.asks(Player::press_play)), []);
    assert_eq!((table.says(), table.shown()["at"].clone()), ("This song needs a connection. Choose a song marked ↓.".to_string(), json!(25.0)));
    table.reach = true;
    let todo = bare(table.later(1000).asks(Player::press_play));
    table.asked(&todo, "s-1", 25.0);
}

#[test]
fn what_a_page_wrote_on_the_bar_goes_with_the_next_song() {
    let mut table = Table::playing(2);
    let line = table.shown()["says"].clone();
    table.press_song(1, 0.0);
    assert_eq!((line["words"].clone(), table.shown()["says"]["words"].clone()), (json!(""), json!("")));
    assert!(table.shown()["says"]["number"].as_u64() > line["number"].as_u64(), "an empty line is one of its own");
}

#[test]
fn the_queue_of_the_last_run_waits_where_it_was_left() {
    let mut table = Table::new(2);
    let serial = table.queue.serial().unwrap();
    table.queue.progress("s-1", serial, 25);
    assert_eq!(table.asks(|player, here| player.brought_back(here)), [Do::AskLoved]);
    assert_eq!((table.shown()["at"].clone(), table.shown()["goes"].clone()), (json!(25.0), json!(false)));
    let todo = bare(table.asks(Player::press_play));
    let asked = table.asked(&todo, "s-1", 25.0);
    // Something plays: a page that comes anew changes nothing.
    table.engine_plays(asked);
    assert_eq!(table.asks(|player, here| player.brought_back(here)), []);
    // Another song starts at its start, wherever the last one was.
    table.later(1000).press_song(1, 0.0);
}

#[test]
fn a_song_can_be_heard_from_a_place_whether_it_plays_or_not() {
    let mut table = Table::new(2);
    let todo = bare(table.asks(|player, here| player.play_from(here, 40.0)));
    let asked = table.asked(&todo, "s-1", 40.0);
    table.engine_plays(asked);
    // It plays: that is a jump.
    assert_eq!(table.asks(|player, here| player.play_from(here, 70.0)), [Do::Jump(70.0)]);
    // Paused, it is started there.
    table.asks(Player::press_play);
    let todo = bare(table.asks(|player, here| player.play_from(here, 10.0)));
    table.asked(&todo, "s-1", 10.0);
}

// ---- Play, and jumps

#[test]
fn play_pauses_the_engine_and_has_it_go_on() {
    let mut table = Table::playing(2);
    table.look(&table.deck("playing", 61.0));
    assert_eq!(table.asks(Player::press_play), [Do::Pause]);
    assert_eq!((table.sign(), table.shown()["moves"].clone(), table.shown()["at"].clone()), ("play".to_string(), json!(false), json!(61.0)));
    assert_eq!(table.look(&table.deck("paused", 61.0)), []);
    assert_eq!(table.asks(Player::press_play), [Do::GoOn]);
    assert_eq!(table.sign(), "pause");
    // Asked to go while it goes, or to stop while it stands, nothing is done.
    assert_eq!(table.asks(|player, here| player.set_going(here, true)), []);
    assert_eq!(table.asks(|player, here| player.set_going(here, false)), [Do::Pause]);
    assert_eq!(table.asks(|player, here| player.set_going(here, false)), []);
}

#[test]
fn a_song_paused_while_it_is_opened_stays_paused_whoever_plays_it() {
    let mut table = Table::new(2);
    let asked = table.press_song(0, 0.0);
    assert_eq!(table.asks(Player::press_play), [Do::Pause]);
    table.engine_plays(asked);
    assert_eq!((table.sign(), table.shown()["opening"].clone()), ("play".to_string(), json!(false)));

    let mut table = Table::new(2);
    let asked = table.press_song(0, 0.0);
    table.asks(Player::press_play);
    table.asks(|player, here| player.answered(here, asked, &json!({"then": "web", "play": 1})));
    assert_eq!((table.sign(), table.shown()["other"]["on"].clone(), table.shown()["other"]["song"].clone()), ("play".to_string(), json!(false), json!("s-1")));
}

#[test]
fn play_starts_the_queue_and_starts_a_song_that_is_over_once_more() {
    let mut table = Table::new(0);
    assert_eq!(table.asks(Player::press_play), []);
    table.queue.add(&json!([song(1)]), false).unwrap();
    assert_eq!(table.asks(Player::press_play), [Do::First]);
    // The last song ended, and the queue stops.
    let mut table = Table::playing(1);
    assert_eq!(table.look(&table.deck("ended", 100.0)), [Do::Ended]);
    assert_eq!(table.change(|queue| queue.ended()), []);
    assert_eq!((table.sign(), table.shown()["can_jump"].clone()), ("play".to_string(), json!(false)));
    let todo = bare(table.asks(Player::press_play));
    table.asked(&todo, "s-1", 0.0);
}

#[test]
fn a_jump_goes_to_whoever_has_the_song_and_never_past_its_ends() {
    let mut table = Table::playing(2);
    table.look(&table.deck("playing", 10.0));
    assert_eq!(table.asks(|player, here| player.jump(here, 61.5)), [Do::Jump(61.5)]);
    assert_eq!(table.shown()["at"], 61.5, "the time shows the new place at once");
    assert_eq!(table.asks(|player, here| player.jump(here, 5000.0)), [Do::Jump(100.4)]);
    assert_eq!(table.asks(|player, here| player.jump(here, -4.0)), [Do::Jump(0.0)]);
    for nowhere in [f64::NAN, f64::INFINITY] {
        assert_eq!(table.asks(|player, here| player.jump(here, nowhere)), []);
    }
    // While it is opened the engine is told too: the jump belongs to that play.
    let mut table = Table::new(2);
    let asked = table.press_song(0, 0.0);
    assert_eq!(table.asks(|player, here| player.jump(here, 77.0)), [Do::Jump(77.0)]);
    table.engine_plays(asked);
    assert_eq!(table.shown()["at"], 77.0);
    // With nothing in a player nothing jumps.
    let mut table = Table::new(2);
    assert_eq!(table.asks(|player, here| player.jump(here, 30.0)), []);
    assert_eq!(table.shown()["at"], 0.0);
}

#[test]
fn a_jump_made_before_a_song_is_asked_for_goes_with_it_and_not_with_another_one() {
    let mut table = Table::playing(5);
    table.change(|queue| queue.next());
    table.later(50).change(|queue| queue.next());
    assert_eq!(table.asks(|player, here| player.jump(here, 100.0)), []);
    assert_eq!((table.shown()["at"].clone(), table.shown()["length"].clone()), (json!(100.0), json!(300.0)));
    table.later(400);
    let todo = table.look(&Json::Null);
    let asked = table.asked(&todo, "s-3", 100.0);
    table.engine_plays(asked);
    // Now one that is jumped in and then skipped.
    table.change(|queue| queue.next());
    table.asks(|player, here| player.jump(here, 70.0));
    table.later(50).change(|queue| queue.next());
    table.later(400);
    let todo = table.look(&Json::Null);
    table.asked(&todo, "s-5", 0.0);
}

// ---- What the engine does by itself

#[test]
fn a_song_that_ends_has_the_queue_say_what_comes_next() {
    let mut table = Table::playing(2);
    assert_eq!(table.look(&table.deck("ended", 100.4)), [Do::Ended]);
    let todo = table.change(|queue| queue.ended());
    table.asked(&todo, "s-2", 0.0);
}

/// The engine is on a play that followed by itself: this song, in this state.
fn went_on(play: u64, id: &str, state: &str) -> Json {
    json!({"state": state, "play": play, "song": id, "follows": play - 1, "at": 1.0, "length": 200.0, "short": "FLAC 16/44.1", "exact": true, "mix": null})
}

#[test]
fn the_engine_goes_on_by_itself_and_the_queue_follows_without_a_stop() {
    let mut table = Table::playing(3);
    let deck = went_on(2, "s-2", "playing");
    assert_eq!(table.look(&deck), [Do::Followed]);
    let then = table.queue.followed();
    assert_eq!(bare(table.asks(|player, here| player.followed(here, then, &deck))), []);
    let shown = table.shown();
    assert_eq!((&shown["song"]["id"], &shown["sound"], &shown["play"], &shown["at"], &shown["goes"]), (&json!("s-2"), &json!("s-2"), &json!(2), &json!(1.0), &json!(true)));
    assert!(table.lines().ends_with(&["sound: played to its end".to_string(), "---- song: \"Song 2\" by Slowdive, FLAC 24/96.0".to_string()]));
    assert_eq!(table.look(&deck), []);
}

#[test]
fn a_song_that_was_over_between_two_looks_is_not_played_again() {
    let mut table = Table::playing(3);
    let deck = went_on(3, "s-3", "playing");
    assert_eq!(table.look(&deck), [Do::Followed]);
    let then = table.queue.followed();
    assert_eq!(table.asks(|player, here| player.followed(here, then, &deck)), [Do::Followed]);
    let then = table.queue.followed();
    assert_eq!(bare(table.asks(|player, here| player.followed(here, then, &deck))), []);
    assert_eq!((table.shown()["song"]["id"].clone(), table.shown()["sound"].clone(), table.shown()["play"].clone()), (json!("s-3"), json!("s-3"), json!(3)));
    assert_eq!(table.lines().iter().filter(|line| line.starts_with("---- song")).count(), 3);
}

#[test]
fn a_song_that_follows_but_is_not_for_the_engine_goes_to_the_other_player() {
    let mut table = Table::playing(3);
    let deck = went_on(2, "s-2", "declined");
    assert_eq!(table.look(&deck), [Do::Followed]);
    let then = table.queue.followed();
    let todo = bare(table.asks(|player, here| player.followed(here, then, &deck)));
    assert_eq!(todo, [Do::Started { play: OTHERS + 1, id: "s-2".to_string(), length: Some(200.0) }]);
    assert_eq!(table.shown()["other"], json!({"number": 1, "song": "s-2", "from": 0.0, "on": true, "jumps": 0, "to": 0.0}));
    assert_eq!((table.says(), table.shown()["says"]["stays"].clone()), ("The web player plays this one. Why is in Settings, under Log.".to_string(), json!(3000)));
}

#[test]
fn one_that_turns_out_later_not_to_be_for_the_engine_goes_there_too() {
    let mut table = Table::playing(2);
    assert_eq!(table.look(&went_on(2, "s-2", "opening")), [Do::Followed]);
    let then = table.queue.followed();
    table.asks(|player, here| player.followed(here, then, &went_on(2, "s-2", "opening")));
    assert_eq!(table.look(&went_on(2, "s-2", "declined")), [Do::Started { play: OTHERS + 1, id: "s-2".to_string(), length: Some(200.0) }]);
    let shown = table.shown();
    assert_eq!((&shown["other"]["song"], &shown["other"]["on"], &shown["goes"]), (&json!("s-2"), &json!(true), &json!(true)));
}

#[test]
fn when_the_queue_was_changed_in_a_songs_last_moments_the_queue_is_right() {
    let mut table = Table::playing(3);
    let deck = went_on(2, "s-2", "playing");
    assert_eq!(table.look(&deck), [Do::Followed]);
    // The song that followed was taken out meanwhile.
    table.queue.remove(1).unwrap();
    let then = table.queue.followed();
    let todo = bare(table.asks(|player, here| player.followed(here, then, &deck)));
    table.asked(&todo, "s-3", 0.0);

    // Or nothing follows any more.
    let mut table = Table::playing(2);
    assert_eq!(table.look(&deck), [Do::Followed]);
    table.queue.remove(1).unwrap();
    let then = table.queue.followed();
    assert_eq!(then, Then::Stop);
    assert_eq!(bare(table.asks(|player, here| player.followed(here, then, &deck))), [Do::Stop]);
    assert_eq!(table.sign(), "play");
}

#[test]
fn a_device_that_goes_away_has_the_other_player_go_on_from_there_and_the_song_is_not_counted_twice() {
    let mut table = Table::playing(2);
    table.look(&table.deck("playing", 41.0));
    let mut lost = table.deck("failed", 42.0);
    lost["device_lost"] = json!(true);
    assert_eq!(table.look(&lost), [Do::GoesOn, Do::Started { play: OTHERS + 1, id: "s-1".to_string(), length: Some(100.0) }], "it is the same play still");
    assert_eq!(table.shown()["other"], json!({"number": 1, "song": "s-1", "from": 42.0, "on": true, "jumps": 0, "to": 0.0}));
    assert_eq!((table.says(), table.shown()["says"]["stays"].clone(), table.sign()), ("The sound device went away or was changed. The web player plays the song on.".to_string(), json!(5000), "pause".to_string()));
    table.other("plays", 42.0);
    table.later(9000);
    assert_eq!(table.other("plays", 51.0), [Do::Heard { play: OTHERS + 1, seconds: 9.0 }]);
}

/// The engine keeps a paused song to itself where it can (`deck.rs`). Where it can't, the song is given over as it is.
#[test]
fn a_paused_song_whose_device_goes_away_does_not_start_to_play() {
    let mut table = Table::playing(2);
    table.look(&table.deck("playing", 41.0));
    table.asks(Player::press_play);
    table.look(&table.deck("paused", 42.0));
    let mut lost = table.deck("failed", 42.0);
    lost["device_lost"] = json!(true);
    table.look(&lost);
    let shown = table.shown();
    assert_eq!((&shown["goes"], &shown["at"], &shown["other"]["on"]), (&json!(false), &json!(42.0), &json!(false)));
    table.asks(Player::press_play);
    assert_eq!((table.shown()["goes"].clone(), table.shown()["other"]["on"].clone()), (json!(true), json!(true)));
}

#[test]
fn a_device_that_goes_away_in_a_pause_starts_nothing() {
    let mut table = Table::playing(2);
    table.look(&table.deck("playing", 41.0));
    assert_eq!(table.asks(Player::press_play), [Do::Pause]);
    table.look(&table.deck("paused", 42.0));
    let mut lost = table.deck("failed", 42.0);
    lost["device_lost"] = json!(true);
    table.look(&lost);
    assert_eq!((table.shown()["other"]["on"].clone(), table.shown()["at"].clone(), table.sign()), (json!(false), json!(42.0), "play".to_string()));
}

/// A speaker in another room (AirPlay). The song is not to come out of the computer instead.
#[test]
fn a_song_whose_speaker_goes_away_waits_at_its_place() {
    const SAYS: &str = "Kitchen doesn't answer. Press Play to try again, or choose another output.";
    let waits = |table: &Table, at: f64| {
        let shown = table.shown();
        assert_eq!((table.says().as_str(), &shown["says"]["stays"], table.sign().as_str()), (SAYS, &Json::Null, "play"));
        assert_eq!((&shown["at"], &shown["other"], &shown["opening"], &shown["song"]["id"]), (&json!(at), &Json::Null, &json!(false), &json!("s-1")));
    };
    let mut table = Table::playing(2);
    table.look(&table.deck("playing", 41.0));
    let mut lost = table.deck("failed", 42.0);
    (lost["device_lost"], lost["waits_for"]) = (json!(true), json!("Kitchen"));
    assert_eq!(table.look(&lost), []);
    waits(&table, 42.0);
    // Play tries again from there, and it is still gone.
    table.later(5000);
    let todo = bare(table.asks(Player::press_play));
    let asked = table.asked(&todo, "s-1", 42.0);
    assert_eq!(table.says(), "");
    assert_eq!(table.asks(|player, here| player.answered(here, asked, &json!({"then": "waits", "play": 2, "waits_for": "Kitchen", "said": ""}))), []);
    waits(&table, 42.0);
    assert!(table.lines().iter().any(|line| line == "sound: Kitchen can't be played to. The song waits at 0:42"), "{:?}", table.lines());
}

/// The engine went on by itself, and the speaker was gone by then.
#[test]
fn a_song_that_followed_and_broke_off_at_once_says_so() {
    let mut table = Table::playing(2);
    let mut next = json!({"state": "failed", "play": 2, "song": "s-2", "follows": 1, "at": 0.0, "length": null, "short": null, "exact": null, "mix": null, "device_lost": true, "waits_for": "Kitchen"});
    assert_eq!(table.look(&next), [Do::Followed]);
    let then = table.queue.followed();
    table.asks(|player, here| player.followed(here, then, &next));
    assert_eq!(table.look(&next), []);
    assert_eq!((table.says(), table.sign(), table.shown()["song"]["id"].clone()), ("Kitchen doesn't answer. Press Play to try again, or choose another output.".to_string(), "play".to_string(), json!("s-2")));
    // The song's own fault.
    let mut table = Table::playing(2);
    (next["device_lost"], next["waits_for"]) = (json!(false), Json::Null);
    table.look(&next);
    let then = table.queue.followed();
    table.asks(|player, here| player.followed(here, then, &next));
    table.look(&next);
    assert_eq!(table.says(), "The engine stopped playing this song. Why is in Settings, under Log.");
}

#[test]
fn a_song_that_breaks_off_says_so_and_play_starts_it_again() {
    let mut table = Table::playing(2);
    assert_eq!(table.look(&table.deck("failed", 42.0)), []);
    assert_eq!((table.says(), table.shown()["says"]["wrong"].clone(), table.sign()), ("The engine stopped playing this song. Why is in Settings, under Log.".to_string(), json!(true), "play".to_string()));
    let todo = bare(table.asks(Player::press_play));
    table.asked(&todo, "s-1", 0.0);
    assert_eq!(table.says(), "");
}

// ---- The other player

#[test]
fn a_song_the_engine_does_not_play_goes_to_the_other_player_with_the_jump_that_was_made() {
    let mut table = Table::new(2);
    let asked = table.press_song(0, 0.0);
    table.asks(|player, here| player.jump(here, 70.0));
    let todo = table.asks(|player, here| player.answered(here, asked, &json!({"then": "web", "play": 1})));
    assert_eq!(todo, [Do::Started { play: OTHERS + 1, id: "s-1".to_string(), length: Some(100.0) }]);
    let shown = table.shown();
    assert_eq!((&shown["other"]["from"], &shown["at"], &shown["by"], &shown["play"], &shown["signal"]["mode"]), (&json!(70.0), &json!(70.0), &json!("other"), &json!(OTHERS + 1), &json!("Web player")));
    // A later jump is one of its own.
    assert_eq!(table.asks(|player, here| player.jump(here, 97.0)), []);
    assert_eq!((table.shown()["other"]["jumps"].clone(), table.shown()["other"]["to"].clone(), table.shown()["at"].clone()), (json!(1), json!(97.0), json!(97.0)));
}

#[test]
fn that_the_other_player_plays_is_said_once_until_the_engine_has_played_one() {
    let web = json!({"then": "web", "play": 1});
    let mut table = Table::new(4);
    let mut says = Vec::new();
    for (at, engine) in [(0, false), (1, false), (2, true), (3, false)] {
        let asked = table.later(1000).press_song(at, 0.0);
        if engine {
            table.engine_plays(asked);
        } else {
            table.asks(|player, here| player.answered(here, asked, &web));
        }
        says.push(!table.says().is_empty());
    }
    assert_eq!(says, [true, false, false, true]);
}

#[test]
fn the_other_player_is_told_to_stop_and_to_go_on() {
    let mut table = Table::in_other(2);
    assert_eq!((table.sign(), table.shown()["moves"].clone()), ("pause".to_string(), json!(true)));
    assert_eq!(table.asks(Player::press_play), []);
    assert_eq!((table.shown()["other"]["on"].clone(), table.shown()["moves"].clone(), table.sign()), (json!(false), json!(false), "play".to_string()));
    // It says so itself after that, and a last word from before is not taken for more.
    table.other("plays", 1.0);
    assert_eq!((table.sign(), table.shown()["moves"].clone()), ("play".to_string(), json!(false)));
    table.asks(Player::press_play);
    assert_eq!((table.shown()["other"]["on"].clone(), table.shown()["other"]["number"].clone()), (json!(true), json!(1)));
    // Somebody else pauses it, such as the system.
    table.other("plays", 2.0);
    table.other("paused", 2.0);
    assert_eq!((table.shown()["other"]["on"].clone(), table.sign()), (json!(false), "play".to_string()));
}

#[test]
fn what_it_says_of_a_song_left_behind_is_not_followed() {
    let mut table = Table::in_other(3);
    table.change(|queue| queue.next());
    assert_eq!(table.shown()["other"]["number"], 2);
    let old = Said { number: 1, stands: "ended".to_string(), at: 100.0, length: Some(100.0), why: None };
    assert_eq!(table.asks(|player, here| player.other_says(here, &old)), []);
    assert_eq!((table.shown()["at"].clone(), table.sign()), (json!(0.0), "pause".to_string()));
}

#[test]
fn what_was_heard_of_it_is_told_and_a_jump_is_no_listening() {
    let mut table = Table::new(2);
    table.asks(|player, here| player.switch(here, false));
    let todo = table.change(|queue| queue.jump(0).unwrap());
    assert_eq!(todo, [Do::Started { play: OTHERS + 1, id: "s-1".to_string(), length: Some(100.0) }]);
    table.other("plays", 0.0);
    // Four seconds are played, and then a jump far ahead.
    for second in 1..=4 {
        assert_eq!(table.later(1000).other("plays", f64::from(second)), []);
    }
    table.asks(|player, here| player.jump(here, 60.0));
    table.later(100).other("jumped", 60.0);
    let told = table.later(1000).other("plays", 61.0);
    assert_eq!(told, [Do::Heard { play: OTHERS + 1, seconds: 5.0 }]);
    // A pause is no listening either. What is left is told when the song ends.
    table.asks(Player::press_play);
    table.later(60_000).other("paused", 61.0);
    table.asks(Player::press_play);
    table.later(100).other("plays", 61.0);
    table.later(2000).other("plays", 63.0);
    let todo = table.later(100).other("ended", 63.1);
    assert_eq!(todo.len(), 2);
    assert!(matches!(todo[0], Do::Heard { seconds, .. } if (seconds - 7.1).abs() < 0.01), "{todo:?}");
    assert_eq!(todo[1], Do::Ended);
    // It says so twice: the queue moves on once.
    assert_eq!(table.other("ended", 63.1), []);
}

#[test]
fn of_a_song_whose_length_nobody_knew_navidrome_hears_once_the_player_says_it() {
    let mut table = Table::new(1);
    let mut unknown = song(1);
    unknown.as_object_mut().unwrap().remove("seconds");
    table.queue.play(&json!([unknown]), 0).unwrap();
    table.asks(|player, here| player.switch(here, false));
    assert_eq!(table.change(|queue| queue.jump(0).unwrap()), []);
    let number = table.shown()["other"]["number"].as_u64().unwrap();
    let mut says = |stands: &str, at: f64| table.asks(|player, here| player.other_says(here, &Said { number, stands: stands.to_string(), at, length: Some(31.5), why: None }));
    assert_eq!(says("waits", 0.0), []);
    assert_eq!(says("plays", 0.0), [Do::Started { play: OTHERS + 1, id: "s-1".to_string(), length: Some(31.5) }]);
    assert_eq!(says("plays", 0.1), []);
}

#[test]
fn a_song_it_cant_play_says_why_and_is_looked_into() {
    let mut table = Table::in_other(2);
    let fails = |table: &mut Table| {
        let number = table.shown()["other"]["number"].as_u64().unwrap();
        table.asks(|player, here| player.other_says(here, &Said { number, stands: "failed".to_string(), at: 0.0, length: None, why: Some("the network failed".to_string()) }))
    };
    assert_eq!(fails(&mut table), [Do::LookAt { number: 1, id: "s-1".to_string() }]);
    assert_eq!((table.says(), table.sign()), ("This song did not play: the network failed. Press Play to try again, or Next.".to_string(), "play".to_string()));
    table.player.looked_at(1, false, "Navidrome could not be reached.");
    assert_eq!(table.says(), "This song could not be fetched. Navidrome could not be reached. Press Play to try again, or Next.");
    // Play tries it again, as a new play. What is learnt of the old one then is only written down.
    assert_eq!(bare(table.asks(Player::press_play)), [Do::Started { play: OTHERS + 2, id: "s-1".to_string(), length: Some(100.0) }]);
    table.player.looked_at(1, true, "200, audio/flac");
    assert_eq!(table.says(), "");
    let refused = Said { number: 2, stands: "refused".to_string(), at: 0.0, length: None, why: Some("NotAllowedError".to_string()) };
    assert_eq!(table.asks(|player, here| player.other_says(here, &refused)), []);
    assert_eq!((table.says(), table.sign()), ("The song could not start: NotAllowedError".to_string(), "play".to_string()));
}

#[test]
fn the_switch_has_the_other_of_the_two_play_from_then_on() {
    let mut table = Table::playing(3);
    // What goes starts again in the other player.
    let todo = bare(table.asks(|player, here| player.switch(here, false)));
    assert_eq!(todo, [Do::Stop, Do::Started { play: OTHERS + 1, id: "s-1".to_string(), length: Some(100.0) }]);
    assert_eq!((table.shown()["by"].clone(), table.shown()["engine"].clone()), (json!("other"), json!(false)));
    // What is paused there is let go of, so that Play starts it in the engine.
    table.other("plays", 0.0);
    table.asks(Player::press_play);
    assert_eq!(table.asks(|player, here| player.switch(here, true)), []);
    assert_eq!(table.shown()["other"], Json::Null);
    let todo = bare(table.later(1000).asks(Player::press_play));
    table.asked(&todo, "s-1", 0.0);
    // And a song the engine holds paused is stopped.
    table.asks(Player::press_play);
    assert_eq!(table.asks(|player, here| player.switch(here, false)), [Do::Stop]);
    assert_eq!(table.shown()["sound"], "");
}

/// AirPlay on the Mac: Joey, Dec 28, 2026, "There should be no gaps in playback when simply selecting the option."
#[test]
fn a_song_goes_over_to_the_other_player_and_back_at_its_place() {
    let mut table = Table::playing(3);
    table.look(&table.deck("playing", 41.0));
    let todo = bare(table.asks(|player, here| player.switch_at(here, false, 41.3)));
    assert_eq!(todo[..2], [Do::GoesOn, Do::Stop]);
    let shown = table.shown();
    assert_eq!((&shown["by"], &shown["at"], &shown["goes"], &shown["other"]["on"]), (&json!("other"), &json!(41.3), &json!(true), &json!(true)));
    table.other("plays", 50.0);
    let todo = bare(table.asks(|player, here| player.switch_at(here, true, 50.2)));
    assert_eq!(todo[0], Do::GoesOn);
    table.asked(&todo[1..], "s-1", 50.2);
    assert_eq!((table.shown()["other"].clone(), table.shown()["at"].clone()), (Json::Null, json!(50.2)));
}

#[test]
fn a_paused_song_keeps_its_place_and_stays_paused_on_the_way() {
    let mut table = Table::playing(3);
    table.look(&table.deck("playing", 97.0));
    table.asks(Player::press_play);
    table.asks(|player, here| player.switch_at(here, false, 97.0));
    let shown = table.shown();
    assert_eq!((&shown["at"], &shown["goes"], &shown["other"]), (&json!(97.0), &json!(false), &Json::Null));
    // And there and back again without a note played.
    table.asks(|player, here| player.switch_at(here, true, 97.0));
    table.asks(|player, here| player.switch_at(here, false, 97.0));
    assert_eq!((table.shown()["at"].clone(), table.shown()["goes"].clone()), (json!(97.0), json!(false)));
    table.later(1000).asks(Player::press_play);
    let shown = table.shown();
    assert_eq!((&shown["by"], &shown["at"], &shown["goes"]), (&json!("other"), &json!(97.0), &json!(true)));
}

/// One play, whoever plays it: what is heard in the second player comes to what was heard in the first (`listens.rs`).
#[test]
fn a_song_that_changes_players_part_way_is_one_play_and_what_is_heard_of_the_rest_is_told() {
    let goes_over = |table: &mut Table, lost: bool| {
        let mut deck = table.deck(if lost { "failed" } else { "playing" }, 12.0);
        deck["device_lost"] = json!(lost);
        let todo = table.look(&deck);
        if lost { todo } else { bare(table.asks(|player, here| player.switch_at(here, false, 12.0))) }
    };
    for lost in [true, false] {
        let mut table = Table::playing(2);
        let told = goes_over(&mut table, lost);
        let at = |what: &dyn Fn(&Do) -> bool| told.iter().position(what);
        assert!(at(&|one| *one == Do::GoesOn).is_some_and(|goes_on| at(&|one| matches!(one, Do::Started { .. })).is_some_and(|started| goes_on < started)), "{told:?}");
        let mut told = table.other("plays", 12.0);
        for second in 13..=100 {
            told.extend(table.later(1000).other("plays", f64::from(second)));
        }
        told.extend(table.other("ended", 100.0));
        assert!(told.contains(&Do::Heard { play: OTHERS + 1, seconds: 88.0 }), "{told:?}");
        // Played once more it is another play.
        let again = table.later(1000).asks(Player::press_play);
        assert!(!again.is_empty() && !again.contains(&Do::GoesOn), "{again:?}");
    }
}

#[test]
fn the_dial_says_the_same_for_both_where_both_are_as_loud() {
    let mut table = Table::playing(1);
    table.player.set_volume(66);
    let words = table.shown()["volume"]["words"].clone();
    assert_eq!(words, "-10.8 dB");
    table.player.other_goes_by_the_cube();
    table.asks(|player, here| player.switch_at(here, false, 3.0));
    assert_eq!(table.shown()["volume"]["words"], words);
    let mut today = Table::in_other(1);
    today.player.set_volume(66);
    assert_eq!(today.shown()["volume"]["words"], "-3.6 dB", "today's app is as it was");
}

// ---- The queue stops, and what is kept

/// Takes one song out after the other, until there is none.
fn takes_all_out(queue: &mut Queue) -> Then {
    while queue.len() > 1 {
        queue.remove(queue.len() - 1).unwrap();
    }
    queue.remove(0).unwrap()
}

#[test]
fn a_queue_that_stops_silences_whoever_plays() {
    let mut table = Table::playing(2);
    assert_eq!(table.change(takes_all_out), [Do::Stop]);
    let shown = table.shown();
    assert_eq!((&shown["song"], &shown["sound"], &shown["goes"], &shown["keys"]["play"]["can"]), (&Json::Null, &json!(""), &json!(false), &json!(false)));
    let mut table = Table::in_other(1);
    table.change(takes_all_out);
    assert_eq!(table.shown()["other"], Json::Null);
}

#[test]
fn a_song_that_was_not_answered_for_yet_does_not_start_after_a_stop() {
    let mut table = Table::new(2);
    let asked = table.press_song(0, 0.0);
    table.change(takes_all_out);
    table.asks(|player, here| player.answered(here, asked, &json!({"then": "web", "play": 1})));
    assert_eq!((table.shown()["other"].clone(), table.sign()), (Json::Null, "play".to_string()));
}

#[test]
fn when_the_sleep_timer_is_up_the_song_after_it_waits() {
    let mut table = Table::playing(3);
    table.queue.sleep(Some(0), 0).unwrap();
    assert_eq!(table.look(&table.deck("ended", 100.0)), [Do::Ended]);
    let before = table.queue.serial();
    let then = table.queue.ended();
    assert_eq!(table.asks(|player, here| player.took(here, then, before)), [Do::AskLoved]);
    let shown = table.shown();
    assert_eq!((&shown["song"]["id"], &shown["goes"], &shown["at"]), (&json!("s-2"), &json!(false), &json!(0.0)));
    let todo = bare(table.asks(Player::press_play));
    table.asked(&todo, "s-2", 0.0);
}

#[test]
fn the_place_is_kept_once_for_each_second_and_never_the_one_of_another_song() {
    let mut table = Table::playing(3);
    let keeps = |table: &mut Table| table.asks(|player, here| player.keeps(here)).map(|(id, _, seconds)| (id, seconds));
    table.look(&table.deck("playing", 61.2));
    assert_eq!(keeps(&mut table), Some(("s-1".to_string(), 61)));
    table.look(&table.deck("playing", 61.9));
    assert_eq!(keeps(&mut table), None);
    table.look(&table.deck("playing", 62.0));
    assert_eq!(keeps(&mut table), Some(("s-1".to_string(), 62)));
    // Another song is opened: nothing is kept until it plays.
    let asked = table.press_song(1, 0.0);
    assert_eq!(keeps(&mut table), None);
    table.engine_plays(asked);
    table.look(&table.deck("playing", 0.4));
    assert_eq!(keeps(&mut table), Some(("s-2".to_string(), 0)));
    table.look(&table.deck("ended", 200.0));
    assert_eq!(keeps(&mut table), None);
    // The other player's, once it has said something.
    let mut table = Table::in_other(1);
    table.other("plays", 7.7);
    assert_eq!(keeps(&mut table), Some(("s-1".to_string(), 7)));
    table.other("ended", 100.0);
    assert_eq!(keeps(&mut table), None);
}

#[test]
fn the_heart_can_be_pressed_once_at_a_time_and_only_with_a_line() {
    let mut table = Table::playing(1);
    let can = |table: &Table, up| table.player.shown(&Here { now: table.now, queue: &table.queue, reach: &|_| true }, up)["keys"]["love"]["can"] == true;
    assert!(can(&table, true) && !can(&table, false));
    table.player.loves(true);
    assert!(!can(&table, true));
    table.player.loves(false);
    table.queue.set_loved("s-1", true);
    assert_eq!(table.shown()["keys"]["love"]["sign"], "loved");
}

#[test]
fn how_loud_is_said_in_the_words_of_whoever_plays_and_a_line_said_twice_is_seen_twice() {
    let mut table = Table::playing(1);
    assert_eq!(table.player.set_volume(50), 50);
    assert_eq!(table.shown()["volume"], json!({"percent": 50, "words": "-18.1 dB"}));
    assert_eq!(table.player.set_volume(250), 100);
    let mut table = Table::in_other(1);
    table.player.set_volume(50);
    assert_eq!(table.shown()["volume"]["words"], "-6.0 dB");
    table.player.complains("no");
    let first = table.shown()["says"]["number"].as_u64().unwrap();
    table.player.complains("no");
    assert_eq!(table.shown()["says"]["number"], first + 1);
}

#[test]
fn the_record_keeps_its_newest_lines_and_hands_out_those_not_seen() {
    let mut player = Player::default();
    for n in 1..=450 {
        player.note(format!("line {n}"));
    }
    let all = player.lines(0);
    assert_eq!((all["lines"].as_array().unwrap().len(), &all["lines"][0], &all["upto"]), (400, &json!("line 51"), &json!(450)));
    assert_eq!(player.lines(448), json!({"lines": ["line 449", "line 450"], "upto": 450}));
}
