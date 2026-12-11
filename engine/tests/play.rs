//! Playing, end to end, to a pretend device: what reaches the device is compared with the file sample for sample.
//!
//! The pretend device stands in for cpal and the sound hardware. It can do what a real one does: take samples
//! as floats, refuse a rate, report another rate than it was asked for, go away in the middle of a song.

mod common;

use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use audio_probe::decode::to_f32;
use audio_probe::play::{Feed, Offer, Output, Plan, Player, Song, Wire, to_i16};
use audio_probe::source;
use common::*;

/// One time the device was opened: how, and every sample it was handed, back as the file's own numbers.
#[derive(Debug, Clone, PartialEq)]
struct Opened {
    plan: Plan,
    heard: Vec<i32>,
}

struct Pretend {
    offers: Vec<Offer>,
    /// The rate the device says it runs at once opened. None: the rate it was asked for.
    reports: Option<Option<u32>>,
    /// Goes away after this many samples.
    fails_after: Option<usize>,
    /// Says once that it was left without samples, the way a real device reports it.
    reports_a_gap: bool,
    /// Asks for samples as fast as it can, whether or not any are waiting: faster than they can be decoded.
    greedy: bool,
    never: Option<&'static str>,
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
            reports_a_gap: false,
            greedy: false,
            never: None,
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
        Ok(self.offers.clone())
    }

    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.stop();
        if !self.offers.iter().any(|offer| (offer.min_rate..=offer.max_rate).contains(&plan.rate) && offer.channels == plan.device_channels) {
            return Err("the pretend device was asked for something it never offered".to_string());
        }
        let at = {
            let mut opened = self.opened.lock().unwrap();
            opened.push(Opened { plan: *plan, heard: Vec::new() });
            opened.len() - 1
        };
        let (opened, wire, fails_after, reports_a_gap, greedy) = (self.opened.clone(), plan.wire, self.fails_after, self.reports_a_gap, self.greedy);
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        // A real device asks for a few hundred samples at a time, in its own thread.
        let chunk = usize::from(plan.device_channels) * 256;
        let device = std::thread::spawn(move || {
            if reports_a_gap {
                feed.device_gap();
            }
            let mut heard = 0;
            while !stopped.load(Relaxed) {
                // A real device asks at the pace of the music, and decoding is far faster. This loop is faster
                // than both, so it asks only when what it wants is waiting, or the end has been called.
                let ending = feed.is_ending();
                if feed.waiting() < chunk && !ending && !greedy {
                    std::thread::yield_now();
                    continue;
                }
                // Each kind of number is turned back into the file's own, to be compared with the file.
                let (real, back): (usize, Vec<i32>) = match wire {
                    Wire::F32 => {
                        let mut out = vec![9.0f32; chunk];
                        let real = feed.pull(&mut out, to_f32);
                        (real, out.iter().map(|sample| (f64::from(*sample) * 2_147_483_648.0) as i32).collect())
                    }
                    Wire::I32 => {
                        let mut out = vec![9i32; chunk];
                        let real = feed.pull(&mut out, |sample| sample);
                        (real, out)
                    }
                    Wire::I16 => {
                        let mut out = vec![9i16; chunk];
                        let real = feed.pull(&mut out, to_i16);
                        (real, out.iter().map(|sample| i32::from(*sample) << 16).collect())
                    }
                };
                assert!(back[real..].iter().all(|sample| *sample == 0), "what is not music must be silence");
                opened.lock().unwrap()[at].heard.extend_from_slice(&back[..real]);
                heard += real;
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
    let (source, tally) = source::counted(Box::new(Cursor::new(bytes)));
    Song { source, tally, extension: Some("flac".to_string()), if_cut_off: "the file could not be read to its end" }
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
    assert_eq!((played, finished), (vec![true, true], true), "{lines:?}");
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
    assert_eq!(played, [true], "it still plays: the line is the warning");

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
    assert_eq!(lines[0], "  Problem: can't decode this: it is not FLAC or WAV, the only kinds this build reads. Or the file is empty.");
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
    let clean = fixture_bytes("tone-24-96.flac");
    // Cut inside the first block, inside the last, and before anything that reads as a file at all.
    for left in [2, 3_000, clean.len() - 300] {
        let (source, tally) = source::counted(Box::new(Breaks { bytes: Cursor::new(clean.clone()), left }));
        let cut_off = Song { source, tally, extension: Some("flac".to_string()), if_cut_off: "the connection dropped before the whole song arrived. Try again" };
        let mut device = Pretend::scarlett();
        let mut lines = Vec::new();
        let mut player = Player::new(&mut device);
        let played = player.play(cut_off, &mut |line| lines.push(line.to_string()));
        let finished = player.finish(&mut |line| lines.push(line.to_string()));
        assert!(!played && finished, "cut after {left} bytes: {lines:?}");
        let problems: Vec<&String> = lines.iter().filter(|line| line.contains("Problem")).collect();
        assert_eq!(problems, ["  Problem: the connection dropped before the whole song arrived. Try again."], "cut after {left} bytes: one reason, in those words: {lines:?}");
    }
}

#[test]
fn a_device_that_goes_away_stops_the_playing_and_says_why() {
    let mut device = Pretend::scarlett();
    device.fails_after = Some(3_000);
    // Long enough to more than fill the queue, so the decoder is waiting on the device when it goes.
    let long = signal(16, 2, 300_000);
    let (played, finished, lines) = play_all(&mut device, vec![plain_flac(&long, 2, 4_096).0, fixture_bytes("tone-16-44.flac")]);
    assert_eq!(lines[0], "  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect");
    assert_eq!(lines[1], "  Problem: the device went away. Playing stopped.");
    assert!(!played[0], "{lines:?}");
    // The next song is tried, on a device opened afresh. This one goes away again, and that is said too.
    assert_eq!(lines[2], "  FLAC 16/44.1 -> Pretend Solo 44100 Hz, bit-perfect");
    assert_eq!(lines[3], "Problem: the device went away. Playing stopped.");
    assert!(!finished);
    assert_eq!(lines.len(), 4, "nothing is said about gaps when the playing broke off: {lines:?}");
    assert!(device.opened()[0].heard[..] == long.iter().map(|sample| sample << 16).collect::<Vec<_>>()[..device.opened()[0].heard.len()], "what was heard before it went is the start of the song");
}

#[test]
fn a_gap_the_device_reports_is_said_at_the_end() {
    let mut device = Pretend::scarlett();
    device.reports_a_gap = true;
    let (played, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-16-44.flac")]);
    assert_eq!((played, finished), (vec![true], false), "{lines:?}");
    assert_eq!(lines[1], "Problem: the device was left waiting for samples once. That is a gap in the sound.");

    // Twice: once at each rate.
    let mut device = Pretend::scarlett();
    device.reports_a_gap = true;
    let (_, finished, lines) = play_all(&mut device, vec![fixture_bytes("tone-16-44.flac"), fixture_bytes("tone-24-96.flac")]);
    assert!(!finished);
    assert_eq!(lines[2], "Problem: the device was left waiting for samples 2 times. Each is a gap in the sound.");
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
    // It is said, with the count. (Only if it happened: on a very slow machine the device might never be short.)
    let last = lines.last().unwrap();
    if finished {
        assert_eq!(last, "The device was never left waiting for samples: no gaps.");
    } else {
        assert!(last.starts_with("Problem: the device was left waiting for samples ") && last.ends_with("a gap in the sound."), "{last}");
    }
}

#[test]
fn playing_nothing_says_nothing() {
    let mut device = Pretend::scarlett();
    let (played, finished, lines) = play_all(&mut device, Vec::new());
    assert_eq!((played, finished, lines), (Vec::new(), true, Vec::<String>::new()));
    assert!(device.opened().is_empty());
}
