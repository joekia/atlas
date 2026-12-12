//! The engine's reader over the song store, against a pretend Navidrome whose line can drop.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::media::{Desk, FIRST, PART, Patience};
use audio_probe::reader::{STOPPED, SongReader};
use audio_probe::sound;
use audio_probe::subsonic::Server;
use common::*;

const USER: &str = "joey";
const PASSWORD: &str = "open-sesame-42";

/// The line to the pretend Navidrome. A part of a song that starts at or after `down_from` is answered
/// "502, down": 0 is a line that is down, `u64::MAX` one that is up.
struct Line {
    down_from: AtomicU64,
    /// Once true, every song's file is seven bytes longer than it was: it was changed on the server.
    grown: AtomicBool,
}

impl Line {
    fn up() -> Arc<Line> {
        Arc::new(Line { down_from: AtomicU64::new(u64::MAX), grown: AtomicBool::new(false) })
    }

    fn down_from(&self, from: u64) {
        self.down_from.store(from, Ordering::SeqCst);
    }
}

/// A pretend Navidrome with these songs, each under its id.
fn navidrome(songs: Vec<(&'static str, Vec<u8>)>, line: &Arc<Line>) -> FakeNavidrome {
    let line = line.clone();
    FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/stream" => {
            if call.range().is_some_and(|(from, _)| from >= line.down_from.load(Ordering::SeqCst)) {
                return Reply::page(502, "text/plain", b"down");
            }
            match songs.iter().find(|(id, _)| call.param("id") == Some(id)) {
                Some((_, song)) if line.grown.load(Ordering::SeqCst) => Reply::file(call, "audio/flac", &[&[7u8; 7][..], song].concat()),
                Some((_, song)) => Reply::file(call, "audio/flac", song),
                None => Reply::refused(70, "not found"),
            }
        }
        _ => Reply::refused(70, "not found"),
    })
}

fn sign_in(navidrome: &FakeNavidrome) -> Arc<Server> {
    Arc::new(Server::new(&navidrome.base, USER, PASSWORD).unwrap())
}

/// A desk that tries again quickly, and keeps whoever asks for a part waiting `wait_ms` at the most.
fn desk(wait_ms: u64) -> Desk {
    Desk::new(3).patient(Patience { wait: Duration::from_millis(wait_ms), retry_first: Duration::from_millis(10), retry_longest: Duration::from_millis(40) })
}

/// A reader of a song, and the flag that stops it.
fn reader(desk: &Arc<Desk>, server: &Arc<Server>, id: &str) -> (SongReader, Arc<AtomicBool>) {
    let stop = Arc::new(AtomicBool::new(false));
    (desk.reader(server, id, stop.clone()), stop)
}

fn all_of(mut reader: SongReader) -> std::io::Result<Vec<u8>> {
    let mut got = Vec::new();
    reader.read_to_end(&mut got).map(|_| got)
}

/// Waits until something is so, and gives up after ten seconds.
fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(10), "waited ten seconds for: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

/// Waits for a thread that is reading, and gives up after ten seconds: a reader that never stops must fail
/// its test, not hang it.
fn joined<T>(reading: thread::JoinHandle<T>) -> T {
    until("the reader to be done", || reading.is_finished());
    reading.join().unwrap()
}

fn whole(desk: &Desk, server: &Server, id: &str) -> bool {
    desk.song_here(server, id).is_some_and(|(here, total)| here == total)
}

/// Which bytes of a song each call to Navidrome asked for, in the order they came.
fn parts_asked(navidrome: &FakeNavidrome, id: &str) -> Vec<(u64, u64)> {
    navidrome.calls().iter().filter(|call| call.path == "/rest/stream" && call.param("id") == Some(id)).map(|call| call.range().map(|(from, to)| (from, to.unwrap())).unwrap()).collect()
}

/// A folder of its own for one test, deleted when the test is done.
struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("atlas-reader-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// ---- The bytes

#[test]
fn the_reader_hands_over_the_files_bytes_and_nothing_is_fetched_twice() {
    let song = noise(PART as usize * 2 + 4321, 201);
    let total = song.len() as u64;
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    let (first, _) = reader(&desk, &server, "abc");
    assert_eq!(all_of(first).unwrap(), song);
    // Each byte was asked of Navidrome once.
    let asked = parts_asked(&navidrome, "abc");
    let fetched: u64 = asked.iter().map(|&(from, to)| to.min(total - 1) - from + 1).sum();
    assert_eq!(fetched, total, "{asked:?}");

    // A second reading, and a player's, come from what is kept: Navidrome is asked nothing more.
    let (again, _) = reader(&desk, &server, "abc");
    assert_eq!(all_of(again).unwrap(), song);
    let player = desk.answer_ahead(&server, "/song/abc", Some("bytes=0-"));
    assert_eq!((player.status, &player.body[..]), (206, &song[..FIRST as usize]));
    assert_eq!(parts_asked(&navidrome, "abc"), asked);
}

#[test]
fn a_song_a_player_has_taken_is_read_without_asking_navidrome() {
    let song = noise(PART as usize + 99, 202);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));
    assert_eq!(desk.answer_ahead(&server, "/song/abc", Some("bytes=0-1")).status, 206);
    until("the whole song to be here", || whole(&desk, &server, "abc"));
    let asked = parts_asked(&navidrome, "abc");

    // The line goes down, and the engine reads the song all the same.
    line.down_from(0);
    let (reader, _) = reader(&desk, &server, "abc");
    assert_eq!(all_of(reader).unwrap(), song);
    assert_eq!(parts_asked(&navidrome, "abc"), asked);
}

#[test]
fn reading_a_little_makes_the_store_fetch_the_rest_ahead() {
    let song = noise(PART as usize * 3, 203);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    let (mut reader, _) = reader(&desk, &server, "abc");
    let mut start = [0u8; 10];
    reader.read_exact(&mut start).unwrap();
    assert_eq!(start, song[..10]);
    // The reader's asking counts as a player's: the song is the one asked for last, and all of it comes.
    until("the whole song to be here", || whole(&desk, &server, "abc"));
}

#[test]
fn the_length_is_known_before_anything_is_read() {
    let song = noise(PART as usize + 5, 204);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));
    let (mut reader, _) = reader(&desk, &server, "abc");
    assert_eq!(reader.length().unwrap(), Some(song.len() as u64));
    // Asking for the length moved nothing: the song is still read from its first byte.
    assert_eq!(all_of(reader).unwrap(), song);
}

// ---- Jumps

#[test]
fn a_jump_is_read_from_exactly_there_and_fetched_first() {
    let song = noise(PART as usize * 5 + 77, 205);
    let total = song.len() as u64;
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    // A song that is first asked for from its middle is fetched from there.
    let jump = 3_000_000u64;
    let (mut reader, _) = reader(&desk, &server, "abc");
    assert_eq!(reader.seek(SeekFrom::Start(jump)).unwrap(), jump);
    let mut got = [0u8; 1000];
    reader.read_exact(&mut got).unwrap();
    assert_eq!(got, song[jump as usize..jump as usize + 1000]);
    assert_eq!(parts_asked(&navidrome, "abc")[0].0, jump);

    // Back by a count, from where it is.
    assert_eq!(reader.seek(SeekFrom::Current(-500)).unwrap(), jump + 500);
    reader.read_exact(&mut got[..100]).unwrap();
    assert_eq!(got[..100], song[jump as usize + 500..jump as usize + 600]);

    // Counted from the end.
    assert_eq!(reader.seek(SeekFrom::End(-5)).unwrap(), total - 5);
    let mut tail = Vec::new();
    reader.read_to_end(&mut tail).unwrap();
    assert_eq!(tail, song[song.len() - 5..]);

    // Back to the start: the song comes whole, and by now every byte was fetched once.
    assert_eq!(reader.seek(SeekFrom::Start(0)).unwrap(), 0);
    assert_eq!(all_of(reader).unwrap(), song);
    until("the whole song to be here", || whole(&desk, &server, "abc"));
    let asked = parts_asked(&navidrome, "abc");
    let fetched: u64 = asked.iter().map(|&(from, to)| to.min(total - 1) - from + 1).sum();
    assert_eq!(fetched, total, "{asked:?}");
}

#[test]
fn a_place_past_the_end_reads_as_the_end_and_one_before_the_start_is_refused() {
    let song = noise(5000, 206);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));
    let (mut reader, _) = reader(&desk, &server, "abc");

    assert_eq!(reader.seek(SeekFrom::Start(9000)).unwrap(), 9000);
    let mut got = [0u8; 16];
    assert_eq!(reader.read(&mut got).unwrap(), 0);
    assert_eq!(reader.seek(SeekFrom::End(0)).unwrap(), 5000);
    assert_eq!(reader.read(&mut got).unwrap(), 0);

    let before = reader.seek(SeekFrom::Current(-5001)).unwrap_err();
    assert_eq!(before.kind(), ErrorKind::InvalidInput);
    // A refused jump moves nothing.
    assert_eq!(reader.seek(SeekFrom::Current(-4)).unwrap(), 4996);
    assert_eq!(reader.read(&mut got).unwrap(), 4);
    assert_eq!(got[..4], song[4996..]);
}

// ---- A line that drops

#[test]
fn a_line_that_drops_makes_the_reader_wait_and_not_fail() {
    let song = noise(PART as usize * 3 + 11, 207);
    let line = Line::up();
    line.down_from(PART);
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    // A player is told "504" after 30 ms here. The reader asks again.
    let desk = Arc::new(desk(30));

    let (reader, _) = reader(&desk, &server, "abc");
    let reading = thread::spawn(move || all_of(reader));
    // Ten times as long as a player would wait, and the reader is still waiting.
    thread::sleep(Duration::from_millis(300));
    assert!(!reading.is_finished(), "the reader gave the song up while the line was down");
    assert!(desk.song_here(&server, "abc").unwrap().0 < song.len() as u64);

    line.down_from(u64::MAX);
    assert_eq!(joined(reading).unwrap(), song);
}

#[test]
fn a_reader_that_is_told_to_stop_gives_up_when_its_wait_is_over() {
    let song = noise(PART as usize * 2, 208);
    let line = Line::up();
    line.down_from(0);
    let navidrome = navidrome(vec![("abc", song)], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(30));

    let (reader, stop) = reader(&desk, &server, "abc");
    let reading = thread::spawn(move || all_of(reader));
    thread::sleep(Duration::from_millis(100));
    assert!(!reading.is_finished());
    let began = Instant::now();
    stop.store(true, Ordering::SeqCst);
    let failed = joined(reading).unwrap_err();
    assert_eq!(failed.to_string(), STOPPED);
    assert!(began.elapsed() < Duration::from_secs(2), "it stops when the wait it was in is over");
}

#[test]
fn a_reader_stopped_before_it_starts_asks_the_store_for_nothing() {
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", noise(1000, 209))], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));
    let (reader, stop) = reader(&desk, &server, "abc");
    stop.store(true, Ordering::SeqCst);
    assert_eq!(all_of(reader).unwrap_err().to_string(), STOPPED);
    assert!(navidrome.calls().is_empty());
    assert_eq!(desk.song_here(&server, "abc"), None);
}

// ---- Songs that can't be had, and songs that are not kept

#[test]
fn a_song_that_cant_be_had_fails_with_the_stores_sentence() {
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", noise(PART as usize * 2, 210))], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    let (none, _) = reader(&desk, &server, "nothing");
    assert_eq!(all_of(none).unwrap_err().to_string(), "Navidrome has nothing with that id.");
    let (odd, _) = reader(&desk, &server, "");
    assert_eq!(all_of(odd).unwrap_err().to_string(), "That is not the id of a song.");

    // A file that changes on the server part way is never read as one song.
    let (mut changed, _) = reader(&desk, &server, "abc");
    let mut start = [0u8; 10];
    changed.read_exact(&mut start).unwrap();
    line.grown.store(true, Ordering::SeqCst);
    let mut rest = Vec::new();
    let failed = changed.read_to_end(&mut rest).unwrap_err();
    assert_eq!(failed.to_string(), "The song's file on the server changed while it was being fetched. Play it again.");
}

#[test]
fn a_song_too_big_to_keep_is_read_a_part_at_a_time() {
    let song = noise(PART as usize * 2 + 7, 211);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    // Room for one megabyte of songs: this one is not kept.
    let desk = Arc::new(desk(5000).keeping_songs(PART));
    let (mut reader, _) = reader(&desk, &server, "abc");
    assert_eq!(reader.length().unwrap(), Some(song.len() as u64));
    let mut got = Vec::new();
    reader.read_to_end(&mut got).unwrap();
    assert_eq!(got, song);
    assert_eq!(desk.song_here(&server, "abc"), None);
    // Once the end has been seen, a read there asks nobody, so a line that is down does not matter.
    line.down_from(0);
    let asked = navidrome.calls().len();
    assert_eq!(reader.read(&mut [0u8; 8]).unwrap(), 0);
    assert_eq!(navidrome.calls().len(), asked);
}

#[test]
fn a_song_kept_on_disk_is_read_from_there_with_no_line() {
    let song = noise(PART as usize * 2 + 4321, 212);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let folder = Folder::new();
    let first = Arc::new(desk(5000).keeping_on_disk(&folder.0, 50_000_000));
    let (reader_one, _) = reader(&first, &server, "abc");
    assert_eq!(all_of(reader_one).unwrap(), song);
    until("the song to be on disk", || first.song_on_disk(&server, "abc"));
    let asked = parts_asked(&navidrome, "abc").len();

    // The app is closed and opened again, and the line is down.
    drop(first);
    line.down_from(0);
    let second = Arc::new(desk(5000).keeping_on_disk(&folder.0, 50_000_000));
    let (mut reader_two, _) = reader(&second, &server, "abc");
    assert_eq!(reader_two.seek(SeekFrom::Start(PART + 5)).unwrap(), PART + 5);
    let mut got = [0u8; 64];
    reader_two.read_exact(&mut got).unwrap();
    assert_eq!(got, song[PART as usize + 5..PART as usize + 69]);
    reader_two.seek(SeekFrom::Start(0)).unwrap();
    assert_eq!(all_of(reader_two).unwrap(), song);
    // Navidrome was asked once more at the most: for the file's length now, which it could not say.
    assert!(parts_asked(&navidrome, "abc").len() <= asked + 1);
}

// ---- The engine reads a song and decodes it

/// What `read_check` says of a song, with the time it took taken off the end.
fn checked(desk: &Arc<Desk>, server: &Arc<Server>, id: &str) -> (String, bool) {
    let (reader, _) = reader(desk, server, id);
    let told = sound::read_check(reader);
    let said = told["said"].as_str().unwrap();
    let said = match said.rsplit_once(" It took ") {
        Some((before, took)) => {
            let (all, waiting) = took.split_once(" s, ").unwrap_or_else(|| panic!("{said}"));
            let waiting = waiting.strip_suffix(" s of it waiting for the song's bytes.").unwrap_or_else(|| panic!("{said}"));
            let (all, waiting): (f64, f64) = (all.parse().unwrap(), waiting.parse().unwrap());
            assert!(waiting <= all + 0.1, "{said}");
            before.to_string()
        }
        None => said.to_string(),
    };
    (said, told["wrong"].as_bool().unwrap())
}

/// A FLAC file of more than a megabyte, so that it comes from the store in several parts. 16-bit, 44,100 Hz,
/// two channels, 300,000 frames.
fn long_flac() -> Vec<u8> {
    let (file, _) = plain_flac(&signal(16, 2, 300_000), 2, 4096);
    assert!(file.len() as u64 > PART);
    file
}

#[test]
fn a_flac_read_from_the_store_decodes_exact() {
    let tone = fixture_bytes("tone-24-96.flac");
    let long = long_flac();
    let (tone_len, long_len) = (tone.len(), long.len());
    let line = Line::up();
    let navidrome = navidrome(vec![("tone", tone), ("long", long)], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    assert_eq!(checked(&desk, &server, "tone"), (format!("engine: read the song from the store, {tone_len} bytes. FLAC 24/96, 2 channels, 0:00. Decode: exact."), false));
    assert_eq!(checked(&desk, &server, "long"), (format!("engine: read the song from the store, {long_len} bytes. FLAC 16/44.1, 2 channels, 0:06. Decode: exact."), false));
    // The long one came in more than one part, and no byte of it twice.
    let asked = parts_asked(&navidrome, "long");
    assert!(asked.len() > 1, "{asked:?}");
    let fetched: u64 = asked.iter().map(|&(from, to)| to.min(long_len as u64 - 1) - from + 1).sum();
    assert_eq!(fetched, long_len as u64, "{asked:?}");
}

#[test]
fn what_follows_the_audio_is_kept_from_the_decoder_and_said() {
    let mut tagged = long_flac();
    tagged.extend(id3v1_tag());
    let len = tagged.len();
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", tagged)], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));
    assert_eq!(
        checked(&desk, &server, "abc"),
        (format!("engine: read the song from the store, {len} bytes. FLAC 16/44.1, 2 channels, 0:06. Decode: exact. 128 bytes after the audio were kept from the decoder."), false)
    );
}

#[test]
fn a_file_with_no_checksum_is_said_to_prove_nothing() {
    let bare = without_count_or_checksum(&fixture_bytes("tone-16-44.flac"));
    let len = bare.len();
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", bare)], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));
    assert_eq!(
        checked(&desk, &server, "abc"),
        (format!("engine: read the song from the store, {len} bytes. FLAC 16/44.1, 2 channels, 0:00. Nothing wrong found. The file carries no checksum, so nothing proves the decode."), false)
    );
}

#[test]
fn a_damaged_song_is_said_to_be_not_clean() {
    let mut damaged = long_flac();
    // One byte in the middle of the audio is changed.
    let middle = damaged.len() / 2;
    damaged[middle] ^= 0x55;
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", damaged)], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));
    let (said, wrong) = checked(&desk, &server, "abc");
    assert!(wrong, "{said}");
    assert!(said.contains(". NOT clean: 1 block of audio is damaged or missing, the samples do not match the file's own checksum"), "{said}");
}

#[test]
fn a_song_the_decoder_does_not_read_stays_with_the_web_player_and_is_not_wrong() {
    let line = Line::up();
    let navidrome = navidrome(vec![("mp3", noise(40_000, 213))], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));
    let (said, wrong) = checked(&desk, &server, "mp3");
    assert!(!wrong, "{said}");
    assert!(said.starts_with("engine: the song is in the store, and this build's decoder does not read it: ") && said.ends_with(" It stays with the web player."), "{said}");
}

#[test]
fn a_song_that_cant_be_read_and_a_reading_that_was_stopped_are_told_apart() {
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", long_flac())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(30));
    assert_eq!(checked(&desk, &server, "nothing"), ("engine: the song could not be read from the store: Navidrome has nothing with that id.".to_string(), true));

    // The line drops part way, and the reading is stopped while it waits.
    line.down_from(FIRST);
    let (reader, stop) = reader(&desk, &server, "abc");
    let said = Arc::new(Mutex::new(None));
    let into = said.clone();
    let checking = thread::spawn(move || *into.lock().unwrap() = Some(sound::read_check(reader)));
    thread::sleep(Duration::from_millis(100));
    assert!(!checking.is_finished());
    stop.store(true, Ordering::SeqCst);
    joined(checking);
    let told = said.lock().unwrap().take().unwrap();
    assert_eq!((told["said"].as_str().unwrap(), told["wrong"].as_bool().unwrap()), ("engine: the reading of the song was stopped before its end.", false));
}
