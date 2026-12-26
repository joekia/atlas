//! Playing, end to end, to a pretend device: what reaches the device is compared with the file sample for sample.
//!
//! The pretend device stands in for cpal and the sound hardware. It can do what a real one does: take samples
//! as floats, refuse a rate, report another rate than it was asked for, go away in the middle of a song, say
//! that it fell behind, refuse to open. It keeps its own count of the silences it was handed between music.
//!
//! What it can't stand in for is `output.rs`, the code that talks to cpal. No test runs that: the Mac does.

mod common;

use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use audio_probe::play::{Feed, Offer, Opening, Output, Plan, Player, Song, Wire};
use audio_probe::source;
use common::*;

/// One time the device was opened: how, and every sample it was handed, back as the file's own numbers.
#[derive(Debug, Clone, PartialEq)]
struct Opened {
    plan: Plan,
    heard: Vec<i32>,
    /// Each time the device was handed silence after music and then music again, by its own record: how many
    /// samples it had heard when the silence began, and how many samples of silence there were.
    gaps: Vec<(usize, usize)>,
}

struct Pretend {
    offers: Vec<Offer>,
    /// The rate the device says it runs at once opened. None: the rate it was asked for.
    reports: Option<Option<u32>>,
    /// Goes away after this many samples.
    fails_after: Option<usize>,
    /// Goes away only the first time it is opened.
    fails_once: bool,
    /// Says that it fell behind before it has asked for a single sample.
    overload_at_start: bool,
    /// Says once that it fell behind, right after the first request that music filled.
    overload_in_music: bool,
    /// Asks for samples as fast as it can, whether or not any are waiting: faster than they can be decoded.
    greedy: bool,
    never: Option<&'static str>,
    /// Can't be opened, and why.
    refuses: Option<&'static str>,
    /// Can't say what it offers, and why.
    offers_fail: Option<&'static str>,
    /// Stops asking for this long, once, right after the first request that music filled. The device keeps
    /// a clock of its own, which moves on by the length of each buffer it asks for: no real time passes.
    pauses_for: Option<Duration>,
    /// Asks for nothing until this is set: a device slower than the decoder, so the queue fills up.
    held: Option<Arc<AtomicBool>>,
    /// The queue of each opening, for a test to look into.
    feeds: Arc<Mutex<Vec<Arc<Feed>>>>,
    opened: Arc<Mutex<Vec<Opened>>>,
    running: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
}

impl Pretend {
    /// A two-output device that takes floats at the usual rates, as cpal shows a Scarlett on the Mac.
    fn scarlett() -> Pretend {
        Pretend::offering(&[44_100, 48_000, 88_200, 96_000, 176_400, 192_000], 2, Wire::F32)
    }

    fn offering(rates: &[u32], channels: u16, wire: Wire) -> Pretend {
        Pretend {
            offers: rates.iter().map(|rate| Offer { channels, min_rate: *rate, max_rate: *rate, wire }).collect(),
            reports: None,
            fails_after: None,
            fails_once: false,
            overload_at_start: false,
            overload_in_music: false,
            greedy: false,
            never: None,
            refuses: None,
            offers_fail: None,
            pauses_for: None,
            held: None,
            feeds: Arc::default(),
            opened: Arc::default(),
            running: None,
        }
    }

    fn opened(&self) -> Vec<Opened> {
        self.opened.lock().unwrap().clone()
    }
}

impl Output for Pretend {
    fn name(&self) -> String {
        "Pretend Solo".to_string()
    }

    fn offers(&self) -> Result<Vec<Offer>, String> {
        match self.offers_fail {
            Some(why) => Err(why.to_string()),
            None => Ok(self.offers.clone()),
        }
    }

    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.stop();
        if let Some(why) = self.refuses {
            return Err(why.to_string());
        }
        if !self.offers.iter().any(|offer| (offer.min_rate..=offer.max_rate).contains(&plan.rate) && offer.channels == plan.device_channels) {
            return Err("the pretend device was asked for something it never offered".to_string());
        }
        let at = {
            let mut opened = self.opened.lock().unwrap();
            opened.push(Opened { plan: *plan, heard: Vec::new(), gaps: Vec::new() });
            opened.len() - 1
        };
        self.feeds.lock().unwrap().push(feed.clone());
        let fails_after = if self.fails_once && at > 0 { None } else { self.fails_after };
        let (opened, wire, greedy, held) = (self.opened.clone(), plan.wire, self.greedy, self.held.clone());
        let (overload_at_start, mut overload_due) = (self.overload_at_start, self.overload_in_music);
        let mut pause_due = self.pauses_for;
        // The device's own clock: it moves on by the time one buffer plays for, each time the device asks.
        let tick = Duration::from_nanos(256 * 1_000_000_000 / u64::from(plan.rate));
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        // A real device asks for a few hundred samples at a time, in its own thread.
        let chunk = usize::from(plan.device_channels) * 256;
        let device = std::thread::spawn(move || {
            if overload_at_start {
                feed.device_overload();
            }
            let mut heard = 0;
            let (mut silent_after_music, mut silent_from, mut silent) = (false, 0, 0);
            let (mut clock, mut last_was_music) = (Instant::now(), false);
            while !stopped.load(Relaxed) {
                if held.as_ref().is_some_and(|held| !held.load(Relaxed)) {
                    std::thread::yield_now();
                    continue;
                }
                // A real device asks at the pace of the music, and decoding is far faster. This loop is faster
                // than both, so it asks only when what it wants is waiting, or the end has been called.
                let ending = feed.is_ending();
                if feed.waiting() < chunk && !ending && !greedy {
                    std::thread::yield_now();
                    continue;
                }
                clock += tick;
                if last_was_music {
                    clock += pause_due.take().unwrap_or_default();
                }
                // Each kind of number is turned back into the file's own, to be compared with the file.
                let (real, back): (usize, Vec<i32>) = match wire {
                    Wire::F32 => {
                        let mut out = vec![9.0f32; chunk];
                        let real = feed.pull_f32(&mut out, clock);
                        (real, out.iter().map(|sample| (f64::from(*sample) * 2_147_483_648.0) as i32).collect())
                    }
                    Wire::I32 => {
                        let mut out = vec![9i32; chunk];
                        let real = feed.pull_i32(&mut out, clock);
                        (real, out)
                    }
                    Wire::I24In32 | Wire::I24 => unreachable!("only Windows' exclusive mode has these: see tests/alone.rs"),
                    Wire::I16 => {
                        let mut out = vec![9i16; chunk];
                        let real = feed.pull_i16(&mut out, clock);
                        (real, out.iter().map(|sample| i32::from(*sample) << 16).collect())
                    }
                };
                assert!(back[real..].iter().all(|sample| *sample == 0), "what is not music must be silence");
                last_was_music = real == chunk;
                // The device's own record of gaps: silence after music, and then music again.
                let mut gap = None;
                if real > 0 && silent_after_music {
                    gap = Some((silent_from, silent));
                    silent_after_music = false;
                }
                heard += real;
                if real < chunk && heard > 0 {
                    if !silent_after_music {
                        (silent_after_music, silent_from, silent) = (true, heard, 0);
                    }
                    silent += chunk - real;
                }
                {
                    let mut opened = opened.lock().unwrap();
                    opened[at].heard.extend_from_slice(&back[..real]);
                    opened[at].gaps.extend(gap);
                }
                if overload_due && real == chunk {
                    feed.device_overload();
                    overload_due = false;
                }
                if fails_after.is_some_and(|limit| heard >= limit) {
                    feed.fail("the device went away".to_string());
                    return;
                }
                if ending && real == 0 {
                    return;
                }
            }
        });
        self.running = Some((stop, device));
        Ok(self.reports.unwrap_or(Some(plan.rate)))
    }

    fn stop(&mut self) {
        if let Some((stop, device)) = self.running.take() {
            stop.store(true, Relaxed);
            device.join().unwrap();
        }
    }

    fn never_exact(&self) -> Option<&'static str> {
        self.never
    }
}

fn song(bytes: Vec<u8>) -> Song {
    // The name's ending is only a hint: a WAV file is told from a FLAC file by what is in it.
    // Read ahead, as `audio-probe play` reads a file or a stream.
    let (source, tally) = source::counted_ahead(Box::new(Cursor::new(bytes)));
    Song { source, tally, extension: Some("flac".to_string()), if_cut_off: "the file could not be read to its end" }
}

const NO_GAPS: &str = "The device was never left waiting for samples: no gaps.";

/// The lines at the end for these gaps, as a 44.1 kHz stereo device recorded them itself: how many there were,
/// then where each of the first ten fell. `songs` is each song's number and the sample it starts at. Nothing
/// for no gaps.
fn gap_lines(gaps: &[(usize, usize)], songs: &[(u64, usize)]) -> Vec<String> {
    let mut lines = match gaps.len() {
        0 => return Vec::new(),
        1 => vec!["Problem: the device was left waiting for samples once. That is a gap in the sound.".to_string()],
        count => vec![format!("Problem: the device was left waiting for samples {count} times. Each is a gap in the sound.")],
    };
    let second = 88_200.0;
    for (at, silent) in gaps.iter().take(10) {
        let (number, start) = songs.iter().rev().find(|(_, start)| start <= at).unwrap();
        let into = ((at - start) as f64 / second) as u64;
        lines.push(format!("  {}:{:02} into song {number}: {:.2} s of silence.", into / 60, into % 60, *silent as f64 / second));
    }
    if gaps.len() > 10 {
        lines.push(format!("  And {} more.", gaps.len() - 10));
    }
    lines
}

/// What a device with two outputs should be handed for a test file: the file's samples, left-justified in 32
/// bits as the decoder gives them, a mono file on both outputs.
fn expected(bits: u32, channels: usize, frames: usize) -> Vec<i32> {
    let samples = signal(bits, channels, frames).into_iter().map(|sample| sample << (32 - bits));
    if channels == 1 { samples.flat_map(|sample| [sample, sample]).collect() } else { samples.collect() }
}

/// Plays these files in turn. Gives back what each `play` returned, what `finish` returned, and every line said.
fn play_all(device: &mut Pretend, files: Vec<Vec<u8>>) -> (Vec<bool>, bool, Vec<String>) {
    let mut lines = Vec::new();
    let mut player = Player::new(device);
    let played: Vec<bool> = files.into_iter().map(|file| player.play(song(file), &mut |line| lines.push(line.to_string()))).collect();
    let finished = player.finish(&mut |line| lines.push(line.to_string()));
    (played, finished, lines)
}

#[test]
fn what_reaches_the_device_is_the_file_sample_for_sample() {
    for wire in [Wire::F32, Wire::I32] {
        for (name, bits, rate, channels, frames) in TONES {
            let mut device = Pretend::offering(&[44_100, 48_000, 96_000], 2, wire);
            let (played, finished, lines) = play_all(&mut device, vec![fixture_bytes(name)]);
            assert_eq!((played, finished), (vec![true], true), "{name}: {lines:?}");
            let opened = device.opened();
            assert_eq!(opened.len(), 1, "{name}");
            assert_eq!(opened[0].plan, Plan { rate, device_channels: 2, file_channels: channels as u16, wire }, "{name}");
            assert!(opened[0].heard == expected(bits, channels, frames), "{name} as {wire:?}: the device was handed something else");
            let mono = if channels == 1 { " (mono, sent to both outputs)" } else { "" };
            let readout = format!("  FLAC {bits}/{} -> Pretend Solo {rate} Hz, bit-perfect{mono}", audio_probe::decode::khz(rate));
            assert_eq!(lines, [readout.as_str(), "The device was never left waiting for samples: no gaps."], "{name}");
        }
    }
}

#[test]
fn sixteen_bit_numbers_carry_a_sixteen_bit_file_and_not_a_deeper_one() {
    let mut device = Pretend::offering(&[44_100, 96_000], 2, Wire::I16);
    let (played, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-16-44.flac"), fixture_bytes("tone-24-96.flac")]);
    assert_eq!((played, finished), (vec![true, false], true), "a song that is not bit-perfect plays, and the run does not pass: {lines:?}");
    assert_eq!(lines[0], "  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect");
    assert_eq!(lines[1], "  FLAC 24/96 -> Pretend Solo 96000 Hz, NOT bit-perfect: the file's samples have 24 bits, and 16 get through to the device");
    let opened = device.opened();
    assert!(opened[0].heard == expected(16, 2, 4_410));
    // The deeper file still plays: its top 16 bits.
    let top: Vec<i32> = expected(24, 2, 9_600).iter().map(|sample| sample >> 16 << 16).collect();
    assert!(opened[1].heard == top);
}

#[test]
fn songs_at_one_rate_follow_on_with_nothing_between_them() {
    let mut device = Pretend::scarlett();
    let tone = fixture_bytes("tone-24-96.flac");
    let (played, finished, lines) = play_all(&mut device, vec![tone.clone(), tone.clone(), tone]);
    assert_eq!((played, finished), (vec![true; 3], true), "{lines:?}");
    let opened = device.opened();
    assert_eq!(opened.len(), 1, "the device is opened once and left open");
    let once = expected(24, 2, 9_600);
    assert!(opened[0].heard == [&once[..], &once[..], &once[..]].concat(), "three songs, back to back, nothing added and nothing lost");
    assert_eq!(lines.len(), 4);
    assert!(lines[..3].iter().all(|line| line == "  FLAC 24/96 -> Pretend Solo 96000 Hz, bit-perfect"), "{lines:?}");
}

#[test]
fn a_mono_song_and_a_stereo_song_at_one_rate_share_the_open_device() {
    // Made here: 48 kHz stereo, to sit beside the 48 kHz mono test file. 16 bits, as the little writer makes them.
    let stereo = signal(16, 2, 2_000);
    let (stereo_file, _) = plain_flac(&stereo, 2, 500);
    let stereo_file = at_48k(stereo_file);
    let mut device = Pretend::scarlett();
    let (played, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-24-48-mono.flac"), stereo_file]);
    assert_eq!((played, finished), (vec![true, true], true), "{lines:?}");
    let opened = device.opened();
    assert_eq!(opened.len(), 1);
    let both = [expected(24, 1, 4_800), stereo.iter().map(|sample| sample << 16).collect()].concat();
    assert!(opened[0].heard == both);
    assert_eq!(lines[0], "  FLAC 24/48 -> Pretend Solo 48000 Hz, bit-perfect (mono, sent to both outputs)");
    assert_eq!(lines[1], "  FLAC 16/48 -> Pretend Solo 48000 Hz, bit-perfect");
}

/// Rewrites the rate in a file from `plain_flac` (44.1 kHz) to 48 kHz: in the header, and in every block.
fn at_48k(mut file: Vec<u8>) -> Vec<u8> {
    // The header packs the rate into 20 bits from byte 18 on.
    let packed = u64::from_be_bytes(file[18..26].try_into().unwrap());
    let packed = (packed & !(0xf_ffffu64 << 44)) | (48_000u64 << 44);
    file[18..26].copy_from_slice(&packed.to_be_bytes());
    let starts = flac_block_starts(&file);
    for (at, start) in starts.iter().enumerate() {
        // Each block says the rate again as a code in the low half of its third byte: 9 is 44.1 kHz, 10 is 48.
        assert_eq!(file[start + 2] & 0x0f, 9);
        file[start + 2] = (file[start + 2] & 0xf0) | 10;
        let own_check = start + 7;
        file[own_check] = flac_header_check(&file[*start..own_check]);
        let end = starts.get(at + 1).copied().unwrap_or(file.len());
        recheck_flac_block(&mut file[*start..end]);
    }
    file
}

#[test]
fn a_change_of_rate_plays_the_first_song_out_and_opens_the_device_again() {
    let mut device = Pretend::scarlett();
    let (played, finished, lines) =
        play_all(&mut device, vec![fixture_bytes("tone-16-44.flac"), fixture_bytes("tone-24-96.flac"), fixture_bytes("tone-16-44.flac")]);
    assert_eq!((played, finished), (vec![true; 3], true), "{lines:?}");
    let opened = device.opened();
    assert_eq!(opened.iter().map(|open| open.plan.rate).collect::<Vec<_>>(), [44_100, 96_000, 44_100], "the device follows each file");
    // Each song is whole, in the opening meant for it: nothing of one song is played at another's rate.
    assert!(opened[0].heard == expected(16, 2, 4_410));
    assert!(opened[1].heard == expected(24, 2, 9_600));
    assert!(opened[2].heard == expected(16, 2, 4_410));
    assert_eq!(
        lines,
        [
            "  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect",
            "  FLAC 24/96 -> Pretend Solo 96000 Hz, bit-perfect",
            "  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect",
            "The device was never left waiting for samples: no gaps.",
        ]
    );
}

#[test]
fn a_device_that_does_not_follow_the_file_is_never_called_bit_perfect() {
    let mut stuck = Pretend::scarlett();
    stuck.reports = Some(Some(48_000));
    let (played, _, lines) = play_all(&mut stuck, vec![fixture_bytes("tone-24-96.flac")]);
    assert_eq!(lines[0], "  FLAC 24/96 -> Pretend Solo 48000 Hz, NOT bit-perfect: the device is running at 48000 Hz, not the file's 96000 Hz");
    assert_eq!(played, [false], "the run does not pass");
    assert!(stuck.opened()[0].heard == expected(24, 2, 9_600), "it still plays, whole: the line is the warning");

    let mut silent = Pretend::scarlett();
    silent.reports = Some(None);
    let (_, _, lines) = play_all(&mut silent, vec![fixture_bytes("tone-24-96.flac")]);
    assert_eq!(lines[0], "  FLAC 24/96 -> Pretend Solo, NOT bit-perfect: the device's rate could not be read back");

    let mut shared = Pretend::scarlett();
    shared.never = Some("on Windows this build plays through shared mode, where Windows mixes and resamples");
    let (_, _, lines) = play_all(&mut shared, vec![fixture_bytes("tone-24-96.flac")]);
    assert_eq!(lines[0], "  FLAC 24/96 -> Pretend Solo 96000 Hz, NOT bit-perfect: on Windows this build plays through shared mode, where Windows mixes and resamples");
}

#[test]
fn a_song_the_device_cannot_take_is_skipped_and_the_next_one_plays() {
    let mut device = Pretend::offering(&[44_100, 48_000], 2, Wire::F32);
    let (played, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-24-96.flac"), fixture_bytes("tone-16-44.flac")]);
    assert_eq!((played, finished), (vec![false, true], true), "{lines:?}");
    assert_eq!(lines[0], "  Problem: FLAC 24/96: the device can't run at the file's rate, 96000 Hz. It offers: 44100, 48000 Hz. Not played.");
    assert_eq!(lines[1], "  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect");
    let opened = device.opened();
    assert_eq!(opened.len(), 1, "the device is never opened at a rate near the file's");
    assert!(opened[0].heard == expected(16, 2, 4_410));

    // Too many channels for the device.
    let six = signal(16, 6, 600);
    let mut device = Pretend::scarlett();
    let (played, _, lines) = play_all(&mut device, vec![plain_flac(&six, 6, 200).0]);
    assert_eq!(played, [false]);
    assert_eq!(lines, ["  Problem: FLAC 16/44.1: the file has 6 channels and the device has 2. Nothing is mixed down in this build. Not played."]);
    assert!(device.opened().is_empty());
}

#[test]
fn what_is_not_music_is_said_and_the_next_song_plays() {
    let mut device = Pretend::scarlett();
    let (played, finished, lines) = play_all(&mut device, vec![b"Not music at all. ".repeat(200), fixture_bytes("tone-16-44.flac")]);
    assert_eq!((played, finished), (vec![false, true], true), "{lines:?}");
    assert_eq!(lines[0], "  Problem: can't decode this: the file is empty or its audio format is unsupported.");
    assert!(device.opened()[0].heard == expected(16, 2, 4_410));
}

#[test]
fn a_damaged_song_plays_what_is_whole_and_is_said_to_be_damaged() {
    let mut damaged = fixture_bytes("tone-24-96.flac");
    let middle = flac_block_starts(&damaged)[1] + 200;
    damaged[middle] ^= 0x10;
    let mut device = Pretend::scarlett();
    let (played, finished, lines) = play_all(&mut device, vec![damaged, fixture_bytes("tone-24-96.flac")]);
    assert_eq!((played, finished), (vec![false, true], true), "{lines:?}");
    assert_eq!(lines[0], "  FLAC 24/96 -> Pretend Solo 96000 Hz, bit-perfect");
    assert_eq!(
        lines[1],
        "  Problem: this song did not decode cleanly, so what was played is not all of it or not all right. `audio-probe verify` says what is wrong with it."
    );
    // The damaged block (4,096 frames, the second of three) is left out, not played wrong.
    let whole = expected(24, 2, 9_600);
    let heard = &device.opened()[0].heard;
    assert!(heard[..4_096 * 2] == whole[..4_096 * 2] && heard[4_096 * 2..(9_600 - 4_096) * 2] == whole[8_192 * 2..]);
    assert!(heard[(9_600 - 4_096) * 2..] == whole[..], "and the next song follows whole");
}

#[test]
fn damage_is_said_whichever_way_it_shows() {
    let said = "  Problem: this song did not decode cleanly, so what was played is not all of it or not all right. `audio-probe verify` says what is wrong with it.";
    let clean = fixture_bytes("tone-24-96.flac");
    let starts = flac_block_starts(&clean);
    // A hole in the middle of a file that carries no checksum: only the count of holes shows it.
    let mut hole = without_count_or_checksum(&clean);
    hole[starts[1] + 200] ^= 0x10;
    // The last block gone from a file with no checksum: only the count of frames shows it.
    let mut short = clean[..starts[2]].to_vec();
    short[FLAC_MD5_AT..FLAC_MD5_AT + 16].fill(0);
    // One sample changed and the block's own check made to fit: only the file's checksum shows it.
    let mut wrong = clean.clone();
    wrong[starts[1] + 200] ^= 0x10;
    recheck_flac_block(&mut wrong[starts[1]..starts[2]]);
    for (what, file) in [("a hole", hole), ("frames missing", short), ("wrong samples", wrong)] {
        let mut device = Pretend::scarlett();
        let (played, finished, lines) = play_all(&mut device, vec![file]);
        assert_eq!((played, finished), (vec![false], true), "{what}: {lines:?}");
        assert_eq!(lines[1], said, "{what}");
    }
}

/// A source that breaks off after so many bytes, as a dropped connection does.
struct Breaks {
    bytes: Cursor<Vec<u8>>,
    left: usize,
}

impl std::io::Read for Breaks {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.left == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::ConnectionReset, "the line went dead"));
        }
        let most = out.len().min(self.left);
        let read = self.bytes.read(&mut out[..most])?;
        self.left -= read;
        Ok(read)
    }
}

#[test]
fn a_song_that_stops_arriving_is_said_in_the_words_for_where_it_came_from() {
    // Long enough that much of it is decoded and queued before the break: the end of a file is held back
    // until its last block is found, so a short file gives nothing at all when it is cut.
    let long = signal(16, 2, 300_000);
    let clean = plain_flac(&long, 2, 4_096).0;
    let whole: Vec<i32> = long.iter().map(|sample| sample << 16).collect();
    // Cut before anything that reads as a file at all, inside the first block, in the middle, and near the end.
    for left in [2, 3_000, clean.len() / 2, clean.len() - 300] {
        let (source, tally) = source::counted_ahead(Box::new(Breaks { bytes: Cursor::new(clean.clone()), left }));
        let cut_off = Song { source, tally, extension: Some("flac".to_string()), if_cut_off: "the connection dropped before the whole song arrived. Try again" };
        let mut device = Pretend::scarlett();
        let mut lines = Vec::new();
        let mut player = Player::new(&mut device);
        let played = player.play(cut_off, &mut |line| lines.push(line.to_string()));
        let finished = player.finish(&mut |line| lines.push(line.to_string()));
        assert!(!played && finished, "cut after {left} bytes: {lines:?}");
        let problems: Vec<&String> = lines.iter().filter(|line| line.contains("Problem")).collect();
        assert_eq!(problems, ["  Problem: the connection dropped before the whole song arrived. Try again."], "cut after {left} bytes: one reason, in those words: {lines:?}");
        // What did reach the device is the start of the song: nothing twice, nothing out of place.
        let heard: Vec<i32> = device.opened().into_iter().flat_map(|open| open.heard).collect();
        assert!(heard[..] == whole[..heard.len()], "cut after {left} bytes");
        assert_eq!(heard.is_empty(), left < clean.len() / 2, "cut after {left} bytes: {} samples were heard", heard.len());
    }
}

#[test]
fn a_device_that_goes_away_stops_the_playing_and_says_why() {
    let mut device = Pretend::scarlett();
    device.fails_after = Some(3_000);
    // A long song: the device goes while the decoder is still at work on it.
    let long = signal(16, 2, 300_000);
    let (played, finished, lines) = play_all(&mut device, vec![plain_flac(&long, 2, 4_096).0, fixture_bytes("tone-16-44.flac")]);
    assert_eq!(lines[0], "  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect");
    assert_eq!(lines[1], "  Problem: the device went away. Playing stopped.");
    assert!(!played[0], "{lines:?}");
    // The next song is tried, on a device opened afresh. This one goes away again, and that is said too.
    assert_eq!(lines[2], "  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect");
    assert_eq!(lines[3], "Problem: the device went away. The end of the last song was not played.");
    assert!(!finished);
    assert_eq!(lines.len(), 4, "nothing is said about gaps when the playing broke off: {lines:?}");
    assert!(device.opened()[0].heard[..] == long.iter().map(|sample| sample << 16).collect::<Vec<_>>()[..device.opened()[0].heard.len()], "what was heard before it went is the start of the song");
}

#[test]
fn nothing_is_said_about_gaps_once_the_device_has_broken_a_song_off() {
    // One song, and the device goes away in the middle of it.
    let mut device = Pretend::scarlett();
    device.fails_after = Some(3_000);
    let (played, _, lines) = play_all(&mut device, vec![plain_flac(&signal(16, 2, 300_000), 2, 4_096).0]);
    assert_eq!(lines, ["  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect", "  Problem: the device went away. Playing stopped."]);
    assert_eq!(played, [false]);
}

#[test]
fn a_device_that_goes_away_at_a_change_of_rate_is_blamed_on_the_song_that_lost_its_end() {
    // The first song is short: all of it is queued, and nothing of it has gone out, when the second comes.
    let mut device = Pretend::scarlett();
    device.fails_after = Some(3_000);
    let (played, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-16-44.flac"), fixture_bytes("tone-24-96.flac")]);
    assert_eq!(
        lines,
        [
            "  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect",
            "  Problem: the device went away. The end of the song before this one was not played.",
            "  FLAC 24/96 -> Pretend Solo 96000 Hz, bit-perfect",
            "Problem: the device went away. The end of the last song was not played.",
        ]
    );
    assert_eq!((played, finished), (vec![true, false], false), "the run does not pass");
}

#[test]
fn a_break_off_at_a_change_of_rate_is_remembered_to_the_end() {
    // Only the first opening goes away. The second song plays whole, on the device opened afresh.
    let mut device = Pretend::scarlett();
    device.fails_after = Some(3_000);
    device.fails_once = true;
    let (played, _, lines) = play_all(&mut device, vec![fixture_bytes("tone-16-44.flac"), fixture_bytes("tone-24-96.flac")]);
    assert_eq!(
        lines,
        [
            "  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect",
            "  Problem: the device went away. The end of the song before this one was not played.",
            "  FLAC 24/96 -> Pretend Solo 96000 Hz, bit-perfect",
        ],
        "and nothing is said about gaps: the sound was not whole"
    );
    assert_eq!(played, [true, false]);
    assert!(device.opened()[1].heard == expected(24, 2, 9_600));
}

#[test]
fn a_device_that_cannot_be_opened_or_asked_what_it_offers_is_said_and_nothing_plays() {
    let mut busy = Pretend::scarlett();
    busy.refuses = Some("something else has it to itself");
    let (played, finished, lines) = play_all(&mut busy, vec![fixture_bytes("tone-16-44.flac")]);
    assert_eq!(lines, ["  Problem: FLAC 16/44.1: the device could not be opened: something else has it to itself. Not played."]);
    assert_eq!((played, finished), (vec![false], true));

    let mut mute = Pretend::scarlett();
    mute.offers_fail = Some("it did not answer");
    let (played, finished, lines) = play_all(&mut mute, vec![fixture_bytes("tone-16-44.flac")]);
    assert_eq!(lines, ["  Problem: FLAC 16/44.1: what the device offers could not be read: it did not answer. Not played."]);
    assert_eq!((played, finished), (vec![false], true));
    assert!(mute.opened().is_empty());
}

#[test]
fn a_file_with_no_audio_in_it_is_a_problem_and_leaves_the_device_alone() {
    let tone = fixture_bytes("tone-24-96.flac");
    let mut device = Pretend::scarlett();
    let (played, finished, lines) = play_all(&mut device, vec![tone.clone(), wav(&[], 16, 48_000, 2), tone]);
    assert_eq!(
        lines,
        [
            "  FLAC 24/96 -> Pretend Solo 96000 Hz, bit-perfect",
            "  Problem: WAV 16/48: no audio came out of it. Not played.",
            "  FLAC 24/96 -> Pretend Solo 96000 Hz, bit-perfect",
            NO_GAPS,
        ]
    );
    assert_eq!((played, finished), (vec![true, false, true], true));
    // The device was not closed and opened at 48 kHz for nothing: the two songs around it follow on.
    let opened = device.opened();
    assert_eq!(opened.len(), 1);
    let once = expected(24, 2, 9_600);
    assert!(opened[0].heard == [&once[..], &once[..]].concat());
}

#[test]
fn a_device_that_says_it_fell_behind_while_music_played_is_said_at_the_end() {
    let once = "Problem: the device said once that it fell behind while music was playing. That can be a click or a gap in the sound.";
    let mut device = Pretend::scarlett();
    device.overload_in_music = true;
    let (played, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-16-44.flac")]);
    assert_eq!((played, finished), (vec![true], false), "{lines:?}");
    assert_eq!(lines[1..], [once]);

    // Twice: once at each rate.
    let mut device = Pretend::scarlett();
    device.overload_in_music = true;
    let (_, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-16-44.flac"), fixture_bytes("tone-24-96.flac")]);
    assert!(!finished);
    assert_eq!(lines[2..], ["Problem: the device said 2 times that it fell behind while music was playing. Each can be a click or a gap in the sound."]);

    // It is still said when the device then goes away.
    let mut device = Pretend::scarlett();
    device.overload_in_music = true;
    device.fails_after = Some(30_000);
    let (_, finished, lines) = play_all(&mut device, vec![plain_flac(&signal(16, 2, 300_000), 2, 4_096).0]);
    assert!(!finished);
    assert_eq!(lines[1..], ["  Problem: the device went away. Playing stopped.", once]);
}

#[test]
fn a_device_that_says_it_fell_behind_before_the_music_has_not_broken_the_sound() {
    let mut device = Pretend::scarlett();
    device.overload_at_start = true;
    let (played, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-16-44.flac")]);
    assert_eq!((played, finished), (vec![true], true), "{lines:?}");
    assert_eq!(lines[1..], [NO_GAPS]);
}

#[test]
fn a_device_slower_than_the_decoder_is_waited_for_with_two_seconds_queued() {
    let mut device = Pretend::scarlett();
    let release = Arc::new(AtomicBool::new(false));
    device.held = Some(release.clone());
    let feeds = device.feeds.clone();
    // Longer than the queue holds: 300,000 frames is 6.8 seconds at 44.1 kHz.
    let long = signal(16, 2, 300_000);
    // Two seconds of stereo at 44.1 kHz.
    const FULL: usize = 176_400;
    let watcher = std::thread::spawn(move || {
        let waiting = || feeds.lock().unwrap().first().map(|feed| feed.waiting()).unwrap_or(0);
        // The device takes nothing yet, so the decoder fills the queue, and then has to wait.
        let started = Instant::now();
        let mut most = 0;
        while most < FULL && started.elapsed() < Duration::from_secs(30) {
            most = most.max(waiting());
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(100));
        let still = waiting();
        release.store(true, Relaxed);
        (most, still)
    });
    let (played, finished, lines) = play_all(&mut device, vec![plain_flac(&long, 2, 4_096).0, fixture_bytes("tone-16-44.flac")]);
    assert_eq!(watcher.join().unwrap(), (FULL, FULL), "the queue fills to two seconds and no further");
    assert_eq!((played, finished), (vec![true, true], true), "{lines:?}");
    // From then on the decoder is the one waiting, as with a real device. Every sample still arrives, the
    // second song right behind the first.
    let opened = device.opened();
    assert_eq!(opened.len(), 1);
    let both = [long.iter().map(|sample| sample << 16).collect(), expected(16, 2, 4_410)].concat();
    assert!(opened[0].heard == both, "every sample arrives, once and in order");
    assert!(opened[0].gaps.is_empty(), "and the device was never handed silence in the middle");
    assert_eq!(lines.last().unwrap(), NO_GAPS);
}

#[test]
fn a_device_left_short_gets_silence_and_loses_no_music() {
    // This device asks far faster than music can be decoded, so it is left short again and again.
    let mut device = Pretend::scarlett();
    device.greedy = true;
    let long = signal(16, 2, 200_000);
    let (played, finished, lines) = play_all(&mut device, vec![plain_flac(&long, 2, 4_096).0, fixture_bytes("tone-16-44.flac")]);
    assert_eq!(played, [true, true], "{lines:?}");
    let opened = device.opened();
    assert_eq!(opened.len(), 1);
    let both = [long.iter().map(|sample| sample << 16).collect(), expected(16, 2, 4_410)].concat();
    assert!(opened[0].heard == both, "every sample still arrives, once and in order");
    // It is said, with the count, and the count is the device's own. (How often it happens is up to the
    // machine: on a very slow one the device might never be left short.)
    // The second song starts where the first ends: 200,000 frames, two samples each.
    let mut said = gap_lines(&opened[0].gaps, &[(1, 0), (2, 400_000)]);
    if said.is_empty() {
        said.push(NO_GAPS.to_string());
    }
    assert_eq!(lines[2..], said[..], "what is said about gaps is the device's own record of them");
    assert_eq!(finished, opened[0].gaps.is_empty());
}

#[test]
fn gaps_before_the_device_went_away_are_still_said() {
    // Left short again and again, and then gone, in the middle of the song.
    let mut device = Pretend::scarlett();
    device.greedy = true;
    device.fails_after = Some(150_000);
    // The first thing asked for is not music and plays nothing. The song after it is still the second.
    let (played, finished, lines) = play_all(&mut device, vec![b"Not music at all. ".repeat(200), plain_flac(&signal(16, 2, 300_000), 2, 4_096).0]);
    assert_eq!(played, [false, false]);
    assert_eq!(lines[2], "  Problem: the device went away. Playing stopped.");
    // The record is the device's own, up to the moment it went.
    let said = gap_lines(&device.opened()[0].gaps, &[(2, 0)]);
    assert_eq!(lines[3..], said[..]);
    assert_eq!(finished, said.is_empty());
}

#[test]
fn a_device_that_stops_asking_for_a_while_is_said_at_the_end() {
    let mut device = Pretend::scarlett();
    device.pauses_for = Some(Duration::from_millis(3_200));
    let (played, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-16-44.flac")]);
    assert_eq!((played, finished), (vec![true], false), "{lines:?}");
    assert_eq!(lines[1..], ["Problem: the device stopped asking for samples once, for 3.2 s. The sound stopped for that long. Nothing was lost."]);
    assert!(device.opened()[0].heard == expected(16, 2, 4_410), "nothing was lost");

    // Twice: once at each rate.
    let mut device = Pretend::scarlett();
    device.pauses_for = Some(Duration::from_millis(700));
    let (_, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-16-44.flac"), fixture_bytes("tone-24-96.flac")]);
    assert!(!finished);
    assert_eq!(lines[2..], ["Problem: the device stopped asking for samples 2 times, the longest for 0.7 s. The sound stopped each time. Nothing was lost."]);
}

#[test]
fn playing_nothing_says_nothing() {
    let mut device = Pretend::scarlett();
    let (played, finished, lines) = play_all(&mut device, Vec::new());
    assert_eq!((played, finished, lines), (Vec::new(), true, Vec::<String>::new()));
    assert!(device.opened().is_empty());
}

/// One thing in a list for `play_all`: its lines, and its file or why it could not be opened.
fn opening(lines: &[&str], file: Result<Vec<u8>, &str>) -> Opening {
    Opening { lines: lines.iter().map(|line| line.to_string()).collect(), song: file.map(song).map_err(str::to_string) }
}

/// Plays a list through `Player::play_all`. Gives back what it returned, what `finish` returned, every line said.
fn play_list(device: &mut Pretend, count: usize, open: &(dyn Fn(usize) -> Opening + Sync)) -> (bool, bool, Vec<String>) {
    let mut lines = Vec::new();
    let mut player = Player::new(device);
    let played = player.play_all(count, open, &mut |line| lines.push(line.to_string()));
    let finished = player.finish(&mut |line| lines.push(line.to_string()));
    (played, finished, lines)
}

const TONE_READOUT: &str = "  FLAC 24/96 -> Pretend Solo 96000 Hz, bit-perfect";

#[test]
fn a_list_plays_in_order_and_each_things_lines_come_before_it() {
    let mut device = Pretend::scarlett();
    let tone = fixture_bytes("tone-24-96.flac");
    let asked = Mutex::new(Vec::new());
    let (played, finished, lines) = play_list(&mut device, 3, &|place| {
        asked.lock().unwrap().push(place);
        match place {
            0 => opening(&["one"], Ok(tone.clone())),
            1 => opening(&["two", "  looked for two"], Err("couldn't open it: it is not there")),
            _ => opening(&["three", "  found three"], Ok(tone.clone())),
        }
    });
    assert_eq!(*asked.lock().unwrap(), [0, 1, 2], "each is opened once, in order");
    assert_eq!(
        lines,
        ["one", TONE_READOUT, "two", "  looked for two", "  Problem: couldn't open it: it is not there.", "three", "  found three", TONE_READOUT, NO_GAPS]
    );
    assert_eq!((played, finished), (false, true), "one of them did not play");
    let opened = device.opened();
    assert_eq!(opened.len(), 1);
    let once = expected(24, 2, 9_600);
    assert!(opened[0].heard == [&once[..], &once[..]].concat(), "the two songs, back to back");

    // All of them good: true. Nothing to play: true, and nothing is opened.
    let mut device = Pretend::scarlett();
    let (played, finished, lines) = play_list(&mut device, 2, &|_| opening(&[], Ok(tone.clone())));
    assert_eq!((played, finished), (true, true), "{lines:?}");
    assert_eq!(lines, [TONE_READOUT, TONE_READOUT, NO_GAPS]);
    let (played, _, lines) = play_list(&mut device, 0, &|_| panic!("there is nothing to open"));
    assert!(played && lines.is_empty());
}

/// A reader that counts what it hands out. Once it has handed out `gate_at` bytes it waits, once, for `gate`
/// to be set, and keeps whether that came in time.
struct Gated {
    bytes: Cursor<Vec<u8>>,
    handed: Arc<AtomicUsize>,
    gate_at: usize,
    gate: Arc<(Mutex<bool>, Condvar)>,
    in_time: Arc<Mutex<Option<bool>>>,
}

impl std::io::Read for Gated {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.handed.load(Relaxed) >= self.gate_at && self.in_time.lock().unwrap().is_none() {
            let (set, changed) = &*self.gate;
            let (set, _) = changed.wait_timeout_while(set.lock().unwrap(), Duration::from_secs(10), |set| !*set).unwrap();
            *self.in_time.lock().unwrap() = Some(*set);
        }
        let n = self.bytes.read(out)?;
        self.handed.fetch_add(n, Relaxed);
        Ok(n)
    }
}

/// Thirty seconds of sound at 48 kHz, as a WAV file: 192,000 bytes for each second, after 44 for the header.
fn thirty_seconds() -> (Vec<u8>, usize) {
    let frames = 48_000 * 30;
    (wav(&signal(16, 2, frames), 16, 48_000, 2), frames)
}

#[test]
fn the_next_song_is_opened_twenty_seconds_before_this_one_ends_and_not_at_its_start() {
    let (long, frames) = thirty_seconds();
    let tone = fixture_bytes("tone-24-96.flac");
    let handed = Arc::new(AtomicUsize::new(0));
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let in_time = Arc::new(Mutex::new(None));
    let handed_when_opened = Mutex::new(None);
    let mut device = Pretend::scarlett();
    let (played, finished, lines) = play_list(&mut device, 2, &|place| {
        if place == 0 {
            // Read as the decoder asks, so that how much has been read says how far the decoder has come.
            // The reader stops when 24 of the 30 seconds have been read, until the next song is being opened.
            let gated = Gated { bytes: Cursor::new(long.clone()), handed: handed.clone(), gate_at: 192_000 * 24, gate: gate.clone(), in_time: in_time.clone() };
            let (source, tally) = source::counted(Box::new(gated));
            return Opening { lines: Vec::new(), song: Ok(Song { source, tally, extension: Some("wav".to_string()), if_cut_off: "cut off" }) };
        }
        *handed_when_opened.lock().unwrap() = Some(handed.load(Relaxed));
        let (set, changed) = &*gate;
        *set.lock().unwrap() = true;
        changed.notify_all();
        opening(&[], Ok(tone.clone()))
    });
    assert_eq!((played, finished), (true, true), "{lines:?}");
    assert_eq!(*in_time.lock().unwrap(), Some(true), "the next song was not being opened when 6 seconds of this one were left");
    // 20 seconds before the end is 10 seconds in. The decoder had come that far, so that much had been read.
    let read = handed_when_opened.lock().unwrap().expect("the second song was opened");
    assert!(read >= 192_000 * 10, "the next song was opened when only {read} bytes of this one had been read");
    let opened = device.opened();
    assert!(opened[0].heard == expected(16, 2, frames), "the long song arrived whole");
    assert!(opened[1].heard == expected(24, 2, 9_600));
}

#[test]
fn a_song_is_told_once_that_its_end_is_near() {
    let (long, _) = thirty_seconds();
    let noise_file = noise(5_000, 3);
    for (file, times) in [(long, 1), (fixture_bytes("tone-24-96.flac"), 1), (noise_file, 0)] {
        let mut device = Pretend::scarlett();
        let mut player = Player::new(&mut device);
        let mut told = 0;
        player.play_then(song(file), &mut |_| {}, &mut || told += 1);
        player.finish(&mut |_| {});
        assert_eq!(told, times);
    }
}

#[test]
fn a_song_that_was_slow_to_open_is_said() {
    let mut device = Pretend::scarlett();
    let tone = fixture_bytes("tone-24-96.flac");
    let (played, finished, lines) = play_list(&mut device, 2, &|place| {
        if place == 1 {
            std::thread::sleep(Duration::from_millis(1_050));
        }
        opening(&[["one", "two"][place]], Ok(tone.clone()))
    });
    assert_eq!((played, finished), (true, true), "{lines:?}");
    assert_eq!(lines.len(), 6, "{lines:?}");
    assert_eq!(lines[..3], ["one", TONE_READOUT, "two"]);
    assert!(lines[3].starts_with("  Note: this took 1.") && lines[3].ends_with(" s to open."), "{lines:?}");
    assert_eq!(lines[4..], [TONE_READOUT, NO_GAPS]);
    // The wait was for the opening, not in the sound: the two songs still met with nothing between them.
    let opened = device.opened();
    assert_eq!(opened.len(), 1);
    assert!(opened[0].gaps.is_empty());
}

#[test]
fn an_opening_that_stops_dead_is_a_problem_and_the_rest_plays() {
    let mut device = Pretend::scarlett();
    let tone = fixture_bytes("tone-24-96.flac");
    let (played, finished, lines) = play_list(&mut device, 3, &|place| {
        if place == 1 {
            // Stops the thread the way a crash does, without printing the crash into the test's output.
            std::panic::resume_unwind(Box::new("the opening died"));
        }
        opening(&[], Ok(tone.clone()))
    });
    assert_eq!((played, finished), (false, true));
    assert_eq!(lines, [TONE_READOUT, "  Problem: it could not be opened: the opening of it stopped part way.", TONE_READOUT, NO_GAPS]);
    let once = expected(24, 2, 9_600);
    assert!(device.opened()[0].heard == [&once[..], &once[..]].concat());
}
