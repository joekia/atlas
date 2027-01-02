//! The engine's player, as the app drives it, against a pretend device: what reaches the device is compared
//! with the file sample for sample.

// The deck needs the JSON library, which is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::io::{Cursor, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::alone::Either;
use audio_probe::deck::{Deck, Devices, Follower, HEARD_EVERY, Mixes, Pair, Played};
use audio_probe::decode::Decoder;
use audio_probe::media::{Desk, PART, Patience};
use audio_probe::mix::{self, Blend, Hints, Reached, Stream};
use audio_probe::play::{Feed, Offer, Output, Plan, Wire};
use audio_probe::smart::Key;
use audio_probe::subsonic::Server;
use common::*;
use serde_json::{Value, json};

// ---- The pretend device

/// One time the device was opened: how, and every sample it was handed, back as the file's own numbers.
#[derive(Debug, Clone, PartialEq)]
struct Opened {
    plan: Plan,
    heard: Vec<i32>,
}

/// What the pretend devices of one test share: how they behave, and what they were handed.
#[derive(Clone)]
struct Rig {
    rates: Vec<u32>,
    /// The rate the device runs at before it is opened.
    before: Option<u32>,
    /// The rate the device says it runs at once opened. None: the rate it was asked for.
    reports: Option<Option<u32>>,
    /// Can't be opened, and why.
    refuses: Option<&'static str>,
    /// Goes away after this many samples.
    fails_after: Option<usize>,
    /// Goes away as soon as this is true, if it is the first one that was opened.
    gone: Arc<AtomicBool>,
    /// Says that its rate was changed after this many samples, though it was not, and stops: each time it has
    /// been started, for so many times.
    false_news: Option<(usize, u64)>,
    /// Is given back in a pause, and can't be had again after it: the first time it is opened.
    let_go: bool,
    /// While true the device asks for nothing: a device that is slower than the decoder.
    held: Arc<AtomicBool>,
    /// The device stops asking (`held`) once it has been handed this many samples. Not one that is opened after the first went
    /// away (`gone`).
    holds_at: Option<usize>,
    /// How long the device takes over each 256 frames, in millionths of a second, and from which sample on it takes
    /// as long as a real one does. This one takes a minute of music in a moment otherwise.
    pace: Arc<AtomicU64>,
    real_from: Arc<AtomicU64>,
    /// Asks for samples whether or not any are waiting, as a real device does.
    greedy: bool,
    /// While true, opening the device does not return: a device that takes its time.
    slow_to_open: Arc<AtomicBool>,
    /// True once the device is being opened.
    opening: Arc<AtomicBool>,
    /// What is to be told the person about the choice of device.
    note: Option<&'static str>,
    /// Once true, the system plays to another device: any that is made from then on is "Pretend Speakers".
    moved: Arc<AtomicBool>,
    /// The rates that other device has.
    others: Vec<u32>,
    /// How long the device says it takes until what it is handed is heard.
    late: Duration,
    opened: Arc<Mutex<Vec<Opened>>>,
    /// How many times a device was made.
    made: Arc<AtomicU64>,
    /// How many devices are open now.
    open_now: Arc<AtomicU64>,
}

/// These tests take a few seconds together. A player that waits for ever would hold them for ever, and a
/// test that never ends tells nobody anything: so after three minutes the whole run is ended as a failure.
fn watched() {
    static WATCH: std::sync::Once = std::sync::Once::new();
    WATCH.call_once(|| {
        thread::spawn(|| {
            thread::sleep(Duration::from_secs(180));
            eprintln!("the deck's tests have run for three minutes: something waits for ever");
            std::process::abort();
        });
    });
}

impl Rig {
    /// Two outputs that take floats at the usual rates, as the Mac shows a Scarlett.
    fn scarlett() -> Rig {
        watched();
        Rig {
            rates: vec![44_100, 48_000, 88_200, 96_000, 176_400, 192_000],
            before: Some(48_000),
            reports: None,
            refuses: None,
            fails_after: None,
            gone: Arc::default(),
            false_news: None,
            let_go: false,
            held: Arc::default(),
            holds_at: None,
            pace: Arc::default(),
            real_from: Arc::new(AtomicU64::new(u64::MAX)),
            greedy: false,
            slow_to_open: Arc::default(),
            opening: Arc::default(),
            note: None,
            moved: Arc::default(),
            others: vec![44_100, 48_000],
            late: Duration::ZERO,
            opened: Arc::default(),
            made: Arc::default(),
            open_now: Arc::default(),
        }
    }

    fn devices(&self) -> Devices {
        let rig = self.clone();
        Box::new(move || {
            rig.made.fetch_add(1, Ordering::SeqCst);
            let other = rig.moved.load(Ordering::SeqCst);
            Ok((Box::new(Pretend { rig: rig.clone(), other, running: None }) as Box<dyn Output>, rig.note.map(str::to_string)))
        })
    }

    fn deck(&self) -> Deck {
        Deck::new(self.devices())
    }

    /// From this sample on the device takes as long as a real one, and until then no time at all.
    fn hurry_to(&self, sample: usize) {
        self.real_from.store(sample as u64, Ordering::SeqCst);
        self.pace.store(0, Ordering::SeqCst);
    }

    /// How many samples the first device was handed.
    fn handed(&self) -> usize {
        self.opened.lock().unwrap()[0].heard.len()
    }

    fn opened(&self) -> Vec<Opened> {
        self.opened.lock().unwrap().clone()
    }
}

struct Pretend {
    rig: Rig,
    /// True for the other device: see `Rig::moved`.
    other: bool,
    running: Option<(Arc<AtomicBool>, thread::JoinHandle<()>, Arc<Feed>, usize)>,
}

impl Output for Pretend {
    fn name(&self) -> String {
        if self.other { "Pretend Speakers" } else { "Pretend Solo" }.to_string()
    }

    fn offers(&self) -> Result<Vec<Offer>, String> {
        let rates = if self.other { &self.rig.others } else { &self.rig.rates };
        Ok(rates.iter().map(|rate| Offer { channels: 2, min_rate: *rate, max_rate: *rate, wire: Wire::F32 }).collect())
    }

    fn rate_now(&self) -> Option<u32> {
        self.rig.before
    }

    fn moved(&self) -> bool {
        self.rig.moved.load(Ordering::SeqCst) != self.other
    }

    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.stop();
        if let Some(why) = self.rig.refuses {
            return Err(why.to_string());
        }
        let at = {
            let mut opened = self.rig.opened.lock().unwrap();
            opened.push(Opened { plan: *plan, heard: Vec::new() });
            opened.len() - 1
        };
        self.rig.opening.store(true, Ordering::SeqCst);
        while self.rig.slow_to_open.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(2));
        }
        feed.heard_after(self.rig.late);
        let (rig, other, stop) = (self.rig.clone(), self.other, Arc::new(AtomicBool::new(false)));
        let (stopped, theirs) = (stop.clone(), feed.clone());
        let (chunk, rate) = (usize::from(plan.device_channels) * 256, plan.rate);
        let device = thread::spawn(move || {
            let mut heard = 0;
            while !stopped.load(Ordering::SeqCst) {
                // A real device asks at the pace of the music. This one asks when what it wants is waiting,
                // or the end has been called, and not at all while it is held.
                // Whether the end has been called is looked at once, before asking: looked at again after,
                // an end called in between would read as "the end, and nothing came", and the device would
                // leave with the song still queued.
                let ending = feed.is_ending();
                if rig.let_go && at == 0 && feed.is_held() {
                    while feed.is_held() && !stopped.load(Ordering::SeqCst) {
                        thread::sleep(Duration::from_millis(1));
                    }
                    feed.give_away("the device could not be had again after the pause: another program has it".to_string());
                    return;
                }
                if at == 0 && rig.gone.load(Ordering::SeqCst) {
                    feed.fail("the device went away".to_string());
                    return;
                }
                if rig.held.load(Ordering::SeqCst) || (feed.waiting() < chunk && !ending && !rig.greedy) {
                    thread::yield_now();
                    continue;
                }
                let mut out = vec![9.0f32; chunk];
                let real = feed.pull_f32(&mut out, Instant::now());
                assert!(out[real..].iter().all(|sample| *sample == 0.0), "what is not music must be silence");
                let back = out[..real].iter().map(|sample| (f64::from(*sample) * 2_147_483_648.0) as i32);
                rig.opened.lock().unwrap()[at].heard.extend(back);
                let before = heard;
                heard += real;
                let pace = if heard as u64 >= rig.real_from.load(Ordering::SeqCst) { 5_800 } else { rig.pace.load(Ordering::SeqCst) };
                if pace > 0 {
                    thread::sleep(Duration::from_micros(pace));
                }
                if rig.fails_after.is_some_and(|limit| heard >= limit) {
                    feed.fail("the device went away".to_string());
                    return;
                }
                if rig.false_news.is_some_and(|(limit, times)| heard >= limit && (at as u64) < times) {
                    feed.rate_told(rate, Some(rate));
                    return;
                }
                if rig.holds_at.is_some_and(|limit| !other && before < limit && heard >= limit) && (at == 0 || !rig.gone.load(Ordering::SeqCst)) {
                    rig.held.store(true, Ordering::SeqCst);
                }
                // The device is done when the queue says the last sample is out. Silence at the end of a
                // song that is paused is not that.
                if feed.is_played_out() {
                    return;
                }
            }
        });
        self.rig.open_now.fetch_add(1, Ordering::SeqCst);
        self.running = Some((stop, device, theirs, at));
        Ok(self.rig.reports.unwrap_or(Some(plan.rate)))
    }

    fn stop(&mut self) {
        if let Some((stop, device, feed, at)) = self.running.take() {
            stop.store(true, Ordering::SeqCst);
            device.join().unwrap();
            self.rig.open_now.fetch_sub(1, Ordering::SeqCst);
            // A real device goes on asking for a moment while it is closed. Whatever is still queued then
            // is heard: after a song that was stopped, that must be nothing.
            let mut out = vec![9.0f32; 4096];
            loop {
                let real = feed.pull_f32(&mut out, Instant::now());
                if real == 0 {
                    break;
                }
                let back = out[..real].iter().map(|sample| (f64::from(*sample) * 2_147_483_648.0) as i32);
                self.rig.opened.lock().unwrap()[at].heard.extend(back);
            }
        }
    }
}

// ---- Songs

/// The 16-bit test file, a tenth of a second, and what a device with two outputs should be handed for it.
fn tone() -> (Vec<u8>, Vec<i32>) {
    (fixture_bytes("tone-16-44.flac"), left_justified(&signal(16, 2, 4_410)))
}

/// A FLAC file of nearly seven seconds and more than a megabyte: 16-bit, 44,100 Hz, two channels.
fn long() -> (Vec<u8>, Vec<i32>) {
    let samples = signal(16, 2, 300_000);
    let (file, _) = plain_flac(&samples, 2, 4096);
    (file, left_justified(&samples))
}

/// 16-bit samples as the decoder gives them: in the top bits of 32.
fn left_justified(samples: &[i32]) -> Vec<i32> {
    samples.iter().map(|sample| sample << 16).collect()
}

fn play(deck: &Deck, file: Vec<u8>) -> Value {
    deck.play("song", Box::new(Cursor::new(file)), Arc::default())
}

/// Waits until something is so, and gives up after ten seconds.
fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(10), "waited ten seconds for: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

/// Waits until the deck says a play stands as `state`.
fn until_state(deck: &Deck, play: u64, state: &str) {
    until(&format!("play {play} to be {state}"), || {
        let told = deck.told(0);
        told["play"] == play && told["state"] == state
    });
}

fn lines(deck: &Deck) -> Vec<String> {
    deck.told(0)["lines"].as_array().unwrap().iter().map(|line| line.as_str().unwrap().to_string()).collect()
}

const READOUT: &str = "FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect";
const RATES: &str = "engine: the device was at 48000 Hz before, was asked for 44100 Hz, and reports 44100 Hz now.";
const NO_GAPS: &str = "engine: played to its end. The device was never left waiting for samples: no gaps.";

// ---- Playing

#[test]
fn a_song_reaches_the_device_sample_for_sample_and_the_record_says_how_it_went() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    assert_eq!(deck.told(0), json!({"state": "idle", "play": 0, "song": "", "follows": null, "readout": null, "short": null, "exact": null, "corrected": null, "volume": 100, "db": 0.0, "device_lost": false, "waits_for": null, "at": null, "length": null, "jumpable": false, "mix": null, "lines": [], "upto": 0}));

    let (file, samples) = tone();
    assert_eq!(play(&deck, file), json!({"then": "engine", "play": 1, "said": READOUT, "bit_perfect": true, "paused": false}));
    until_state(&deck, 1, "ended");
    let opened = rig.opened();
    assert_eq!(opened.len(), 1);
    assert_eq!((opened[0].plan.rate, opened[0].plan.device_channels, opened[0].plan.wire), (44_100, 2, Wire::F32));
    assert!(opened[0].heard == samples, "the device was not handed the file's samples");
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0, "the device was left open after the song");
    assert_eq!(lines(&deck), [format!("engine: {READOUT}"), RATES.to_string(), NO_GAPS.to_string()]);
    assert_eq!(deck.told(0)["readout"], Value::Null);
}

#[test]
fn a_long_song_comes_through_whole_and_says_it_plays_while_it_does() {
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    let (file, samples) = long();
    assert_eq!(play(&deck, file)["then"], "engine");
    // The device takes nothing yet, so the song is still playing.
    let length = 300_000.0 / 44_100.0;
    assert_eq!(
        deck.told(0),
        json!({"state": "playing", "play": 1, "song": "song", "follows": null, "readout": READOUT, "short": "FLAC 16/44.1 \u{2192} Pretend Solo 44.1 kHz", "exact": true, "corrected": null, "volume": 100, "db": 0.0, "device_lost": false, "waits_for": null, "at": 0.0, "length": length, "jumpable": true, "mix": null, "lines": [format!("engine: {READOUT}"), RATES], "upto": 2})
    );
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples, "the device was not handed the file's samples");
    assert_eq!(lines(&deck).last().unwrap(), NO_GAPS);
}

/// Plays the long song until the device has some of it, then has the system play to another device.
fn moved_part_way(rig: &Rig, deck: &Deck, file: Vec<u8>) {
    assert_eq!(play(deck, file)["then"], "engine");
    moves_on(rig);
}

fn moves_on(rig: &Rig) {
    until("the device to have some of the song", || rig.held.load(Ordering::SeqCst));
    // Where the music goes is looked at every half second.
    thread::sleep(Duration::from_millis(600));
    rig.moved.store(true, Ordering::SeqCst);
    rig.held.store(false, Ordering::SeqCst);
}

#[test]
fn a_song_goes_on_at_the_next_sample_when_the_system_plays_to_another_device() {
    let mut rig = Rig::scarlett();
    rig.holds_at = Some(20_000);
    let deck = rig.deck();
    let (file, samples) = long();
    moved_part_way(&rig, &deck, file);
    until_state(&deck, 1, "ended");
    let opened = rig.opened();
    assert_eq!(opened.len(), 2, "one device after the other");
    assert!(opened[0].heard.len() >= 20_000 && opened[1].heard.len() > 100_000, "each has its part of the song");
    assert!([&opened[0].heard[..], &opened[1].heard[..]].concat() == samples, "a sample was lost or given twice");
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0);
    let lines = lines(&deck);
    assert_eq!(lines[2..4], ["engine: The system's sound output is Pretend Speakers now. The song goes on there.", "engine: FLAC 16/44.1 -> Pretend Speakers 44100 Hz, bit-perfect"]);
    // The one stop there was is this test's own, on the first device. The move itself is no gap.
    assert!(lines[4].starts_with("engine: played to its end. The device stopped asking for samples once") && !lines[4].contains("gap"), "{}", lines[4]);
}

/// A song at this rate, as the engine makes it.
fn at_rate(file: &[u8], rate: u32) -> Vec<i32> {
    let source = audio_probe::source::jumpable(Box::new(Cursor::new(file.to_vec()))).unwrap_or_else(|_| panic!("it has a length"));
    let mut song = Stream::new(Decoder::open(source, None).unwrap()).at_rate(rate).unwrap();
    let (mut all, mut block) = (Vec::new(), Vec::new());
    while song.next_block(&mut block).unwrap() {
        all.extend_from_slice(&block);
    }
    all
}

/// From the Scarlett to AirPods and back (Joey, Dec 24). It is one play all along.
#[test]
fn a_song_goes_on_from_its_place_on_a_device_that_needs_another_rate_and_back_at_its_own() {
    let mut rig = Rig::scarlett();
    (rig.holds_at, rig.others) = (Some(20_000), vec![24_000, 48_000]);
    let deck = rig.deck();
    let heard: Arc<Mutex<Vec<Played>>> = Arc::default();
    let theirs = heard.clone();
    deck.tell_with(Box::new(move |played| theirs.lock().unwrap().push(played)));
    let (file, samples) = long();
    // Slow enough to have the system play to the first one again part way.
    rig.pace.store(2_000, Ordering::SeqCst);
    moved_part_way(&rig, &deck, file.clone());
    until("the other device to have some of it", || rig.opened().get(1).is_some_and(|there| there.heard.len() > 20_000));
    let told = deck.told(0);
    assert_eq!((&told["play"], &told["exact"]), (&json!(1), &json!(false)));
    assert_eq!(told["short"], "FLAC 16/44.1 \u{2192} Pretend Speakers 48 kHz. Not bit-perfect: the device does not run at 44.1 kHz.");
    rig.moved.store(false, Ordering::SeqCst);
    until("the first device again", || rig.opened().len() == 3);
    // That one stops asking at the same sample each time.
    until("it to have some of the rest", || rig.held.load(Ordering::SeqCst));
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");

    let opened = rig.opened();
    assert_eq!(opened.iter().map(|one| one.plan.rate).collect::<Vec<_>>(), [44_100, 48_000, 44_100]);
    let turned = at_rate(&file, 48_000);
    // How many frames a device was handed before the move is looked at a moment before it is closed.
    let there = opened[1].heard.len();
    let from = (0..turned.len() - there).step_by(2).find(|from| is_near(&opened[1].heard[..64], &turned[*from..from + 64])).expect("it is the song, at 48,000 Hz");
    assert!(is_near(&opened[1].heard, &turned[from..from + there]));
    let before = opened[0].heard.len();
    assert!((from as f64 / 96_000.0 - before as f64 / 88_200.0).abs() < 0.02, "{before} samples were heard, and it goes on at {from}");
    assert!(opened[2].heard.len() < samples.len() - before && samples.ends_with(&opened[2].heard), "it does not go on at its own rate");
    // One play, that began once, and all that was heard of it counted together.
    let heard = heard.lock().unwrap();
    assert_eq!(heard.iter().filter(|played| matches!(played, Played::Started { .. })).count(), 1);
    let seconds: Vec<f64> = heard.iter().filter_map(|played| if let Played::Heard { play: 1, seconds } = played { Some(*seconds) } else { None }).collect();
    assert!(seconds.is_sorted() && (seconds.last().unwrap() - 300_000.0 / 44_100.0).abs() < 0.05, "{seconds:?}");
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0);
}

#[test]
fn a_song_that_cant_be_moved_about_in_is_given_to_the_web_player_when_the_other_device_needs_another_rate() {
    let mut rig = Rig::scarlett();
    (rig.holds_at, rig.others) = (Some(20_000), vec![48_000]);
    let deck = rig.deck();
    assert_eq!(deck.play("song", Box::new(FrontToBack(Cursor::new(long().0))), Arc::default())["then"], "engine");
    moves_on(&rig);
    until_state(&deck, 1, "failed");
    assert_eq!(deck.told(0)["device_lost"], true);
    assert_eq!(lines(&deck).last().unwrap(), "engine: playing broke off: The system's sound output is Pretend Speakers now, which does not take this song as it is.");
    assert_eq!((rig.opened().len(), rig.open_now.load(Ordering::SeqCst)), (1, 0));
}

/// Over Bluetooth the sound comes a good while after the samples, and words light up as they are sung.
#[test]
fn the_place_in_a_song_is_the_one_that_is_heard() {
    let mut rig = Rig::scarlett();
    (rig.holds_at, rig.late) = (Some(100_000), Duration::from_millis(250));
    let deck = rig.deck();
    assert_eq!(play(&deck, long().0)["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    let handed = rig.handed();
    assert_eq!(place(&deck), handed - 22_050);
    // From a new place it counts on from there, and never from before it.
    deck.jump(3.0);
    assert_eq!(place(&deck), 3 * 88_200);
    deck.stop();
}

#[test]
fn each_song_asks_the_device_for_its_own_rate_and_a_mono_song_goes_to_both_outputs() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let songs = [("tone-16-44.flac", 44_100), ("tone-24-96.flac", 96_000), ("tone-24-48-mono.flac", 48_000)];
    for (number, (name, _)) in songs.iter().enumerate() {
        assert_eq!(play(&deck, fixture_bytes(name))["bit_perfect"], true);
        until_state(&deck, number as u64 + 1, "ended");
    }
    let opened = rig.opened();
    assert_eq!(opened.iter().map(|opened| opened.plan.rate).collect::<Vec<_>>(), songs.map(|(_, rate)| rate));
    let deep: Vec<i32> = signal(24, 2, 9_600).iter().map(|sample| sample << 8).collect();
    assert!(opened[1].heard == deep, "the 24-bit song was not handed over as it is in the file");
    let mono: Vec<i32> = signal(24, 1, 4_800).iter().flat_map(|sample| [sample << 8, sample << 8]).collect();
    assert!(opened[2].heard == mono, "the mono song was not handed to both outputs");
    let lines = lines(&deck);
    assert_eq!(lines[3], "engine: FLAC 24/96 -> Pretend Solo 96000 Hz, bit-perfect");
    assert_eq!(lines[4], "engine: the device was at 48000 Hz before, was asked for 96000 Hz, and reports 96000 Hz now.");
    assert_eq!(lines[6], "engine: FLAC 24/48 -> Pretend Solo 48000 Hz, bit-perfect (mono, sent to both outputs)");
}

#[test]
fn a_page_is_told_only_the_lines_it_has_not_seen() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    play(&deck, tone().0);
    until_state(&deck, 1, "ended");
    let all = deck.told(0);
    assert_eq!(all["upto"], 3);
    assert_eq!(deck.told(2)["lines"], json!([NO_GAPS]));
    assert_eq!(deck.told(3)["lines"], json!([]));
    assert_eq!(deck.told(3)["upto"], 3);
}

// ---- Stopping, and a newer song

#[test]
fn a_song_that_is_stopped_part_way_stops_at_once_and_the_next_one_plays_whole() {
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    let (file, samples) = long();
    assert_eq!(play(&deck, file)["then"], "engine");

    let began = Instant::now();
    deck.stop();
    until_state(&deck, 1, "stopped");
    assert!(began.elapsed() < Duration::from_secs(2), "a stop is not kept waiting for the device");
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0, "the device was left open after the stop");
    assert_eq!(lines(&deck).last().unwrap(), "engine: stopped.");
    assert!(rig.opened()[0].heard.len() < samples.len());

    // Stopping again, with nothing playing, changes nothing.
    deck.stop();
    rig.held.store(false, Ordering::SeqCst);
    let (file, samples) = tone();
    assert_eq!(play(&deck, file), json!({"then": "engine", "play": 2, "said": READOUT, "bit_perfect": true, "paused": false}));
    until_state(&deck, 2, "ended");
    let opened = rig.opened();
    assert_eq!(opened.len(), 2);
    assert!(opened[1].heard == samples, "the song after a stop was not handed over whole");
    // What was thrown away at the stop never reaches the device, and a stop is not a gap.
    assert_eq!(lines(&deck)[2..], ["engine: stopped.".to_string(), format!("engine: {READOUT}"), RATES.to_string(), NO_GAPS.to_string()]);
}

#[test]
fn a_newer_song_takes_the_place_of_the_one_that_plays() {
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    let (first, all_of_first) = long();
    assert_eq!(play(&deck, first)["play"], 1);
    let (second, samples) = tone();
    let began = Instant::now();
    assert_eq!(play(&deck, second), json!({"then": "engine", "play": 2, "said": READOUT, "bit_perfect": true, "paused": false}));
    assert!(began.elapsed() < Duration::from_secs(2), "the newer song does not wait for the older one's end");
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 2, "ended");
    let opened = rig.opened();
    assert_eq!(opened.len(), 2);
    assert!(opened[0].heard.len() < all_of_first.len());
    assert!(opened[1].heard == samples, "the newer song was not handed over whole");
    assert_eq!(lines(&deck)[2], "engine: stopped.");
}

#[test]
fn a_song_stopped_while_its_end_plays_out_is_stopped_and_not_ended() {
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    // A tenth of a second: all of it is queued at once, and the device has taken none of it.
    assert_eq!(play(&deck, tone().0)["then"], "engine");
    thread::sleep(Duration::from_millis(100));
    assert_eq!(deck.told(0)["state"], "playing");
    deck.stop();
    until_state(&deck, 1, "stopped");
    assert!(rig.opened()[0].heard.is_empty());
}

/// A reader that gives nothing until it is told to stop, like a song whose bytes do not come.
struct Waits(Arc<AtomicBool>);

impl Read for Waits {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        while !self.0.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(2));
        }
        Err(std::io::Error::other("The reading was stopped."))
    }
}

/// Says "no" to being moved about in: for the made-up readers that give no real song.
fn no_place() -> std::io::Result<u64> {
    Err(std::io::Error::other("this reader does not say how long the song is"))
}

impl Seek for Waits {
    fn seek(&mut self, _: SeekFrom) -> std::io::Result<u64> {
        no_place()
    }
}

#[test]
fn songs_passed_over_before_they_started_are_answered_nothing() {
    let rig = Rig::scarlett();
    let deck = Arc::new(rig.deck());
    // Two songs whose bytes do not come, each asked for while the one before is still being opened.
    let mut waiting = Vec::new();
    for number in 1..=2u64 {
        let (theirs, stop) = (deck.clone(), Arc::new(AtomicBool::new(false)));
        waiting.push(thread::spawn(move || theirs.play("song", Box::new(Waits(stop.clone())), stop)));
        until("the song to be asked for", || deck.told(0)["play"] == number || number == 2);
        thread::sleep(Duration::from_millis(20));
    }
    let (file, samples) = tone();
    assert_eq!(play(&deck, file), json!({"then": "engine", "play": 3, "said": READOUT, "bit_perfect": true, "paused": false}));
    for (number, waited) in waiting.into_iter().enumerate() {
        until("the older song to be answered", || waited.is_finished());
        assert_eq!(waited.join().unwrap(), json!({"then": "nothing", "play": number + 1, "said": "Another song was asked for meanwhile."}));
    }
    until_state(&deck, 3, "ended");
    // Only the song landed on opened the device, and nothing was said of the others.
    assert_eq!(rig.opened().len(), 1);
    assert!(rig.opened()[0].heard == samples);
    assert_eq!(lines(&deck).len(), 3);
}

#[test]
fn a_song_stopped_while_the_device_was_being_opened_does_not_play() {
    let rig = Rig::scarlett();
    rig.slow_to_open.store(true, Ordering::SeqCst);
    let deck = Arc::new(rig.deck());
    let asked = {
        let theirs = deck.clone();
        thread::spawn(move || play(&theirs, long().0))
    };
    until("the device to be opening", || rig.opening.load(Ordering::SeqCst));
    deck.stop();
    rig.slow_to_open.store(false, Ordering::SeqCst);
    assert_eq!(asked.join().unwrap(), json!({"then": "nothing", "play": 1, "said": "Another song was asked for meanwhile."}));
    assert_eq!(deck.told(0)["state"], "stopped");
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0, "the device was left open");
    assert!(rig.opened()[0].heard.is_empty(), "a song that was stopped before it started was heard");
    assert!(lines(&deck).is_empty());
}

/// A song that is stopped as soon as its first bytes are read: its reader goes on giving bytes all the same,
/// as the store's reader does while it has them in hand.
struct StoppedEarly {
    file: Cursor<Vec<u8>>,
    stop: Arc<AtomicBool>,
}

impl Read for StoppedEarly {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        self.stop.store(true, Ordering::SeqCst);
        self.file.read(out)
    }
}

impl Seek for StoppedEarly {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(to)
    }
}

#[test]
fn a_song_stopped_while_it_was_being_read_never_asks_for_the_device() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let stop = Arc::new(AtomicBool::new(false));
    let answer = deck.play("song", Box::new(StoppedEarly { file: Cursor::new(tone().0), stop: stop.clone() }), stop);
    assert_eq!(answer["then"], "nothing");
    assert_eq!(rig.made.load(Ordering::SeqCst), 0, "a device was made for a song that was already stopped");
    assert_eq!(deck.told(0)["state"], "stopped");
}

#[test]
fn a_song_passed_over_while_it_waited_its_turn_is_not_opened_at_all() {
    let rig = Rig::scarlett();
    let deck = Arc::new(rig.deck());
    // The first song holds the playing thread until the test lets it go: it does not look at its stop flag.
    let gate = Arc::new(AtomicBool::new(false));
    let first = {
        let (theirs, gate) = (deck.clone(), gate.clone());
        thread::spawn(move || theirs.play("song", Box::new(Waits(gate)), Arc::default()))
    };
    until("the first song to be opening", || deck.told(0)["state"] == "opening");
    // Two good songs are asked for meanwhile, one after the other.
    let mut later = Vec::new();
    for _ in 0..2 {
        let theirs = deck.clone();
        later.push(thread::spawn(move || play(&theirs, tone().0)));
        thread::sleep(Duration::from_millis(50));
    }
    gate.store(true, Ordering::SeqCst);
    assert_eq!(first.join().unwrap()["then"], "nothing");
    let third = later.pop().unwrap().join().unwrap();
    let second = later.pop().unwrap().join().unwrap();
    assert_eq!((&second["then"], &second["play"]), (&json!("nothing"), &json!(2)));
    assert_eq!((&third["then"], &third["play"]), (&json!("engine"), &json!(3)));
    until_state(&deck, 3, "ended");
    // The second song was a good one, and still no device was made for it.
    assert_eq!(rig.made.load(Ordering::SeqCst), 1);
    assert_eq!(lines(&deck).len(), 3);
}

// ---- Pause, and the place in the song

/// The place the deck says the song is at, in samples handed to a device with two outputs at 44,100 Hz.
fn place(deck: &Deck) -> usize {
    (deck.told(0)["at"].as_f64().unwrap() * 88_200.0).round() as usize
}

/// Plays the long song until the device has been handed 100,352 samples and asks for no more.
fn part_way(rig: &mut Rig) -> (Deck, Vec<i32>) {
    rig.holds_at = Some(100_000);
    let deck = rig.deck();
    let (file, samples) = long();
    assert_eq!(play(&deck, file)["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    until("the device to say what it heard", || rig.opened()[0].heard.len() == 100_352);
    (deck, samples)
}

#[test]
fn a_pause_gives_the_device_silence_and_the_music_goes_on_from_the_very_next_sample() {
    let mut rig = Rig::scarlett();
    let (deck, samples) = part_way(&mut rig);
    assert_eq!((deck.told(0)["state"].as_str(), place(&deck)), (Some("playing"), 100_352));

    deck.pause();
    // The device asks again, and goes on asking all through the pause. It is handed nothing.
    rig.held.store(false, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(150));
    assert_eq!(rig.opened()[0].heard.len(), 100_352, "the device was handed music in a pause");
    assert_eq!((deck.told(0)["state"].as_str(), place(&deck)), (Some("paused"), 100_352));
    assert_eq!(deck.told(0)["readout"], READOUT);
    // A second pause changes nothing.
    deck.pause();

    deck.go_on();
    assert_eq!(deck.told(0)["state"], "playing");
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples, "a sample was lost or given twice around the pause");
    // The silence of a pause was asked for: it is not a gap.
    assert_eq!(lines(&deck).last().unwrap(), NO_GAPS);
    assert_eq!((place(&deck), &deck.told(0)["length"]), (samples.len(), &json!(300_000.0 / 44_100.0)));
}

#[test]
fn a_device_that_was_given_back_in_a_pause_and_is_gone_is_asked_for_anew() {
    let mut rig = Rig::scarlett();
    rig.let_go = true;
    let (deck, samples) = part_way(&mut rig);
    deck.pause();
    rig.held.store(false, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(50));
    assert_eq!((deck.told(0)["state"].as_str(), place(&deck), rig.made.load(Ordering::SeqCst)), (Some("paused"), 100_352, 1));

    deck.go_on();
    // The second one stops asking at the same count of its own.
    until("the second device to stop asking", || rig.held.load(Ordering::SeqCst));
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    let opened = rig.opened();
    assert_eq!((opened.len(), rig.open_now.load(Ordering::SeqCst)), (2, 0));
    assert!([opened[0].heard.clone(), opened[1].heard.clone()].concat() == samples, "a sample was lost or given twice around the pause");
    assert!(lines(&deck).contains(&"engine: The device could not be had again after the pause: another program has it. It is asked for anew, and the song goes on.".to_string()), "{:?}", lines(&deck));
}

#[test]
fn a_song_paused_while_it_was_being_opened_starts_paused() {
    let rig = Rig::scarlett();
    rig.slow_to_open.store(true, Ordering::SeqCst);
    let deck = Arc::new(rig.deck());
    let asked = {
        let theirs = deck.clone();
        thread::spawn(move || play(&theirs, tone().0))
    };
    until("the device to be opening", || rig.opening.load(Ordering::SeqCst));
    deck.pause();
    rig.slow_to_open.store(false, Ordering::SeqCst);
    assert_eq!(asked.join().unwrap(), json!({"then": "engine", "play": 1, "said": READOUT, "bit_perfect": true, "paused": true}));
    thread::sleep(Duration::from_millis(100));
    assert!(rig.opened()[0].heard.is_empty(), "a song that was to start paused was heard");
    assert_eq!((deck.told(0)["state"].as_str(), place(&deck)), (Some("paused"), 0));
    deck.go_on();
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == tone().1);
}

#[test]
fn a_pause_is_waited_out_however_long_and_a_device_that_stops_asking_is_given_up() {
    // A deck that gives a device up after half a second with nothing taken. Less, and a busy machine
    // can take that long between two lines of this test.
    let mut rig = Rig::scarlett();
    rig.holds_at = Some(100_000);
    let deck = rig.deck().gives_up_after(Duration::from_millis(500));
    let (file, samples) = long();
    assert_eq!(play(&deck, file)["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    // Paused, with the queue full and the decoder waiting to put more in: three times as long.
    deck.pause();
    rig.held.store(false, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(deck.told(0)["state"], "paused");
    deck.go_on();
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples);

    // Paused while the song's end plays out: the same.
    rig.held.store(true, Ordering::SeqCst);
    assert_eq!(play(&deck, tone().0)["then"], "engine");
    deck.pause();
    rig.held.store(false, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(deck.told(0)["state"], "paused");
    deck.go_on();
    until_state(&deck, 2, "ended");

    // Not paused, and the device asks for nothing: given up, at a song's end and in its middle.
    rig.held.store(true, Ordering::SeqCst);
    for (number, file) in [(3, tone().0), (4, long().0)] {
        assert_eq!(play(&deck, file)["then"], "engine");
        until_state(&deck, number, "failed");
        assert_eq!(lines(&deck).last().unwrap(), "engine: playing broke off: The device stopped taking samples.");
        assert_eq!(deck.told(0)["device_lost"], true);
    }
}

#[test]
fn a_paused_song_is_stopped_at_once_and_its_place_is_kept() {
    let mut rig = Rig::scarlett();
    let (deck, _) = part_way(&mut rig);
    deck.pause();
    rig.held.store(false, Ordering::SeqCst);
    let began = Instant::now();
    deck.stop();
    until_state(&deck, 1, "stopped");
    assert!(began.elapsed() < Duration::from_secs(2));
    assert_eq!((place(&deck), rig.opened()[0].heard.len()), (100_352, 100_352));
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0);
    // Going on does not bring a stopped song back.
    deck.go_on();
    thread::sleep(Duration::from_millis(50));
    assert_eq!(deck.told(0)["state"], "stopped");
}

#[test]
fn a_pause_does_not_carry_over_to_the_next_song() {
    let mut rig = Rig::scarlett();
    let (deck, _) = part_way(&mut rig);
    deck.pause();
    rig.held.store(false, Ordering::SeqCst);
    rig.holds_at = None;
    let (file, samples) = tone();
    // A device made from here on does not stop asking.
    let deck = { drop(deck); rig.deck() };
    assert_eq!(play(&deck, long().0)["then"], "engine");
    deck.pause();
    assert_eq!(play(&deck, file.clone())["paused"], false);
    until_state(&deck, 2, "ended");
    assert!(rig.opened().last().unwrap().heard == samples);
    assert_eq!((place(&deck), &deck.told(0)["length"]), (samples.len(), &json!(0.1)));
    // A pause with nothing playing is not kept for the song after either.
    deck.pause();
    assert_eq!(deck.told(0)["state"], "ended");
    assert_eq!(play(&deck, file)["paused"], false);
    until_state(&deck, 3, "ended");
}

#[test]
fn the_place_and_length_of_the_song_before_are_not_said_of_the_next() {
    let rig = Rig::scarlett();
    let deck = Arc::new(rig.deck());
    play(&deck, tone().0);
    until_state(&deck, 1, "ended");
    assert_eq!((&deck.told(0)["at"], &deck.told(0)["length"]), (&json!(0.1), &json!(0.1)));
    // The next song, while its device is still being opened.
    rig.opening.store(false, Ordering::SeqCst);
    rig.slow_to_open.store(true, Ordering::SeqCst);
    let asked = {
        let theirs = deck.clone();
        thread::spawn(move || play(&theirs, long().0))
    };
    until("the device to be opening", || rig.opening.load(Ordering::SeqCst));
    let told = deck.told(0);
    assert_eq!((&told["play"], &told["state"], &told["at"], &told["length"]), (&json!(2), &json!("opening"), &Value::Null, &Value::Null));
    deck.stop();
    rig.slow_to_open.store(false, Ordering::SeqCst);
    asked.join().unwrap();
}

#[test]
fn a_pause_before_any_song_does_nothing() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    deck.pause();
    deck.go_on();
    assert_eq!(deck.told(0)["state"], "idle");
    assert_eq!(play(&deck, tone().0)["paused"], false);
    until_state(&deck, 1, "ended");
}

// ---- A jump

/// The seconds a frame of a 44,100 Hz song is at.
fn seconds(frame: usize) -> f64 {
    frame as f64 / 44_100.0
}

#[test]
fn the_last_jump_during_opening_wins_before_the_first_sample_even_after_resume() {
    let rig = Rig::scarlett();
    rig.slow_to_open.store(true, Ordering::SeqCst);
    let deck = Arc::new(rig.deck());
    let (file, samples) = long();
    let asked = {
        let deck = deck.clone();
        thread::spawn(move || deck.play_from("song", Box::new(Cursor::new(file)), Arc::default(), 1.0))
    };
    until("the device to be opening", || rig.opening.load(Ordering::SeqCst));
    deck.jump(2.0);
    deck.jump(3.0);
    rig.slow_to_open.store(false, Ordering::SeqCst);
    assert_eq!(asked.join().unwrap()["then"], "engine");
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples[264_600..], "the output should start at 3 seconds");
    assert_eq!(place(&deck), samples.len());
}

#[test]
fn a_jump_to_zero_during_opening_cancels_resume_and_preserves_pause() {
    let rig = Rig::scarlett();
    rig.slow_to_open.store(true, Ordering::SeqCst);
    let deck = Arc::new(rig.deck());
    let (file, samples) = tone();
    let asked = {
        let deck = deck.clone();
        thread::spawn(move || deck.play_from("song", Box::new(Cursor::new(file)), Arc::default(), 0.05))
    };
    until("the device to be opening", || rig.opening.load(Ordering::SeqCst));
    deck.pause();
    deck.jump(0.0);
    rig.slow_to_open.store(false, Ordering::SeqCst);
    assert_eq!(asked.join().unwrap()["paused"], true);
    assert_eq!(place(&deck), 0);
    assert!(rig.opened()[0].heard.is_empty());
    deck.go_on();
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples);
}

#[test]
fn a_jump_during_opening_does_not_follow_a_skipped_song() {
    let rig = Rig::scarlett();
    let deck = Arc::new(rig.deck());
    let stop = Arc::new(AtomicBool::new(false));
    let first = {
        let deck = deck.clone();
        thread::spawn(move || deck.play("first", Box::new(Waits(stop.clone())), stop))
    };
    until_state(&deck, 1, "opening");
    deck.jump(0.05);
    let (file, samples) = tone();
    assert_eq!(play(&deck, file)["then"], "engine");
    assert_eq!(first.join().unwrap()["then"], "nothing");
    until_state(&deck, 2, "ended");
    assert!(rig.opened()[0].heard == samples);
}

#[test]
fn a_jump_for_a_queued_request_survives_the_previous_reader_stopping() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    // The old reader keeps the playback thread busy until explicitly released.
    let gate = Arc::new(AtomicBool::new(false));
    let first = deck.request_play_from("first", Box::new(Waits(gate.clone())), Arc::default(), 0.0);
    until_state(&deck, 1, "opening");
    let (file, samples) = tone();
    let second = deck.request_play_from("second", Box::new(Cursor::new(file)), Arc::default(), 0.0);
    deck.jump(0.05);
    gate.store(true, Ordering::SeqCst);
    assert_eq!(first()["then"], "nothing");
    assert_eq!(second()["then"], "engine");
    until_state(&deck, 2, "ended");
    assert!(rig.opened()[0].heard == samples[4410..]);
}

#[test]
fn an_early_jump_on_a_forward_only_stream_keeps_the_audio_and_reports_why() {
    let rig = Rig::scarlett();
    rig.slow_to_open.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    let (file, samples) = tone();
    let answer = deck.request_play_from("song", Box::new(FrontToBack(Cursor::new(file))), Arc::default(), 0.0);
    until("the device to be opening", || rig.opening.load(Ordering::SeqCst));
    deck.jump(0.05);
    rig.slow_to_open.store(false, Ordering::SeqCst);
    assert_eq!(answer()["then"], "engine");
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples);
    assert!(lines(&deck).iter().any(|line| line.contains("no jump")));
}

#[test]
fn a_jump_goes_on_from_exactly_the_sample_asked_for_and_nothing_of_the_old_place_is_heard() {
    let mut rig = Rig::scarlett();
    let (deck, samples) = part_way(&mut rig);
    // The device has been handed 100,352 samples, and up to two seconds more are queued for it.
    deck.jump(3.0);
    // The place said is the new one at once.
    assert_eq!(place(&deck), 264_600);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    let heard = rig.opened()[0].heard.clone();
    assert!(heard[..100_352] == samples[..100_352]);
    assert!(heard[100_352..] == samples[264_600..], "after the jump the device was not handed the song from 3.0 s on");
    // The silence of a jump was asked for: no gap. And a jump is not damage.
    assert_eq!(lines(&deck)[2..], [NO_GAPS.to_string()]);
    assert_eq!(place(&deck), samples.len());

    // The next song is counted from its own start, not from where this one jumped to.
    rig.held.store(true, Ordering::SeqCst);
    let (file, samples) = tone();
    assert_eq!(play(&deck, file)["then"], "engine");
    assert_eq!(place(&deck), 0);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 2, "ended");
    assert_eq!(place(&deck), samples.len());
}

#[test]
fn a_jump_lands_on_the_sample_at_every_kind_of_place() {
    let (file, samples) = long();
    // The song's blocks are 4,096 frames long: the start, around the edges of blocks, in the middle of
    // one, far in, in the song's last block and on its last frame.
    for frame in [0, 1, 4_095, 4_096, 4_097, 10_000, 150_000, 250_001, 297_000, 299_999] {
        let rig = Rig::scarlett();
        rig.held.store(true, Ordering::SeqCst);
        let deck = rig.deck();
        assert_eq!(play(&deck, file.clone())["then"], "engine");
        deck.jump(seconds(frame));
        rig.held.store(false, Ordering::SeqCst);
        until_state(&deck, 1, "ended");
        assert!(rig.opened()[0].heard == samples[frame * 2..], "a jump to frame {frame} did not go on from there");
        assert_eq!(lines(&deck)[2..], [NO_GAPS.to_string()], "frame {frame}");
    }
}

#[test]
fn a_jump_in_a_wav_song_lands_on_the_sample_too() {
    let samples = signal(16, 2, 50_000);
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    assert_eq!(play(&deck, wav(&samples, 16, 44_100, 2))["then"], "engine");
    deck.jump(seconds(20_001));
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == left_justified(&samples)[40_002..]);
}

#[test]
fn a_jump_back_in_a_pause_stays_paused_and_goes_on_from_there() {
    let mut rig = Rig::scarlett();
    let (deck, samples) = part_way(&mut rig);
    deck.pause();
    deck.jump(1.0);
    rig.held.store(false, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(150));
    assert_eq!(rig.opened()[0].heard.len(), 100_352, "the device was handed music in a pause");
    assert_eq!((deck.told(0)["state"].as_str(), place(&deck)), (Some("paused"), 88_200));
    deck.go_on();
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard[100_352..] == samples[88_200..]);
}

#[test]
fn only_the_last_of_two_jumps_is_heard() {
    let mut rig = Rig::scarlett();
    let (deck, samples) = part_way(&mut rig);
    deck.jump(1.0);
    deck.jump(5.0);
    assert_eq!(place(&deck), 441_000);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard[100_352..] == samples[441_000..], "something of the first jump's place was heard");
}

#[test]
fn a_jump_past_the_end_ends_the_song_and_one_to_a_place_before_the_start_goes_to_the_start() {
    let mut rig = Rig::scarlett();
    let (deck, samples) = part_way(&mut rig);
    deck.jump(-4.0);
    assert_eq!(deck.told(0)["at"], json!(0.0));
    // A place that is no number is the start too.
    deck.jump(f64::NAN);
    assert_eq!(deck.told(0)["at"], json!(0.0));
    deck.jump(1_000.0);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    assert_eq!(rig.opened()[0].heard.len(), 100_352);
    assert_eq!(place(&deck), samples.len());
    assert_eq!(lines(&deck)[2..], [NO_GAPS.to_string()]);
}

#[test]
fn a_jump_while_the_songs_end_plays_out_plays_from_there_again() {
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    let (file, samples) = tone();
    // A tenth of a second: all of it is decoded and queued, and the end is called.
    assert_eq!(play(&deck, file)["then"], "engine");
    thread::sleep(Duration::from_millis(100));
    deck.jump(0.05);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    let heard = rig.opened()[0].heard.clone();
    assert!(heard == samples[4_410..], "heard {} samples, the first {:?}; wanted {} from {:?}; lines {:?}", heard.len(), &heard[..4.min(heard.len())], samples.len() - 4_410, &samples[4_410..4_414], lines(&deck));
    // With no song playing a jump does nothing.
    deck.jump(0.0);
    thread::sleep(Duration::from_millis(50));
    assert_eq!((deck.told(0)["state"].as_str(), rig.opened().len()), (Some("ended"), 1));
}

#[test]
fn damage_after_a_jump_is_still_found_and_said() {
    let (mut file, _) = long();
    let late = file.len() / 4 * 3;
    file[late] ^= 0x55;
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    assert_eq!(play(&deck, file)["then"], "engine");
    deck.jump(3.0);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    let damaged = "engine: this song did not decode cleanly, so what was played is not all of it or not all right.";
    assert_eq!(lines(&deck)[2], damaged);

    // And damage that was decoded before the jump is not forgotten by it. This is in the song's first
    // second, which is queued before the device takes anything.
    let (mut file, _) = long();
    let early = file.len() / 8;
    file[early] ^= 0x55;
    assert_eq!(play(&deck, file)["then"], "engine");
    rig.held.store(true, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(200));
    deck.jump(3.0);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 2, "ended");
    assert_eq!(lines(&deck)[6], damaged);
}

/// A song whose every other read is interrupted, as a read can be when a signal arrives.
struct Interrupted {
    file: Cursor<Vec<u8>>,
    next: bool,
}

impl Read for Interrupted {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        self.next = !self.next;
        if self.next {
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "interrupted"));
        }
        self.file.read(out)
    }
}

impl Seek for Interrupted {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(to)
    }
}

#[test]
fn an_interrupted_read_is_asked_again_and_is_not_a_failure_to_read_the_song() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let (file, samples) = long();
    assert_eq!(deck.play("song", Box::new(Interrupted { file: Cursor::new(file), next: false }), Arc::default())["then"], "engine");
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples, "a block was lost to an interrupted read");
    assert_eq!(lines(&deck)[2..], [NO_GAPS.to_string()]);
    // A file the decoder does not read is still said to be that, not a song that could not be read.
    let said = deck.play("song", Box::new(Interrupted { file: Cursor::new(noise(40_000, 301)), next: false }), Arc::default())["said"].as_str().unwrap().to_string();
    assert!(said.starts_with("Not played by the engine: This build's decoder does not read the song: "), "{said}");
}

/// A song whose reader can't be moved about in, as for a file whose length Navidrome does not say.
struct FrontToBack(Cursor<Vec<u8>>);

impl Read for FrontToBack {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(out)
    }
}

impl Seek for FrontToBack {
    fn seek(&mut self, _: SeekFrom) -> std::io::Result<u64> {
        no_place()
    }
}

#[test]
fn a_song_of_unknown_length_plays_whole_and_says_no_to_a_jump() {
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    let (mut file, samples) = long();
    // With a tag after its audio: read front to back, that is kept from the decoder as before.
    file.extend(id3v1_tag());
    assert_eq!(deck.play("song", Box::new(FrontToBack(Cursor::new(file))), Arc::default())["then"], "engine");
    deck.jump(3.0);
    assert_eq!(place(&deck), 0);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples);
    assert_eq!(
        lines(&deck)[2..],
        ["engine: no jump: this song is read front to back, because Navidrome does not say how long its file is.".to_string(), NO_GAPS.to_string()]
    );
    // Not being told the length is not a failure to read the song: a file the decoder does not read is
    // still said to be that.
    let said = deck.play("song", Box::new(FrontToBack(Cursor::new(noise(40_000, 301)))), Arc::default())["said"].as_str().unwrap().to_string();
    assert!(said.starts_with("Not played by the engine: This build's decoder does not read the song: "), "{said}");
}

// ---- The song after

/// Has these songs follow whatever plays, one each time the deck asks, and nothing after the last. Gives
/// the flags the songs were handed out with, in that order.
fn followed_by(deck: &Deck, songs: Vec<(&'static str, Vec<u8>)>) -> Arc<Mutex<Vec<Arc<AtomicBool>>>> {
    let flags: Arc<Mutex<Vec<Arc<AtomicBool>>>> = Arc::default();
    let (theirs, asked) = (flags.clone(), AtomicU64::new(0));
    deck.follow_with(Box::new(move |_| {
        let (name, file) = songs.get(asked.fetch_add(1, Ordering::SeqCst) as usize)?.clone();
        let stop = Arc::new(AtomicBool::new(false));
        theirs.lock().unwrap().push(stop.clone());
        Some(Follower { name: name.to_string(), reader: Box::new(Cursor::new(file)), stop, joined: false })
    }));
    flags
}

/// A second short song at 44,100 Hz, not the same as the tone: 2,000 frames.
fn short() -> (Vec<u8>, Vec<i32>) {
    let samples = signal(16, 2, 2_000);
    (plain_flac(&samples, 2, 500).0, left_justified(&samples))
}

/// What is told of the play now: its number, its song, the play it follows, and how it stands.
fn now(deck: &Deck) -> (u64, String, Option<u64>, String) {
    let told = deck.told(0);
    (told["play"].as_u64().unwrap(), told["song"].as_str().unwrap().to_string(), told["follows"].as_u64(), told["state"].as_str().unwrap().to_string())
}

#[test]
fn songs_of_one_rate_follow_each_other_with_nothing_between_them() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let ((a, first), (b, second)) = (tone(), short());
    followed_by(&deck, vec![("b", b), ("c", a.clone())]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(a)), Arc::default())["then"], "engine");
    until_state(&deck, 3, "ended");
    // One device, opened once, and handed the three songs end to end: no silence and no sample lost.
    let opened = rig.opened();
    assert_eq!(opened.len(), 1);
    assert!(opened[0].heard == [first.clone(), second.clone(), first.clone()].concat(), "the songs did not meet sample to sample");
    assert_eq!(now(&deck), (3, "c".to_string(), Some(2), "ended".to_string()));
    // The place is counted from each song's own start.
    assert_eq!((place(&deck), &deck.told(0)["length"]), (first.len(), &json!(0.1)));
    let short_readout = format!("engine: {READOUT}");
    assert_eq!(lines(&deck), [&short_readout, RATES, NO_GAPS, &short_readout, NO_GAPS, &short_readout, NO_GAPS]);
}

#[test]
fn a_device_that_is_chosen_another_way_is_asked_for_by_the_next_song() {
    let mut rig = Rig::scarlett();
    rig.holds_at = Some(20_000);
    let deck = rig.deck();
    let ((a, first), (b, second)) = (long(), short());
    followed_by(&deck, vec![("b", b.clone()), ("c", b)]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(a)), Arc::default())["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    deck.chosen_anew();
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 3, "ended");
    // The song that plays stays where it is. The next one opens the device anew, and the one after it follows on.
    let opened = rig.opened();
    assert_eq!((opened.len(), rig.made.load(Ordering::SeqCst)), (2, 2));
    assert!(opened[0].heard == first && opened[1].heard == [second.clone(), second].concat());
    assert_eq!(now(&deck), (3, "c".to_string(), Some(2), "ended".to_string()));
}

#[test]
fn what_is_told_changes_to_the_next_song_when_the_device_has_taken_the_last_sample_of_this_one() {
    let mut rig = Rig::scarlett();
    // The device stops asking 960 samples before the long song's end.
    rig.holds_at = Some(599_000);
    let deck = rig.deck();
    let ((a, first), (b, second)) = (long(), short());
    followed_by(&deck, vec![("b", b)]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(a)), Arc::default())["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    thread::sleep(Duration::from_millis(100));
    // The next song is queued behind this one by now. What is told is still this one.
    assert_eq!((now(&deck), place(&deck)), ((1, "a".to_string(), None, "playing".to_string()), 599_040));
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 2, "ended");
    // The length is the new song's.
    assert_eq!(deck.told(0)["length"], json!(2_000.0 / 44_100.0));
    assert!(rig.opened()[0].heard == [first, second.clone()].concat());
    assert_eq!((now(&deck), place(&deck)), ((2, "b".to_string(), Some(1), "ended".to_string()), second.len()));
}

#[test]
fn a_song_at_another_rate_starts_when_this_one_has_played_out_on_a_device_opened_anew() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    // The deck asks twice: when the first song's last block is queued, and again when it has played out.
    followed_by(&deck, vec![("b", fixture_bytes("tone-24-96.flac")), ("b", fixture_bytes("tone-24-96.flac"))]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    until_state(&deck, 2, "ended");
    let opened = rig.opened();
    assert_eq!(opened.iter().map(|opened| opened.plan.rate).collect::<Vec<_>>(), [44_100, 96_000]);
    assert!(opened[0].heard == tone().1);
    let deep: Vec<i32> = signal(24, 2, 9_600).iter().map(|sample| sample << 8).collect();
    assert!(opened[1].heard == deep);
    assert_eq!(now(&deck), (2, "b".to_string(), Some(1), "ended".to_string()));
    assert_eq!(lines(&deck)[2..5], [NO_GAPS, "engine: FLAC 24/96 -> Pretend Solo 96000 Hz, bit-perfect", "engine: the device was at 48000 Hz before, was asked for 96000 Hz, and reports 96000 Hz now."]);
}

#[test]
fn a_song_the_engine_does_not_play_is_told_as_the_one_that_follows_and_declined() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    followed_by(&deck, vec![("b", noise(40_000, 301)), ("b", noise(40_000, 301))]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    until_state(&deck, 2, "declined");
    assert_eq!(now(&deck), (2, "b".to_string(), Some(1), "declined".to_string()));
    assert!(rig.opened()[0].heard == tone().1);
    let said = lines(&deck);
    // The first song is said to have ended, once, and the reason for the second is said once.
    assert_eq!(said[2], NO_GAPS);
    assert!(said[3].starts_with("engine: Not played by the engine: This build's decoder does not read the song: "), "{said:?}");
    assert_eq!(said.len(), 4);
}

#[test]
fn a_stop_lets_go_of_the_song_that_was_queued_behind_too() {
    let mut rig = Rig::scarlett();
    rig.holds_at = Some(599_000);
    let deck = rig.deck();
    let flags = followed_by(&deck, vec![("b", short().0)]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(long().0)), Arc::default())["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    until("the next song to be handed out", || flags.lock().unwrap().len() == 1);
    thread::sleep(Duration::from_millis(50));
    deck.stop();
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "stopped");
    assert_eq!(rig.opened()[0].heard.len(), 599_040, "something was heard after the stop");
    assert!(flags.lock().unwrap()[0].load(Ordering::SeqCst), "the song behind was not let go");
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0);
}

#[test]
fn a_song_that_followed_by_itself_is_stopped_paused_and_jumped_in_like_any_other() {
    let mut rig = Rig::scarlett();
    // The device stops asking a little way into the second song: 8,820 samples of the first, then some.
    rig.holds_at = Some(100_000);
    let deck = rig.deck();
    let (b, second) = long();
    followed_by(&deck, vec![("b", b)]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    until("the second song to be the one that plays", || now(&deck) == (2, "b".to_string(), Some(1), "playing".to_string()));
    assert_eq!(place(&deck), 100_352 - 8_820);
    deck.pause();
    assert_eq!(now(&deck).3, "paused");
    deck.go_on();
    deck.jump(3.0);
    assert_eq!(place(&deck), 264_600);
    rig.held.store(false, Ordering::SeqCst);
    until("the device to go on", || rig.opened()[0].heard.len() > 150_000);
    deck.stop();
    until_state(&deck, 2, "stopped");
    let heard = rig.opened()[0].heard.clone();
    assert!(heard[8_820..100_352] == second[..100_352 - 8_820]);
    assert!(heard[100_352..] == second[264_600..264_600 + heard.len() - 100_352], "the jump in the second song did not land");
    assert_eq!(lines(&deck).last().unwrap(), "engine: stopped.");
}

#[test]
fn a_jump_back_lets_go_of_the_song_queued_behind_and_it_is_asked_for_again_at_the_end() {
    let mut rig = Rig::scarlett();
    rig.holds_at = Some(599_000);
    let deck = rig.deck();
    let ((a, first), (b, second)) = (long(), short());
    let flags = followed_by(&deck, vec![("b", b.clone()), ("b", b)]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(a)), Arc::default())["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    until("the next song to be handed out", || flags.lock().unwrap().len() == 1);
    thread::sleep(Duration::from_millis(50));
    deck.jump(6.0);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 2, "ended");
    let heard = rig.opened()[0].heard.clone();
    assert!(heard == [&first[..599_040], &first[529_200..], &second[..]].concat(), "heard {} samples", heard.len());
    let flags = flags.lock().unwrap();
    assert_eq!((flags.len(), flags[0].load(Ordering::SeqCst), flags[1].load(Ordering::SeqCst)), (2, true, false));
}

#[test]
fn another_song_asked_for_takes_the_place_of_the_one_that_was_to_follow() {
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    let flags = followed_by(&deck, vec![("b", fixture_bytes("tone-24-96.flac"))]);
    // The tone is all queued, with its end called: the song after it is at another rate and waits.
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    thread::sleep(Duration::from_millis(100));
    let (file, samples) = short();
    assert_eq!(deck.play("c", Box::new(Cursor::new(file)), Arc::default())["then"], "engine");
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 2, "ended");
    assert_eq!(now(&deck), (2, "c".to_string(), None, "ended".to_string()));
    assert!(rig.opened().last().unwrap().heard == samples);
    // The song that was to follow was looked at, and let go: it never opened a device.
    assert!(flags.lock().unwrap().iter().all(|flag| flag.load(Ordering::SeqCst)));
    assert!(rig.opened().iter().all(|opened| opened.plan.rate == 44_100));
}

#[test]
fn a_song_that_followed_on_a_device_opened_anew_can_be_stopped() {
    let mut rig = Rig::scarlett();
    // The tone is shorter than this, so the first device plays it out. The second one stops asking.
    rig.holds_at = Some(10_000);
    let deck = rig.deck();
    followed_by(&deck, vec![("b", fixture_bytes("tone-24-96.flac")), ("b", fixture_bytes("tone-24-96.flac"))]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    until("the second device to stop asking", || rig.held.load(Ordering::SeqCst));
    assert_eq!(now(&deck), (2, "b".to_string(), Some(1), "playing".to_string()));
    deck.stop();
    until_state(&deck, 2, "stopped");
    assert_eq!(lines(&deck).last().unwrap(), "engine: stopped.");
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0);
}

#[test]
fn while_the_device_is_opened_anew_nothing_of_the_song_before_is_told() {
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    followed_by(&deck, vec![("b", fixture_bytes("tone-24-96.flac")), ("b", fixture_bytes("tone-24-96.flac"))]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    // The second device takes its time to open.
    rig.slow_to_open.store(true, Ordering::SeqCst);
    rig.held.store(false, Ordering::SeqCst);
    until("the second song to be opening", || now(&deck) == (2, "b".to_string(), Some(1), "opening".to_string()));
    let told = deck.told(0);
    assert_eq!((&told["at"], &told["length"], &told["readout"]), (&Value::Null, &Value::Null, &Value::Null));
    rig.slow_to_open.store(false, Ordering::SeqCst);
    until_state(&deck, 2, "ended");
}

#[test]
fn a_stop_that_comes_just_as_a_song_has_played_out_keeps_the_next_one_from_starting() {
    let rig = Rig::scarlett();
    let deck = Arc::new(rig.deck());
    let flags: Arc<Mutex<Vec<Arc<AtomicBool>>>> = Arc::default();
    let (theirs, weak) = (flags.clone(), Arc::downgrade(&deck));
    deck.follow_with(Box::new(move |_| {
        let stop = Arc::new(AtomicBool::new(false));
        let mut flags = theirs.lock().unwrap();
        flags.push(stop.clone());
        // The second time it is asked, the song has played out. The stop comes right then.
        if flags.len() == 2 {
            weak.upgrade().unwrap().stop();
        }
        Some(Follower { name: "b".to_string(), reader: Box::new(Cursor::new(fixture_bytes("tone-24-96.flac"))), stop, joined: false })
    }));
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    until("the next song to be let go", || flags.lock().unwrap().get(1).is_some_and(|flag| flag.load(Ordering::SeqCst)));
    thread::sleep(Duration::from_millis(100));
    assert_eq!(rig.opened().len(), 1, "the next song started after the stop");
    assert_eq!(now(&deck).0, 1);
}

// ---- What was heard

/// Keeps what the deck says was heard.
fn listening(deck: &Deck) -> Arc<Mutex<Vec<Played>>> {
    let heard: Arc<Mutex<Vec<Played>>> = Arc::default();
    let theirs = heard.clone();
    deck.tell_with(Box::new(move |played| theirs.lock().unwrap().push(played)));
    heard
}

fn started(play: u64, song: &str, length: f64) -> Played {
    Played::Started { play, song: song.to_string(), length: Some(length) }
}

/// So many samples of a play went to a device at 44,100 Hz with two outputs.
fn heard(play: u64, samples: u64) -> Played {
    Played::Heard { play, seconds: samples as f64 / 88_200.0 }
}

#[test]
fn a_song_played_whole_is_said_to_have_started_and_to_have_been_heard_whole() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let said = listening(&deck);
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    until_state(&deck, 1, "ended");
    assert_eq!(*said.lock().unwrap(), [started(1, "a", 0.1), heard(1, 8_820)]);
}

#[test]
fn what_was_heard_is_said_while_a_long_song_plays_and_not_only_at_its_end() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let said = listening(&deck);
    let (file, samples) = long();
    assert_eq!(deck.play("a", Box::new(Cursor::new(file)), Arc::default())["then"], "engine");
    until_state(&deck, 1, "ended");
    let said = said.lock().unwrap();
    assert_eq!((said.len(), &said[0], &said[2]), (3, &started(1, "a", samples.len() as f64 / 88_200.0), &heard(1, samples.len() as u64)));
    let Played::Heard { play: 1, seconds } = said[1] else { panic!("{said:?}") };
    assert!((HEARD_EVERY..samples.len() as f64 / 88_200.0).contains(&seconds), "{seconds}");
}

#[test]
fn a_jump_forward_is_not_heard_and_a_stop_says_how_much_was() {
    let mut rig = Rig::scarlett();
    rig.holds_at = Some(100_000);
    let deck = rig.deck();
    let said = listening(&deck);
    assert_eq!(deck.play("a", Box::new(Cursor::new(long().0)), Arc::default())["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    // From a little over a second in to six seconds in: the song's end is 70,800 samples from there.
    deck.jump(6.0);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    assert_eq!(said.lock().unwrap()[1..], [heard(1, 100_352 + 70_800)]);

    // A song that is stopped says how much of it went out.
    rig.held.store(false, Ordering::SeqCst);
    said.lock().unwrap().clear();
    assert_eq!(deck.play("b", Box::new(Cursor::new(long().0)), Arc::default())["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    deck.stop();
    until_state(&deck, 2, "stopped");
    assert_eq!(said.lock().unwrap()[1..], [heard(2, 100_352)]);
}

#[test]
fn each_song_that_follows_is_said_to_have_started_with_the_last_word_on_the_one_before_first() {
    // In the same queue to the device.
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let said = listening(&deck);
    followed_by(&deck, vec![("b", short().0), ("c", tone().0)]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    until_state(&deck, 3, "ended");
    // Each song's seconds are its own, not all that the device took.
    assert_eq!(
        *said.lock().unwrap(),
        [started(1, "a", 0.1), heard(1, 8_820), started(2, "b", 2_000.0 / 44_100.0), heard(2, 4_000), started(3, "c", 0.1), heard(3, 8_820)]
    );

    // On a device opened anew: 9,600 frames at 96,000 Hz.
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let said = listening(&deck);
    followed_by(&deck, vec![("b", fixture_bytes("tone-24-96.flac")), ("b", fixture_bytes("tone-24-96.flac"))]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    until_state(&deck, 2, "ended");
    assert_eq!(*said.lock().unwrap(), [started(1, "a", 0.1), heard(1, 8_820), started(2, "b", 0.1), Played::Heard { play: 2, seconds: 0.1 }]);
}

#[test]
fn a_song_the_engine_does_not_play_is_not_said_to_have_started() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let said = listening(&deck);
    assert_eq!(deck.play("a", Box::new(Cursor::new(noise(40_000, 301))), Arc::default())["then"], "web");
    assert_eq!(*said.lock().unwrap(), []);
}

// ---- Songs the engine does not play

/// What the engine answers for a song it leaves to the web player, and that it opened no device for it.
fn declined(rig: &Rig, file: Vec<u8>) -> String {
    let deck = rig.deck();
    let answer = play(&deck, file);
    assert_eq!((&answer["then"], &answer["play"]), (&json!("web"), &json!(1)));
    assert_eq!(deck.told(0)["state"], "declined");
    assert!(rig.opened().is_empty(), "a song the engine does not play must not open the device");
    let said = answer["said"].as_str().unwrap().to_string();
    assert_eq!(lines(&deck), [format!("engine: {said}")]);
    said
}

#[test]
fn a_kind_of_file_the_decoder_does_not_read_goes_to_the_web_player() {
    let rig = Rig::scarlett();
    let said = declined(&rig, noise(40_000, 301));
    assert!(said.starts_with("Not played by the engine: This build's decoder does not read the song: ") && said.ends_with(". The web player plays it."), "{said}");
    // The device was not even asked for.
    assert_eq!(rig.made.load(Ordering::SeqCst), 0);
}

/// AirPods only run at 48 kHz (Joey, Dec 24: "the web player doesn't mix songs? Can we fix that?").
#[test]
fn songs_whose_rate_the_device_does_not_have_play_at_the_nearest_one_after_another_and_say_so() {
    let mut rig = Rig::scarlett();
    rig.rates = vec![24_000, 48_000];
    let deck = rig.deck();
    let ((first, _), deep) = (long(), fixture_bytes("tone-24-96.flac"));
    let own = signal(16, 2, 9_000);
    followed_by(&deck, vec![("deep", deep.clone()), ("own", wav(&own, 16, 48_000, 2))]);
    let answer = play(&deck, first.clone());
    assert_eq!((&answer["then"], &answer["bit_perfect"]), (&json!("engine"), &json!(false)));
    assert_eq!(answer["said"], "FLAC 16/44.1 -> Pretend Solo 48000 Hz, NOT bit-perfect: the device does not run at 44.1 kHz");
    until_state(&deck, 3, "ended");
    let opened = rig.opened();
    assert_eq!((opened.len(), opened[0].plan.rate), (1, 48_000), "all in one queue, with nothing between them");
    let all = [at_rate(&first, 48_000), at_rate(&deep, 48_000), left_justified(&own)].concat();
    assert!(is_near(&opened[0].heard, &all), "the songs are not whole");
    let lines = lines(&deck);
    assert!(lines.contains(&"engine: FLAC 24/96 -> Pretend Solo 48000 Hz, NOT bit-perfect: the device does not run at 96 kHz".to_string()));
    assert!(lines.contains(&"engine: WAV 16/48 -> Pretend Solo 48000 Hz, bit-perfect".to_string()), "a song that has the device's rate is left alone: {lines:?}");
}

#[test]
fn a_song_of_unknown_length_plays_whole_at_another_rate_too_and_a_jump_lands_where_it_should() {
    let mut rig = Rig::scarlett();
    rig.rates = vec![48_000];
    let deck = rig.deck();
    let file = long().0;
    let turned = at_rate(&file, 48_000);
    assert_eq!(deck.play("song", Box::new(FrontToBack(Cursor::new(file.clone()))), Arc::default())["then"], "engine");
    until_state(&deck, 1, "ended");
    assert!(is_near(&rig.opened()[0].heard, &turned));
    assert_eq!(deck.play_from("song", Box::new(Cursor::new(file)), Arc::default(), 4.0)["then"], "engine");
    until_state(&deck, 2, "ended");
    assert!(is_near(&rig.opened()[1].heard, &turned[4 * 96_000..]));
}

#[test]
fn a_device_that_cant_be_had_or_opened_leaves_the_song_to_the_web_player() {
    let mut rig = Rig::scarlett();
    rig.refuses = Some("it is in use");
    assert_eq!(declined(&rig, tone().0), "Not played by the engine: FLAC 16/44.1: the device, Pretend Solo, could not be opened: it is in use. The web player plays it.");

    let deck = Deck::new(Box::new(|| Err("there is no sound output device to play to".to_string())));
    let answer = play(&deck, tone().0);
    assert_eq!(answer, json!({"then": "web", "play": 1, "said": "Not played by the engine: There is no sound output device to play to. The web player plays it."}));
}

#[test]
fn a_device_that_atlas_cant_have_to_itself_is_shared() {
    // To itself it has another rate than the song, so the song is changed for it, and has to be read anew once it is shared.
    for rates in [vec![44_100], vec![96_000]] {
        let (mut alone, shared) = (Rig::scarlett(), Rig::scarlett());
        (alone.rates, alone.refuses) = (rates, Some("another program has it to itself"));
        let (tried, played) = (alone.devices(), shared.devices());
        let deck = Deck::new(Box::new(move || Ok((Box::new(Either::new(played()?.0, Some(tried()?.0))) as Box<dyn Output>, None))));
        let (bytes, samples) = tone();
        let answer = play(&deck, bytes);
        assert_eq!((&answer["then"], &answer["bit_perfect"]), (&json!("engine"), &json!(false)));
        assert!(answer["said"].as_str().unwrap().ends_with("44100 Hz, NOT bit-perfect: ATLAS could not have the device to itself, so Windows mixes and resamples"), "{answer}");
        until_state(&deck, 1, "ended");
        assert!(alone.opened().is_empty());
        let opened = shared.opened();
        assert_eq!((opened.len(), opened[0].plan.rate), (1, 44_100));
        assert_eq!(opened[0].heard, samples, "every sample, from the first");
    }
}

#[test]
fn a_song_that_cant_be_read_says_why_and_goes_to_the_web_player() {
    struct Fails;
    impl Read for Fails {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("Navidrome has nothing with that id."))
        }
    }
    impl Seek for Fails {
        fn seek(&mut self, _: SeekFrom) -> std::io::Result<u64> {
            no_place()
        }
    }
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let answer = deck.play("song", Box::new(Fails), Arc::default());
    assert_eq!(answer, json!({"then": "web", "play": 1, "said": "Not played by the engine: The song could not be read: Navidrome has nothing with that id. The web player plays it."}));
    assert!(rig.opened().is_empty());
}

// ---- What the device says and does

#[test]
fn a_device_that_does_not_follow_the_file_plays_and_is_never_called_bit_perfect() {
    let mut rig = Rig::scarlett();
    rig.reports = Some(Some(48_000));
    let deck = rig.deck();
    let (file, samples) = tone();
    let readout = "FLAC 16/44.1 -> Pretend Solo 48000 Hz, NOT bit-perfect: the device is running at 48000 Hz, not the file's 44100 Hz";
    assert_eq!(play(&deck, file), json!({"then": "engine", "play": 1, "said": readout, "bit_perfect": false, "paused": false}));
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples);
    assert_eq!(lines(&deck)[..2], [format!("engine: {readout}"), "engine: the device was at 48000 Hz before, was asked for 44100 Hz, and reports 48000 Hz now.".to_string()]);
}

#[test]
fn rates_that_cant_be_read_are_said_so() {
    let mut rig = Rig::scarlett();
    (rig.before, rig.reports) = (None, Some(None));
    let deck = rig.deck();
    assert_eq!(play(&deck, tone().0)["bit_perfect"], false);
    until_state(&deck, 1, "ended");
    assert_eq!(lines(&deck)[1], "engine: the device was at a rate that could not be read before, was asked for 44100 Hz, and reports a rate that could not be read now.");
}

#[test]
fn a_device_that_goes_away_breaks_the_song_off_and_says_why() {
    let mut rig = Rig::scarlett();
    rig.fails_after = Some(20_000);
    let deck = rig.deck();
    assert_eq!(play(&deck, long().0)["then"], "engine");
    until_state(&deck, 1, "failed");
    assert_eq!(lines(&deck).last().unwrap(), "engine: playing broke off: The device went away.");
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0, "the device was left open after it failed");
    // It was the device, and not the song: the page can play the song on by other means.
    let told = deck.told(0);
    assert_eq!((&told["device_lost"], &told["readout"], &told["short"], &told["exact"]), (&json!(true), &Value::Null, &Value::Null, &Value::Null));
    assert!(told["at"].as_f64().unwrap() > 0.0, "where it got to is kept");
}

/// Headphones that are pulled out in a pause: nothing is heard of it, and the song goes on from its place on what there is by
/// then.
#[test]
fn a_device_that_goes_away_in_a_pause_is_asked_for_anew_when_the_song_goes_on() {
    let mut rig = Rig::scarlett();
    rig.holds_at = Some(20_000);
    let deck = rig.deck();
    let listening = listening(&deck);
    let (file, samples) = long();
    assert_eq!(play(&deck, file)["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    deck.pause();
    let paused = deck.told(0);
    rig.gone.store(true, Ordering::SeqCst);
    until("the device to be let go", || rig.open_now.load(Ordering::SeqCst) == 0);
    thread::sleep(Duration::from_millis(50));
    let told = deck.told(0);
    for said in ["state", "play", "at", "length", "short", "device_lost", "jumpable"] {
        assert_eq!(told[said], paused[said], "{said} in the pause");
    }
    assert_eq!(rig.opened().len(), 1, "no device is opened in the pause");
    rig.held.store(false, Ordering::SeqCst);
    deck.go_on();
    until_state(&deck, 1, "ended");
    let opened = rig.opened();
    assert!([&opened[0].heard[..], &opened[1].heard[..]].concat() == samples, "every sample once, in order");
    // One play, and all of it was heard.
    let said = listening.lock().unwrap();
    assert_eq!(said.iter().filter(|played| matches!(played, Played::Started { .. })).count(), 1);
    let Some(Played::Heard { play: 1, seconds }) = said.last() else { panic!("{said:?}") };
    assert!((seconds - samples.len() as f64 / 88_200.0).abs() < 1e-9, "{seconds} s were heard");
}

#[test]
fn a_song_whose_device_went_away_in_a_pause_can_be_jumped_in_and_stopped_and_another_one_plays() {
    let gone = || {
        let mut rig = Rig::scarlett();
        rig.holds_at = Some(20_000);
        let deck = rig.deck();
        assert_eq!(play(&deck, long().0)["then"], "engine");
        until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
        deck.pause();
        rig.gone.store(true, Ordering::SeqCst);
        until("the device to be let go", || rig.open_now.load(Ordering::SeqCst) == 0);
        rig.held.store(false, Ordering::SeqCst);
        (rig, deck)
    };
    let (rig, deck) = gone();
    deck.jump(5.0);
    assert_eq!((&deck.told(0)["state"], &deck.told(0)["at"]), (&json!("paused"), &json!(5.0)));
    deck.go_on();
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[1].heard == long().1[5 * 44_100 * 2..], "the song from the new place, whole");
    let (rig, deck) = gone();
    deck.stop();
    until_state(&deck, 1, "stopped");
    assert_eq!(rig.opened().len(), 1);
    let (rig, deck) = gone();
    let (file, samples) = tone();
    assert_eq!(play(&deck, file)["then"], "engine");
    until_state(&deck, 2, "ended");
    assert!(rig.opened()[1].heard == samples);
}

/// The Mac says a device's rate was changed when nothing did, or when it was this player's own change, a while
/// ago. The sound library stops the device on that. (Joey, Dec 22: "the device was lost at 0:00".)
#[test]
fn a_device_that_stops_over_news_that_changed_nothing_is_started_again() {
    let news = "engine: The device said its rate was changed while it was playing, though it still runs at 44100 Hz. That can be news of this tool's own change of rate, arriving late. The device was started again, and the song goes on.";
    // At the song's very start, part way, and while its end plays out.
    for (after, (file, samples)) in [(512, long()), (200_000, long()), (6_000, tone())] {
        let mut rig = Rig::scarlett();
        rig.false_news = Some((after, 2));
        let deck = rig.deck();
        assert_eq!(play(&deck, file)["then"], "engine");
        until_state(&deck, 1, "ended");
        let opened = rig.opened();
        let heard: Vec<i32> = opened.iter().flat_map(|one| one.heard.clone()).collect();
        assert!(heard == samples, "every sample once, in order, for news after {after}: {} of {}", heard.len(), samples.len());
        assert_eq!(opened.len() - 1, lines(&deck).iter().filter(|line| *line == news).count());
        assert!(opened.len() > 1 && opened.iter().all(|one| one.plan == opened[0].plan));
        assert_eq!(deck.told(0)["device_lost"], false);
        assert_eq!(rig.open_now.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn a_device_that_keeps_stopping_over_nothing_is_taken_for_lost() {
    let mut rig = Rig::scarlett();
    rig.false_news = Some((512, u64::MAX));
    let deck = rig.deck();
    assert_eq!(play(&deck, long().0)["then"], "engine");
    until_state(&deck, 1, "failed");
    assert_eq!(rig.opened().len(), 4, "opened once, and started again three times");
    let told = deck.told(0);
    assert_eq!(told["device_lost"], true);
    assert!(told["at"].as_f64().unwrap() > 0.0, "where it got to is kept");
}

#[test]
fn a_song_can_be_jumped_in_paused_and_stopped_after_its_device_was_started_again() {
    let mut rig = Rig::scarlett();
    rig.false_news = Some((2_000, 1));
    rig.holds_at = Some(4_000);
    let deck = rig.deck();
    let (file, samples) = long();
    assert_eq!(play(&deck, file)["then"], "engine");
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    assert_eq!(rig.opened().len(), 2);
    deck.jump(5.0);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    let opened = rig.opened();
    // From the second start on: what followed on the first, and then nothing but the song from the new place.
    let from = 5 * 44_100 * 2;
    assert!(opened[1].heard.ends_with(&samples[from..]), "the song from the new place, whole");
    let before = opened[1].heard.len() - (samples.len() - from);
    assert!(opened[1].heard[..before] == samples[opened[0].heard.len()..opened[0].heard.len() + before]);
}

/// A song whose bytes stop coming part way: the read fails from `at` on.
struct Breaking {
    file: Cursor<Vec<u8>>,
    at: u64,
}

impl Read for Breaking {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.file.position() >= self.at {
            return Err(std::io::Error::other("the line dropped"));
        }
        self.file.read(out)
    }
}

impl Seek for Breaking {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(to)
    }
}

#[test]
fn a_song_that_breaks_off_by_itself_is_not_blamed_on_the_device() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let file = long().0;
    let at = file.len() as u64 / 2;
    assert_eq!(deck.play("song", Box::new(Breaking { file: Cursor::new(file), at }), Arc::default())["then"], "engine");
    until_state(&deck, 1, "failed");
    let last = lines(&deck).pop().unwrap();
    assert!(last.starts_with("engine: playing broke off: The song could not be read"), "{last}");
    assert_eq!(deck.told(0)["device_lost"], false);
}

#[test]
fn a_song_after_a_lost_device_starts_with_that_forgotten_and_a_stop_is_no_loss() {
    let mut rig = Rig::scarlett();
    rig.fails_after = Some(20_000);
    let deck = rig.deck();
    assert_eq!(play(&deck, long().0)["then"], "engine");
    until_state(&deck, 1, "failed");
    assert_eq!(deck.told(0)["device_lost"], true);
    // A short song, all of it out before the device fails again.
    assert_eq!(play(&deck, tone().0)["then"], "engine");
    until_state(&deck, 2, "ended");
    assert_eq!(deck.told(0)["device_lost"], false);
    // A song that is stopped was not lost, though its queue was cut.
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    assert_eq!(play(&deck, long().0)["then"], "engine");
    deck.stop();
    until_state(&deck, 1, "stopped");
    assert_eq!(deck.told(0)["device_lost"], false);
}

#[test]
fn a_song_that_is_not_bit_perfect_says_so_in_a_sentence_for_the_bar() {
    let mut rig = Rig::scarlett();
    rig.reports = Some(Some(48_000));
    rig.holds_at = Some(4_000);
    let deck = rig.deck();
    assert_eq!(play(&deck, long().0)["bit_perfect"], false);
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    let told = deck.told(0);
    assert_eq!(
        (&told["exact"], &told["short"]),
        (&json!(false), &json!("FLAC 16/44.1 \u{2192} Pretend Solo 48 kHz. Not bit-perfect: the device is running at 48000 Hz, not the file's 44100 Hz."))
    );
    deck.stop();
}

#[test]
fn a_device_that_goes_away_while_a_songs_end_plays_out_is_not_called_the_end() {
    let mut rig = Rig::scarlett();
    rig.fails_after = Some(4_000);
    let deck = rig.deck();
    // A tenth of a second: all of it is queued, and the end called, before the device fails.
    assert_eq!(play(&deck, tone().0)["then"], "engine");
    let began = Instant::now();
    until_state(&deck, 1, "failed");
    assert!(began.elapsed() < Duration::from_secs(2));
    assert_eq!(lines(&deck).last().unwrap(), "engine: playing broke off: The device went away.");
    assert_eq!(deck.told(0)["device_lost"], true, "it was the device here too");
}

#[test]
fn a_damaged_song_plays_what_is_whole_and_is_said_to_be_damaged() {
    let (mut file, _) = long();
    let middle = file.len() / 2;
    file[middle] ^= 0x55;
    let rig = Rig::scarlett();
    let deck = rig.deck();
    assert_eq!(play(&deck, file)["then"], "engine");
    until_state(&deck, 1, "ended");
    assert_eq!(
        lines(&deck)[2..],
        ["engine: this song did not decode cleanly, so what was played is not all of it or not all right.".to_string(), NO_GAPS.to_string()]
    );
}

#[test]
fn a_song_with_no_audio_in_it_goes_to_the_web_player_and_no_device_is_asked_for() {
    let rig = Rig::scarlett();
    let said = declined(&rig, wav(&[], 16, 44_100, 2));
    assert!(said.ends_with(": no audio came out of it. The web player plays it."), "{said}");
    assert_eq!(rig.made.load(Ordering::SeqCst), 0);
}

#[test]
fn what_is_to_be_said_of_the_choice_of_device_comes_first() {
    let mut rig = Rig::scarlett();
    rig.note = Some("The device chosen in the app is not connected. Playing to the default one.");
    let deck = rig.deck();
    play(&deck, tone().0);
    until_state(&deck, 1, "ended");
    assert_eq!(lines(&deck)[..2], ["engine: The device chosen in the app is not connected. Playing to the default one.".to_string(), format!("engine: {READOUT}")]);
}

/// A song whose bytes stop coming for a while, half way.
struct Halting {
    file: Cursor<Vec<u8>>,
    at: u64,
    halted: bool,
}

impl Read for Halting {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if !self.halted && self.file.position() >= self.at {
            self.halted = true;
            thread::sleep(Duration::from_millis(400));
        }
        self.file.read(out)
    }
}

impl Seek for Halting {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(to)
    }
}

#[test]
fn a_device_left_waiting_in_the_middle_of_a_song_is_a_gap_and_the_record_says_so() {
    let mut rig = Rig::scarlett();
    rig.greedy = true;
    let deck = rig.deck();
    let (file, samples) = long();
    let at = file.len() as u64 / 2;
    assert_eq!(deck.play("song", Box::new(Halting { file: Cursor::new(file), at, halted: false }), Arc::default())["then"], "engine");
    until_state(&deck, 1, "ended");
    // Every sample still came, in order: a gap is silence between them, and nothing is lost.
    assert!(rig.opened()[0].heard == samples);
    let last = lines(&deck).pop().unwrap();
    assert!(last.starts_with("engine: played to its end. The device was left waiting for samples ") && last.contains("gap in the sound"), "{last}");
}

#[test]
fn the_oldest_lines_go_when_there_are_many_and_the_numbers_go_on() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let file = tone().0;
    for number in 1..=70 {
        play(&deck, file.clone());
        until_state(&deck, number, "ended");
    }
    let told = deck.told(0);
    assert_eq!((told["lines"].as_array().unwrap().len(), &told["upto"]), (200, &json!(210)));
    assert_eq!(deck.told(207)["lines"], json!([format!("engine: {READOUT}"), RATES, NO_GAPS]));
}

#[test]
fn a_tag_after_the_audio_is_kept_from_the_decoder_and_the_song_ends_cleanly() {
    let (mut file, samples) = tone();
    file.extend(id3v1_tag());
    let rig = Rig::scarlett();
    let deck = rig.deck();
    assert_eq!(play(&deck, file)["then"], "engine");
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples);
    assert_eq!(lines(&deck), [format!("engine: {READOUT}"), RATES.to_string(), NO_GAPS.to_string()]);
}

#[test]
fn a_deck_that_is_let_go_stops_its_song() {
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    assert_eq!(play(&deck, long().0)["then"], "engine");
    drop(deck);
    // The device is closed: its thread is gone, and it was handed nothing more.
    rig.held.store(false, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(200));
    let heard = rig.opened()[0].heard.len();
    thread::sleep(Duration::from_millis(100));
    assert_eq!(rig.opened()[0].heard.len(), heard);
    assert!(heard < 600_000);
}

// ---- A song from the store

const USER: &str = "joey";
const PASSWORD: &str = "open-sesame-42";

/// A pretend Navidrome with these songs. A part that starts at or after `down_from` is answered "502, down".
fn navidrome(songs: Vec<(&'static str, Vec<u8>)>, down_from: &Arc<AtomicU64>) -> FakeNavidrome {
    let down_from = down_from.clone();
    FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/stream" => {
            if call.range().is_some_and(|(from, _)| from >= down_from.load(Ordering::SeqCst)) {
                return Reply::page(502, "text/plain", b"down");
            }
            match songs.iter().find(|(id, _)| call.param("id") == Some(id)) {
                Some((_, song)) => Reply::file(call, "audio/flac", song),
                None => Reply::refused(70, "not found"),
            }
        }
        _ => Reply::refused(70, "not found"),
    })
}

/// A store that keeps a reader waiting five seconds for a part, and tries a line that is down again after
/// `retry`.
fn desk(retry: Duration) -> Arc<Desk> {
    Arc::new(Desk::new(3).patient(Patience { wait: Duration::from_secs(5), retry_first: retry, retry_longest: retry }))
}

fn play_from(deck: &Deck, desk: &Arc<Desk>, server: &Arc<Server>, id: &str) -> Value {
    let stop = Arc::new(AtomicBool::new(false));
    deck.play("song", Box::new(desk.reader(server, id, stop.clone())), stop)
}

#[test]
fn a_song_from_the_store_reaches_the_device_whole_and_is_fetched_once() {
    let (file, samples) = long();
    let total = file.len() as u64;
    assert!(total > PART);
    let line = Arc::new(AtomicU64::new(u64::MAX));
    let navidrome = navidrome(vec![("abc", file)], &line);
    let server = Arc::new(Server::new(&navidrome.base, USER, PASSWORD).unwrap());
    let desk = desk(Duration::from_millis(20));
    let rig = Rig::scarlett();
    let deck = rig.deck();

    assert_eq!(play_from(&deck, &desk, &server, "abc")["then"], "engine");
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples, "the device was not handed the file's samples");
    // Played again, with the line down: it comes from what is kept.
    line.store(0, Ordering::SeqCst);
    assert_eq!(play_from(&deck, &desk, &server, "abc")["then"], "engine");
    until_state(&deck, 2, "ended");
    assert!(rig.opened()[1].heard == samples);
    let asked: Vec<(u64, u64)> = navidrome.calls().iter().filter(|call| call.path == "/rest/stream").map(|call| call.range().map(|(from, to)| (from, to.unwrap())).unwrap()).collect();
    // In the order the song plays: its end is not fetched first to look for tags there.
    assert!(asked.windows(2).all(|pair| pair[0].0 < pair[1].0), "{asked:?}");
    let fetched: u64 = asked.iter().map(|&(from, to)| to.min(total - 1) - from + 1).sum();
    assert_eq!(fetched, total, "{asked:?}");

    // A song Navidrome does not have is left to the web player, in the store's words.
    line.store(u64::MAX, Ordering::SeqCst);
    assert_eq!(
        play_from(&deck, &desk, &server, "nothing")["said"],
        "Not played by the engine: The song could not be read: Navidrome has nothing with that id. The web player plays it."
    );
}

#[test]
fn a_jump_in_a_song_from_the_store_lands_on_the_sample_also_near_a_tag_at_its_end() {
    // More than two megabytes, with a tag after the audio. The last 256 KB of the file hold the tag and
    // about the last second and a half of the song.
    let samples = signal(16, 2, 600_000);
    let (mut file, _) = plain_flac(&samples, 2, 4096);
    file.extend(id3v1_tag());
    let samples = left_justified(&samples);
    let line = Arc::new(AtomicU64::new(u64::MAX));
    let navidrome = navidrome(vec![("abc", file)], &line);
    let server = Arc::new(Server::new(&navidrome.base, USER, PASSWORD).unwrap());
    let desk = desk(Duration::from_millis(20));
    // Far in, back again, and into the song's last second.
    for (number, frame) in [(1, 400_000), (2, 30_000), (3, 580_000)] {
        let rig = Rig::scarlett();
        rig.held.store(true, Ordering::SeqCst);
        let deck = rig.deck();
        assert_eq!(play_from(&deck, &desk, &server, "abc")["then"], "engine");
        deck.jump(seconds(frame));
        rig.held.store(false, Ordering::SeqCst);
        until_state(&deck, 1, "ended");
        assert!(rig.opened()[0].heard == samples[frame * 2..], "play {number}: a jump to frame {frame} did not go on from there");
        // The tag is kept from the decoder: the song's last block is whole, and nothing is called damage.
        assert_eq!(lines(&deck)[2..], [NO_GAPS.to_string()], "play {number}");
    }
}

/// A song of more than two megabytes from the store, with the line down for all but its first megabyte,
/// and a jump asked into the part that has not come: the playing thread waits there for the line.
fn waiting_in_a_jump(line: &Arc<AtomicU64>, rig: &Rig) -> (FakeNavidrome, Deck, Vec<i32>) {
    let samples = signal(16, 2, 600_000);
    let (file, _) = plain_flac(&samples, 2, 4096);
    assert!(file.len() as u64 > 2 * PART);
    line.store(PART, Ordering::SeqCst);
    let navidrome = navidrome(vec![("abc", file)], line);
    let server = Arc::new(Server::new(&navidrome.base, USER, PASSWORD).unwrap());
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    assert_eq!(play_from(&deck, &desk(Duration::from_millis(20)), &server, "abc")["then"], "engine");
    deck.jump(seconds(550_000));
    thread::sleep(Duration::from_millis(150));
    (navidrome, deck, left_justified(&samples))
}

#[test]
fn a_newer_jump_is_the_one_made_when_an_older_one_was_still_waiting_for_the_song() {
    let (line, rig) = (Arc::new(AtomicU64::new(0)), Rig::scarlett());
    let (_navidrome, deck, samples) = waiting_in_a_jump(&line, &rig);
    // Back to a part that has come. The thread is still looking for the first place.
    deck.jump(seconds(20_000));
    assert_eq!(place(&deck), 40_000);
    line.store(u64::MAX, Ordering::SeqCst);
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples[40_000..], "the older jump's place was heard");
}

#[test]
fn a_jump_that_was_never_made_is_not_made_in_the_next_song() {
    let (line, rig) = (Arc::new(AtomicU64::new(0)), Rig::scarlett());
    let (_navidrome, deck, _) = waiting_in_a_jump(&line, &rig);
    // Another song is asked for while the jump waits, and starts at once, from its own start.
    let (file, samples) = tone();
    let began = Instant::now();
    assert_eq!(play(&deck, file)["then"], "engine");
    assert!(began.elapsed() < Duration::from_secs(2), "the next song waited for the jump");
    rig.held.store(false, Ordering::SeqCst);
    until_state(&deck, 2, "ended");
    assert!(rig.opened().last().unwrap().heard == samples);
}

/// A song whose bytes from `at` on take until `come` is set, and come then, whether or not anybody still wants them: so does the
/// store's reader with what it has in hand.
struct Late {
    file: Cursor<Vec<u8>>,
    at: u64,
    come: Arc<AtomicBool>,
    waits: Arc<AtomicBool>,
}

impl Read for Late {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.file.position() >= self.at && !self.come.load(Ordering::SeqCst) {
            self.waits.store(true, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(1));
        }
        self.file.read(out)
    }
}

impl Seek for Late {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(to)
    }
}

/// A jump takes the playing thread a moment, and in a pause as well. A stop in that moment is no device that went away in the
/// pause: nobody presses Play on that song any more, and the thread would wait for it for ever.
#[test]
fn a_song_stopped_in_a_pause_while_a_jump_is_made_is_over_and_the_next_one_plays() {
    let rig = Rig::scarlett();
    rig.held.store(true, Ordering::SeqCst);
    let deck = rig.deck();
    let (come, waits) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    // The queue to the device holds less than what lies before this.
    let reader = Late { file: Cursor::new(long().0), at: 700_000, come: come.clone(), waits: waits.clone() };
    assert_eq!(deck.play("song", Box::new(reader), Arc::default())["then"], "engine");
    deck.pause();
    deck.jump(5.0);
    until("the jump to be on its way", || waits.load(Ordering::SeqCst));
    deck.stop();
    come.store(true, Ordering::SeqCst);
    until_state(&deck, 1, "stopped");
    assert_eq!(lines(&deck)[2..], ["engine: stopped."]);
    assert_eq!(rig.open_now.load(Ordering::SeqCst), 0, "the device was left open");
    rig.held.store(false, Ordering::SeqCst);
    let (file, samples) = tone();
    assert_eq!(play(&deck, file)["then"], "engine");
    until_state(&deck, 2, "ended");
    assert!(rig.opened()[1].heard == samples);
}

#[test]
fn a_song_whose_bytes_stop_coming_waits_and_is_stopped_at_once_when_asked() {
    // A song of more than two megabytes. The line drops once a megabyte and a quarter of it has come: the
    // decoder keeps the last quarter megabyte of what it has read to itself, so it needs more than the start.
    let samples = signal(16, 2, 600_000);
    let (file, _) = plain_flac(&samples, 2, 4096);
    let samples = left_justified(&samples);
    assert!(file.len() as u64 > 2 * PART);
    let line = Arc::new(AtomicU64::new(PART));
    let navidrome = navidrome(vec![("abc", file)], &line);
    let server = Arc::new(Server::new(&navidrome.base, USER, PASSWORD).unwrap());
    // Nothing stirs in the store for five seconds once the line is down: no new try wakes the reader.
    let desk = desk(Duration::from_secs(5));
    let rig = Rig::scarlett();
    let deck = rig.deck();
    assert_eq!(play_from(&deck, &desk, &server, "abc")["then"], "engine");
    // The device plays what came, and the song is not given up while the line is down.
    until("the device to have taken what came", || rig.opened()[0].heard.len() > 40_000);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(deck.told(0)["state"], "playing");
    let heard = rig.opened()[0].heard.clone();
    assert!(heard.len() < samples.len() && heard[..] == samples[..heard.len()]);

    // The store would keep a reader waiting five seconds here. A stop does not wait for that.
    let began = Instant::now();
    deck.stop();
    until_state(&deck, 1, "stopped");
    assert!(began.elapsed() < Duration::from_secs(2), "the stop waited for the store");
}

// ---- The volume

#[test]
fn a_song_played_below_full_volume_is_turned_down_and_is_never_called_bit_perfect() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    assert_eq!(deck.set_volume(50), json!({"volume": 50, "db": audio_probe::play::decibels(50), "full": false}));
    assert_eq!(lines(&deck), Vec::<String>::new(), "with nothing playing there is nothing to say");
    let (file, samples) = tone();
    let answer = play(&deck, file);
    assert_eq!((&answer["then"], &answer["bit_perfect"]), (&json!("engine"), &json!(false)));
    until_state(&deck, 1, "ended");
    // Half the slider is an eighth of each sample.
    let eighth: Vec<i32> = samples.iter().map(|sample| sample >> 3).collect();
    assert!(rig.opened()[0].heard == eighth);
    assert_eq!(lines(&deck)[1], "engine: the volume is at 50 percent: NOT bit-perfect while it is below full.");
    // The next song at full is itself again, and nothing is said of the volume.
    assert_eq!(deck.set_volume(250), json!({"volume": 100, "db": 0.0, "full": true}));
    let before = lines(&deck).len();
    assert_eq!(play(&deck, tone().0)["bit_perfect"], true);
    until_state(&deck, 2, "ended");
    assert!(rig.opened()[1].heard == samples);
    assert!(lines(&deck)[before..].iter().all(|line| !line.contains("volume")));
}

#[test]
fn a_song_is_corrected_only_on_the_output_that_was_told_so() {
    let kept = |output: &str| audio_probe::correct::Chosen::read(&json!({"outputs": {output: "dt-770-pro-x"}}).to_string());
    let rig = Rig::scarlett();
    let deck = rig.deck();
    deck.correct(kept("Some other speakers"));
    let (file, samples) = tone();
    assert_eq!(play(&deck, file.clone())["bit_perfect"], true);
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples, "another output's correction changes nothing here");

    deck.correct(kept("Pretend Solo"));
    assert_eq!(play(&deck, file.clone())["bit_perfect"], false);
    until_state(&deck, 2, "ended");
    assert!(rig.opened()[1].heard.len() == samples.len() && rig.opened()[1].heard != samples);
    assert!(lines(&deck).contains(&"engine: corrected for the DT 770 Pro X: NOT bit-perfect.".to_string()), "{:?}", lines(&deck));

    deck.correct(Default::default());
    assert_eq!(play(&deck, file)["bit_perfect"], true);
    until_state(&deck, 3, "ended");
    assert!(rig.opened()[2].heard == samples, "off again, it is the very samples");
}

#[test]
fn a_correction_chosen_while_a_song_plays_is_told_at_once() {
    let mut rig = Rig::scarlett();
    rig.holds_at = Some(4_000);
    let deck = rig.deck();
    play(&deck, long().0);
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    assert_eq!((&deck.told(0)["exact"], &deck.told(0)["corrected"]), (&json!(true), &Value::Null));
    deck.correct(audio_probe::correct::Chosen::read(r#"{"outputs": {"Pretend Solo": "airpods-max"}}"#));
    let told = deck.told(0);
    assert_eq!((&told["exact"], &told["corrected"]), (&json!(false), &json!("AirPods Max")));
    assert_eq!(told["short"], "FLAC 16/44.1 \u{2192} Pretend Solo 44.1 kHz. Not bit-perfect: corrected for the AirPods Max.");
    deck.correct(Default::default());
    assert_eq!(deck.told(0)["exact"], true);
}

#[test]
fn a_song_that_follows_another_below_full_volume_is_said_not_to_be_bit_perfect_too() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    deck.set_volume(50);
    followed_by(&deck, vec![("b", tone().0)]);
    assert_eq!(deck.play("a", Box::new(Cursor::new(tone().0)), Arc::default())["then"], "engine");
    until_state(&deck, 2, "ended");
    let said = lines(&deck);
    let volume = "engine: the volume is at 50 percent: NOT bit-perfect while it is below full.";
    assert_eq!(said.iter().filter(|line| *line == volume).count(), 2, "{said:?}");
    // Both went out turned down, in the one queue.
    let eighth: Vec<i32> = tone().1.iter().chain(tone().1.iter()).map(|sample| sample >> 3).collect();
    assert!(rig.opened()[0].heard == eighth);
}

#[test]
fn the_volume_turned_while_a_song_plays_is_told_and_said_once_each_way() {
    let mut rig = Rig::scarlett();
    rig.holds_at = Some(4_000);
    let deck = rig.deck();
    assert_eq!(play(&deck, long().0)["bit_perfect"], true);
    until("the device to stop asking", || rig.held.load(Ordering::SeqCst));
    let told = deck.told(0);
    assert_eq!((&told["exact"], &told["volume"], &told["db"]), (&json!(true), &json!(100), &json!(0.0)));
    let before = lines(&deck).len();
    deck.set_volume(80);
    deck.set_volume(30);
    let told = deck.told(0);
    assert_eq!((&told["exact"], &told["volume"]), (&json!(false), &json!(30)));
    assert_eq!(told["short"], "FLAC 16/44.1 \u{2192} Pretend Solo 44.1 kHz. Not bit-perfect: the volume here is at 30 percent (-31.4 dB).");
    assert_eq!(told["readout"], "FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect", "the record's line of the song stays");
    deck.set_volume(0);
    assert_eq!(deck.told(0)["db"], Value::Null);
    deck.set_volume(100);
    deck.set_volume(100);
    assert_eq!(deck.told(0)["exact"], true);
    assert_eq!(
        lines(&deck)[before..],
        ["engine: the volume was turned down: NOT bit-perfect while it is below full.", "engine: the volume is at full again: the samples go to the device untouched."]
    );
    deck.stop();
}


#[test]
fn resume_sends_no_samples_from_before_the_saved_position() {
    let rig = Rig::scarlett();
    let deck = rig.deck();
    let (file, samples) = long();
    assert_eq!(deck.play_from("song", Box::new(Cursor::new(file)), Arc::default(), 3.0)["then"], "engine");
    until_state(&deck, 1, "ended");
    assert!(rig.opened()[0].heard == samples[264_600..]);
    assert_eq!(place(&deck), samples.len());
}

#[test]
fn lossy_audio_uses_the_device_without_a_bit_perfect_claim() {
    for name in ["tone.mp3", "tone.m4a", "tone.opus"] {
        let rig = Rig::scarlett();
        let deck = rig.deck();
        let reply = play(&deck, fixture_bytes(name));
        assert_eq!(reply["then"], "engine", "{name}: {reply}");
        assert_eq!(reply["bit_perfect"], false);
        assert!(reply["said"].as_str().unwrap().contains("lossy"));
        until_state(&deck, 1, "ended");
        assert!(rig.opened()[0].heard.iter().any(|&sample| sample != 0));
    }
}

// ---- Songs that mix into each other

/// Mixes "a" into "b", as long as `on` is true.
struct Mixing {
    songs: [Vec<u8>; 2],
    on: Arc<AtomicBool>,
    hints: Hints,
    /// Every flag a next song was given.
    stops: Arc<Mutex<Vec<Arc<AtomicBool>>>>,
}

impl Mixes for Mixing {
    fn pair(&self, now: &str) -> Option<Pair> {
        if !self.stands(now, "b") {
            return None;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.stops.lock().unwrap().push(stop.clone());
        let [one, other] = self.songs.clone();
        let hints = self.hints.clone();
        let next = Follower { name: "b".to_string(), reader: Box::new(Cursor::new(other)), stop, joined: false };
        Some(Pair { now: Box::new(Cursor::new(one)), next, hints: Box::new(move || hints) })
    }

    fn stands(&self, now: &str, next: &str) -> bool {
        self.on.load(Ordering::SeqCst) && (now, next) == ("a", "b")
    }
}

/// Two songs of a minute with a beat, at these rates, that go together, and what the deck needs to mix them.
struct Two {
    a: Vec<i32>,
    b: Vec<i32>,
    files: [Vec<u8>; 2],
    rates: [u32; 2],
    hints: Hints,
}

impl Two {
    fn at(rates: [u32; 2]) -> Two {
        let ((a, _), (b, _)) = (beating(rates[0], 120.0, 0.2, 110, 1.0, 220.0), beating(rates[1], 124.0, 0.4, 110, 1.0, 220.0));
        let files = [wav(&a, 24, rates[0], 2), wav(&b, 24, rates[1], 2)];
        let hints = Hints { bpm: (Some(120.0), Some(124.0)), key: (Key::read("Am"), Key::read("C")), sung: (None, None) };
        let whole = |samples: &[i32]| samples.iter().map(|sample| sample << 8).collect();
        Two { a: whole(&a), b: whole(&b), files, rates, hints }
    }

    /// The mix the deck is to play, worked out here once more.
    fn blend(&self) -> (Blend, Stream) {
        let open = |file: &Vec<u8>| Stream::new(Decoder::open(audio_probe::source::jumpable(Box::new(Cursor::new(file.clone()))).unwrap_or_else(|_| panic!("it has a length")), None).unwrap()).at_rate(self.rates[0]).unwrap();
        let (mut one, mut other) = (open(&self.files[0]), open(&self.files[1]));
        let blend = mix::prepare(&mut one, &mut other, |_| self.hints.clone(), &Reached::default(), &AtomicBool::new(false)).unwrap().mix().expect("they fit");
        (blend, other)
    }

    /// A deck that plays "a", with the mix switched on. When it is switched off "b" still follows, and nothing after it.
    fn deck(&self, rig: &Rig) -> (Deck, Arc<AtomicBool>, Arc<Mutex<Vec<Arc<AtomicBool>>>>) {
        let deck = rig.deck().gives_up_after(Duration::from_secs(40));
        let (on, stops) = (Arc::new(AtomicBool::new(true)), Arc::default());
        let (file, mixed, once) = (self.files[1].clone(), on.clone(), AtomicBool::new(false));
        deck.follow_with(Box::new(move |_| {
            let follows = !mixed.load(Ordering::SeqCst) && !once.swap(true, Ordering::SeqCst);
            follows.then(|| Follower { name: "b".to_string(), reader: Box::new(Cursor::new(file.clone())), stop: Arc::default(), joined: false })
        }));
        deck.mix_with(Box::new(Mixing { songs: self.files.clone(), on: on.clone(), hints: self.hints.clone(), stops: Arc::clone(&stops) }));
        assert_eq!(deck.play("a", Box::new(Cursor::new(self.files[0].clone())), Arc::new(AtomicBool::new(false)))["then"], "engine");
        (deck, on, stops)
    }
}

/// A device that takes a tenth of the time a real one does: long enough to have the mix worked out meanwhile.
fn slow() -> Rig {
    let rig = Rig::scarlett();
    rig.pace.store(500, Ordering::SeqCst);
    rig
}

fn knows_the_mix(deck: &Deck) {
    until("the mix is known", || deck.told(0)["mix"]["kind"] == "beat");
}

fn is_near(one: &[i32], other: &[i32]) -> bool {
    // The device takes floats: 24 bits of each sample get through, and the mix has more.
    one.len() == other.len() && one.iter().zip(other).all(|(one, other)| (i64::from(*one) - i64::from(*other)).abs() < 256)
}

#[test]
fn a_song_is_mixed_into_the_next_and_what_is_told_goes_with_it() {
    let (two, rig) = (Two::at([44_100, 44_100]), slow());
    let (blend, _) = two.blend();
    let (from, turn, over) = (blend.from as usize * 2, blend.turn * 2, blend.changed.1 * 2);
    let (deck, _, _) = two.deck(&rig);
    knows_the_mix(&deck);
    let told = deck.told(0);
    assert_eq!((told["mix"]["on"].as_bool(), told["exact"].as_bool(), told["mix"]["next"].as_str()), (Some(false), Some(true), Some("b")));
    assert!((told["mix"]["at"].as_f64().unwrap() - blend.from as f64 / 44_100.0).abs() < 0.001);
    let listening = listening(&deck);
    rig.hurry_to(usize::MAX);
    until_state(&deck, 2, "ended");

    let opened = rig.opened();
    assert_eq!(opened.len(), 1, "one device, opened once");
    let heard = &opened[0].heard;
    assert!(heard[..from] == two.a[..from], "the first song is not the same up to the mix");
    assert!(is_near(&heard[from..from + over], &blend.samples[..over]), "the mix is not what was worked out");
    let there = ((blend.turn_at * 44_100.0).round() as usize) * 2 + over - turn;
    assert!(heard[from + over..] == two.b[there..], "the second song is not the same after the mix");
    let lines = lines(&deck);
    assert!(lines.iter().any(|line| line.contains("mixing into the next song on the beat: from 120.0 to 124.0 beats a minute, over 16 beats")), "{lines:#?}");
    assert!(!lines.iter().any(|line| line.contains("cleanly")), "{lines:#?}");
    // The first song was heard up to the middle of the mix, and the second from there.
    let listening = listening.lock().unwrap();
    let last = |play: u64| listening.iter().rev().find_map(|played| match played { Played::Heard { play: which, seconds } if *which == play => Some(*seconds), _ => None }).unwrap();
    assert!((last(1) - (from + turn) as f64 / 88_200.0).abs() < 0.001 && (last(2) - (heard.len() - from - turn) as f64 / 88_200.0).abs() < 0.001);
}

#[test]
fn during_a_mix_the_page_is_told_so_and_where_the_songs_are() {
    let two = Two::at([44_100, 44_100]);
    let (blend, _) = two.blend();
    let from = blend.from as usize * 2;
    // Held in the first song to have the mix worked out, and then again in the middle of its two halves.
    for (frame, song, play) in [(blend.turn * 3 / 4, "a", 1), (blend.turn + (blend.changed.1 - blend.turn) / 2, "b", 2)] {
        let rig = slow();
        let (deck, _, _) = two.deck(&rig);
        knows_the_mix(&deck);
        rig.hurry_to(from + frame * 2);
        until("it is told", || rig.handed() >= from + frame * 2 && deck.told(0)["play"] == play);
        let (before, told, after) = (rig.handed(), deck.told(0), rig.handed());
        assert_eq!((told["song"].as_str(), told["mix"]["on"].as_bool(), told["exact"].as_bool()), (Some(song), Some(true), Some(false)));
        assert!(told["short"].as_str().unwrap().contains("Not bit-perfect: one song is going over into the next."));
        let place = |handed: usize| {
            let there = (handed - from) / 2;
            if play == 2 {
                return blend.turn_at + (there - blend.turn) as f64 / 44_100.0;
            }
            let nth = blend.course.partition_point(|(at, _)| *at <= there);
            let ((a, one), (b, other)) = (blend.course[nth - 1], blend.course[nth]);
            one + (other - one) * (there - a) as f64 / (b - a) as f64
        };
        let at = told["at"].as_f64().unwrap();
        assert!(at > place(before) - 0.02 && at < place(after) + 0.02, "{at} is not between {} and {}", place(before), place(after));
        deck.stop();
        until_state(&deck, play, "stopped");
        assert!(deck.told(0)["mix"].is_null());
    }
}

#[test]
fn when_the_next_song_is_another_one_the_songs_meet_as_they_always_did() {
    let (two, rig) = (Two::at([44_100, 44_100]), slow());
    let (deck, on, stops) = two.deck(&rig);
    knows_the_mix(&deck);
    on.store(false, Ordering::SeqCst);
    rig.hurry_to(usize::MAX);
    until_state(&deck, 2, "ended");
    assert!(rig.opened()[0].heard == [two.a, two.b].concat(), "both songs are whole, with nothing between");
    assert!(stops.lock().unwrap().iter().all(|stop| stop.load(Ordering::SeqCst)), "a song that is not wanted is still read");
}

#[test]
fn songs_that_nothing_suits_are_said_to_meet_as_they_are_and_do() {
    let mut two = Two::at([44_100, 44_100]);
    // Neither their keys go together, nor is there any quiet at the end of the one or the start of the other.
    two.hints.key = (Key::read("Am"), Key::read("F#m"));
    let cut = |samples: &mut Vec<i32>, from: usize, to: usize| *samples = samples[from * 2..to * 2].to_vec();
    cut(&mut two.a, 0, 44_100 * 40);
    cut(&mut two.b, 44_100, 44_100 * 41);
    let whole = |samples: &[i32]| wav(&samples.iter().map(|sample| sample >> 8).collect::<Vec<_>>(), 24, 44_100, 2);
    two.files = [whole(&two.a), whole(&two.b)];
    let rig = slow();
    let (deck, on, _) = two.deck(&rig);
    until("they were listened to", || deck.told(0)["mix"]["kind"] == "none");
    assert_eq!((deck.told(0)["mix"]["next"].as_str(), deck.told(0)["mix"]["on"].as_bool(), deck.told(0)["exact"].as_bool()), (Some("b"), Some(false), Some(true)));
    // What follows is asked for the usual way.
    on.store(false, Ordering::SeqCst);
    rig.hurry_to(two.a.len() + 88_200);
    until("the next song plays", || deck.told(0)["play"] == 2);
    assert!(deck.told(0)["mix"].is_null());
    rig.hurry_to(usize::MAX);
    until_state(&deck, 2, "ended");
    assert!(rig.opened()[0].heard == [two.a, two.b].concat(), "both songs are whole, with nothing between");
}

#[test]
fn a_mix_that_has_begun_is_left_when_the_next_song_is_another_one_and_by_a_jump_back() {
    let two = Two::at([44_100, 44_100]);
    let (blend, _) = two.blend();
    let from = blend.from as usize * 2;
    for jumps in [false, true] {
        let rig = slow();
        let (deck, on, _) = two.deck(&rig);
        knows_the_mix(&deck);
        rig.hurry_to(from + blend.turn);
        until("the mix has begun", || rig.handed() >= from + blend.turn);
        on.store(false, Ordering::SeqCst);
        if jumps {
            deck.jump(20.0);
        } else {
            until("the mix is left", || deck.told(0)["mix"].is_null());
        }
        let handed = rig.handed();
        rig.hurry_to(usize::MAX);
        until_state(&deck, 2, "ended");
        // From its place on the first song is itself again, and the second one follows whole.
        let heard = &rig.opened()[0].heard;
        let whole = heard.len() - two.b.len();
        assert!(heard[whole..] == two.b[..], "the second song is not whole");
        let first = if jumps { two.a.len() - 20 * 88_200 } else { whole - handed - 88_200 / 4 };
        assert!(whole > handed && heard[whole - first..whole] == two.a[two.a.len() - first..], "the first song is not itself again");
    }
}

#[test]
fn a_song_at_another_rate_is_mixed_in_on_the_same_device_and_says_that_it_is_not_bit_perfect() {
    let (two, rig) = (Two::at([48_000, 44_100]), slow());
    let (blend, mut rest) = two.blend();
    let (deck, _, _) = two.deck(&rig);
    knows_the_mix(&deck);
    let past = (blend.from as usize + blend.samples.len() / 2 + 48_000 * 5) * 2;
    rig.hurry_to(past);
    until("it is told", || rig.handed() >= past && deck.told(0)["play"] == 2);
    let told = deck.told(0);
    assert!(told["mix"].is_null() && told["exact"] == json!(false));
    assert!(told["short"].as_str().unwrap().contains("it was mixed in, and is played at 48 kHz to its end"), "{}", told["short"]);
    // A jump in it lands where it should.
    deck.jump(30.0);
    rig.hurry_to(usize::MAX);
    until_state(&deck, 2, "ended");
    let opened = rig.opened();
    assert_eq!(opened.len(), 1, "one device, opened once");
    rest.seek(30 * 48_000).unwrap();
    let (mut after, mut block) = (Vec::new(), Vec::new());
    while rest.next_block(&mut block).unwrap() {
        after.extend_from_slice(&block);
    }
    let heard = &opened[0].heard;
    assert!(is_near(&heard[heard.len() - after.len()..], &after), "the second song does not go on from there");
}

#[test]
fn songs_are_mixed_on_a_device_that_has_the_rate_of_neither() {
    let (two, mut rig) = (Two::at([44_100, 44_100]), slow());
    rig.rates = vec![24_000, 48_000];
    // Both songs are taken to another rate for the mix. That is more work, and the test's own build is slow at it.
    rig.pace.store(3_000, Ordering::SeqCst);
    let (deck, _, _) = two.deck(&rig);
    knows_the_mix(&deck);
    rig.hurry_to(usize::MAX);
    until_state(&deck, 2, "ended");
    let opened = rig.opened();
    assert_eq!((opened.len(), opened[0].plan.rate), (1, 48_000));
    let b = at_rate(&two.files[1], 48_000);
    let heard = &opened[0].heard;
    assert!(heard.len() < two.a.len() / 441 * 480 + b.len() - 96_000, "the two do not lie over each other");
    assert!(is_near(&heard[heard.len() - 96_000 * 20..], &b[b.len() - 96_000 * 20..]), "the second song does not go on from there");
    let lines = lines(&deck);
    assert!(lines.iter().any(|line| line.starts_with("engine: mixing into the next song on the beat")));
    assert_eq!(lines.iter().filter(|line| line.contains("the device does not run at 44.1 kHz")).count(), 2, "{lines:?}");
}

#[test]
fn a_song_that_belongs_to_a_converted_one_stays_with_it_and_any_other_has_its_own_rate() {
    let two = Two::at([48_000, 44_100]);
    for joined in [true, false] {
        let rig = slow();
        let (deck, _, _) = two.deck(&rig);
        let asked = AtomicU64::new(0);
        let third = short().0;
        deck.follow_with(Box::new(move |_| {
            // Asked once at the second song's end, and once more when the third one does not go into the same queue.
            let next = Follower { name: "c".to_string(), reader: Box::new(Cursor::new(third.clone())), stop: Arc::default(), joined };
            (asked.fetch_add(1, Ordering::SeqCst) < if joined { 1 } else { 2 }).then_some(next)
        }));
        knows_the_mix(&deck);
        rig.hurry_to(usize::MAX);
        until_state(&deck, 3, "ended");
        assert_eq!(rig.opened().iter().map(|opened| opened.plan.rate).collect::<Vec<_>>(), if joined { vec![48_000] } else { vec![48_000, 44_100] });
    }
}

/// How the current song goes over into the next, as a page is told it. Empty while nothing is said.
fn goes_over(deck: &Deck) -> String {
    deck.told(0)["mix"]["kind"].as_str().unwrap_or_default().to_string()
}

/// Lets it play to its end, and looks at what was heard from the sample `from` on: the first song from `place` seconds,
/// up to where the mix says it takes over, and the second one to its end, sooner than it would come by itself.
fn is_mixed_to_the_end(two: &Two, rig: &Rig, deck: &Deck, from: usize, place: f64) {
    let at = deck.told(0)["mix"]["at"].as_f64().expect("where the mix starts is told");
    rig.hurry_to(usize::MAX);
    until_state(deck, 2, "ended");
    let opened = rig.opened();
    let (heard, place) = (&opened[0].heard[from..], (place * 44_100.0).round() as usize * 2);
    let alone = ((at * 44_100.0).round() as usize * 2).checked_sub(place).expect("the mix starts after the place that was jumped to");
    assert_eq!(opened.len(), 1, "one device, opened once");
    assert!(heard[..alone] == two.a[place..place + alone], "the first song is not the same up to the mix");
    assert!(heard[heard.len() - 88_200 * 20..] == two.b[two.b.len() - 88_200 * 20..], "the second song is not the same after the mix");
    assert!(heard.len() < two.a.len() - place + two.b.len() - 88_200 / 4, "the two are as far apart as they were");
}

/// Waits until the device is handed the first song from `place` seconds on, and says which sample that is.
fn goes_on_from(two: &Two, rig: &Rig, place: f64) -> usize {
    let there = place as usize * 88_200;
    let mut at = None;
    until("it goes on from there", || {
        at = rig.opened.lock().unwrap()[0].heard.windows(2_000).rposition(|some| *some == two.a[there..there + 2_000]);
        at.is_some()
    });
    at.unwrap()
}

/// Joey, Dec 25: "Mixing is touch and go, sometimes it works, sometimes it doesn't. I think it's when songs are queued
/// after the first song starts to play or I jump in the first song closer to the end."
#[test]
fn a_jump_past_where_the_mix_was_to_start_gets_a_shorter_one() {
    let two = Two::at([44_100, 44_100]);
    let (blend, _) = two.blend();
    // Past its start, with the last beats still to come. And in the last ten seconds, where only the end of the song is
    // left to go by: the next one starts right after it, without the silence between the two.
    for (place, kind) in [((blend.from as f64 / 44_100.0).round() + 4.0, "beat"), (46.0, "breath")] {
        let rig = slow();
        let (deck, _, _) = two.deck(&rig);
        knows_the_mix(&deck);
        rig.pace.store(5_800, Ordering::SeqCst);
        deck.jump(place);
        let first = goes_on_from(&two, &rig, place);
        until("there is another mix", || goes_over(&deck) == kind);
        is_mixed_to_the_end(&two, &rig, &deck, first, place);
    }
}

#[test]
fn a_jump_to_before_the_mix_keeps_what_was_worked_out() {
    let two = Two::at([44_100, 44_100]);
    let (blend, _) = two.blend();
    let (rig, place) = (slow(), (blend.from as f64 / 44_100.0).floor() - 1.0);
    let (deck, _, stops) = two.deck(&rig);
    knows_the_mix(&deck);
    rig.pace.store(5_800, Ordering::SeqCst);
    deck.jump(place);
    until("the jump is made and the mix is known still", || goes_over(&deck) == "beat");
    assert!((deck.told(0)["mix"]["at"].as_f64().unwrap() - blend.from as f64 / 44_100.0).abs() < 0.001);
    let first = goes_on_from(&two, &rig, place);
    is_mixed_to_the_end(&two, &rig, &deck, first, place);
    assert_eq!(stops.lock().unwrap().len(), 1, "it was worked out again");
}

#[test]
fn a_song_lined_up_when_the_last_one_is_nearly_over_is_mixed_in_too() {
    let two = Two::at([44_100, 44_100]);
    let (blend, _) = two.blend();
    let rig = slow();
    let (deck, on, _) = two.deck(&rig);
    on.store(false, Ordering::SeqCst);
    let late = blend.from as usize * 2 + 88_200 * 4;
    until("it is nearly over", || rig.handed() >= late);
    rig.pace.store(5_800, Ordering::SeqCst);
    assert_eq!(goes_over(&deck), "");
    on.store(true, Ordering::SeqCst);
    until("there is a mix", || matches!(goes_over(&deck).as_str(), "beat" | "flow"));
    is_mixed_to_the_end(&two, &rig, &deck, 0, 0.0);
}

#[test]
fn a_song_that_there_is_no_time_left_to_mix_is_said_to_come_as_it_is() {
    let two = Two::at([44_100, 44_100]);
    let rig = slow();
    let (deck, on, _) = two.deck(&rig);
    knows_the_mix(&deck);
    rig.pace.store(5_800, Ordering::SeqCst);
    // The last chord has died away half a second later.
    deck.jump(two.a.len() as f64 / 88_200.0 - 0.4);
    until("it is said", || goes_over(&deck) == "late");
    assert_eq!((deck.told(0)["song"].as_str(), deck.told(0)["mix"]["next"].as_str(), deck.told(0)["mix"]["on"].as_bool()), (Some("a"), Some("b"), Some(false)));
    on.store(false, Ordering::SeqCst);
}

// ---- The next song does not arrive, or can't be read on

/// A song whose bytes stop coming at `at`, as they do when the line is away: who reads on waits until `stop` is set.
struct Hangs {
    file: Cursor<Vec<u8>>,
    at: u64,
    stop: Arc<AtomicBool>,
    waits: Arc<AtomicBool>,
}

impl Read for Hangs {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.file.position() < self.at {
            return self.file.read(out);
        }
        self.waits.store(true, Ordering::SeqCst);
        while !self.stop.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(1));
        }
        Err(std::io::Error::other("the song was stopped"))
    }
}

impl Seek for Hangs {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(to)
    }
}

/// A long song plays, and the one after it stops arriving at `at`: the playing thread waits for it. The device has most of the
/// first one by then, and takes no more for now.
fn waits_for_the_next(at: u64) -> (Rig, Arc<Deck>, Vec<i32>) {
    let mut rig = Rig::scarlett();
    rig.holds_at = Some(500_000);
    let deck = Arc::new(rig.deck());
    let waits = Arc::new(AtomicBool::new(false));
    let theirs = waits.clone();
    deck.follow_with(Box::new(move |now| {
        let stop = Arc::new(AtomicBool::new(false));
        let reader = Hangs { file: Cursor::new(long().0), at, stop: stop.clone(), waits: theirs.clone() };
        (now == "song").then(|| Follower { name: "b".to_string(), reader: Box::new(reader), stop, joined: false })
    }));
    let (file, whole) = long();
    assert_eq!(play(&deck, file)["then"], "engine");
    until("the next song to be waited for", || waits.load(Ordering::SeqCst) && rig.held.load(Ordering::SeqCst));
    (rig, deck, whole)
}

/// Next, or a song that is on the device, pressed while the line is away. The next song is being opened then, or read on in.
#[test]
fn another_song_plays_at_once_while_the_next_one_does_not_arrive() {
    for at in [0, 100_000] {
        let (rig, deck, _) = waits_for_the_next(at);
        let theirs = deck.clone();
        let other = thread::spawn(move || theirs.play("c", Box::new(Cursor::new(tone().0)), Arc::default()));
        rig.held.store(false, Ordering::SeqCst);
        until("the other song to be answered for", || other.is_finished());
        assert_eq!(other.join().unwrap()["then"], "engine");
        until_state(&deck, 2, "ended");
        assert_eq!(rig.opened()[1].heard, tone().1);
    }
}

#[test]
fn a_stop_and_a_jump_hold_while_the_next_song_does_not_arrive() {
    for at in [0, 100_000] {
        let (_rig, deck, _) = waits_for_the_next(at);
        deck.stop();
        until_state(&deck, 1, "stopped");
        // A jump is one in the song that plays, and that goes on from there to its end. (This device takes 512 samples at a time, and
        // leaves what is less than that until there is more.)
        let (rig, deck, whole) = waits_for_the_next(at);
        let (handed, rest) = (rig.handed(), &whole[88_200..whole.len() - 512]);
        deck.jump(1.0);
        rig.held.store(false, Ordering::SeqCst);
        until("the song to go on from there to its end", || rig.handed() >= handed + rest.len());
        assert!(rig.opened()[0].heard[handed..handed + rest.len()] == *rest, "it does not go on from there");
    }
}

/// A file that was changed on the server can't be read on, and opened anew it is right.
#[test]
fn a_next_song_that_cant_be_read_on_takes_nothing_from_the_end_of_this_one() {
    for broken in [1, 2] {
        let mut rig = Rig::scarlett();
        rig.holds_at = Some(500_000);
        let deck = rig.deck();
        let asked = AtomicU64::new(0);
        deck.follow_with(Box::new(move |now| {
            if now != "song" {
                return None;
            }
            let at = if asked.fetch_add(1, Ordering::SeqCst) < broken { 100_000 } else { u64::MAX };
            Some(Follower { name: "b".to_string(), reader: Box::new(Breaking { file: Cursor::new(long().0), at }), stop: Arc::default(), joined: false })
        }));
        let (file, whole) = long();
        assert_eq!(play(&deck, file)["then"], "engine");
        until("the next song to be let go", || rig.held.load(Ordering::SeqCst) && lines(&deck).iter().any(|line| line.contains("could not be read ahead")));
        assert_eq!((deck.told(0)["state"].as_str(), deck.told(0)["play"].as_u64()), (Some("playing"), Some(1)));
        rig.held.store(false, Ordering::SeqCst);
        // Then it is a song of its own, on a device opened anew that stops at the same place. What is wrong with it is said of it and
        // not of the one before.
        if broken == 1 {
            until("the second song to play", || rig.held.load(Ordering::SeqCst));
            rig.held.store(false, Ordering::SeqCst);
        }
        until_state(&deck, 2, if broken == 1 { "ended" } else { "failed" });
        assert_eq!(deck.told(0)["song"], "b");
        let opened = rig.opened();
        assert!(opened[0].heard == whole, "{} of {} samples of the first song were heard", opened[0].heard.len(), whole.len());
        assert!(if broken == 1 { opened[1].heard == whole } else { whole.starts_with(&opened[1].heard) });
    }
}
