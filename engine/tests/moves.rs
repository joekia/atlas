//! A song goes on on another output, from its place and without a gap (`Deck::move_there`). The outputs are pretend ones that take the music in
//! its own time. One is a speaker over AirPlay, which is heard two seconds after it was handed the music. Each frame of the song
//! says which one it is, so what is missing or comes twice shows.

#![cfg(feature = "navidrome")]

mod common;

use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::deck::Deck;
use audio_probe::play::{Feed, Offer, Output, Plan, Wire};
use common::*;
use serde_json::Value as Json;

const RATE: u32 = 44_100;

/// (when it was handed over, which output took it, which frame)
type Heard = Arc<Mutex<Vec<(Instant, &'static str, usize)>>>;

struct Pretend {
    name: &'static str,
    late: Duration,
    heard: Heard,
    running: Option<(Arc<AtomicBool>, thread::JoinHandle<()>)>,
}

impl Output for Pretend {
    fn name(&self) -> String {
        self.name.to_string()
    }
    fn offers(&self) -> Result<Vec<Offer>, String> {
        Ok(vec![Offer { channels: 2, min_rate: RATE, max_rate: RATE, wire: Wire::I16 }])
    }
    fn late(&self) -> Duration {
        self.late
    }
    fn start(&mut self, _plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.stop();
        // It takes a moment, as real ones do.
        thread::sleep(Duration::from_millis(120));
        feed.heard_after(self.late);
        let (stop, heard, name) = (Arc::new(AtomicBool::new(false)), self.heard.clone(), self.name);
        let stops = stop.clone();
        let takes = thread::spawn(move || {
            let (began, mut taken) = (Instant::now(), 0usize);
            while !stops.load(Ordering::SeqCst) {
                let due = (began.elapsed().as_secs_f64() * f64::from(RATE)) as usize;
                let mut block = vec![0i16; (due - taken).min(4096) * 2];
                taken += block.len() / 2;
                let now = Instant::now();
                feed.pull_i16(&mut block, now);
                let mut heard = heard.lock().unwrap();
                heard.extend(block.chunks(2).filter(|frame| frame[1] != 0).map(|frame| (now, name, frame_of(frame))));
                drop(heard);
                thread::sleep(Duration::from_millis(5));
            }
        });
        self.running = Some((stop, takes));
        Ok(Some(RATE))
    }
    fn stop(&mut self) {
        if let Some((stop, takes)) = self.running.take() {
            stop.store(true, Ordering::SeqCst);
            let _ = takes.join();
        }
    }
}

impl Drop for Pretend {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The left side counts to 30,000, and the right says how often it did, from 1.
fn frame_of(frame: &[i16]) -> usize {
    (frame[1] as usize - 1) * 30_000 + frame[0] as usize
}

struct Rig {
    deck: Deck,
    heard: Heard,
    chosen: Arc<Mutex<&'static str>>,
}

const LATE: Duration = Duration::from_secs(2);

fn rig() -> Rig {
    let (heard, chosen) = (Heard::default(), Arc::new(Mutex::new("Scarlett")));
    let (hears, chooses) = (heard.clone(), chosen.clone());
    let deck = Deck::new(Box::new(move || {
        let name = *chooses.lock().unwrap();
        let late = if name.ends_with("(AirPlay)") { LATE } else { Duration::ZERO };
        Ok((Box::new(Pretend { name, late, heard: hears.clone(), running: None }) as Box<dyn Output>, None))
    }));
    let samples: Vec<i32> = (0..30 * RATE as usize).flat_map(|frame| [(frame % 30_000) as i32, (frame / 30_000 + 1) as i32]).collect();
    let song = plain_flac(&samples, 2, 4096).0;
    let answer = deck.play("a song", Box::new(Cursor::new(song)), Arc::new(AtomicBool::new(false)));
    assert_eq!(answer["then"], "engine", "{answer}");
    Rig { deck, heard, chosen }
}

impl Rig {
    fn told(&self) -> Json {
        self.deck.told(0)
    }
    fn at(&self) -> f64 {
        self.told()["at"].as_f64().unwrap()
    }
    fn picks(&self, name: &'static str) {
        *self.chosen.lock().unwrap() = name;
        self.deck.move_there();
    }
    /// For so long the place that is shown goes on as the clock does, and the song counts as playing.
    fn goes_on_for(&self, seconds: f64) {
        let (began, from) = (Instant::now(), self.at());
        while began.elapsed().as_secs_f64() < seconds {
            let (told, by_the_clock) = (self.told(), from + began.elapsed().as_secs_f64());
            let at = told["at"].as_f64().unwrap();
            assert!((at - by_the_clock).abs() < 0.12 && told["state"] == "playing", "{at} is shown at {by_the_clock}, {}", told["state"]);
            thread::sleep(Duration::from_millis(4));
        }
    }
    /// What each output took, one after the other: its name, the first frame and when, the last and when.
    fn stretches(&self) -> Vec<(&'static str, usize, Instant, usize, Instant)> {
        let mut all: Vec<(&'static str, usize, Instant, usize, Instant)> = Vec::new();
        for name in ["Scarlett", "Speakers", "Kitchen (AirPlay)", "Bath (AirPlay)"] {
            let heard = self.heard.lock().unwrap();
            let mut last: Option<usize> = None;
            for (when, _, frame) in heard.iter().filter(|(_, theirs, _)| *theirs == name) {
                match all.last_mut().filter(|_| last.is_some_and(|last| last + 1 == *frame)) {
                    Some(stretch) => (stretch.3, stretch.4) = (*frame, *when),
                    None => all.push((name, *frame, *when, *frame, *when)),
                }
                last = Some(*frame);
            }
        }
        all.sort_by_key(|stretch| stretch.2);
        all
    }
}

/// How long the ear has nothing, or two at once, where a song goes from one output to the next, in seconds.
fn seam(from: Instant, to: Instant) -> f64 {
    if to > from { (to - from).as_secs_f64() } else { -(from - to).as_secs_f64() }
}

#[test]
fn to_a_speaker_and_back_no_sample_is_missing_and_there_is_no_gap() {
    let rig = rig();
    rig.goes_on_for(1.0);
    rig.picks("Kitchen (AirPlay)");
    rig.goes_on_for(6.0);
    let there = rig.stretches();
    assert_eq!(there.len(), 2, "{there:?}");
    let ((here, _, _, last, ended), (speaker, first, began, ..)) = (there[0], there[1]);
    assert_eq!((here, speaker, first), ("Scarlett", "Kitchen (AirPlay)", last + 1));
    let gap = seam(ended, began + LATE);
    println!("to the speaker: {:.0} ms", gap * 1000.0);
    assert!(gap.abs() < 0.06, "{gap}");

    // Back again: the speaker is hushed as this one begins.
    rig.picks("Speakers");
    rig.goes_on_for(3.0);
    let back = rig.stretches();
    assert_eq!(back.len(), 3, "{back:?}");
    let (name, first, began, ..) = back[2];
    // What was heard from the speaker then: what it had been handed two seconds before.
    let heard = rig.heard.lock().unwrap().iter().filter(|(when, name, _)| *name == "Kitchen (AirPlay)" && *when + LATE <= began).map(|(.., frame)| *frame).max().unwrap();
    let off = (first as f64 - heard as f64) / f64::from(RATE);
    println!("and back: {:.0} ms", off * 1000.0);
    assert!(name == "Speakers" && off.abs() < 0.06, "{off}");
    assert!(back[1].4 < began + Duration::from_millis(60), "the speaker is still played to");
}

#[test]
fn between_two_outputs_of_this_computer_too() {
    let rig = rig();
    rig.goes_on_for(1.0);
    rig.picks("Speakers");
    rig.goes_on_for(2.5);
    let all = rig.stretches();
    let ((_, _, _, last, ended), (name, first, began, ..)) = (all[0], all[1]);
    assert_eq!((all.len(), name, first), (2, "Speakers", last + 1), "{all:?}");
    assert!(seam(ended, began).abs() < 0.06, "{}", seam(ended, began));
}

#[test]
fn from_one_speaker_to_another() {
    let rig = rig();
    rig.goes_on_for(0.5);
    rig.picks("Kitchen (AirPlay)");
    rig.goes_on_for(5.0);
    rig.picks("Bath (AirPlay)");
    rig.goes_on_for(6.0);
    let all = rig.stretches();
    let ((_, _, _, last, ended), (name, first, began, ..)) = (all[1], all[2]);
    assert_eq!((all.len(), name, first), (3, "Bath (AirPlay)", last + 1), "{all:?}");
    assert!(seam(ended, began).abs() < 0.06, "{}", seam(ended, began));
}

#[test]
fn a_paused_song_stays_paused_at_its_place() {
    let rig = rig();
    rig.goes_on_for(1.5);
    rig.deck.pause();
    thread::sleep(Duration::from_millis(50));
    let (at, taken) = (rig.at(), rig.heard.lock().unwrap().len());
    rig.picks("Kitchen (AirPlay)");
    thread::sleep(Duration::from_millis(1200));
    assert_eq!((rig.told()["state"].as_str(), rig.heard.lock().unwrap().len()), (Some("paused"), taken));
    assert!((rig.at() - at).abs() < 0.05, "{} after {at}", rig.at());
    rig.deck.go_on();
    thread::sleep(Duration::from_millis(700));
    let all = rig.stretches();
    assert!(all.len() == 2 && all[1].0 == "Kitchen (AirPlay)", "{all:?}");
    let off = all[1].1 as f64 - (all[0].3 + 1) as f64;
    assert!(off.abs() / f64::from(RATE) < 0.05, "it goes on {off} frames further");
}

#[test]
fn a_pause_a_jump_and_a_stop_on_the_way_count_at_once() {
    for what in ["pause", "jump", "stop"] {
        let rig = rig();
        rig.goes_on_for(1.0);
        rig.picks("Kitchen (AirPlay)");
        // Both are open by now: one is heard, and the other has the music that comes two seconds later.
        rig.goes_on_for(1.5);
        let (at, pressed) = (rig.at(), Instant::now());
        match what {
            "pause" => rig.deck.pause(),
            "jump" => rig.deck.jump(20.0),
            _ => rig.deck.stop(),
        }
        thread::sleep(Duration::from_millis(900));
        let here = rig.stretches().into_iter().find(|stretch| stretch.0 == "Scarlett").unwrap();
        assert!(here.4 < pressed + Duration::from_millis(40), "{what}: it still plays here");
        match what {
            "pause" => {
                assert!(rig.told()["state"] == "paused" && (rig.at() - at).abs() < 0.05, "{} after {at}", rig.at());
                rig.deck.go_on();
                thread::sleep(Duration::from_millis(500));
                let on = *rig.stretches().last().unwrap();
                assert!(on.0 == "Kitchen (AirPlay)" && (on.1 as f64 / f64::from(RATE) - at).abs() < 0.08, "{on:?} after {at}");
            }
            "jump" => assert!(rig.stretches().last().is_some_and(|on| on.0 == "Kitchen (AirPlay)" && on.1 == 20 * RATE as usize), "{:?}", rig.stretches()),
            _ => assert!(rig.told()["state"] == "stopped" && (rig.at() - at).abs() < 0.05, "{}", rig.told()),
        }
    }
}

#[test]
fn as_loud_as_before_and_the_same_output_again_changes_nothing() {
    let rig = rig();
    rig.deck.set_volume(40);
    rig.goes_on_for(1.0);
    rig.picks("Scarlett");
    rig.goes_on_for(1.5);
    let told = rig.told();
    rig.picks("Kitchen (AirPlay)");
    rig.goes_on_for(5.0);
    assert_eq!((&rig.told()["volume"], &rig.told()["db"], &rig.told()["play"]), (&told["volume"], &told["db"], &told["play"]));
    assert!(rig.told()["readout"].as_str().unwrap().contains("Kitchen"), "{}", rig.told()["readout"]);
}

#[test]
fn the_end_of_a_song_is_not_cut_short_by_a_move_shortly_before_it() {
    let rig = rig();
    // Four seconds are left: 1.6 of them are still to come when the speaker is heard.
    rig.deck.jump(26.0);
    thread::sleep(Duration::from_millis(200));
    rig.picks("Kitchen (AirPlay)");
    thread::sleep(Duration::from_millis(4500));
    let all: Vec<_> = rig.stretches().into_iter().filter(|stretch| stretch.1 >= 26 * RATE as usize).collect();
    println!("{:?}", all.iter().map(|one| (one.0, one.1, one.3)).collect::<Vec<_>>());
    assert_eq!(all.last().unwrap().3, 30 * RATE as usize - 1);
    if all.len() == 2 {
        assert!(all[1].1 == all[0].3 + 1 && seam(all[0].4, all[1].2 + LATE).abs() < 0.06, "{all:?}");
    }
    assert_eq!(rig.told()["state"], "ended", "{}", rig.told());
}
