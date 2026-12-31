//! A song's waveform, measured from the song the store keeps, against a pretend Navidrome.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::media::{Desk, Patience};
use audio_probe::subsonic::Server;
use audio_probe::waveform::{MOST, Waveforms, measure};
use common::*;
use serde_json::Value as Json;

const RATE: u32 = 44_100;

/// A 16-bit stereo WAV of so many seconds. `loud` says how high the wave goes at each moment, 0 to 1.
fn song(seconds: f64, loud: impl Fn(f64) -> f64) -> Vec<u8> {
    let frames = (seconds * f64::from(RATE)) as usize;
    let mut samples = Vec::with_capacity(frames * 2);
    for at in 0..frames {
        let now = at as f64 / f64::from(RATE);
        // A wave that is as high as it says now: full up, full down.
        let sample = (loud(now) * 32_767.0) as i32 * if at % 100 < 50 { 1 } else { -1 };
        samples.extend([sample, sample]);
    }
    wav(&samples, 16, RATE, 2)
}

fn measured(file: Vec<u8>) -> Vec<u8> {
    measure(Box::new(Cursor::new(file))).unwrap()
}

/// What a waveform says at a moment of a song that is `seconds` long.
fn at(shape: &[u8], now: f64, seconds: f64) -> u8 {
    shape[(now / seconds * shape.len() as f64) as usize]
}

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("atlas-waveform-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What a test can change about the pretend Navidrome while it runs.
struct Line {
    /// Once set, "one" is another file.
    changed: AtomicBool,
    /// Parts of a song that start at or after this byte are answered "down".
    down_from: AtomicU64,
}

impl Line {
    fn up() -> Arc<Line> {
        Arc::new(Line { changed: AtomicBool::new(false), down_from: AtomicU64::new(u64::MAX) })
    }
}

/// How long the song "slow" is, in seconds: 10 MB, so that it comes in many parts.
const SLOW: f64 = 60.0;

/// Silent for five seconds, then louder every ten.
fn slow() -> Vec<u8> {
    song(SLOW, |now| if now < 5.0 { 0.0 } else { 0.1 + (now / 10.0).floor() * 0.1 })
}

/// A pretend Navidrome with three songs, "one", "two" and "slow", and a fourth that is no music.
fn navidrome(line: &Arc<Line>) -> FakeNavidrome {
    let line = line.clone();
    let quiet_first = song(4.0, |now| if now < 2.0 { 0.1 } else { 0.8 });
    let loud_first = song(5.0, |now| if now < 2.5 { 0.8 } else { 0.1 });
    let slow = slow();
    FakeNavidrome::start(move |call| {
        if call.range().is_some_and(|(from, _)| from >= line.down_from.load(Ordering::SeqCst)) {
            return Reply::page(502, "text/plain", b"down");
        }
        match (call.path.as_str(), call.param("id")) {
            ("/rest/stream", Some("one")) if !line.changed.load(Ordering::SeqCst) => Reply::file(call, "audio/wav", &quiet_first),
            ("/rest/stream", Some("one" | "two")) => Reply::file(call, "audio/wav", &loud_first),
            ("/rest/stream", Some("slow")) => Reply::file(call, "audio/wav", &slow),
            ("/rest/stream", Some("words")) => Reply::file(call, "audio/wav", &noise(50_000, 3)),
            _ => Reply::refused(70, "not found"),
        }
    })
}

/// A desk that tries again quickly when the line is down.
fn desk() -> Desk {
    Desk::new(3).patient(Patience { wait: Duration::from_millis(50), retry_first: Duration::from_millis(10), retry_longest: Duration::from_millis(40) })
}

/// Asks for a waveform as a page does, again and again, until it is what the test waits for.
fn told_when(waveforms: &Waveforms, desk: &Arc<Desk>, server: &Server, id: &str, so: impl Fn(&Json) -> bool) -> Json {
    let began = Instant::now();
    loop {
        let told = waveforms.of(desk, server, id);
        if so(&told) {
            return told;
        }
        assert!(began.elapsed() < Duration::from_secs(30), "{id} is still told as {}", told["state"]);
        thread::sleep(Duration::from_millis(5));
    }
}

fn told(waveforms: &Waveforms, desk: &Arc<Desk>, server: &Server, id: &str) -> Json {
    told_when(waveforms, desk, server, id, |told| told["state"] != "waiting" && told["state"] != "arriving")
}

fn sign_in(navidrome: &FakeNavidrome) -> Arc<Server> {
    Arc::new(Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap())
}

/// Has the store fetch a song, as playing it does, and waits until all of it is here.
fn fetch(desk: &Arc<Desk>, server: &Arc<Server>, id: &str) {
    let (came, words) = desk.look_at_song(server, id);
    assert!(came, "{id}: {words}");
    let began = Instant::now();
    while desk.song_here(server, id).is_none_or(|(here, total)| here != total) {
        assert!(began.elapsed() < Duration::from_secs(10), "{id} did not arrive");
        thread::sleep(Duration::from_millis(5));
    }
}

fn numbers(told: &Json) -> Vec<u8> {
    told["loud"].as_array().unwrap().iter().map(|one| one.as_u64().unwrap() as u8).collect()
}

#[test]
fn it_follows_the_music() {
    // Quiet, silent, loud, and a little less loud.
    let shape = measured(song(8.0, |now| [0.2, 0.0, 1.0, 0.5][(now / 2.0) as usize]));
    for (now, loud) in [(1.0, 51), (3.0, 0), (5.0, 255), (7.0, 128)] {
        assert!(at(&shape, now, 8.0).abs_diff(loud) <= 1, "at {now} s it is {}", at(&shape, now, 8.0));
    }
}

#[test]
fn a_moment_that_is_loud_half_of_its_time_is_less_loud() {
    // Loud all the time, then loud for sixteen samples and silent for sixteen: slices are a multiple of that.
    let shape = measured(song(4.0, |now| if now < 2.0 || (now * f64::from(RATE)).round() as u64 / 16 % 2 == 0 { 0.8 } else { 0.0 }));
    assert_eq!(at(&shape, 1.0, 4.0), 255);
    assert!(at(&shape, 3.0, 4.0).abs_diff(180) <= 1, "it is {}", at(&shape, 3.0, 4.0));
}

#[test]
fn a_quiet_recording_fills_the_height_too() {
    let shape = measured(song(2.0, |now| if now < 1.0 { 0.01 } else { 0.02 }));
    assert_eq!(at(&shape, 1.5, 2.0), 255);
    assert!(at(&shape, 0.5, 2.0).abs_diff(128) <= 2);
}

#[test]
fn silence_is_flat_and_no_error() {
    let shape = measured(song(1.0, |_| 0.0));
    assert!(shape.iter().all(|&loud| loud == 0));
}

#[test]
fn a_long_song_has_no_more_slices_than_a_short_one_may() {
    for seconds in [0.5, 3.0, 60.0, 200.0] {
        let slices = measured(song(seconds, |_| 0.5)).len();
        assert!(slices <= MOST && (seconds < 3.0 || slices > MOST / 2 - 1), "{slices} slices for {seconds} s");
    }
}

#[test]
fn every_kind_of_file_the_engine_plays_has_one() {
    for name in ["tone-16-44.flac", "tone-24-96.flac", "tone-24-48-mono.flac", "tone.mp3", "tone.m4a", "tone.opus"] {
        let shape = measured(fixture_bytes(name));
        assert!(shape.contains(&255) && shape.iter().filter(|&&loud| loud > 100).count() > shape.len() / 2, "{name}");
    }
}

#[test]
fn it_is_measured_from_what_is_here_and_fetches_nothing_itself() {
    let navidrome = navidrome(&Line::up());
    let (server, desk, waveforms) = (sign_in(&navidrome), Arc::new(desk()), Waveforms::default());
    assert_eq!(waveforms.of(&desk, &server, "one")["state"], "waiting");
    thread::sleep(Duration::from_millis(50));
    assert!(navidrome.calls().is_empty(), "a waveform asked Navidrome for something");
    fetch(&desk, &server, "one");
    let asked = navidrome.calls().len();
    let loud = numbers(&told(&waveforms, &desk, &server, "one"));
    assert!(at(&loud, 1.0, 4.0) < 40 && at(&loud, 3.0, 4.0) == 255);
    assert_eq!(navidrome.calls().len(), asked);
}

#[test]
fn it_grows_as_the_song_arrives() {
    let line = Line::up();
    let navidrome = navidrome(&line);
    let (server, desk, waveforms) = (sign_in(&navidrome), Arc::new(desk()), Waveforms::default());
    // The line drops with about half of the song here.
    let half = slow().len() as u64 / 2;
    line.down_from.store(half, Ordering::SeqCst);
    assert!(desk.look_at_song(&server, "slow").0);
    let far = |told: &Json| told["seconds"].as_f64().unwrap_or(0.0);
    let (mut most, mut here) = (0.0, 0);
    let began = Instant::now();
    // Until nothing more arrives and all that is here has been measured.
    let partly = loop {
        let told = waveforms.of(&desk, &server, "slow");
        assert_ne!(told["state"], "here");
        assert!(far(&told) >= most, "it went back from {most} s to {} s", far(&told));
        most = far(&told);
        let now = desk.song_here(&server, "slow").map_or(0, |(here, _)| here);
        // A second of this song is 176,400 bytes.
        if now == here && now >= half && most > now as f64 / 176_400.0 - 3.0 {
            break told;
        }
        here = now;
        assert!(began.elapsed() < Duration::from_secs(20), "{most} s measured with {now} bytes here");
        thread::sleep(Duration::from_millis(60));
    };
    assert_eq!(partly["state"], "arriving");
    assert!(most > 25.0 && most < SLOW - 5.0, "{most} s are measured");
    let loud = numbers(&partly);
    // The silence, a quieter stretch and the loudest one so far, each where it is in the song.
    assert_eq!(at(&loud, 2.0, most), 0);
    assert_eq!(at(&loud, most - 1.0, most), 255);
    assert!((1..254).contains(&at(&loud, 12.0, most)));
    // The line is back. The rest comes, and the whole is what measuring the file at once gives.
    line.down_from.store(u64::MAX, Ordering::SeqCst);
    assert_eq!(numbers(&told(&waveforms, &desk, &server, "slow")), measured(slow()));
}

#[test]
fn asking_about_another_song_ends_the_one_that_waits_for_more() {
    let line = Line::up();
    let navidrome = navidrome(&line);
    let (server, desk, waveforms) = (sign_in(&navidrome), Arc::new(desk()), Waveforms::default());
    fetch(&desk, &server, "one");
    line.down_from.store(3_000_000, Ordering::SeqCst);
    assert!(desk.look_at_song(&server, "slow").0);
    told_when(&waveforms, &desk, &server, "slow", |told| told["state"] == "arriving");
    assert_eq!(told(&waveforms, &desk, &server, "one")["state"], "here");
    // The first one starts anew when it is asked about again, and is whole in the end.
    line.down_from.store(u64::MAX, Ordering::SeqCst);
    assert_eq!(numbers(&told(&waveforms, &desk, &server, "slow")), measured(slow()));
}

#[test]
fn it_is_measured_from_the_copy_on_disk_and_kept_for_next_time() {
    let (navidrome, songs, shapes) = (navidrome(&Line::up()), Folder::new(), Folder::new());
    let server = sign_in(&navidrome);
    let first = Arc::new(desk().keeping_on_disk(&songs.0, 50_000_000));
    fetch(&first, &server, "one");
    let began = Instant::now();
    while !first.song_on_disk(&server, "one") {
        assert!(began.elapsed() < Duration::from_secs(10), "the song was not kept");
        thread::sleep(Duration::from_millis(5));
    }
    let in_memory = told(&Waveforms::default(), &first, &server, "one");
    // The app is opened again: the song is on disk only now.
    let asked = navidrome.calls().len();
    let second = Arc::new(desk().keeping_on_disk(&songs.0, 50_000_000));
    let waveforms = Waveforms::default();
    waveforms.open(&shapes.0, 8);
    let from_disk = told(&waveforms, &second, &server, "one");
    assert_eq!(from_disk["state"], "here");
    assert_eq!(from_disk, in_memory);
    assert_eq!(navidrome.calls().len(), asked);
    // And again, with the song itself gone from the folder meanwhile. It is told at the first asking.
    let (third, waveforms) = (Arc::new(desk()), Waveforms::default());
    waveforms.open(&shapes.0, 8);
    assert_eq!(waveforms.of(&third, &server, "one"), from_disk);
    // It is this user's. Another one's song of the same id has none yet.
    let other = Arc::new(Server::new(&navidrome.base, "someone", "open-sesame-42").unwrap());
    assert_eq!(waveforms.of(&third, &other, "one")["state"], "waiting");
}

#[test]
fn a_file_that_was_changed_is_measured_again() {
    let (line, shapes) = (Line::up(), Folder::new());
    let navidrome = navidrome(&line);
    let (server, waveforms) = (sign_in(&navidrome), Waveforms::default());
    waveforms.open(&shapes.0, 8);
    let before = Arc::new(desk());
    fetch(&before, &server, "one");
    let first = told(&waveforms, &before, &server, "one");
    line.changed.store(true, Ordering::SeqCst);
    let after = Arc::new(desk());
    fetch(&after, &server, "one");
    let second = told(&waveforms, &after, &server, "one");
    assert_ne!(first["loud"], second["loud"]);
    assert_eq!(at(&numbers(&second), 1.0, 5.0), 255);
}

#[test]
fn a_file_that_is_no_music_says_so_and_is_not_tried_again() {
    let navidrome = navidrome(&Line::up());
    let (server, desk, waveforms) = (sign_in(&navidrome), Arc::new(desk()), Waveforms::default());
    fetch(&desk, &server, "words");
    let why = told(&waveforms, &desk, &server, "words");
    assert_eq!(why["state"], "none");
    assert!(!why["why"].as_str().unwrap().is_empty());
    assert_eq!(waveforms.of(&desk, &server, "words"), why);
}

#[test]
fn looking_at_a_song_does_not_change_which_one_is_fetched() {
    let line = Line::up();
    let navidrome = navidrome(&line);
    let (server, desk) = (sign_in(&navidrome), Arc::new(desk()));
    fetch(&desk, &server, "one");
    // "slow" is being played now, and has stopped arriving. Measuring "one" must leave it the song asked for last.
    line.down_from.store(3_000_000, Ordering::SeqCst);
    assert!(desk.look_at_song(&server, "slow").0);
    assert_eq!(told(&Waveforms::default(), &desk, &server, "one")["state"], "here");
    line.down_from.store(u64::MAX, Ordering::SeqCst);
    let began = Instant::now();
    while desk.song_here(&server, "slow").is_none_or(|(here, total)| here != total) {
        assert!(began.elapsed() < Duration::from_secs(20), "the song that plays stopped arriving");
        thread::sleep(Duration::from_millis(5));
    }
}
