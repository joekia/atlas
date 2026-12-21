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

use audio_probe::media::Desk;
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
    measure(Box::new(Cursor::new(file)), &|| false).unwrap().unwrap()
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

/// A pretend Navidrome with two songs, "one" and "two", and a third that is no music. Once `changed` is set,
/// "one" is another file.
fn navidrome(changed: &Arc<AtomicBool>) -> FakeNavidrome {
    let changed = changed.clone();
    let quiet_first = song(4.0, |now| if now < 2.0 { 0.1 } else { 0.8 });
    let loud_first = song(5.0, |now| if now < 2.5 { 0.8 } else { 0.1 });
    FakeNavidrome::start(move |call| match (call.path.as_str(), call.param("id")) {
        ("/rest/stream", Some("one")) if !changed.load(Ordering::SeqCst) => Reply::file(call, "audio/wav", &quiet_first),
        ("/rest/stream", Some("one" | "two")) => Reply::file(call, "audio/wav", &loud_first),
        ("/rest/stream", Some("words")) => Reply::file(call, "audio/wav", &noise(50_000, 3)),
        _ => Reply::refused(70, "not found"),
    })
}

fn sign_in(navidrome: &FakeNavidrome) -> Arc<Server> {
    Arc::new(Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap())
}

/// Has the store fetch a song, as playing it does, and waits until all of it is here.
fn fetch(desk: &Arc<Desk>, server: &Arc<Server>, id: &str) {
    assert!(desk.look_at_song(server, id).0);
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
fn it_waits_for_the_whole_song_and_fetches_nothing_itself() {
    let navidrome = navidrome(&Arc::default());
    let (server, desk, waveforms) = (sign_in(&navidrome), Arc::new(Desk::new(3)), Waveforms::default());
    assert_eq!(waveforms.of(&desk, &server, "one")["state"], "waiting");
    assert!(navidrome.calls().is_empty(), "a waveform asked Navidrome for something");
    fetch(&desk, &server, "one");
    let asked = navidrome.calls().len();
    let told = waveforms.of(&desk, &server, "one");
    assert_eq!(told["state"], "here");
    let loud = numbers(&told);
    assert!(at(&loud, 1.0, 4.0) < 40 && at(&loud, 3.0, 4.0) == 255);
    assert_eq!(navidrome.calls().len(), asked);
}

#[test]
fn it_is_measured_from_the_copy_on_disk_and_kept_for_next_time() {
    let (navidrome, songs, shapes) = (navidrome(&Arc::default()), Folder::new(), Folder::new());
    let server = sign_in(&navidrome);
    let desk = Arc::new(Desk::new(3).keeping_on_disk(&songs.0, 50_000_000));
    fetch(&desk, &server, "one");
    let began = Instant::now();
    while !desk.song_on_disk(&server, "one") {
        assert!(began.elapsed() < Duration::from_secs(10), "the song was not kept");
        thread::sleep(Duration::from_millis(5));
    }
    let in_memory = Waveforms::default().of(&desk, &server, "one");
    // The app is opened again: the song is on disk only now.
    let asked = navidrome.calls().len();
    let desk = Arc::new(Desk::new(3).keeping_on_disk(&songs.0, 50_000_000));
    let waveforms = Waveforms::default();
    waveforms.open(&shapes.0, 8);
    let told = waveforms.of(&desk, &server, "one");
    assert_eq!(told["state"], "here");
    assert_eq!(told, in_memory);
    assert_eq!(navidrome.calls().len(), asked);
    // And again, with the song itself gone from the folder meanwhile.
    let (desk, waveforms) = (Arc::new(Desk::new(3)), Waveforms::default());
    waveforms.open(&shapes.0, 8);
    assert_eq!(waveforms.of(&desk, &server, "one"), told);
    // It is this user's. Another one's song of the same id has none yet.
    let other = Arc::new(Server::new(&navidrome.base, "someone", "open-sesame-42").unwrap());
    assert_eq!(waveforms.of(&desk, &other, "one")["state"], "waiting");
}

#[test]
fn a_file_that_was_changed_is_measured_again() {
    let (changed, shapes) = (Arc::new(AtomicBool::new(false)), Folder::new());
    let navidrome = navidrome(&changed);
    let (server, waveforms) = (sign_in(&navidrome), Waveforms::default());
    waveforms.open(&shapes.0, 8);
    let desk = Arc::new(Desk::new(3));
    fetch(&desk, &server, "one");
    let first = waveforms.of(&desk, &server, "one");
    changed.store(true, Ordering::SeqCst);
    let desk = Arc::new(Desk::new(3));
    fetch(&desk, &server, "one");
    let second = waveforms.of(&desk, &server, "one");
    assert_ne!(first["loud"], second["loud"]);
    assert!(at(&numbers(&second), 1.0, 5.0) == 255);
}

#[test]
fn a_file_that_is_no_music_says_so() {
    let navidrome = navidrome(&Arc::default());
    let (server, desk) = (sign_in(&navidrome), Arc::new(Desk::new(3)));
    fetch(&desk, &server, "words");
    let told = Waveforms::default().of(&desk, &server, "words");
    assert_eq!(told["state"], "none");
    assert!(told["why"].as_str().unwrap().contains("can't decode"));
}

#[test]
fn it_gives_up_when_told_to() {
    assert_eq!(measure(Box::new(Cursor::new(song(3.0, |_| 0.5))), &|| true).unwrap(), None);
}

#[test]
fn looking_at_a_song_does_not_change_which_one_is_fetched() {
    let navidrome = navidrome(&Arc::default());
    let (server, desk) = (sign_in(&navidrome), Arc::new(Desk::new(3)));
    fetch(&desk, &server, "one");
    // "two" is being played now. Measuring "one" must leave it the song asked for last.
    assert!(desk.look_at_song(&server, "two").0);
    assert_eq!(Waveforms::default().of(&desk, &server, "one")["state"], "here");
    let began = Instant::now();
    while desk.song_here(&server, "two").is_none_or(|(here, total)| here != total) {
        assert!(began.elapsed() < Duration::from_secs(10), "the song that plays stopped arriving");
        thread::sleep(Duration::from_millis(5));
    }
}
