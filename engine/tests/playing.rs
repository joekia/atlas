//! The player with everything it works with: the engine on a pretend device, the queue, the store, and a pretend
//! Navidrome. What it decides is tested in `player.rs`. Here is whether it is done.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;
#[path = "common/table.rs"]
mod table;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::deck::Deck;
use audio_probe::mixing::Has;
use audio_probe::player::OTHERS;
use audio_probe::playing::Playing;
use audio_probe::queue::{Queue, Then};
use audio_probe::system::Press;
use common::{FakeNavidrome, Reply};
use serde_json::{Value as Json, json};
use table::*;

/// Takes one song out after the other, until there is none.
fn takes_all_out(queue: &mut Queue) -> Then {
    while queue.len() > 1 {
        queue.remove(queue.len() - 1).unwrap();
    }
    queue.remove(0).unwrap()
}

#[test]
fn songs_play_one_after_the_other_and_what_changes_is_told() {
    let navidrome = navidrome();
    let table = table(&navidrome, &["s-1", "s-2", "s-3"]);
    table.playing.start();
    let answer = table.jump(0);
    // The answer has the queue, as every change of it, and the player.
    assert_eq!((&answer["at"], &answer["songs"].as_array().unwrap().len()), (&json!(0), &3));
    assert_eq!((&answer["player"]["song"]["id"], &answer["player"]["goes"], &answer["player"]["opening"]), (&json!("s-1"), &json!(true), &json!(true)));
    table.until("the last song to be over", |shown| shown["song"]["id"] == "s-3" && shown["goes"] == false);
    assert_eq!(table.started().into_iter().map(|(_, song)| song).collect::<Vec<_>>(), ["s-1", "s-2", "s-3"]);
    assert!(table.app.lined.load(Ordering::SeqCst) >= 4, "each move of the queue has the next song fetched ahead");
    // Nobody pressed anything for the second song: the queue came with the news. Two threads can hand theirs over the wrong
    // way round, so each has a number of its own, and whoever listens drops the older.
    let news = table.app.news.lock().unwrap().clone();
    assert!(news.iter().any(|one| one["songs"].is_array() && one["at"] == 1 && one["player"]["song"]["id"] == "s-2"), "{news:?}");
    let turns: Vec<u64> = news.iter().map(|one| one["player"]["turn"].as_u64().unwrap()).collect();
    let numbers: std::collections::BTreeSet<u64> = turns.iter().copied().collect();
    assert!(numbers.len() == turns.len() && *numbers.first().unwrap() > answer["player"]["turn"].as_u64().unwrap(), "{turns:?}");
    // The engine's own lines are in the record too, between the player's.
    let lines = table.lines();
    assert!(lines.contains("---- song: \"S-1\" by Slowdive") && lines.contains("engine: FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect") && lines.contains("sound: played to its end"), "{lines}");
}

#[test]
fn a_song_shorter_than_the_time_between_two_looks_is_played_once() {
    // The engine is a song or more ahead of the queue then.
    let navidrome = navidrome();
    let table = table(&navidrome, &["s-1", "short-1", "s-3"]);
    table.playing.start();
    table.jump(0);
    table.until("the last song to be over", |shown| shown["song"]["id"] == "s-3" && shown["goes"] == false);
    assert_eq!(table.started().into_iter().map(|(_, song)| song).collect::<Vec<_>>(), ["s-1", "short-1", "s-3"]);
}

#[test]
fn a_song_pauses_goes_on_and_jumps_and_its_place_is_kept() {
    let navidrome = navidrome();
    let table = table(&navidrome, &["s-1", "s-2"]);
    table.speaker.held.store(true, Ordering::SeqCst);
    table.jump(0);
    table.until("the engine to play it", |shown| shown["opening"] == false && shown["goes"] == true);
    table.playing.look();
    let shown = table.shown();
    assert_eq!((&shown["signal"]["mode"], &shown["length"], &shown["moves"]), (&json!("Bit-perfect"), &json!(3.0), &json!(true)));
    let paused = table.playing.press(Press::Toggle).unwrap();
    assert_eq!((&paused["player"]["goes"], &paused["player"]["keys"]["play"]["words"], &paused["songs"]), (&json!(false), &json!("Play"), &Json::Null));
    table.playing.look();
    assert_eq!(table.shown()["goes"], false);
    assert_eq!(table.playing.press(Press::Jump(2.0)).unwrap()["player"]["at"], 2.0);
    assert_eq!(table.playing.step(-0.5)["player"]["at"], 1.5);
    assert_eq!(table.playing.press(Press::Play).unwrap()["player"]["goes"], true);
    let began = Instant::now();
    while table.app.queue(|queue| queue.position()) != 1 {
        assert!(began.elapsed() < Duration::from_secs(10), "the place is not kept");
        table.playing.look();
        thread::sleep(Duration::from_millis(5));
    }
    // From here on Previous starts the song before, and three seconds in it would start this one again.
    let answer = table.playing.press(Press::Next).unwrap();
    assert_eq!((&answer["at"], &answer["player"]["song"]["id"]), (&json!(1), &json!("s-2")));
    assert_eq!(table.playing.press(Press::Previous).unwrap()["at"], 0);
}

#[test]
fn a_song_is_heard_from_somewhere_in_it_and_what_was_lined_up_stays() {
    let navidrome = navidrome();
    let table = table(&navidrome, &["s-1", "s-2"]);
    table.speaker.held.store(true, Ordering::SeqCst);
    table.jump(0);
    let line = |answer: &Json| answer["songs"].as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" ");
    let answer = table.playing.hear(&song("s-5"), 2.0).unwrap();
    assert_eq!((line(&answer).as_str(), &answer["at"], &answer["player"]["at"], &answer["player"]["goes"]), ("s-1 s-5 s-2", &json!(1), &json!(2.0), &json!(true)));
    table.until("the engine to play it from there", |shown| shown["opening"] == false && shown["at"] == 2.0);
    // The one that plays is jumped in, and the queue stays as it is.
    let answer = table.playing.hear(&song("s-5"), 1.0).unwrap();
    assert_eq!((&answer["songs"], &answer["player"]["at"], &answer["player"]["opening"]), (&Json::Null, &json!(1.0), &json!(false)));
    // With an empty queue it is all there is, and what is no song is refused.
    table.playing.change(|queue| Ok(takes_all_out(queue))).unwrap();
    assert_eq!(line(&table.playing.hear(&song("s-1"), 1.0).unwrap()), "s-1");
    assert!(table.playing.hear(&json!("no song"), 1.0).is_err());
}

#[test]
fn what_the_engine_does_not_play_the_other_player_does_and_navidrome_hears_of_it() {
    let navidrome = navidrome();
    let table = table(&navidrome, &["x-1", "s-2"]);
    table.jump(0);
    let shown = table.until("the other player to have it", |shown| !shown["other"].is_null());
    assert_eq!((&shown["other"]["song"], &shown["by"], &shown["signal"]["mode"], &shown["goes"]), (&json!("x-1"), &json!("other"), &json!("Web player"), &json!(true)));
    assert!(table.app.news.lock().unwrap().iter().any(|one| one["player"]["other"]["song"] == "x-1"), "nobody asked, so it is told");
    assert_eq!(table.started(), [(OTHERS + 1, "x-1".to_string())]);
    table.other("plays", 0.0);
    thread::sleep(Duration::from_millis(310));
    // It ends, and the queue goes on with a song for the engine.
    let answer = table.other("ended", 3.0);
    assert_eq!((&answer["at"], &answer["player"]["song"]["id"], &answer["player"]["other"], &answer["player"]["by"]), (&json!(1), &json!("s-2"), &Json::Null, &json!("engine")));
    // A device that can't be opened has the other player play too.
    table.speaker.refuses.store(true, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(310));
    table.jump(1);
    table.until("the other player to have the song", |shown| shown["other"]["song"] == "s-2");
}

#[test]
fn a_song_the_other_player_can_not_play_is_looked_into() {
    let navidrome = navidrome();
    let table = table(&navidrome, &["x-1", "gone"]);
    table.playing.switch(false);
    for (at, says) in [(0, "The song is here, but the player would not play it (no reason given). Press Play to try again, or Next."), (1, "This song could not be fetched.")] {
        table.jump(at);
        // The second one comes quickly after the first, and waits a moment.
        thread::sleep(Duration::from_millis(310));
        table.playing.look();
        let failed = table.other("failed", 0.0);
        assert_eq!(failed["player"]["says"]["words"], "This song did not play: no reason given. Press Play to try again, or Next.");
        table.until(says, |shown| shown["says"]["words"].as_str().unwrap().starts_with(says));
    }
}

#[test]
fn navidrome_is_asked_for_a_songs_heart_when_it_starts() {
    let navidrome = navidrome();
    let table = table(&navidrome, &["s-1", "s-2"]);
    table.speaker.held.store(true, Ordering::SeqCst);
    // The queue has s-2 as not loved, and Navidrome knows better.
    table.jump(1);
    table.until("its heart", |shown| shown["keys"]["love"]["sign"] == "loved");
    assert!(table.lines().contains("love: Navidrome says \"S-2\" is loved"));
}

#[test]
fn the_heart_is_navidromes_star_and_says_when_it_could_not_be_set() {
    let navidrome = navidrome();
    let table = table(&navidrome, &["s-1", "s-9"]);
    let stars = || navidrome.calls().iter().filter(|call| call.path.ends_with("star")).map(|call| format!("{} {}", call.path.trim_start_matches("/rest/"), call.param("id").unwrap())).collect::<Vec<_>>();
    let answer = table.playing.love().unwrap();
    assert_eq!((&answer["songs"][0]["loved"], &answer["player"]["keys"]["love"]["sign"], &answer["player"]["keys"]["love"]["can"]), (&json!(true), &json!("loved"), &json!(true)));
    // While Navidrome was asked the heart could not be pressed, and that was told.
    assert_eq!(table.app.news.lock().unwrap()[0]["player"]["keys"]["love"]["can"], false);
    assert_eq!(table.playing.love().unwrap()["songs"][0]["loved"], false);
    assert_eq!(stars(), ["star s-1", "unstar s-1"]);
    // One that is refused stays as it was, and the bar says why.
    table.app.queue(|queue| queue.jump(1)).unwrap();
    let answer = table.playing.love().unwrap();
    assert_eq!((&answer["songs"][1]["loved"], &answer["player"]["says"]["wrong"]), (&json!(false), &json!(true)));
    assert!(!answer["player"]["says"]["words"].as_str().unwrap().is_empty() && !answer.to_string().contains("sesame"), "{answer}");
    // Any song in a list, in the queue or not.
    assert_eq!(table.playing.love_song("s-1", true).unwrap()["songs"][0]["loved"], true);
    assert!(table.playing.love_song("s-7", true).is_ok());
    assert!(table.playing.love_song("s-9", true).is_err());
    // With nothing in the queue nothing is asked.
    table.playing.change(|queue| Ok(takes_all_out(queue))).unwrap();
    let before = stars().len();
    table.playing.love().unwrap();
    assert_eq!(stars().len(), before);
}

#[test]
fn the_keys_change_the_queue_and_how_loud_it_is() {
    let navidrome = navidrome();
    let table = table(&navidrome, &["s-1", "s-2", "s-3"]);
    let repeats: Vec<Json> = (0..3).map(|_| table.playing.repeat_on().unwrap()["repeat"].clone()).collect();
    assert_eq!(repeats, ["all", "one", "off"]);
    let answer = table.playing.shuffle_on().unwrap();
    assert_eq!((&answer["shuffle"], &answer["player"]["keys"]["shuffle"]["on"]), (&json!(true), &json!(true)));
    assert!(table.app.queue(|queue| queue.has_keys()), "Atlas was asked for the songs' keys");
    assert_eq!(table.playing.shuffle_on().unwrap()["shuffle"], false);
    let volume = |to: f64| table.playing.key("volume", Some(to)).unwrap()["player"]["volume"]["percent"].clone();
    assert_eq!([volume(40.4), volume(-3.0), volume(150.0)], [40, 0, 100]);
    assert_eq!(table.playing.loud(), 100);
    // By their names, as a page presses them.
    assert_eq!(table.playing.key("repeat", None).unwrap()["repeat"], "all");
    assert_eq!(table.playing.key("next", None).unwrap()["at"], 1);
    assert_eq!(table.playing.key("play", None).unwrap()["player"]["goes"], false);
    assert_eq!(table.playing.key("go", None).unwrap()["player"]["goes"], true);
    assert_eq!(table.playing.key("jump", Some(1.0)).unwrap()["player"]["at"], 1.0);
    assert_eq!(table.playing.key("step", Some(0.5)).unwrap()["player"]["at"], 1.5);
    assert_eq!(table.playing.key("stand", None).unwrap()["player"]["goes"], false);
    // The iPhone and the iPad say "pause", and a second one doesn't start it again.
    assert_eq!(table.playing.key("go", None).unwrap()["player"]["goes"], true);
    assert_eq!([(); 2].map(|()| table.playing.key("pause", None).unwrap()["player"]["goes"].clone()), [false, false]);
    assert_eq!(table.playing.key("previous", None).unwrap()["at"], 0);
    assert!(table.playing.key("jump", None).is_err() && table.playing.key("dance", None).is_err());
    // A change that is no good is refused, and nothing else happens.
    let lined = table.app.lined.load(Ordering::SeqCst);
    assert!(table.playing.change(|queue| queue.jump(9)).is_err());
    assert_eq!(table.app.lined.load(Ordering::SeqCst), lined);
    // The system's own controls: what comes of them is told.
    table.playing.pressed(Press::Repeat("all"));
    assert_eq!(table.app.news.lock().unwrap().last().unwrap()["repeat"], "all");
    // Songs that are lined up by themselves, and a look that found nothing to line up.
    assert!(table.playing.lines_up(|queue| queue.add(&json!([song("s-4")]), false).is_ok()));
    assert_eq!(table.app.news.lock().unwrap().last().unwrap()["songs"].as_array().unwrap().len(), 4);
    let told = table.app.news.lock().unwrap().len();
    assert!(!table.playing.lines_up(|_| false));
    assert_eq!(table.app.news.lock().unwrap().len(), told);
}

#[test]
fn nothing_is_told_while_nothing_changes_and_nobody_signed_in_is_no_trouble() {
    let navidrome = navidrome();
    let mut table = table(&navidrome, &["s-1"]);
    table.playing.told();
    table.playing.look();
    table.playing.look();
    assert_eq!(table.app.news.lock().unwrap().len(), 0);
    // Nobody is signed in: the engine can't be given a song.
    table.app.server = None;
    let deck = Arc::new(Deck::new(Box::new(|| Err("there is none".to_string()))));
    let playing = Playing::new(table.app.clone(), deck, mpsc::channel().0);
    let answer = playing.change(|queue| queue.jump(0)).unwrap();
    assert_eq!((&answer["player"]["by"], &answer["player"]["goes"]), (&json!("other"), &json!(true)));
    assert!(playing.love().is_err());
    // What no page has pressed is told, with the queue: it can be another one by then.
    playing.quiet();
    let quiet = table.app.news.lock().unwrap().last().unwrap().clone();
    assert_eq!((&quiet["player"]["sound"], &quiet["player"]["other"], &quiet["player"]["goes"]), (&json!(""), &Json::Null, &json!(false)));
    table.app.queue(|queue| queue.play(&json!([song("s-7")]), 0)).unwrap();
    playing.brought_back();
    let back = table.app.news.lock().unwrap().last().unwrap().clone();
    assert_eq!((&back["songs"][0]["id"], &back["player"]["song"]["id"], &back["player"]["goes"]), (&json!("s-7"), &json!("s-7"), &json!(false)));
}

#[test]
fn the_first_song_is_as_loud_as_the_last_run_was() {
    // Before anything looks at the engine and before the first song, as at a start. The engine turns the samples down for
    // that song, and says so.
    let navidrome = navidrome();
    let table = table(&navidrome, &["s-1"]);
    table.speaker.held.store(true, Ordering::SeqCst);
    table.playing.volume(46);
    table.playing.start();
    assert_eq!((table.playing.loud(), &table.shown()["volume"]["percent"]), (46, &json!(46)));
    table.jump(0);
    let shown = table.until("the engine to play it", |shown| shown["opening"] == false && shown["goes"] == true);
    assert_eq!(shown["volume"], json!({"percent": 46, "words": "-20.2 dB"}));
    table.playing.look();
    let lines = table.lines();
    assert!(lines.contains("the volume is at 46 percent: NOT bit-perfect while it is below full."), "{lines}");
}

/// Nothing can be fetched ahead and no songs come from Navidrome while the line is away. When the last song plays on through
/// that, they have to come before it is over.
#[test]
fn when_the_line_comes_back_the_songs_to_come_are_seen_to_again() {
    let (down, answers) = (Arc::new(AtomicBool::new(false)), library());
    let is_down = down.clone();
    let navidrome = FakeNavidrome::start_with_open_lines(move |call| if is_down.load(Ordering::SeqCst) { Reply::page(502, "text/plain", b"down") } else { answers(call) });
    let table = table(&navidrome, &["s-1"]);
    table.speaker.held.store(true, Ordering::SeqCst);
    table.jump(0);
    table.until("the song to play", |shown| shown["moves"] == true);
    let server = table.app.server.clone().unwrap();
    let lined = || {
        let _ = server.ping();
        table.playing.look();
        table.playing.look();
        table.app.lined.load(Ordering::SeqCst)
    };
    let before = lined();
    down.store(true, Ordering::SeqCst);
    assert_eq!((lined(), server.line().up), (before, false));
    down.store(false, Ordering::SeqCst);
    assert_eq!((lined(), server.line().up), (before + 1, true));
}
