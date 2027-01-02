//! Playing: everything about it that needs no sound device.
//!
//! What to ask a device for, whether what reaches it is the file untouched, the queue between the decoder and
//! the device, and the loop that plays one song after another. The part that talks to a real device is
//! `output.rs`, built only on the Mac and on Windows. Everything here runs anywhere, and the tests play to a
//! pretend device.
//!
//! "Bit-perfect" here means what the engine itself can vouch for: every sample of the file was handed to the
//! device unchanged, and the device said it was running at the file's rate. What the system does after that
//! is outside the engine: only a recording of the device's output can prove it.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use symphonia::core::io::MediaSource;

use crate::correct::Filters;
use crate::decode::{self, Checksum, Decoder, Format};
use crate::source::Tally;

/// How samples are handed to a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    /// 32-bit floats. What the Mac takes.
    F32,
    /// 32-bit whole numbers.
    I32,
    /// 24-bit whole numbers in four bytes: the last byte is empty. Windows' exclusive mode only, as the next one.
    I24In32,
    /// 24-bit whole numbers in three bytes.
    I24,
    /// 16-bit whole numbers.
    I16,
}

impl Wire {
    /// How many bits of a sample get through this way. A 32-bit float holds 24 exactly.
    pub fn carries(self) -> u32 {
        match self {
            Wire::F32 | Wire::I24In32 | Wire::I24 => 24,
            Wire::I32 => 32,
            Wire::I16 => 16,
        }
    }

    /// How many bytes one sample takes.
    pub fn bytes(self) -> usize {
        match self {
            Wire::F32 | Wire::I32 | Wire::I24In32 => 4,
            Wire::I24 => 3,
            Wire::I16 => 2,
        }
    }
}

/// One thing a device says it can do: this many channels, at any rate from `min_rate` to `max_rate`, with
/// samples sent this way. Most devices give one of these for each rate, with the two rates the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    pub channels: u16,
    pub min_rate: u32,
    pub max_rate: u32,
    pub wire: Wire,
}

/// One output device, as the system describes it: what `audio-probe devices` shows, and what the app tells
/// its pages (`sound::devices`). `output::list` fills these in on the Mac and on Windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    /// True for the one the system plays to by default.
    pub is_default: bool,
    /// The rate it is running at now, or why that could not be read.
    pub rate_now: Result<u32, String>,
    /// What it can do, or why that could not be read.
    pub offers: Result<Vec<Offer>, String>,
}

/// What to ask a device for, to play one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// The file's own rate. The device is asked for exactly this, never anything near it.
    pub rate: u32,
    pub device_channels: u16,
    pub file_channels: u16,
    pub wire: Wire,
}

impl Plan {
    /// True when a device opened for `other` can go on playing this without being opened again. The file's
    /// own channel count does not matter for that: a mono song and a stereo song fit the same open device.
    fn same_stream(&self, other: &Plan) -> bool {
        (self.rate, self.device_channels, self.wire) == (other.rate, other.device_channels, other.wire)
    }
}

/// Picks what to ask the device for. An error is a sentence for the user, without its full stop.
///
/// The rate is never bargained over here: `format` has the rate the samples will have. Whoever plays to a device that
/// does not have the file's own rate changes the samples first, at the rate `rate_for` gives, and says so.
pub fn plan(format: &Format, offers: &[Offer]) -> Result<Plan, String> {
    let file_channels = u16::try_from(format.channels).unwrap_or(u16::MAX);
    let at_rate: Vec<&Offer> = offers.iter().filter(|offer| (offer.min_rate..=offer.max_rate).contains(&format.sample_rate)).collect();
    if at_rate.is_empty() {
        let offered = rates(offers);
        let offered = if offered.is_empty() { "nothing this build can send".to_string() } else { offered };
        return Err(format!("the device can't run at the file's rate, {} Hz. It offers: {offered}", format.sample_rate));
    }
    // A mono song goes to the first two outputs when there are two.
    let wanted = if file_channels == 1 { 2 } else { file_channels };
    let too_narrow = |offer: &Offer| format.bits.is_some_and(|bits| bits > offer.wire.carries());
    // Of the offers with room for the file's channels: first one that carries every bit, then the one nearest
    // the channels wanted, then floats before whole numbers.
    let best = at_rate.iter().filter(|offer| offer.channels >= file_channels).min_by_key(|offer| {
        let order = match offer.wire {
            Wire::F32 => 0,
            Wire::I32 => 1,
            Wire::I24In32 => 2,
            Wire::I24 => 3,
            Wire::I16 => 4,
        };
        (too_narrow(offer), offer.channels.abs_diff(wanted), order)
    });
    let Some(best) = best else {
        let most = at_rate.iter().map(|offer| offer.channels).max().unwrap_or(0);
        return Err(format!(
            "the file has {} channels and the device has {most}. Nothing is mixed down in this build",
            format.channels
        ));
    };
    Ok(Plan { rate: format.sample_rate, device_channels: best.channels, file_channels, wire: best.wire })
}

/// The rate a file is played at: its own when the device has it. When it does not, as with AirPods, which only run at
/// 48 kHz, the song has to be taken to another one (`mix::Stream`): the nearest above, which loses nothing, or else
/// the highest there is. None when the device offers nothing.
pub fn rate_for(format: &Format, offers: &[Offer]) -> Option<u32> {
    let wide = |offer: &&Offer| usize::from(offer.channels) >= format.channels;
    // The rates with room for the file's channels, when there are any.
    let any = offers.iter().any(|offer| wide(&offer));
    let offers = || offers.iter().filter(move |offer| !any || wide(offer));
    let own = format.sample_rate;
    if offers().any(|offer| (offer.min_rate..=offer.max_rate).contains(&own)) {
        return Some(own);
    }
    offers().map(|offer| offer.min_rate).filter(|rate| *rate > own).min().or_else(|| offers().map(|offer| offer.max_rate).max())
}

/// The rates a device offers, as a list for a person: "44100, 48000, 96000 Hz".
pub fn rates(offers: &[Offer]) -> String {
    let mut spans: Vec<(u32, u32)> = offers.iter().map(|offer| (offer.min_rate, offer.max_rate)).collect();
    spans.sort_unstable();
    spans.dedup();
    if spans.is_empty() {
        return String::new();
    }
    let list: Vec<String> = spans.iter().map(|(min, max)| if min == max { min.to_string() } else { format!("{min} to {max}") }).collect();
    format!("{} Hz", list.join(", "))
}

/// Whether the file's samples reach the device untouched, as far as the engine can vouch for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Every sample is handed over unchanged and the device says it runs at the file's rate.
    /// The note says how, when it is not the plain case.
    BitPerfect(Option<&'static str>),
    /// Not, and why.
    Not(String),
}

/// Decides the verdict. `device_rate` is the rate the device reported after it was opened. `never` is a reason
/// why nothing played through this kind of output is ever untouched, when there is one.
pub fn verdict(format: &Format, plan: &Plan, device_rate: Option<u32>, never: Option<&str>) -> Verdict {
    if let Some(why) = never {
        return Verdict::Not(why.to_string());
    }
    let Some(device_rate) = device_rate else {
        return Verdict::Not("the device's rate could not be read back".to_string());
    };
    if device_rate != format.sample_rate {
        return Verdict::Not(format!("the device is running at {device_rate} Hz, not the file's {} Hz", format.sample_rate));
    }
    if format.lossy() {
        return Verdict::Not(format!("{} is a lossy codec", format.kind));
    }
    let Some(bits) = format.bits else {
        return Verdict::Not("the file doesn't say how many bits its samples have".to_string());
    };
    if bits > plan.wire.carries() {
        return Verdict::Not(format!("the file's samples have {bits} bits, and {} get through to the device", plan.wire.carries()));
    }
    Verdict::BitPerfect((plan.file_channels == 1 && plan.device_channels >= 2).then_some("mono, sent to both outputs"))
}

/// The one line printed for each song: `FLAC 24/96 -> Scarlett Solo 96000 Hz, bit-perfect`.
pub fn readout(format: &Format, device: &str, device_rate: Option<u32>, verdict: &Verdict) -> String {
    let rate = device_rate.map(|rate| format!(" {rate} Hz")).unwrap_or_default();
    let verdict = match verdict {
        Verdict::BitPerfect(None) => "bit-perfect".to_string(),
        Verdict::BitPerfect(Some(note)) => format!("bit-perfect ({note})"),
        Verdict::Not(why) => format!("NOT bit-perfect: {why}"),
    };
    format!("{} -> {device}{rate}, {verdict}", format.readout())
}

/// What the app's player bar shows of a song the engine plays: the same facts as `readout`, set out the
/// way the design system's format readout has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The line for the record: what `readout` gives.
    pub line: String,
    /// True when it is bit-perfect.
    pub exact: bool,
    /// For the bar. Bit-perfect: `FLAC 24/96 → Scarlett Solo 96 kHz`, with a note when there is one.
    /// Not: a full sentence that says so and why.
    pub short: String,
    /// The file and the device alone: `FLAC 24/96 → Scarlett Solo 96 kHz`.
    pub to: String,
}

impl Shown {
    /// What the bar shows while the song goes over into the next one: no sample goes out as it came then.
    pub fn in_a_mix(&self) -> (bool, String) {
        (false, format!("{}. Not bit-perfect: one song is going over into the next.", self.to))
    }

    /// What the bar shows while the sound is corrected for these headphones, with the volume at this many percent.
    pub fn corrected(&self, headphones: &str, percent: u32) -> (bool, String) {
        let not = if self.exact { format!("{}. Not bit-perfect: corrected for the {headphones}.", self.to) } else { format!("{} And corrected for the {headphones}.", self.short) };
        (false, if percent >= 100 { not } else { format!("{not} The volume here is at {}.", level(percent)) })
    }

    /// What the bar shows with the app's volume at this many percent: whether the song is bit-perfect,
    /// and the line. At full the volume changes nothing. Below full no song is bit-perfect, and the line
    /// is a sentence that says so.
    pub fn at_volume(&self, percent: u32) -> (bool, String) {
        if percent >= 100 {
            return (self.exact, self.short.clone());
        }
        let level = level(percent);
        if self.exact {
            (false, format!("{}. Not bit-perfect: the volume here is at {level}.", self.to))
        } else {
            (false, format!("{} And the volume here is at {level}.", self.short))
        }
    }
}

/// The gain that leaves every sample as it is.
pub const FULL: u32 = 1 << 24;

/// How far the gain moves with each sample towards the one asked for, so that a change of volume makes
/// no click: all the way from silent to full in 4096 samples, a few hundredths of a second.
const RAMP: u32 = FULL / 4096;

/// The gain for a volume of this many percent, out of `FULL`. 100 and more is `FULL`: the samples go
/// untouched. 0 is silence. Between them it is the cube of the share, which sounds even to the ear:
/// half the slider is 18 dB down, and the bottom of it 120 dB.
pub fn gain(percent: u32) -> u32 {
    if percent >= 100 {
        return FULL;
    }
    let share = f64::from(percent) / 100.0;
    ((share * share * share * f64::from(FULL)).round() as u32).min(FULL - 1)
}

/// How many dB down a volume of this many percent is: 0 at full, and none at 0, which is silence.
pub fn decibels(percent: u32) -> Option<f64> {
    match percent {
        0 => None,
        100.. => Some(0.0),
        percent => Some(60.0 * (f64::from(percent) / 100.0).log10()),
    }
}

fn level(percent: u32) -> String {
    match decibels(percent) {
        Some(db) => format!("{percent} percent ({db:.1} dB)"),
        None => "0 percent, silent".to_string(),
    }
}

/// A sample turned down by this gain. At `FULL` it is the same sample.
fn turned(sample: i32, gain: u32) -> i32 {
    ((i64::from(sample) * i64::from(gain)) >> 24) as i32
}

/// What the bar shows for a song, from the same facts as `readout`.
pub fn shown(format: &Format, device: &str, device_rate: Option<u32>, verdict: &Verdict) -> Shown {
    let rate = device_rate.map(|rate| format!(" {} kHz", crate::decode::khz(rate))).unwrap_or_default();
    let to = format!("{} \u{2192} {device}{rate}", format.readout());
    let (exact, short) = match verdict {
        Verdict::BitPerfect(None) => (true, to.clone()),
        Verdict::BitPerfect(Some(note)) => (true, format!("{to} ({note})")),
        Verdict::Not(why) => (false, format!("{to}. Not bit-perfect: {why}.")),
    };
    Shown { line: readout(format, device, device_rate, verdict), exact, short, to }
}

/// Which device to play to when the app has one chosen. The chosen one, when it is connected. When it is
/// not, the one `pick` gives with nothing asked for (the system's default output), and a line that says so.
/// With nothing chosen, the same as `pick`.
pub fn pick_chosen(names: &[String], default: Option<usize>, chosen: Option<&str>) -> Result<(usize, Option<String>), String> {
    let Some(chosen) = chosen else { return pick(names, default, None) };
    if let Some(at) = names.iter().position(|name| name == chosen) {
        return Ok((at, None));
    }
    let (at, _) = pick(names, default, None)?;
    Ok((at, Some(format!("The device chosen in the app, {chosen}, is not connected. Playing to {}.", names[at]))))
}

/// Lays a block of the file's samples out the way the device takes them: each frame as `device_channels`
/// samples. A mono file goes to the first two outputs. Outputs the file has nothing for get silence.
/// Replaces what was in `out`.
pub fn spread(block: &[i32], plan: &Plan, out: &mut Vec<i32>) {
    let (file, device) = (usize::from(plan.file_channels), usize::from(plan.device_channels));
    out.clear();
    if file == device {
        out.extend_from_slice(block);
        return;
    }
    for frame in block.chunks_exact(file) {
        let at = out.len();
        out.resize(at + device, 0);
        if file == 1 {
            out[at] = frame[0];
            if device >= 2 {
                out[at + 1] = frame[0];
            }
        } else {
            out[at..at + file.min(device)].copy_from_slice(&frame[..file.min(device)]);
        }
    }
}

/// Which device to play to, out of the output devices with these names. `default` is the place in the list of
/// the one the system plays to by default.
///
/// With `wanted`: the one device whose name holds those letters, in upper or lower case. Without: the default,
/// which on a Mac is the one ticked in its Sound menu. The second part of the answer is a line to tell the
/// user, when the choice is one they may not expect. An error is a sentence without its full stop.
pub fn pick(names: &[String], default: Option<usize>, wanted: Option<&str>) -> Result<(usize, Option<String>), String> {
    let holds = |name: &String, letters: &str| name.to_lowercase().contains(&letters.to_lowercase());
    if names.is_empty() {
        return Err("there is no sound output device to play to".to_string());
    }
    let default = default.filter(|at| *at < names.len());
    let Some(wanted) = wanted else {
        return match default {
            Some(at) => Ok((at, None)),
            None => Err(format!("the system names no default output. Choose a device. The devices are: {}", names.join(", "))),
        };
    };
    let found: Vec<usize> = (0..names.len()).filter(|at| holds(&names[*at], wanted)).collect();
    // The ones called exactly that: a whole name wins over names that only hold it.
    let exact: Vec<usize> = found.iter().copied().filter(|at| names[*at].eq_ignore_ascii_case(wanted)).collect();
    let among = if exact.is_empty() { &found } else { &exact };
    match among[..] {
        [at] => Ok((at, None)),
        [] => Err(format!("no output device has \"{wanted}\" in its name. The devices are: {}", names.join(", "))),
        [first, ..] if among.iter().all(|at| names[*at].eq_ignore_ascii_case(&names[first])) => {
            // Devices that share a whole name: one pair of headphones can be there twice, by wire and by
            // radio. No name tells them apart. The system's default does.
            match default.filter(|at| among.contains(at)) {
                Some(at) => Ok((
                    at,
                    Some(format!("{} output devices are called {}. Playing to the one that is the system's default output.", among.len(), names[at])),
                )),
                None => Err(format!(
                    "{} output devices are called {}, and a name can't tell them apart. Make the one you want the system's default output, then run this again",
                    among.len(),
                    names[first]
                )),
            }
        }
        _ => {
            let these: Vec<&str> = among.iter().map(|at| names[*at].as_str()).collect();
            Err(format!("more than one output device has \"{wanted}\" in its name: {}. Give more of the name", these.join(", ")))
        }
    }
}

/// What to say when the device tells a playing stream that its rate was changed. `wanted` is the rate the
/// stream was opened at, `now` the rate read from the device after the news. A sentence without its full stop.
///
/// The sound library stops the stream on any such news, without looking at the rate. So the news can be about
/// a change that changed nothing, or about this tool's own change, arriving late: then the rate still fits.
pub fn rate_news(wanted: u32, now: Option<u32>) -> String {
    match now {
        Some(now) if now == wanted => format!(
            "the device said its rate was changed while it was playing, though it still runs at {now} Hz. That can be news of this tool's own change of rate, arriving late"
        ),
        Some(now) => format!("something else changed the device's rate to {now} Hz while it was playing"),
        None => "the device's rate was changed while it was playing, and the new rate could not be read".to_string(),
    }
}

/// A sample as a 16-bit whole number: its top 16 bits. Exact for a 16-bit file.
pub fn to_i16(sample: i32) -> i16 {
    (sample >> 16) as i16
}

/// How long of sound the queue holds. The decoder is far faster than the device, so the queue is nearly always
/// full, and this is how long the next song has to get started before the device runs dry.
const QUEUE_SECONDS: u32 = 2;
/// How much must be waiting before the device is fed at all, as a fraction of a second: 1/4.
const HEAD_START: u32 = 4;
/// The longest a device is believed to take until what it is handed is heard.
const MOST_LATE: Duration = Duration::from_secs(2);
/// How long `push` and `finish` wait for a device that has stopped asking for samples.
const STALLED: Duration = Duration::from_secs(10);
/// A device asks for samples every few thousandths of a second. One that asks, and then not again for this
/// long while music is going out, was paused or held up: the sound stopped for that time.
const PAUSE: Duration = Duration::from_millis(500);
/// The most gaps whose place and length a queue keeps. More are still counted.
const GAPS_KEPT: usize = 32;
/// The most gaps whose place and length are said at the end of a run.
const GAPS_SAID: usize = 10;
/// A single read of a song's bytes that takes this long is said: it is half of what the queue holds.
const SLOW_READ: Duration = Duration::from_secs(1);

/// What `push` says between a jump (`Feed::flush`) and the queue being filled from the new place.
pub const JUMPED: &str = "the song jumped to another place";
/// What `push` says after the music was cut (`Feed::cut`).
pub const CUT: &str = "the song was stopped";

/// One gap: silence the device was given between music and more music.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    /// How many samples the device had been handed when the silence began.
    pub at: u64,
    /// How many samples of silence it was given before music came again.
    pub silent: u64,
}

/// The queue between the decoder and the device.
///
/// One side pushes samples as fast as it can decode them and is made to wait when the queue is full. The other
/// side is the device, which pulls a few thousand samples many times a second and can never be made to wait:
/// when there is nothing for it, it plays silence. Silence with music before it and music after it is a gap
/// in the sound, and it is counted. Silence before the first sample or after the last is not.
///
/// The device's side takes a lock for a moment each time it asks. That is good enough to prove the sound path,
/// and it shows up honestly: if it ever makes the device late, the device says it fell behind, and that is
/// counted too. The app's engine will want a queue with no lock in it.
pub struct Feed {
    state: Mutex<FeedState>,
    changed: Condvar,
    /// The most samples the queue holds.
    room: usize,
    /// How many more than that, once the song is to move to another device (`holds_more`).
    more: AtomicUsize,
    /// How many samples must be waiting before the device is fed.
    head_start: usize,
    /// How long `push` and `finish` wait for a device that has stopped asking for samples.
    patience: Duration,
    /// The gain asked for, out of `FULL`. Whoever made the queue can change it while it plays.
    volume: Arc<AtomicU32>,
    /// The headphones the sound is corrected for, by their number (`correct::numbered`), or 0. The same.
    corrects: Arc<AtomicU32>,
    /// See `heard_after`, in millionths of a second.
    late: AtomicU32,
    /// See `emptied`.
    emptied: AtomicU32,
}

struct FeedState {
    /// The correction it stays with, once its song goes on on another output (`leaves`).
    keeps: Option<u32>,
    queue: VecDeque<i32>,
    /// True while the device is being fed. It starts once enough is waiting, and stops when the queue runs dry.
    flowing: bool,
    /// True once nothing more is coming: the device plays out what is queued.
    ending: bool,
    /// True once the end has been called and the device has taken the last sample.
    played_out: bool,
    /// Samples queued so far, whether or not the device has taken them yet.
    pushed: u64,
    /// Samples handed to the device.
    handed_over: u64,
    /// True while the last thing the device was given is silence that came after music.
    silent_after_music: bool,
    /// While that is true: how many samples the device had been handed when the silence began, and how many
    /// samples of silence it has been given since.
    silent_from: u64,
    silent: u64,
    /// Times the device was given silence between music and more music.
    gaps: u64,
    /// Where the first of those gaps fell and how long each was.
    marks: Vec<Gap>,
    /// When the device last asked for samples, by the clock of whoever calls for it.
    asked: Option<Instant>,
    /// Times the device did not ask for `PAUSE` or longer while music was going out, and the longest of them.
    pauses: u64,
    longest_pause: Duration,
    /// The longest the device was kept waiting for music it asked for: the wait for this lock, and the copy.
    slowest_answer: Duration,
    /// Times the device said it fell behind while it was being given music.
    overloads: u64,
    /// Why playing can't go on, once the device has said so.
    failed: Option<String>,
    /// True when that was for nothing: the device was stopped over news that changed nothing (`rate_told`).
    /// It is given silence until it has been started again (`start_again`), and what is queued waits.
    for_nothing: bool,
    /// True when it failed for this: the device was given back in a pause, and could not be had again.
    given_away: bool,
    /// True while the music is paused: the device is given silence, and what is queued waits.
    held: bool,
    /// True from a jump until the queue is filled from the new place: the device is given silence.
    flushed: bool,
    /// True once music has gone out since the start, or since the last jump. Silence before that is no gap.
    started: bool,
    /// The gain the last sample went out with. It follows the gain asked for, a little with each sample.
    gain: u32,
    filters: Filters,
}

impl Feed {
    /// A queue for a device opened at this rate with this many channels.
    pub fn new(rate: u32, channels: u16) -> Arc<Feed> {
        Feed::with_patience(rate, channels, STALLED)
    }

    /// As `new`, for a caller that says itself how long `push` and `finish` wait for a device that has
    /// stopped asking for samples.
    pub fn with_patience(rate: u32, channels: u16, patience: Duration) -> Arc<Feed> {
        Feed::with_volume(rate, channels, patience, Arc::new(AtomicU32::new(FULL)), Arc::default())
    }

    /// As `with_patience`, with a volume the caller holds and can change while the queue plays: a gain
    /// out of `FULL` (see `gain`), and with headphones to correct for (see `correct::numbered`). At `FULL`, and with
    /// none, every sample goes to the device as it came.
    pub fn with_volume(rate: u32, channels: u16, patience: Duration, volume: Arc<AtomicU32>, corrects: Arc<AtomicU32>) -> Arc<Feed> {
        let second = rate as usize * usize::from(channels);
        Arc::new(Feed {
            state: Mutex::new(FeedState {
                keeps: None,
                queue: VecDeque::with_capacity(second * QUEUE_SECONDS as usize),
                flowing: false,
                ending: false,
                played_out: false,
                pushed: 0,
                handed_over: 0,
                silent_after_music: false,
                silent_from: 0,
                silent: 0,
                gaps: 0,
                // Room for all of them now: the device's side must never have to ask the system for memory.
                marks: Vec::with_capacity(GAPS_KEPT),
                asked: None,
                pauses: 0,
                longest_pause: Duration::ZERO,
                slowest_answer: Duration::ZERO,
                overloads: 0,
                failed: None,
                for_nothing: false,
                given_away: false,
                held: false,
                flushed: false,
                started: false,
                // A song starts at the volume asked for, with nothing to follow.
                gain: volume.load(Ordering::Relaxed).min(FULL),
                filters: Filters::new(rate, channels),
            }),
            changed: Condvar::new(),
            room: second * QUEUE_SECONDS as usize,
            more: AtomicUsize::new(0),
            head_start: second / HEAD_START as usize,
            patience,
            volume,
            corrects,
            late: AtomicU32::new(0),
            emptied: AtomicU32::new(0),
        })
    }

    fn state(&self) -> MutexGuard<'_, FeedState> {
        // A lock is "poisoned" when a thread stopped with an error while holding it. The numbers behind it are
        // still whole here, and the device must never be stopped by another thread's trouble.
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Queues samples for the device, waiting while the queue is full. An error is why playing can't go on.
    pub fn push(&self, mut samples: &[i32]) -> Result<(), String> {
        self.push_from(&mut samples)
    }

    /// As `push`, for a caller that may go on after an error: what was queued is taken off the front of
    /// `samples`, so that the rest can be given once the device runs again.
    pub fn push_from(&self, samples: &mut &[i32]) -> Result<(), String> {
        let mut state = self.state();
        while !samples.is_empty() {
            if let Some(why) = &state.failed {
                return Err(why.clone());
            }
            if state.flushed {
                return Err(JUMPED.to_string());
            }
            let room = self.room + self.more.load(Ordering::Relaxed);
            let space = room.saturating_sub(state.queue.len());
            if space == 0 {
                let (next, waited) = self.changed.wait_timeout(state, self.patience).unwrap_or_else(|poisoned| poisoned.into_inner());
                state = next;
                // A device that is given silence because the music is paused takes nothing, and is not stuck.
                if waited.timed_out() && state.queue.len() >= room && state.failed.is_none() && !state.held {
                    return Err("the device stopped taking samples".to_string());
                }
                continue;
            }
            let (now, later) = samples.split_at(space.min(samples.len()));
            state.queue.extend(now);
            state.pushed += now.len() as u64;
            *samples = later;
        }
        Ok(())
    }

    /// Says nothing more is coming, and waits until the device has played out what is queued.
    pub fn finish(&self) -> Result<(), String> {
        let mut state = self.state();
        state.ending = true;
        loop {
            if let Some(why) = &state.failed {
                return Err(why.clone());
            }
            if state.played_out {
                return Ok(());
            }
            let before = state.queue.len();
            let (next, waited) = self.changed.wait_timeout(state, self.patience).unwrap_or_else(|poisoned| poisoned.into_inner());
            state = next;
            if waited.timed_out() && state.queue.len() == before && !state.played_out && state.failed.is_none() {
                return Err("the device stopped taking samples".to_string());
            }
        }
    }

    /// Has the device take what is queued without waiting for a head start. For when no more can be
    /// queued until the device has taken some of this: a very short song with the next one behind it.
    pub fn flow_now(&self) {
        let mut state = self.state();
        state.flowing |= !state.queue.is_empty();
    }

    /// Says nothing more is coming, without waiting: the device plays out what is queued. `is_played_out`
    /// says when it has. For a caller that has other things to watch meanwhile.
    pub fn end(&self) {
        self.state().ending = true;
        self.changed.notify_all();
    }

    /// True once the end has been called and the device has taken the last sample.
    pub fn is_played_out(&self) -> bool {
        self.state().played_out
    }

    /// Why playing can't go on, once the device has said so or the music was cut.
    pub fn failure(&self) -> Option<String> {
        self.state().failed.clone()
    }

    /// Pauses the music: from the device's next asking on it is given silence, and what is queued waits.
    /// No sample is lost or given twice, and the silence is not a gap: it was asked for. Whoever is pushing
    /// is made to wait, for as long as it takes.
    pub fn hold(&self) {
        self.state().held = true;
    }

    /// Goes on after a pause, with the sample that was next when it began.
    pub fn go_on(&self) {
        self.state().held = false;
        self.changed.notify_all();
    }

    /// True while the music is paused.
    pub fn is_held(&self) -> bool {
        self.state().held
    }

    /// Waits for as long as the music is paused, and no longer than until it is cut.
    pub fn waits_while_held(&self) {
        let mut state = self.state();
        while state.held && !state.played_out {
            state = self.changed.wait(state).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    /// Empties the queue, for a jump to another place in the song. From the device's next asking on it is
    /// given silence, and whoever is pushing is told (`JUMPED`) and nothing more is taken, until `refill`.
    /// So nothing from the old place can go out after this.
    pub fn flush(&self) {
        let mut state = self.state();
        state.queue.clear();
        (state.flushed, state.flowing, state.started, state.silent_after_music) = (true, false, false, false);
        self.emptied.fetch_add(1, Ordering::Relaxed);
        drop(state);
        self.changed.notify_all();
    }

    /// After a `flush`: the queue takes samples again, from the new place, and an end that was called is
    /// called off. The silence until they go out is not a gap. Returns how many samples the device had
    /// been handed, so that the place in the song can be counted on from here.
    pub fn refill(&self) -> u64 {
        let mut state = self.state();
        (state.flushed, state.ending, state.played_out) = (false, false, false);
        state.handed_over
    }

    /// Takes back what was queued from this sample on, as `end_of_queue` counts them. False, with nothing taken, when the device has
    /// some of that.
    pub fn take_back(&self, from: u64) -> bool {
        let mut state = self.state();
        let Some(stays) = from.checked_sub(state.handed_over) else { return false };
        state.queue.truncate(stays as usize);
        true
    }

    /// Stops the music here, for a song that is stopped part way. What is queued is thrown away, so the
    /// device gets silence from its next asking on, and whoever is pushing is told at once (`CUT`). Nothing
    /// that follows is a gap: no music comes after a cut.
    pub fn cut(&self) {
        let mut state = self.state();
        state.queue.clear();
        if std::mem::take(&mut state.for_nothing) {
            // A device that was to be started again is not, any more.
            state.failed = None;
        }
        state.failed.get_or_insert_with(|| CUT.to_string());
        (state.flowing, state.ending, state.played_out) = (false, true, true);
        self.emptied.fetch_add(1, Ordering::Relaxed);
        drop(state);
        self.changed.notify_all();
    }

    /// The device's side, for a device that takes 32-bit floats: fills `out` with the next samples. Where there
    /// are none, `out` gets silence. Returns how many real samples went in.
    ///
    /// There is one of these for each kind of number a device can take, and each brings its own conversion.
    /// So the code that talks to a real device, which no test can run, has no conversion to get wrong.
    ///
    /// `now` is the time of the asking. The queue keeps it, to tell when a device stops asking for a while.
    pub fn pull_f32(&self, out: &mut [f32], now: Instant) -> usize {
        self.pull_at(out, Some(now), decode::to_f32)
    }

    /// The device's side, for a device that takes 32-bit whole numbers.
    pub fn pull_i32(&self, out: &mut [i32], now: Instant) -> usize {
        self.pull_at(out, Some(now), |sample| sample)
    }

    /// The device's side, for a device that takes 16-bit whole numbers.
    pub fn pull_i16(&self, out: &mut [i16], now: Instant) -> usize {
        self.pull_at(out, Some(now), to_i16)
    }

    /// The device's side, for a device that hands over a stretch of memory, as Windows does in exclusive mode: `out` is
    /// filled with samples sent this way, one behind the other.
    pub fn pull_bytes(&self, out: &mut [u8], wire: Wire, now: Instant) -> usize {
        match wire {
            Wire::F32 => self.pull_at(out.as_chunks_mut().0, Some(now), |sample| decode::to_f32(sample).to_le_bytes()),
            Wire::I32 => self.pull_at(out.as_chunks_mut().0, Some(now), i32::to_le_bytes),
            Wire::I24In32 => self.pull_at(out.as_chunks_mut().0, Some(now), |sample| (sample & !0xff).to_le_bytes()),
            Wire::I24 => self.pull_at(out.as_chunks_mut().0, Some(now), |sample| {
                let [_, low, middle, high] = sample.to_le_bytes();
                [low, middle, high]
            }),
            Wire::I16 => self.pull_at(out.as_chunks_mut().0, Some(now), |sample| to_i16(sample).to_le_bytes()),
        }
    }

    /// As `pull_at`, with no clock: for the tests of the queue itself.
    #[cfg(test)]
    fn pull<T>(&self, out: &mut [T], convert: impl Fn(i32) -> T) -> usize {
        self.pull_at(out, None, convert)
    }

    /// Fills `out` with the next samples, each turned into the device's kind of number by `convert`.
    ///
    /// The device is not fed until a head start is waiting (or the end is). If it is then left short, it waits
    /// for a head start again. If music does come again, the silence in between is one gap.
    fn pull_at<T>(&self, out: &mut [T], now: Option<Instant>, convert: impl Fn(i32) -> T) -> usize {
        let began = Instant::now();
        let mut held = self.state();
        // One name for all of it, so that the queue and the filters can be had at the same time.
        let state = &mut *held;
        // How long since the device last asked. `flowing` still says what the last asking was given: when
        // that was music, more was due by now, and the wait was a stop in the sound.
        if let Some(now) = now && let Some(last) = state.asked.replace(now) {
            let pause = now.saturating_duration_since(last);
            if state.flowing && !state.played_out && pause >= PAUSE {
                state.pauses += 1;
                state.longest_pause = state.longest_pause.max(pause);
            }
        }
        if state.held || state.flushed || state.for_nothing {
            // Paused, in a jump, or being started again: silence, and nothing is counted. In a pause the queue
            // and the count of gaps are left as they are, so the music goes on from the very next sample.
            for slot in out.iter_mut() {
                *slot = convert(0);
            }
            return 0;
        }
        if !state.flowing && (state.queue.len() >= self.head_start || state.ending) && !state.queue.is_empty() {
            state.flowing = true;
        }
        let real = if state.flowing { out.len().min(state.queue.len()) } else { 0 };
        let asked = self.volume.load(Ordering::Relaxed).min(FULL);
        let corrects = state.keeps.unwrap_or_else(|| self.corrects.load(Ordering::Relaxed));
        if real > 0 && !state.started {
            state.filters.begin(corrects);
        }
        if state.filters.works(corrects) {
            let mut gain = state.gain;
            for (slot, sample) in out.iter_mut().zip(state.queue.drain(..real)) {
                gain = if gain < asked { (gain + RAMP).min(asked) } else { gain.saturating_sub(RAMP).max(asked) };
                *slot = convert(turned(state.filters.next(sample, corrects), gain));
            }
            state.gain = gain;
        } else if state.gain == FULL && asked == FULL {
            state.filters.skip(real);
            // Full volume, and nothing to correct: each sample goes out as it came.
            for (slot, sample) in out.iter_mut().zip(state.queue.drain(..real)) {
                *slot = convert(sample);
            }
        } else {
            state.filters.skip(real);
            let mut gain = state.gain;
            for (slot, sample) in out.iter_mut().zip(state.queue.drain(..real)) {
                gain = if gain < asked { (gain + RAMP).min(asked) } else { gain.saturating_sub(RAMP).max(asked) };
                *slot = convert(turned(sample, gain));
            }
            state.gain = gain;
        }
        for slot in &mut out[real..] {
            *slot = convert(0);
        }
        if real > 0 && state.silent_after_music {
            // Music again, after silence that followed music.
            state.gaps += 1;
            state.silent_after_music = false;
            if state.marks.len() < GAPS_KEPT {
                let gap = Gap { at: state.silent_from, silent: state.silent };
                state.marks.push(gap);
            }
        }
        state.handed_over += real as u64;
        state.started |= real > 0;
        if real < out.len() {
            // The device was left short, and got silence for the rest.
            if state.started {
                if !state.silent_after_music {
                    state.silent_after_music = true;
                    state.silent_from = state.handed_over;
                    state.silent = 0;
                }
                state.silent += (out.len() - real) as u64;
            }
            state.flowing = false;
        }
        if state.ending && state.queue.is_empty() {
            state.played_out = true;
        }
        if real > 0 {
            // By the real clock, whatever `now` was: this is about this code, not about the device.
            state.slowest_answer = state.slowest_answer.max(began.elapsed());
        }
        drop(held);
        self.changed.notify_all();
        real
    }

    /// The device's side: the device itself says it fell behind (an overload). That is about the device's own
    /// timing, whatever the queue held. It counts only while music is going out: silence can't be broken,
    /// whether it is before the first sample, after the last, or a gap that is counted already.
    pub fn device_overload(&self) {
        let mut state = self.state();
        if state.flowing && !state.played_out {
            state.overloads += 1;
        }
    }

    /// The device's side: playing can't go on, and why.
    pub fn fail(&self, why: String) {
        self.state().failed.get_or_insert(why);
        self.changed.notify_all();
    }

    /// The device's side: it was given back in a pause, and could not be had again, and why. Whoever plays can ask for a
    /// device anew, as for a song that starts (`is_given_away`).
    pub fn give_away(&self, why: String) {
        let mut state = self.state();
        if state.failed.is_none() {
            (state.failed, state.given_away) = (Some(why), true);
        }
        drop(state);
        self.changed.notify_all();
    }

    /// True when playing can't go on because the device was given back in a pause.
    pub fn is_given_away(&self) -> bool {
        self.state().given_away
    }

    /// The device's side: it was given back in a pause and is open again. How long that took is no stop in the sound.
    pub fn had_again(&self) {
        self.state().asked = None;
    }

    /// The device's side: the device said its rate was changed, and the sound library has stopped it. `wanted`
    /// is the rate it was opened at and `now` the one it runs at. When they are the same, nothing was wrong:
    /// whoever plays can start the device again and go on (`stopped_for_nothing`). Otherwise it is a failure.
    pub fn rate_told(&self, wanted: u32, now: Option<u32>) {
        let mut state = self.state();
        if state.failed.is_none() {
            state.for_nothing = now == Some(wanted);
            state.failed = Some(rate_news(wanted, now));
        }
        drop(state);
        self.changed.notify_all();
    }

    /// True while the device stands still over news that changed nothing.
    pub fn stopped_for_nothing(&self) -> bool {
        self.state().for_nothing
    }

    /// Has the device given silence, and what is queued wait, while the music moves to another device: until
    /// that one runs and `start_again` is called. No sample is lost, and the silence is no gap. A queue that
    /// has failed or was cut stays as it is.
    pub fn stand_by(&self) {
        let mut state = self.state();
        state.for_nothing |= state.failed.is_none();
    }

    /// Goes on after `stopped_for_nothing` or `stand_by`, with the sample that was next, once the device has
    /// been started again. A queue that was cut meanwhile stays cut.
    pub fn start_again(&self) {
        let mut state = self.state();
        if std::mem::take(&mut state.for_nothing) {
            // How long the device did not ask is no news: it was stopped.
            (state.failed, state.asked) = (None, None);
        }
        drop(state);
        self.changed.notify_all();
    }

    /// Has room for some seconds more from now on. The song is to go on on another device, and this one plays until that one is heard.
    pub fn holds_more(&self) {
        self.more.store(self.room / QUEUE_SECONDS as usize * 5 / 2, Ordering::Relaxed);
        self.changed.notify_all();
    }

    /// The song goes on on another output from here on. What is still queued sounds as it did: that one may be corrected otherwise.
    pub fn leaves(&self) {
        self.state().keeps = Some(self.corrects.load(Ordering::Relaxed));
    }

    /// Plays so many samples more, and nothing after them.
    pub fn ends_in(&self, samples: u64) {
        self.state().queue.truncate(samples as usize);
    }

    /// How many times the device was given silence between music and more music.
    pub fn gaps(&self) -> u64 {
        self.state().gaps
    }

    /// Where the gaps fell and how long each was, for the first of them. `gaps` counts them all.
    pub fn gap_marks(&self) -> Vec<Gap> {
        self.state().marks.clone()
    }

    /// How many times the device said it fell behind while it was being given music.
    pub fn overloads(&self) -> u64 {
        self.state().overloads
    }

    /// How many times the device stopped asking for samples for half a second or more while music was going
    /// out, and the longest of those stops.
    pub fn pauses(&self) -> (u64, Duration) {
        let state = self.state();
        (state.pauses, state.longest_pause)
    }

    /// The longest the device was kept waiting for music it asked for. A device asks every hundredth of a
    /// second or so, and has about that long to be answered: a slower answer can be heard as a click.
    pub fn slowest_answer(&self) -> Duration {
        self.state().slowest_answer
    }

    /// How many samples have been queued, whether or not the device has taken them yet.
    pub fn pushed(&self) -> u64 {
        self.state().pushed
    }

    /// The device says how long it takes until a sample it is handed is heard. Over Bluetooth that is a good part of a
    /// second, and words that light up as they are sung have to wait for it.
    pub fn heard_after(&self, late: Duration) {
        self.late.store(late.as_micros().min(MOST_LATE.as_micros()) as u32, Ordering::Relaxed);
    }

    /// How often the music was cut short, by a jump or a stop. A device that holds seconds of it, as a speaker over the network
    /// does, has to let go of them then.
    pub fn emptied(&self) -> u32 {
        self.emptied.load(Ordering::Relaxed)
    }

    /// How long that is, as the device last said.
    pub fn late(&self) -> Duration {
        Duration::from_micros(u64::from(self.late.load(Ordering::Relaxed)))
    }

    /// How many samples have been handed to the device.
    pub fn handed_over(&self) -> u64 {
        self.state().handed_over
    }

    /// How many samples the device will have been handed when it has taken all that is queued now. What
    /// is queued next starts there.
    pub fn end_of_queue(&self) -> u64 {
        let state = self.state();
        state.handed_over + state.queue.len() as u64
    }

    /// How many samples are waiting.
    pub fn waiting(&self) -> usize {
        self.state().queue.len()
    }

    /// True once `finish` has been called: the device should take what is left without waiting for more.
    pub fn is_ending(&self) -> bool {
        self.state().ending
    }
}

/// A sound device, as far as playing needs one. `output.rs` has the real one. The tests have a pretend one.
pub trait Output {
    /// The device's name, for the readout.
    fn name(&self) -> String;
    /// What the device says it can do.
    fn offers(&self) -> Result<Vec<Offer>, String>;
    /// Opens the device as the plan says and starts it pulling from `feed`. Whatever was open before is closed
    /// first. Returns the rate the device says it is running at afterwards: read back, never assumed.
    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String>;
    /// Starts a device again that has stopped by itself, as `start` does.
    fn start_again(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.start(plan, feed)
    }
    /// After `start` failed: true when the same device can be had another way, which is the way from now on. What it offers
    /// has to be asked again. See `alone.rs`.
    fn other_way(&mut self) -> bool {
        false
    }
    /// Closes the device, if it is open.
    fn stop(&mut self);
    /// The rate the device runs at now, when it can be read. Asked before a device is opened, so that the
    /// record can say what its rate was before it was asked for another.
    fn rate_now(&self) -> Option<u32> {
        None
    }
    /// True once the system plays to another device than this one, when this one was picked for being the one
    /// it plays to. The music then moves to the other (`deck.rs`).
    fn moved(&self) -> bool {
        false
    }
    /// How long after it was handed over a sample is heard, where that is long enough to be waited for: a speaker over AirPlay.
    fn late(&self) -> Duration {
        Duration::ZERO
    }
    /// For one that stands in another room: its name, as it is said. When it can't be had, or goes away, the song waits where it
    /// was, and is played by nothing else meanwhile.
    fn waits_for(&self) -> Option<String> {
        None
    }
    /// A reason why nothing played through this output is ever untouched, when there is one.
    fn never_exact(&self) -> Option<&'static str> {
        None
    }
}

/// One song, opened and ready to decode.
pub struct Song {
    pub source: Box<dyn MediaSource>,
    pub tally: Tally,
    /// "flac", "wav": a hint for telling kinds of file apart.
    pub extension: Option<String>,
    /// What to say if the bytes stop coming before the end.
    pub if_cut_off: &'static str,
}

/// One thing given to `play`, opened or not.
pub struct Opening {
    /// What to say before it plays: its name, and what was found out on the way to opening it.
    pub lines: Vec<String>,
    /// The song, or why there is none.
    pub song: Result<Song, String>,
}

/// How long before a song's last decoded sample the next song is opened: 20 seconds. Opening can be slow, a
/// song from Navidrome above all, and a song opened only when the one before it is over leaves the device
/// waiting where the two meet. Not longer than this, so that a stream is not left open and unread for minutes.
const LEAD_SECONDS: u64 = 20;
/// An opening that took this long is said.
const SLOW_OPEN: Duration = Duration::from_secs(1);

/// Whether it is time to open the next song: `decoded` frames of this one are done, and it says it has `all`.
/// A song that does not say how long it is gives no warning of its end, so then it is time at once.
fn nearly_over(decoded: u64, all: Option<u64>, rate: u32) -> bool {
    all.is_none_or(|all| decoded.saturating_add(u64::from(rate) * LEAD_SECONDS) >= all)
}

/// Plays songs one after another through one device.
///
/// The device stays open from one song to the next when both ask the same of it, so their samples follow on
/// with nothing in between: that is all "gapless" means here. When the next song has another rate, the device
/// plays out what it has, is closed, and is opened again at the new rate.
pub struct Player<'a> {
    output: &'a mut dyn Output,
    open: Option<Open>,
    gaps: u64,
    /// Where each of the first gaps fell and how long it was, in words.
    gap_notes: Vec<String>,
    overloads: u64,
    pauses: u64,
    longest_pause: Duration,
    /// The longest the device was kept waiting for music it asked for, and whether to say it at the end.
    slowest_answer: Duration,
    timed: bool,
    /// Songs given to `play`, whether or not they played: a song's number is its place in that order.
    asked: u64,
    songs: u64,
    /// True once the device has broken a song off. Nothing is then said about gaps: the sound was not whole.
    broke_off: bool,
}

struct Open {
    /// What the device was opened for. A later song with another count of channels of its own can still use it.
    plan: Plan,
    feed: Arc<Feed>,
    /// The rate the device said it was running at, once opened.
    device_rate: Option<u32>,
    /// The songs played through this opening: each one's number, and how many samples were queued before it.
    songs: Vec<(u64, u64)>,
}

impl<'a> Player<'a> {
    pub fn new(output: &'a mut dyn Output) -> Player<'a> {
        Player { output, open: None, gaps: 0, gap_notes: Vec::new(), overloads: 0, pauses: 0, longest_pause: Duration::ZERO, slowest_answer: Duration::ZERO, timed: false, asked: 0, songs: 0, broke_off: false }
    }

    /// Makes the player say, at the end, the longest it kept the device waiting for music. That is a time by
    /// the real clock, so it differs from run to run: for a real device, and left out where lines are compared.
    pub fn timed(mut self) -> Player<'a> {
        self.timed = true;
        self
    }

    /// Decodes one song into the queue for the device, waiting whenever the queue is full. Lines for the user
    /// go to `say`. Returns true when nothing was wrong with the song or with playing it, and it went to the
    /// device bit-perfect.
    ///
    /// When this returns, the end of the song is still on its way to the device: `finish` waits for it.
    pub fn play(&mut self, song: Song, say: &mut dyn FnMut(&str)) -> bool {
        self.play_then(song, say, &mut || {})
    }

    /// Plays everything in a list of `count`, in order. `open` opens the one at a place in the list.
    ///
    /// The next song is opened while this one still plays, 20 seconds before its end, by a thread of its own.
    /// What there is to say of it is kept until its turn. So a song that is slow to open is ready when the one
    /// before it ends, and the two meet with nothing in between. True when all of them played and went well.
    pub fn play_all(&mut self, count: usize, open: &(dyn Fn(usize) -> Opening + Sync), say: &mut dyn FnMut(&str)) -> bool {
        let timed = |place: usize| {
            let began = Instant::now();
            let opening = open(place);
            (opening, began.elapsed())
        };
        let mut good = true;
        std::thread::scope(|scope| {
            let mut early = None;
            for place in 0..count {
                let (opening, took) = match early.take() {
                    Some(opened) => opened,
                    None => scope.spawn(move || timed(place)),
                }
                .join()
                .unwrap_or_else(|_| (Opening { lines: Vec::new(), song: Err("it could not be opened: the opening of it stopped part way".to_string()) }, Duration::ZERO));
                for line in &opening.lines {
                    say(line);
                }
                if took >= SLOW_OPEN {
                    say(&format!("  Note: this took {:.1} s to open.", took.as_secs_f64()));
                }
                good &= match opening.song {
                    Ok(song) => self.play_then(song, say, &mut || {
                        if place + 1 < count {
                            early = Some(scope.spawn(move || timed(place + 1)));
                        }
                    }),
                    Err(why) => problem(say, "  ", &why),
                };
            }
        });
        good
    }

    /// As `play`. `near_the_end` is called once: when the song has 20 seconds left to decode, or at its start
    /// when it is shorter than that or does not say how long it is. Not at all for a song that does not open.
    pub fn play_then(&mut self, song: Song, say: &mut dyn FnMut(&str), near_the_end: &mut dyn FnMut()) -> bool {
        self.asked += 1;
        let mut decoder = match Decoder::open(song.source, song.extension.as_deref()) {
            Ok(decoder) => decoder,
            Err(_) if song.tally.bytes().read_failed => return problem(say, "  ", song.if_cut_off),
            Err(err) => return problem(say, "  ", &err.to_string()),
        };
        let format = decoder.format().clone();
        let offers = self.output.offers().map_err(|why| format!("what the device offers could not be read: {why}"));
        let plan = match offers.and_then(|offers| plan(&format, &offers)) {
            Ok(plan) => plan,
            Err(why) => return problem(say, "  ", &format!("{}: {why}. Not played", format.readout())),
        };
        let mut good = true;
        // The device is left alone until the song gives its first samples. A file with no audio in it must not
        // close a device that is playing, or change its rate, for nothing.
        let mut feed: Option<Arc<Feed>> = None;
        let (mut block, mut laid_out) = (Vec::new(), Vec::new());
        let (mut decoded, mut told) = (0u64, false);
        loop {
            if !told && nearly_over(decoded, format.frames, format.sample_rate) {
                told = true;
                near_the_end();
            }
            match decoder.next_block(&mut block) {
                Ok(true) => {}
                Ok(false) => break,
                Err(_) if song.tally.bytes().read_failed => return problem(say, "  ", song.if_cut_off),
                Err(err) => return problem(say, "  ", &err.to_string()),
            }
            decoded += (block.len() / format.channels.max(1)) as u64;
            if feed.is_none() {
                match self.ready(&format, &plan, say) {
                    Ok((opened, exact)) => {
                        good &= exact;
                        feed = Some(opened);
                    }
                    Err(()) => return false,
                }
            }
            let Some(feed) = feed.as_ref() else { return false };
            spread(&block, &plan, &mut laid_out);
            if let Err(why) = feed.push(&laid_out) {
                if let Some(open) = self.open.take() {
                    self.keep_count(&open);
                }
                self.broke_off = true;
                self.output.stop();
                return problem(say, "  ", &format!("{why}. Playing stopped"));
            }
        }
        let found = decoder.finish();
        slow_reads(&song.tally, found.frames, format.sample_rate, say);
        if !song.tally.bytes().complete {
            return problem(say, "  ", song.if_cut_off);
        }
        if feed.is_none() {
            return problem(say, "  ", &format!("{}: no audio came out of it. Not played", format.readout()));
        }
        let short = format.frames.is_some_and(|said| said != found.frames);
        if found.damaged_blocks > 0 || found.checksum == Checksum::Mismatch || short {
            good = problem(
                say,
                "  ",
                "this song did not decode cleanly, so what was played is not all of it or not all right. \
                 `audio-probe verify` says what is wrong with it",
            );
        }
        good
    }

    /// Gets the device ready for a song: keeps it open when it is open the way this song needs, or else plays
    /// out what is queued, closes it and opens it afresh. Then prints the song's readout. Gives the queue to
    /// decode into, and whether all was well and the song goes out bit-perfect. An error has been said.
    fn ready(&mut self, format: &Format, plan: &Plan, say: &mut dyn FnMut(&str)) -> Result<(Arc<Feed>, bool), ()> {
        let mut good = true;
        if !self.open.as_ref().is_some_and(|open| open.plan.same_stream(plan)) {
            // Another rate, or nothing open yet. What is still queued for the old rate is played out first.
            good &= self.close(say, "  ", "the song before this one");
            let feed = Feed::new(plan.rate, plan.device_channels);
            match self.output.start(plan, feed.clone()) {
                Ok(device_rate) => self.open = Some(Open { plan: *plan, feed, device_rate, songs: Vec::new() }),
                Err(why) => {
                    problem(say, "  ", &format!("{}: the device could not be opened: {why}. Not played", format.readout()));
                    return Err(());
                }
            }
        }
        let number = self.asked;
        let Some(open) = self.open.as_mut() else { return Err(()) };
        open.songs.push((number, open.feed.pushed()));
        let verdict = verdict(format, plan, open.device_rate, self.output.never_exact());
        say(&format!("  {}", readout(format, &self.output.name(), open.device_rate, &verdict)));
        self.songs += 1;
        // A song that is not bit-perfect still plays. The readout is the warning, and the run does not pass.
        good &= matches!(verdict, Verdict::BitPerfect(_));
        Ok((open.feed.clone(), good))
    }

    /// Lets the device play out what is queued, then closes it. Says whether the sound was whole.
    /// Returns true when nothing was wrong.
    pub fn finish(mut self, say: &mut dyn FnMut(&str)) -> bool {
        let mut good = self.close(say, "", "the last song");
        match self.gaps {
            0 => {}
            1 => good = problem(say, "", "the device was left waiting for samples once. That is a gap in the sound"),
            gaps => good = problem(say, "", &format!("the device was left waiting for samples {gaps} times. Each is a gap in the sound")),
        }
        // Where each one fell, for the first of them.
        for note in self.gap_notes.iter().take(GAPS_SAID) {
            say(&format!("  {note}."));
        }
        let said = self.gap_notes.len().min(GAPS_SAID) as u64;
        if said > 0 && self.gaps > said {
            say(&format!("  And {} more.", self.gaps - said));
        }
        match self.overloads {
            0 => {}
            1 => good = problem(say, "", "the device said once that it fell behind while music was playing. That can be a click or a gap in the sound"),
            times => {
                good = problem(
                    say,
                    "",
                    &format!("the device said {times} times that it fell behind while music was playing. Each can be a click or a gap in the sound"),
                )
            }
        }
        let stopped_for = format!("{:.1} s", self.longest_pause.as_secs_f64());
        match self.pauses {
            0 => {}
            1 => good = problem(say, "", &format!("the device stopped asking for samples once, for {stopped_for}. The sound stopped for that long. Nothing was lost")),
            times => {
                good = problem(
                    say,
                    "",
                    &format!("the device stopped asking for samples {times} times, the longest for {stopped_for}. The sound stopped each time. Nothing was lost"),
                )
            }
        }
        if good && !self.broke_off && self.songs > 0 {
            say("The device was never left waiting for samples: no gaps.");
        }
        if self.timed && self.songs > 0 {
            say(&format!("Note: the device was answered within {:.2} ms each time it asked for music.", self.slowest_answer.as_secs_f64() * 1_000.0));
        }
        good
    }

    /// Plays out what is queued and closes the device. True when that went well. `whose` names the song whose
    /// end is lost when it did not.
    fn close(&mut self, say: &mut dyn FnMut(&str), indent: &str, whose: &str) -> bool {
        let Some(open) = self.open.take() else { return true };
        let played_out = open.feed.finish();
        self.keep_count(&open);
        self.output.stop();
        match played_out {
            Ok(()) => true,
            Err(why) => {
                self.broke_off = true;
                problem(say, indent, &format!("{why}. The end of {whose} was not played"))
            }
        }
    }
}

impl Player<'_> {
    /// Takes over what the queue of an opening counted, before the opening is let go: the gaps, where each
    /// fell, and what the device said or did.
    fn keep_count(&mut self, open: &Open) {
        self.gaps += open.feed.gaps();
        self.overloads += open.feed.overloads();
        let (pauses, longest) = open.feed.pauses();
        self.pauses += pauses;
        self.longest_pause = self.longest_pause.max(longest);
        self.slowest_answer = self.slowest_answer.max(open.feed.slowest_answer());
        let second = f64::from(open.plan.rate) * f64::from(open.plan.device_channels);
        for gap in open.feed.gap_marks() {
            // The song that was going out when the silence began: the last one queued at or before that point.
            let Some((number, start)) = open.songs.iter().rev().find(|(_, start)| *start <= gap.at) else { continue };
            let into = minutes((gap.at - start) as f64 / second);
            self.gap_notes.push(format!("{into} into song {number}: {:.2} s of silence", gap.silent as f64 / second));
        }
    }
}

/// A time as minutes and seconds: "0:47", "12:03".
fn minutes(seconds: f64) -> String {
    let whole = seconds.max(0.0) as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// Says when a song's bytes were slow to arrive. `frames` is how much of the song was decoded.
fn slow_reads(tally: &Tally, frames: u64, rate: u32, say: &mut dyn FnMut(&str)) {
    let (waited, waited_in_all) = tally.read_times();
    let plays_for = frames as f64 / f64::from(rate.max(1));
    for note in arrival_notes(waited, waited_in_all, tally.slowest_at_source(), plays_for) {
        say(&format!("  Note: {note}."));
    }
}

/// What there is to say about how a song's bytes arrived. Each is a sentence without its full stop.
///
/// `waited` is the longest the decoder waited for bytes in one go, and `waited_in_all` all its waits together.
/// `at_source` is the longest the place the bytes come from took to answer, when it was read ahead.
/// `plays_for` is the song's length in seconds.
fn arrival_notes(waited: Duration, waited_in_all: Duration, at_source: Option<Duration>, plays_for: f64) -> Vec<String> {
    let mut notes = Vec::new();
    if waited >= SLOW_READ {
        // The decoder itself was held up. Whether that became a gap is up to the queue.
        notes.push(format!(
            "the decoder once waited {:.1} s for this song's bytes. The queue holds {QUEUE_SECONDS} s of sound, so a wait that long can leave the device waiting",
            waited.as_secs_f64()
        ));
    } else if let Some(stall) = at_source.filter(|stall| *stall >= SLOW_READ) {
        // The source stalled, and what had been read ahead covered it.
        notes.push(format!(
            "the place this song's bytes come from once took {:.1} s to answer. They had been read ahead: the decoder never waited more than {:.1} s",
            stall.as_secs_f64(),
            waited.as_secs_f64()
        ));
    }
    if plays_for >= 1.0 && waited_in_all.as_secs_f64() >= plays_for / 2.0 {
        notes.push(format!(
            "the decoder waited {:.0} s in all for this song's bytes, and it plays for {:.0} s. They arrive barely faster than the song plays",
            waited_in_all.as_secs_f64(),
            plays_for
        ));
    }
    notes
}

/// Says one problem. Always false, so a caller can write `return problem(...)`.
fn problem(say: &mut dyn FnMut(&str), indent: &str, what: &str) -> bool {
    let stop = if what.ends_with(['.', '?', '!']) { "" } else { "." };
    say(&format!("{indent}Problem: {what}{stop}"));
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flac(bits: u32, rate: u32, channels: usize) -> Format {
        Format { kind: "FLAC".into(), sample_rate: rate, bits: Some(bits), channels, frames: None, has_checksum: true }
    }

    /// What cpal reports for a two-output device on the Mac: floats, one entry for each rate.
    fn scarlett() -> Vec<Offer> {
        [44_100, 48_000, 88_200, 96_000, 176_400, 192_000].map(|rate| Offer { channels: 2, min_rate: rate, max_rate: rate, wire: Wire::F32 }).to_vec()
    }

    #[test]
    fn the_device_is_asked_for_the_files_own_rate() {
        for rate in [44_100, 48_000, 88_200, 96_000, 192_000] {
            let plan = plan(&flac(24, rate, 2), &scarlett()).unwrap();
            assert_eq!(plan, Plan { rate, device_channels: 2, file_channels: 2, wire: Wire::F32 });
        }
    }

    #[test]
    fn a_rate_the_device_does_not_offer_is_never_swapped_for_another() {
        let why = plan(&flac(24, 352_800, 2), &scarlett()).unwrap_err();
        assert_eq!(why, "the device can't run at the file's rate, 352800 Hz. It offers: 44100, 48000, 88200, 96000, 176400, 192000 Hz");
        // One Hz off is off.
        assert!(plan(&flac(16, 44_101, 2), &scarlett()).is_err());
        // A device that gives a span of rates takes any rate inside it.
        let span = [Offer { channels: 2, min_rate: 8_000, max_rate: 96_000, wire: Wire::F32 }];
        assert_eq!(plan(&flac(16, 44_101, 2), &span).unwrap().rate, 44_101);
        assert!(plan(&flac(16, 96_001, 2), &span).is_err());
        assert_eq!(plan(&flac(16, 44_100, 2), &[]).unwrap_err(), "the device can't run at the file's rate, 44100 Hz. It offers: nothing this build can send");
    }

    #[test]
    fn a_rate_the_device_does_not_have_is_swapped_for_the_nearest_above_or_else_the_highest() {
        let at = |channels: u16, rate: u32| Offer { channels, min_rate: rate, max_rate: rate, wire: Wire::F32 };
        let airpods = [at(2, 24_000), at(2, 48_000)];
        assert_eq!(rate_for(&flac(16, 44_100, 2), &airpods), Some(48_000));
        assert_eq!(rate_for(&flac(24, 48_000, 2), &airpods), Some(48_000));
        assert_eq!(rate_for(&flac(24, 192_000, 2), &airpods), Some(48_000));
        for rate in [44_100, 48_000, 88_200, 96_000, 176_400, 192_000] {
            assert_eq!(rate_for(&flac(24, rate, 2), &scarlett()), Some(rate), "a rate the device has is never swapped");
        }
        // With its microphone on a headset has one channel, at a rate of its own.
        assert_eq!(rate_for(&flac(16, 44_100, 2), &[at(1, 44_100), at(2, 48_000)]), Some(48_000));
        assert_eq!(rate_for(&flac(16, 44_100, 2), &[at(1, 24_000)]), Some(24_000));
        let span = [Offer { channels: 2, min_rate: 48_000, max_rate: 96_000, wire: Wire::F32 }];
        assert_eq!((rate_for(&flac(16, 44_100, 2), &span), rate_for(&flac(16, 88_200, 2), &span), rate_for(&flac(16, 192_000, 2), &span)), (Some(48_000), Some(88_200), Some(96_000)));
        assert_eq!(rate_for(&flac(16, 44_100, 2), &[]), None);
    }

    #[test]
    fn channels_are_matched_and_never_mixed_down() {
        // Mono goes to a two-output device as two channels.
        assert_eq!(plan(&flac(24, 48_000, 1), &scarlett()).unwrap().device_channels, 2);
        // Six channels don't fit two outputs.
        let why = plan(&flac(24, 48_000, 6), &scarlett()).unwrap_err();
        assert_eq!(why, "the file has 6 channels and the device has 2. Nothing is mixed down in this build");
        // A device with more outputs than the file has channels is opened with all of them when that is all it
        // offers, and with just enough when it offers that too.
        let four = [Offer { channels: 4, min_rate: 48_000, max_rate: 48_000, wire: Wire::F32 }];
        assert_eq!(plan(&flac(24, 48_000, 2), &four).unwrap().device_channels, 4);
        let either = [four[0], Offer { channels: 2, min_rate: 48_000, max_rate: 48_000, wire: Wire::I32 }];
        assert_eq!(plan(&flac(24, 48_000, 2), &either).unwrap(), Plan { rate: 48_000, device_channels: 2, file_channels: 2, wire: Wire::I32 });
        // A mono device takes a mono file as it is.
        let one = [Offer { channels: 1, min_rate: 48_000, max_rate: 48_000, wire: Wire::F32 }];
        assert_eq!(plan(&flac(16, 48_000, 1), &one).unwrap().device_channels, 1);
        assert!(plan(&flac(16, 48_000, 2), &one).is_err());
    }

    #[test]
    fn a_way_of_sending_that_carries_every_bit_is_chosen_first() {
        let at = |wire| Offer { channels: 2, min_rate: 48_000, max_rate: 48_000, wire };
        // Floats first when they are enough.
        assert_eq!(plan(&flac(24, 48_000, 2), &[at(Wire::I16), at(Wire::I32), at(Wire::F32)]).unwrap().wire, Wire::F32);
        assert_eq!(plan(&flac(16, 48_000, 2), &[at(Wire::I16), at(Wire::I32)]).unwrap().wire, Wire::I32);
        // 16-bit numbers are enough for a 16-bit file, and not for a 24-bit one.
        assert_eq!(plan(&flac(16, 48_000, 2), &[at(Wire::I16)]).unwrap().wire, Wire::I16);
        assert_eq!(plan(&flac(24, 48_000, 2), &[at(Wire::I16), at(Wire::F32)]).unwrap().wire, Wire::F32);
        // 32-bit samples need 32-bit whole numbers.
        assert_eq!(plan(&flac(32, 48_000, 2), &[at(Wire::F32), at(Wire::I32)]).unwrap().wire, Wire::I32);
        // Carrying every bit matters more than the count of outputs.
        let wide = Offer { channels: 4, min_rate: 48_000, max_rate: 48_000, wire: Wire::F32 };
        assert_eq!(plan(&flac(24, 48_000, 2), &[at(Wire::I16), wide]).unwrap(), Plan { rate: 48_000, device_channels: 4, file_channels: 2, wire: Wire::F32 });
        // When nothing carries every bit, the song still plays, and the verdict says what is lost.
        let narrow = plan(&flac(24, 48_000, 2), &[at(Wire::I16)]).unwrap();
        assert_eq!(narrow.wire, Wire::I16);
        assert_eq!(verdict(&flac(24, 48_000, 2), &narrow, Some(48_000), None), Verdict::Not("the file's samples have 24 bits, and 16 get through to the device".into()));
    }

    #[test]
    fn bit_perfect_is_said_only_when_every_part_holds() {
        let file = flac(24, 96_000, 2);
        let plan = plan(&file, &scarlett()).unwrap();
        assert_eq!(verdict(&file, &plan, Some(96_000), None), Verdict::BitPerfect(None));
        // The device did not follow.
        assert_eq!(verdict(&file, &plan, Some(48_000), None), Verdict::Not("the device is running at 48000 Hz, not the file's 96000 Hz".into()));
        assert_eq!(verdict(&file, &plan, Some(95_999), None), Verdict::Not("the device is running at 95999 Hz, not the file's 96000 Hz".into()));
        // Its rate is not known.
        assert_eq!(verdict(&file, &plan, None, None), Verdict::Not("the device's rate could not be read back".into()));
        // The output is of a kind that never is.
        assert_eq!(verdict(&file, &plan, Some(96_000), Some("Windows mixes it")), Verdict::Not("Windows mixes it".into()));
        // More bits than a float holds.
        let deep = Format { bits: Some(32), ..file.clone() };
        assert_eq!(verdict(&deep, &plan, Some(96_000), None), Verdict::Not("the file's samples have 32 bits, and 24 get through to the device".into()));
        // No bit depth given.
        let vague = Format { bits: None, ..file.clone() };
        assert_eq!(verdict(&vague, &plan, Some(96_000), None), Verdict::Not("the file doesn't say how many bits its samples have".into()));
        // 16 bits fit, and so does mono.
        let cd = flac(16, 44_100, 2);
        assert_eq!(verdict(&cd, &super::plan(&cd, &scarlett()).unwrap(), Some(44_100), None), Verdict::BitPerfect(None));
        let mono = flac(24, 48_000, 1);
        assert_eq!(verdict(&mono, &super::plan(&mono, &scarlett()).unwrap(), Some(48_000), None), Verdict::BitPerfect(Some("mono, sent to both outputs")));
    }

    #[test]
    fn the_readout_is_one_line() {
        let file = flac(24, 96_000, 2);
        assert_eq!(readout(&file, "Scarlett Solo", Some(96_000), &Verdict::BitPerfect(None)), "FLAC 24/96 -> Scarlett Solo 96000 Hz, bit-perfect");
        assert_eq!(
            readout(&flac(24, 48_000, 1), "Scarlett Solo", Some(48_000), &Verdict::BitPerfect(Some("mono, sent to both outputs"))),
            "FLAC 24/48 -> Scarlett Solo 48000 Hz, bit-perfect (mono, sent to both outputs)"
        );
        assert_eq!(
            readout(&flac(16, 44_100, 2), "Speakers", Some(48_000), &Verdict::Not("the device is running at 48000 Hz, not the file's 44100 Hz".into())),
            "FLAC 16/44.1 -> Speakers 48000 Hz, NOT bit-perfect: the device is running at 48000 Hz, not the file's 44100 Hz"
        );
        assert_eq!(readout(&file, "Speakers", None, &Verdict::Not("the device's rate could not be read back".into())), "FLAC 24/96 -> Speakers, NOT bit-perfect: the device's rate could not be read back");
    }

    #[test]
    fn the_bar_is_shown_the_same_facts_set_out_its_own_way() {
        let file = flac(24, 96_000, 2);
        let exact = Verdict::BitPerfect(None);
        assert_eq!(
            shown(&file, "Scarlett Solo", Some(96_000), &exact),
            Shown { line: readout(&file, "Scarlett Solo", Some(96_000), &exact), exact: true, short: "FLAC 24/96 \u{2192} Scarlett Solo 96 kHz".to_string(), to: "FLAC 24/96 \u{2192} Scarlett Solo 96 kHz".to_string() }
        );
        let mono = Verdict::BitPerfect(Some("mono, sent to both outputs"));
        let told = shown(&flac(24, 44_100, 1), "Scarlett Solo", Some(44_100), &mono);
        assert_eq!((told.exact, told.short.as_str()), (true, "FLAC 24/44.1 \u{2192} Scarlett Solo 44.1 kHz (mono, sent to both outputs)"));
        let not = Verdict::Not("the device is running at 48000 Hz, not the file's 44100 Hz".into());
        let told = shown(&flac(16, 44_100, 2), "Speakers", Some(48_000), &not);
        assert_eq!(
            (told.exact, told.short.as_str(), told.line.as_str()),
            (
                false,
                "FLAC 16/44.1 \u{2192} Speakers 48 kHz. Not bit-perfect: the device is running at 48000 Hz, not the file's 44100 Hz.",
                "FLAC 16/44.1 -> Speakers 48000 Hz, NOT bit-perfect: the device is running at 48000 Hz, not the file's 44100 Hz"
            )
        );
        // A rate that could not be read is left out.
        assert_eq!(shown(&file, "Speakers", None, &Verdict::Not("why".into())).short, "FLAC 24/96 \u{2192} Speakers. Not bit-perfect: why.");
    }

    #[test]
    fn the_volume_is_a_gain_that_is_full_at_the_top_and_silent_at_the_bottom() {
        assert_eq!((gain(100), gain(250), gain(0)), (FULL, FULL, 0));
        assert_eq!(gain(50), FULL / 8, "half the slider is an eighth: 18 dB down");
        assert!(gain(99) < FULL && gain(1) > 0);
        assert!((1..=100).all(|percent| gain(percent) > gain(percent - 1)), "every step is heard");
        assert_eq!((decibels(100), decibels(0)), (Some(0.0), None));
        assert!((decibels(50).unwrap() + 18.06).abs() < 0.01);
        assert!((decibels(10).unwrap() + 60.0).abs() < 0.01);
        // The gain and the dB said of it are the same thing.
        let said = 20.0 * (f64::from(gain(30)) / f64::from(FULL)).log10();
        assert!((said - decibels(30).unwrap()).abs() < 0.01);
    }

    #[test]
    fn below_full_volume_no_song_is_called_bit_perfect() {
        let file = flac(24, 96_000, 2);
        let exact = shown(&file, "Scarlett Solo", Some(96_000), &Verdict::BitPerfect(Some("mono, sent to both outputs")));
        assert_eq!(exact.at_volume(100), (true, exact.short.clone()));
        assert_eq!(exact.at_volume(50), (false, "FLAC 24/96 \u{2192} Scarlett Solo 96 kHz. Not bit-perfect: the volume here is at 50 percent (-18.1 dB).".to_string()));
        assert_eq!(exact.at_volume(0).1, "FLAC 24/96 \u{2192} Scarlett Solo 96 kHz. Not bit-perfect: the volume here is at 0 percent, silent.");
        // A song that was not bit-perfect keeps its own reason, and the volume is said too.
        let not = shown(&file, "Speakers", Some(48_000), &Verdict::Not("why".into()));
        assert_eq!(not.at_volume(100), (false, not.short.clone()));
        assert_eq!(not.at_volume(99), (false, "FLAC 24/96 \u{2192} Speakers 48 kHz. Not bit-perfect: why. And the volume here is at 99 percent (-0.3 dB).".to_string()));
    }

    #[test]
    fn a_correction_is_heard_at_once_and_off_is_the_very_samples() {
        let corrects = Arc::new(AtomicU32::new(0));
        let feed = Feed::with_volume(48000, 2, STALLED, Arc::new(AtomicU32::new(FULL)), corrects.clone());
        let music: Vec<i32> = (0..60_000).map(|at| (at % 97 - 48) * (1 << 23) + at).collect();
        feed.push(&music).unwrap();
        let mut out = vec![0; 10_000];
        let mut taken = 0;
        let mut pull = |corrected| {
            corrects.store(corrected, Ordering::Relaxed);
            assert_eq!(feed.pull(&mut out, |sample| sample), 10_000);
            taken += 10_000;
            out[8_500..] == music[taken - 1_500..taken] && out == music[taken - 10_000..taken]
        };
        assert!(pull(0), "untouched");
        assert!(!pull(1), "corrected");
        assert!(!pull(0), "goes out slowly");
        assert!(pull(0), "and is untouched again");
        assert!(!pull(2));
        // A jump: what the filters remember of the old place is not heard in the new one.
        feed.flush();
        feed.refill();
        feed.push(&[0; 40_000]).unwrap();
        let mut still = vec![1; 1_000];
        feed.pull(&mut still, |sample| sample);
        assert_eq!(still, [0; 1_000]);
    }

    #[test]
    fn the_bar_says_that_it_is_corrected() {
        let format = flac(24, 96_000, 2);
        let exact = shown(&format, "Scarlett Solo", Some(96000), &Verdict::BitPerfect(None));
        assert_eq!(exact.corrected("DT 770 Pro X", 100), (false, format!("{}. Not bit-perfect: corrected for the DT 770 Pro X.", exact.to)));
        assert_eq!(exact.corrected("DT 770 Pro X", 50).1, format!("{}. Not bit-perfect: corrected for the DT 770 Pro X. The volume here is at 50 percent (-18.1 dB).", exact.to));
    }

    #[test]
    fn at_full_volume_samples_go_untouched_and_below_it_they_are_turned_down_with_no_click() {
        let volume = Arc::new(AtomicU32::new(FULL));
        let feed = Feed::with_volume(8, 1, STALLED, volume.clone(), Arc::default());
        let loud = i32::MAX - 12_345;
        feed.push(&[loud, -loud, 7, i32::MIN]).unwrap();
        let mut out = [0i32; 4];
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!(out, [loud, -loud, 7, i32::MIN], "full: the same numbers");
        // Turned to half the slider: the gain goes down a step with each sample, and stops there.
        volume.store(gain(50), Ordering::Relaxed);
        let steps = ((FULL - gain(50)) / RAMP) as usize;
        let mut heard = Vec::new();
        while heard.len() < steps + 8 {
            feed.push(&[1 << 30; 4]).unwrap();
            let mut out = [0i32; 4];
            assert_eq!(feed.pull(&mut out, |sample| sample), 4);
            heard.extend(out);
        }
        assert_eq!(heard[0], turned(1 << 30, FULL - RAMP), "no jump: one step down first");
        assert!(heard.windows(2).all(|pair| pair[1] <= pair[0]));
        assert!(heard[steps - 2] > heard[steps - 1], "still on its way down just before");
        assert_eq!(heard[steps - 1..], vec![(1 << 30) / 8; heard.len() - steps + 1][..], "an eighth, and it stays");
        // Back to full: up by steps, and then the very same numbers again.
        volume.store(FULL, Ordering::Relaxed);
        let mut last = 0;
        for _ in 0..steps / 4 + 2 {
            feed.push(&[loud; 4]).unwrap();
            let mut out = [0i32; 4];
            feed.pull(&mut out, |sample| sample);
            assert!(out[0] >= last);
            last = out[3];
        }
        assert_eq!(last, loud);
        // A queue made while the volume is down starts down: nothing loud gets out first.
        let quiet = Feed::with_volume(8, 1, STALLED, Arc::new(AtomicU32::new(0)), Arc::default());
        quiet.push(&[loud; 4]).unwrap();
        let mut out = [1i32; 4];
        assert_eq!(quiet.pull(&mut out, |sample| sample), 4);
        assert_eq!(out, [0; 4]);
        // Turned up to a gain that no whole number of steps lands on: it stops there, and not above.
        let asked = gain(30);
        assert!(!asked.is_multiple_of(RAMP));
        quiet.volume.store(asked, Ordering::Relaxed);
        for _ in 0..asked / RAMP / 4 + 2 {
            quiet.push(&[loud; 4]).unwrap();
            quiet.pull(&mut out, |sample| sample);
        }
        assert_eq!(out, [turned(loud, asked); 4]);
    }

    #[test]
    fn a_device_chosen_in_the_app_is_the_one_when_it_is_connected() {
        let three: Vec<String> = ["MacBook Pro Speakers", "Scarlett Solo USB", "Scarlett 2i2 USB"].map(String::from).to_vec();
        assert_eq!(pick_chosen(&three, Some(0), None), pick(&three, Some(0), None), "nothing chosen: the usual rule");
        assert_eq!(pick_chosen(&three, Some(0), Some("MacBook Pro Speakers")), Ok((0, None)));
        assert_eq!(pick_chosen(&three, None, Some("Scarlett 2i2 USB")), Ok((2, None)), "not the first Scarlett");
        // Not connected: the usual one, and a line that says so.
        let gone = "The device chosen in the app, AirPods Pro, is not connected. Playing to Scarlett Solo USB.";
        assert_eq!(pick_chosen(&three, Some(1), Some("AirPods Pro")), Ok((1, Some(gone.to_string()))));
        // A chosen name is a whole name: part of one, or other capitals, is another device.
        assert_eq!(pick_chosen(&three, Some(1), Some("Speakers")).unwrap().0, 1);
        assert_eq!(pick_chosen(&three, Some(1), Some("macbook pro speakers")).unwrap().0, 1);
        let plain: Vec<String> = ["Speakers", "HDMI"].map(String::from).to_vec();
        assert_eq!(pick_chosen(&plain, Some(1), Some("AirPods Pro")), Ok((1, Some("The device chosen in the app, AirPods Pro, is not connected. Playing to HDMI.".to_string()))));
        // Nothing to fall back to.
        assert!(pick_chosen(&plain, None, Some("AirPods Pro")).is_err());
        assert!(pick_chosen(&[], None, Some("AirPods Pro")).is_err());
    }

    #[test]
    fn rates_are_listed_once_each_in_order() {
        let mut offers = scarlett();
        offers.reverse();
        offers.push(Offer { channels: 2, min_rate: 48_000, max_rate: 48_000, wire: Wire::I16 });
        assert_eq!(rates(&offers), "44100, 48000, 88200, 96000, 176400, 192000 Hz");
        assert_eq!(rates(&[Offer { channels: 2, min_rate: 8_000, max_rate: 96_000, wire: Wire::F32 }]), "8000 to 96000 Hz");
        assert_eq!(rates(&[]), "");
    }

    #[test]
    fn samples_are_laid_out_for_the_devices_channels() {
        let mut out = vec![99];
        let stereo = Plan { rate: 48_000, device_channels: 2, file_channels: 2, wire: Wire::F32 };
        spread(&[1, 2, 3, 4], &stereo, &mut out);
        assert_eq!(out, [1, 2, 3, 4]);
        spread(&[5, 6], &Plan { file_channels: 1, ..stereo }, &mut out);
        assert_eq!(out, [5, 5, 6, 6], "mono goes to both");
        spread(&[5, 6], &Plan { file_channels: 1, device_channels: 4, ..stereo }, &mut out);
        assert_eq!(out, [5, 5, 0, 0, 6, 6, 0, 0], "and only to the first two");
        spread(&[1, 2, 3, 4], &Plan { device_channels: 4, ..stereo }, &mut out);
        assert_eq!(out, [1, 2, 0, 0, 3, 4, 0, 0], "outputs the file has nothing for get silence");
        spread(&[7, 8], &Plan { file_channels: 1, device_channels: 1, ..stereo }, &mut out);
        assert_eq!(out, [7, 8]);
    }

    #[test]
    fn a_mono_file_takes_two_outputs_when_the_device_offers_one_or_two() {
        let offer = |channels| Offer { channels, min_rate: 48_000, max_rate: 48_000, wire: Wire::F32 };
        let mono = Format { kind: "FLAC".into(), sample_rate: 48_000, bits: Some(24), channels: 1, frames: None, has_checksum: true };
        // One output would leave it to the system where the sound goes. Two, with the same sample on both, does not.
        for offers in [[offer(1), offer(2)], [offer(2), offer(1)]] {
            assert_eq!(plan(&mono, &offers).map(|plan| plan.device_channels), Ok(2));
        }
        assert_eq!(plan(&mono, &[offer(1)]).map(|plan| plan.device_channels), Ok(1), "one output is still played to, when that is all there is");
        assert_eq!(plan(&mono, &[offer(1), offer(8)]).map(|plan| plan.device_channels), Ok(1), "nearest to two");
    }

    #[test]
    fn the_systems_default_is_played_to_unless_another_device_is_named() {
        let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let three = names(&["MacBook Pro Speakers", "Scarlett Solo USB", "Scarlett 2i2 USB"]);
        assert_eq!(pick(&three, Some(0), None), Ok((0, None)), "the default, though a Scarlett is connected");
        assert_eq!(pick(&three, Some(2), None), Ok((2, None)));
        assert_eq!(pick(&three, Some(0), Some("speakers")), Ok((0, None)));
        assert_eq!(pick(&three, None, Some("2I2")), Ok((2, None)));
        assert_eq!(
            pick(&three, Some(0), Some("scarlett")),
            Err("more than one output device has \"scarlett\" in its name: Scarlett Solo USB, Scarlett 2i2 USB. Give more of the name".into())
        );
        assert_eq!(
            pick(&three, Some(0), Some("headphones")),
            Err("no output device has \"headphones\" in its name. The devices are: MacBook Pro Speakers, Scarlett Solo USB, Scarlett 2i2 USB".into())
        );
        // A whole name wins over names that only hold it.
        let two = names(&["Scarlett", "Scarlett Solo USB"]);
        assert_eq!(pick(&two, None, Some("scarlett")), Ok((0, None)));
        // No default: there are devices, so the user is asked to choose.
        let plain = names(&["Display Audio", "MacBook Pro Speakers"]);
        let choose = "the system names no default output. Choose a device. The devices are: Display Audio, MacBook Pro Speakers";
        assert_eq!(pick(&plain, None, None), Err(choose.into()));
        assert_eq!(pick(&plain, Some(7), None), Err(choose.into()), "a default that is not in the list is no default");
        assert_eq!(pick(&[], None, None), Err("there is no sound output device to play to".into()));
        assert_eq!(pick(&[], None, Some("scarlett")), Err("there is no sound output device to play to".into()));
    }

    #[test]
    fn devices_that_share_a_name_are_told_apart_by_the_systems_default() {
        let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        // One pair of headphones, there twice: by wire and by radio.
        let twins = names(&["AirPods Max", "MacBook Pro Speakers", "AirPods Max"]);
        let told = Some("2 output devices are called AirPods Max. Playing to the one that is the system's default output.".to_string());
        assert_eq!(pick(&twins, Some(2), Some("airpods")), Ok((2, told.clone())));
        assert_eq!(pick(&twins, Some(0), Some("AirPods Max")), Ok((0, told)));
        let stuck = "2 output devices are called AirPods Max, and a name can't tell them apart. Make the one you want the system's default output, then run this again";
        assert_eq!(pick(&twins, Some(1), Some("airpods")), Err(stuck.into()));
        assert_eq!(pick(&twins, None, Some("AirPods Max")), Err(stuck.into()));
        // With no name asked for, the default is played to, whichever twin it is.
        assert_eq!(pick(&twins, Some(2), None), Ok((2, None)));
        // Names that differ are for the user to choose between, default or not.
        let near = names(&["AirPods Max", "AirPods Pro"]);
        assert_eq!(
            pick(&near, Some(0), Some("airpods")),
            Err("more than one output device has \"airpods\" in its name: AirPods Max, AirPods Pro. Give more of the name".into())
        );
    }

    #[test]
    fn news_of_a_changed_rate_says_what_the_rate_is_now() {
        assert_eq!(rate_news(96_000, Some(44_100)), "something else changed the device's rate to 44100 Hz while it was playing");
        assert_eq!(
            rate_news(96_000, Some(96_000)),
            "the device said its rate was changed while it was playing, though it still runs at 96000 Hz. That can be news of this tool's own change of rate, arriving late"
        );
        assert_eq!(rate_news(96_000, None), "the device's rate was changed while it was playing, and the new rate could not be read");
    }

    #[test]
    fn an_open_device_is_kept_only_for_a_song_that_asks_the_same_of_it() {
        let open = Plan { rate: 48_000, device_channels: 2, file_channels: 2, wire: Wire::F32 };
        assert!(open.same_stream(&Plan { file_channels: 1, ..open }), "a mono song fits a device that is open for stereo");
        assert!(!open.same_stream(&Plan { rate: 44_100, ..open }));
        assert!(!open.same_stream(&Plan { device_channels: 4, ..open }));
        assert!(!open.same_stream(&Plan { wire: Wire::I32, ..open }), "another kind of number needs the device opened again");
    }

    #[test]
    fn sixteen_bit_samples_are_their_top_sixteen_bits() {
        for value in [-32_768i32, -1, 0, 1, 12_345, 32_767] {
            assert_eq!(i32::from(to_i16(value << 16)), value);
        }
    }

    /// A queue that holds 16 samples and feeds the device once 2 are waiting.
    fn small_feed() -> Arc<Feed> {
        let feed = Feed::new(8, 1);
        assert_eq!((feed.room, feed.head_start), (16, 2));
        feed
    }

    #[test]
    fn the_device_gets_the_samples_in_order_and_unchanged() {
        let feed = small_feed();
        feed.push(&[1, 2, 3, 4, 5]).unwrap();
        let mut out = [0i32; 3];
        assert_eq!(feed.pull(&mut out, |sample| sample), 3);
        assert_eq!(out, [1, 2, 3]);
        feed.push(&[6]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 3);
        assert_eq!(out, [4, 5, 6]);
        assert_eq!((feed.handed_over(), feed.gaps(), feed.waiting()), (6, 0, 0));
        // And through the conversion it is given.
        feed.push(&[i32::MIN, 0x4000_0000]).unwrap();
        let mut floats = [9.0f32; 2];
        assert_eq!(feed.pull(&mut floats, crate::decode::to_f32), 2);
        assert_eq!(floats, [-1.0, 0.5]);
    }

    #[test]
    fn nothing_is_fed_until_a_head_start_is_waiting() {
        let feed = small_feed();
        let mut out = [7i32; 4];
        assert_eq!(feed.pull(&mut out, |sample| sample), 0);
        assert_eq!(out, [0; 4], "silence, not what was in the buffer before");
        feed.push(&[1]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 0, "one sample is not a head start");
        feed.push(&[2, 3, 4, 5]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!(out, [1, 2, 3, 4]);
        assert_eq!(feed.gaps(), 0, "the silence before the first sample is not a gap");
    }

    #[test]
    fn a_jump_empties_the_queue_and_the_silence_after_it_is_not_a_gap() {
        let feed = small_feed();
        feed.push(&[1, 2, 3, 4, 5, 6]).unwrap();
        let mut out = [9i32; 4];
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        feed.flush();
        // Nothing from the old place goes out, and nothing more of it is taken in.
        assert_eq!((feed.pull(&mut out, |sample| sample), out, feed.waiting()), (0, [0; 4], 0));
        assert_eq!(feed.push(&[7]).unwrap_err(), JUMPED);
        assert_eq!(feed.refill(), 4);
        // The device asks before the new place has come. That silence was asked for.
        assert_eq!(feed.pull(&mut out, |sample| sample), 0);
        feed.push(&[10, 11, 12, 13, 14]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!((out, feed.gaps(), feed.handed_over()), ([10, 11, 12, 13], 0, 8));
        // A queue that runs dry after that is a gap like any other.
        assert_eq!(feed.pull(&mut out, |sample| sample), 1);
        feed.push(&[15, 16, 17, 18, 19]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!(feed.gaps(), 1);
        // A queue that had run dry when the jump came: that silence runs on into the jump's own, and the
        // music that follows is the new place, not the old one going on. It is not counted.
        assert_eq!(feed.pull(&mut out, |sample| sample), 1);
        feed.flush();
        feed.refill();
        feed.push(&[20, 21, 22, 23, 24]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!(feed.gaps(), 1);
    }

    #[test]
    fn a_jump_while_the_end_plays_out_calls_the_end_off() {
        let feed = small_feed();
        feed.push(&[1, 2, 3]).unwrap();
        feed.end();
        feed.flush();
        let mut out = [9i32; 4];
        // The queue is empty and the end was called, and still the song is not over: a jump is under way.
        assert_eq!(feed.pull(&mut out, |sample| sample), 0);
        assert!(!feed.is_played_out());
        feed.refill();
        assert!(!feed.is_ending());
        feed.push(&[4, 5, 6, 7, 8]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!(out, [4, 5, 6, 7]);
        assert!(!feed.is_played_out());
        feed.end();
        assert_eq!(feed.pull(&mut out, |sample| sample), 1);
        assert!(feed.is_played_out());
        // A jump that comes after the last sample went out, and before anyone saw that it had.
        feed.flush();
        feed.refill();
        assert!(!feed.is_played_out());
    }

    #[test]
    fn silence_between_music_and_more_music_is_one_gap() {
        let feed = small_feed();
        feed.push(&[1, 2, 3]).unwrap();
        let mut out = [9i32; 4];
        assert_eq!(feed.pull(&mut out, |sample| sample), 3);
        assert_eq!(out, [1, 2, 3, 0], "the device wanted four and there were three");
        // However long the silence lasts, it is one gap, and it is a gap only once music follows it.
        feed.pull(&mut out, |sample| sample);
        feed.pull(&mut out, |sample| sample);
        assert_eq!(feed.gaps(), 0);
        // The device is fed again only with a head start waiting.
        feed.push(&[4]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 0);
        feed.push(&[5, 6, 7, 8]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!((out, feed.gaps()), ([4, 5, 6, 7], 1));
        assert_eq!(feed.pull(&mut out, |sample| sample), 1, "left short again");
        feed.push(&[9, 10]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 2);
        assert_eq!(feed.gaps(), 2, "and that is a second gap");
        // Where each gap fell, and how much silence the device was given in it. The first: after 3 samples,
        // one in the buffer that came up short, then two buffers of four, then four more waiting for a head
        // start. The second: after 8 samples, three in the buffer that came up short.
        assert_eq!(feed.gap_marks(), [Gap { at: 3, silent: 13 }, Gap { at: 8, silent: 3 }]);
        assert_eq!(feed.pushed(), 10);
    }

    #[test]
    fn only_the_first_gaps_have_their_place_kept_and_all_are_counted() {
        let feed = small_feed();
        let mut out = [9i32; 2];
        for round in 0..40 {
            feed.push(&[round, round]).unwrap();
            assert_eq!(feed.pull(&mut out, |sample| sample), 2);
            assert_eq!(feed.pull(&mut out, |sample| sample), 0);
        }
        assert_eq!(feed.gaps(), 39);
        let marks = feed.gap_marks();
        assert_eq!(marks.len(), 32);
        assert_eq!((marks[0], marks[31]), (Gap { at: 2, silent: 2 }, Gap { at: 64, silent: 2 }));
    }

    #[test]
    fn a_device_that_stops_asking_while_music_goes_out_is_noticed() {
        let feed = small_feed();
        let start = Instant::now();
        let at = |millis: u64| start + Duration::from_millis(millis);
        let mut out = [9i32; 2];
        let mut ask = |millis: u64| feed.pull_i32(&mut out, at(millis));
        // Before the music: the device may take its time. Nothing is going out.
        ask(0);
        ask(3_000);
        assert_eq!(feed.pauses(), (0, Duration::ZERO));
        // Music, asked for every 10 ms.
        feed.push(&[1; 16]).unwrap();
        assert_eq!(ask(3_010), 2);
        assert_eq!(ask(3_020), 2);
        assert_eq!(feed.pauses(), (0, Duration::ZERO));
        // A wait just under half a second is not a stop.
        assert_eq!(ask(3_519), 2);
        assert_eq!(feed.pauses(), (0, Duration::ZERO));
        // Half a second is, and so is longer.
        assert_eq!(ask(4_019), 2);
        assert_eq!(feed.pauses(), (1, Duration::from_millis(500)));
        assert_eq!(ask(6_519), 2);
        assert_eq!(feed.pauses(), (2, Duration::from_millis(2_500)));
        assert_eq!(ask(6_529), 2);
        // A shorter stop is counted, and the longest stays the longest.
        assert_eq!(ask(7_129), 2);
        assert_eq!(feed.pauses(), (3, Duration::from_millis(2_500)));
        // A device that was given back in a pause and is open again took its time for that, which is no stop.
        feed.had_again();
        // The queue runs dry. Silence is going out, so a wait now stops nothing.
        assert_eq!(ask(7_139), 2);
        assert_eq!(ask(7_149), 0);
        assert_eq!(ask(9_000), 0);
        assert_eq!(feed.pauses(), (3, Duration::from_millis(2_500)));
        // Nothing was lost by any of it.
        assert_eq!((feed.handed_over(), feed.gaps()), (16, 0));
    }

    /// A device that is never opened: for the parts of the player that need none.
    struct Mute;

    impl Output for Mute {
        fn name(&self) -> String {
            "Mute".to_string()
        }
        fn offers(&self) -> Result<Vec<Offer>, String> {
            Ok(Vec::new())
        }
        fn start(&mut self, _: &Plan, _: Arc<Feed>) -> Result<Option<u32>, String> {
            Err("it is never opened".to_string())
        }
        fn stop(&mut self) {}
    }

    #[test]
    fn each_gap_is_placed_in_the_song_that_was_playing() {
        // Eight samples a second, one channel. Song 1 is 20 samples long, and song 3 follows it (song 2 was
        // not played, so nothing of it went through the queue).
        let feed = small_feed();
        let mut out = [9i32; 4];
        feed.push(&[1; 12]).unwrap();
        for _ in 0..3 {
            assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        }
        // Left waiting after 12 samples, for one buffer of 4.
        assert_eq!(feed.pull(&mut out, |sample| sample), 0);
        feed.push(&[2; 16]).unwrap();
        for _ in 0..4 {
            assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        }
        // And again after 28 samples, 8 into song 3, for a buffer of 2.
        let mut short = [9i32; 2];
        assert_eq!(feed.pull(&mut short, |sample| sample), 0);
        feed.push(&[3; 4]).unwrap();
        assert_eq!(feed.pull(&mut short, |sample| sample), 2);
        assert_eq!(feed.gap_marks(), [Gap { at: 12, silent: 4 }, Gap { at: 28, silent: 2 }]);

        let open = Open { plan: Plan { rate: 8, device_channels: 1, file_channels: 1, wire: Wire::I32 }, feed, device_rate: Some(8), songs: vec![(1, 0), (3, 20)] };
        let mut mute = Mute;
        let mut player = Player::new(&mut mute);
        player.keep_count(&open);
        assert_eq!(player.gaps, 2);
        assert_eq!(player.gap_notes, ["0:01 into song 1: 0.50 s of silence", "0:01 into song 3: 0.25 s of silence"]);
        // A gap right where one song ends and the next begins is at the start of the next.
        let open = Open { songs: vec![(1, 0), (2, 12)], ..open };
        player.gap_notes.clear();
        player.keep_count(&open);
        assert_eq!(player.gap_notes, ["0:00 into song 2: 0.50 s of silence", "0:02 into song 2: 0.25 s of silence"]);
    }

    #[test]
    fn the_place_of_each_gap_is_said_for_the_first_ten() {
        let mut mute = Mute;
        let mut player = Player::new(&mut mute);
        player.songs = 1;
        player.gaps = 13;
        player.gap_notes = (1..=12).map(|gap| format!("gap {gap}")).collect();
        let mut lines = Vec::new();
        assert!(!player.finish(&mut |line| lines.push(line.to_string())));
        assert_eq!(lines.len(), 12, "{lines:?}");
        assert_eq!(lines[0], "Problem: the device was left waiting for samples 13 times. Each is a gap in the sound.");
        assert_eq!((lines[1].as_str(), lines[10].as_str()), ("  gap 1.", "  gap 10."));
        assert_eq!(lines[11], "  And 3 more.");

        // Few enough to say them all.
        let mut player = Player::new(&mut mute);
        (player.songs, player.gaps, player.gap_notes) = (1, 1, vec!["0:47 into song 2: 1.30 s of silence".to_string()]);
        let mut lines = Vec::new();
        assert!(!player.finish(&mut |line| lines.push(line.to_string())));
        assert_eq!(lines, ["Problem: the device was left waiting for samples once. That is a gap in the sound.", "  0:47 into song 2: 1.30 s of silence."]);
    }

    #[test]
    fn the_longest_the_device_was_kept_waiting_is_said_when_asked_for() {
        let mut mute = Mute;
        let mut player = Player::new(&mut mute).timed();
        (player.songs, player.slowest_answer) = (1, Duration::from_micros(4_230));
        let mut lines = Vec::new();
        assert!(player.finish(&mut |line| lines.push(line.to_string())));
        assert_eq!(lines, ["The device was never left waiting for samples: no gaps.", "Note: the device was answered within 4.23 ms each time it asked for music."]);
        // Not otherwise, and not when nothing played.
        let mut player = Player::new(&mut mute);
        (player.songs, player.slowest_answer) = (1, Duration::from_micros(4_230));
        let mut lines = Vec::new();
        player.finish(&mut |line| lines.push(line.to_string()));
        assert_eq!(lines, ["The device was never left waiting for samples: no gaps."]);
        let mut lines = Vec::new();
        Player::new(&mut mute).timed().finish(&mut |line| lines.push(line.to_string()));
        assert_eq!(lines, Vec::<String>::new());
    }

    #[test]
    fn the_queue_keeps_the_longest_it_took_to_answer_the_device_with_music() {
        let feed = small_feed();
        let mut out = [9i32; 4];
        // Silence handed over is no answer to keep the time of.
        feed.pull(&mut out, |sample| sample);
        assert_eq!(feed.slowest_answer(), Duration::ZERO);
        feed.push(&[1, 2, 3, 4]).unwrap();
        // Four samples can be answered between two ticks of a Mac's clock, which are 42 ns apart. So this answer takes its time.
        let slowly = |sample| {
            std::thread::sleep(Duration::from_micros(20));
            sample
        };
        feed.pull(&mut out, slowly);
        let first = feed.slowest_answer();
        assert!(first >= Duration::from_micros(80));
        // It is the longest, so it never goes down.
        feed.push(&[5, 6, 7, 8]).unwrap();
        feed.pull(&mut out, |sample| sample);
        assert!(feed.slowest_answer() >= first);
        // It is taken over when an opening of the device is let go.
        let open = Open { plan: Plan { rate: 8, device_channels: 1, file_channels: 1, wire: Wire::I32 }, feed, device_rate: Some(8), songs: vec![(1, 0)] };
        let mut mute = Mute;
        let mut player = Player::new(&mut mute);
        player.keep_count(&open);
        assert_eq!(player.slowest_answer, open.feed.slowest_answer());
    }

    #[test]
    fn the_next_song_is_opened_twenty_seconds_before_this_one_is_decoded() {
        let rate = 48_000;
        let all = Some(u64::from(rate) * 60);
        assert!(!nearly_over(0, all, rate));
        assert!(!nearly_over(u64::from(rate) * 40 - 1, all, rate), "a sample more than 20 s is left");
        assert!(nearly_over(u64::from(rate) * 40, all, rate), "20 s are left");
        assert!(nearly_over(u64::from(rate) * 60, all, rate));
        // A song shorter than that: at its start. One that says it is empty, or says nothing: at once.
        assert!(nearly_over(0, Some(u64::from(rate) * 20), rate));
        assert!(!nearly_over(0, Some(u64::from(rate) * 20 + 1), rate));
        assert!(nearly_over(0, Some(0), rate));
        assert!(nearly_over(0, None, rate));
        // It is 20 s of the song's own rate.
        assert!(nearly_over(44_100 * 10, Some(44_100 * 30), 44_100));
        assert!(!nearly_over(44_100 * 10 - 1, Some(44_100 * 30), 44_100));
        // Numbers too big to add are no crash.
        assert!(nearly_over(u64::MAX, Some(u64::MAX), u32::MAX));
    }

    #[test]
    fn a_time_is_said_as_minutes_and_seconds() {
        assert_eq!(minutes(0.0), "0:00");
        assert_eq!(minutes(47.9), "0:47");
        assert_eq!(minutes(60.0), "1:00");
        assert_eq!(minutes(723.2), "12:03");
    }

    #[test]
    fn what_is_said_about_slow_bytes() {
        let (ms, none) = (Duration::from_millis, Vec::<String>::new());
        let ten_minutes = 600.0;
        // Quick all the way: nothing to say.
        assert_eq!(arrival_notes(ms(3), ms(900), None, ten_minutes), none);
        assert_eq!(arrival_notes(ms(3), ms(900), Some(ms(999)), ten_minutes), none);
        // The decoder itself waited a second or more.
        let waited = ["the decoder once waited 2.4 s for this song's bytes. The queue holds 2 s of sound, so a wait that long can leave the device waiting"];
        assert_eq!(arrival_notes(ms(2_400), ms(3_000), None, ten_minutes), waited);
        assert_eq!(arrival_notes(ms(2_400), ms(3_000), Some(ms(9_000)), ten_minutes), waited, "the wait is what matters, whatever the source did");
        assert_eq!(arrival_notes(ms(1_000), ms(1_000), None, ten_minutes).len(), 1, "a second is slow");
        assert_eq!(arrival_notes(ms(999), ms(999), None, ten_minutes), none);
        // The source stalled, and reading ahead covered it.
        assert_eq!(
            arrival_notes(ms(120), ms(900), Some(ms(3_100)), ten_minutes),
            ["the place this song's bytes come from once took 3.1 s to answer. They had been read ahead: the decoder never waited more than 0.1 s"]
        );
        assert_eq!(arrival_notes(ms(120), ms(900), Some(ms(1_000)), ten_minutes).len(), 1, "a second is a stall");
        // Waits that together take half the time the song plays for, each one short.
        assert_eq!(
            arrival_notes(ms(40), ms(61_000), None, 120.0),
            ["the decoder waited 61 s in all for this song's bytes, and it plays for 120 s. They arrive barely faster than the song plays"]
        );
        assert_eq!(arrival_notes(ms(40), ms(60_000), None, 120.0).len(), 1, "half is enough");
        assert_eq!(arrival_notes(ms(40), ms(59_000), None, 120.0), none);
        assert_eq!(arrival_notes(ms(2_400), ms(61_000), None, 120.0).len(), 2, "both can be true");
        // A song of under a second is too short to say that of.
        assert_eq!(arrival_notes(ms(300), ms(600), None, 1.0).len(), 1);
        assert_eq!(arrival_notes(ms(300), ms(600), None, 0.9), none);
    }

    #[test]
    fn a_songs_slow_bytes_are_said_from_what_its_source_counted() {
        use std::io::{Cursor, Read};
        /// A reader that keeps its caller waiting each of the first few times it is asked.
        struct Lags(Cursor<Vec<u8>>, u32, Duration);
        impl Read for Lags {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                if self.1 > 0 {
                    self.1 -= 1;
                    std::thread::sleep(self.2);
                }
                self.0.read(out)
            }
        }
        let said = |tally: &Tally, frames: u64| {
            let mut lines = Vec::new();
            slow_reads(tally, frames, 48_000, &mut |line| lines.push(line.to_string()));
            lines
        };
        // Read as needed, the decoder waits for each slow read itself. Two waits of 0.3 s: neither is long,
        // and together they are over half of a one-second song.
        let (mut source, tally) = crate::source::counted(Box::new(Lags(Cursor::new(vec![7; 1_000]), 2, Duration::from_millis(300))));
        source.read_to_end(&mut Vec::new()).unwrap();
        let lines = said(&tally, 48_000);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with("  Note: the decoder waited "), "{lines:?}");
        assert!(lines[0].ends_with(" s in all for this song's bytes, and it plays for 1 s. They arrive barely faster than the song plays."), "{lines:?}");
        // Read ahead, a stall at the source that is over before the decoder asks keeps nobody waiting.
        let (mut source, tally) = crate::source::counted_ahead(Box::new(Lags(Cursor::new(vec![7; 1_000]), 1, Duration::from_millis(1_050))));
        std::thread::sleep(Duration::from_millis(1_300));
        source.read_to_end(&mut Vec::new()).unwrap();
        let lines = said(&tally, 48_000 * 600);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with("  Note: the place this song's bytes come from once took 1."), "{lines:?}");
        assert!(lines[0].contains(" s to answer. They had been read ahead: the decoder never waited more than 0."), "{lines:?}");
        // A quick source says nothing, read either way.
        for wrap in [crate::source::counted, crate::source::counted_ahead] {
            let (mut source, tally) = wrap(Box::new(Cursor::new(vec![7; 1_000])));
            source.read_to_end(&mut Vec::new()).unwrap();
            assert_eq!(said(&tally, 48_000 * 600), Vec::<String>::new());
        }
    }

    #[test]
    fn an_overload_counts_only_while_music_is_going_out() {
        let feed = small_feed();
        let mut out = [9i32; 4];
        // Before the first sample the device plays silence, and silence can't be broken.
        feed.device_overload();
        feed.pull(&mut out, |sample| sample);
        feed.device_overload();
        assert_eq!(feed.overloads(), 0);
        // While music is going out.
        feed.push(&[1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        feed.device_overload();
        assert_eq!(feed.overloads(), 1);
        // The queue is dry. If music follows, that silence is a gap, and it is not counted a second time here.
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!(feed.pull(&mut out, |sample| sample), 0);
        feed.device_overload();
        assert_eq!(feed.overloads(), 1);
        // Music again, then the end: the device takes the last four samples in one go.
        feed.push(&[9, 10, 11, 12]).unwrap();
        let device = {
            let feed = feed.clone();
            std::thread::spawn(move || {
                let mut out = [9i32; 4];
                while !feed.is_ending() {
                    std::thread::yield_now();
                }
                feed.pull(&mut out, |sample| sample)
            })
        };
        feed.finish().unwrap();
        assert_eq!(device.join().unwrap(), 4);
        // After the last sample.
        feed.device_overload();
        assert_eq!((feed.overloads(), feed.gaps()), (1, 1));
    }

    #[test]
    fn each_kind_of_number_a_device_takes_gets_its_own_conversion() {
        let feed = small_feed();
        feed.push(&[i32::MIN, 0x4000_0000, 0x1234_5678, -0x1234_5678, 256, i32::MAX]).unwrap();
        let mut floats = [9.0f32; 2];
        let now = Instant::now();
        assert_eq!(feed.pull_f32(&mut floats, now), 2);
        assert_eq!(floats, [-1.0, 0.5]);
        let mut whole = [9i32; 2];
        assert_eq!(feed.pull_i32(&mut whole, now), 2);
        assert_eq!(whole, [0x1234_5678, -0x1234_5678]);
        let mut short = [9i16; 3];
        assert_eq!(feed.pull_i16(&mut short, now), 2);
        assert_eq!(short, [0, 0x7fff, 0], "the top 16 bits, and silence where there is nothing");
    }

    #[test]
    fn a_stretch_of_memory_is_filled_with_each_kind_of_number() {
        let samples = [0x1234_5678, -0x1234_5678];
        let filled = |wire: Wire| {
            let feed = small_feed();
            feed.push(&samples).unwrap();
            feed.end();
            // Room for three samples, and one byte that is too few for another.
            let mut out = vec![9u8; wire.bytes() * 3 + 1];
            assert_eq!(feed.pull_bytes(&mut out, wire, Instant::now()), 2);
            assert_eq!(out.pop(), Some(9));
            assert_eq!(out.split_off(wire.bytes() * 2), vec![0; wire.bytes()], "silence where there is nothing");
            out
        };
        assert_eq!(filled(Wire::I32), [0x78, 0x56, 0x34, 0x12, 0x88, 0xa9, 0xcb, 0xed]);
        assert_eq!(filled(Wire::I24In32), [0x00, 0x56, 0x34, 0x12, 0x00, 0xa9, 0xcb, 0xed]);
        assert_eq!(filled(Wire::I24), [0x56, 0x34, 0x12, 0xa9, 0xcb, 0xed]);
        assert_eq!(filled(Wire::I16), [0x34, 0x12, 0xcb, 0xed]);
        assert_eq!(filled(Wire::F32), [decode::to_f32(samples[0]).to_le_bytes(), decode::to_f32(samples[1]).to_le_bytes()].concat());
        // A 24-bit song is whole either way: its last byte is empty as it is.
        let song = 0x1234_5600i32;
        assert_eq!((song & !0xff, i32::from_le_bytes([0, 0x56, 0x34, 0x12])), (song, song));
    }

    #[test]
    fn a_device_that_is_asked_for_nothing_takes_nothing() {
        // What `exclusive.rs` does in a pause, while it does not have the device.
        let feed = small_feed();
        feed.push(&[1 << 16; 8]).unwrap();
        feed.hold();
        assert_eq!(feed.pull_bytes(&mut [], Wire::I16, Instant::now()), 0);
        feed.go_on();
        assert_eq!((feed.pull_bytes(&mut [], Wire::I16, Instant::now()), feed.waiting(), feed.gaps()), (0, 8, 0));
    }

    #[test]
    fn the_queue_holds_two_seconds_and_the_head_start_is_a_quarter_of_one() {
        for (rate, channels, room, head_start) in [(44_100, 2, 176_400, 22_050), (96_000, 2, 384_000, 48_000), (48_000, 1, 96_000, 12_000)] {
            let feed = Feed::new(rate, channels);
            assert_eq!((feed.room, feed.head_start, feed.patience), (room, head_start, Duration::from_secs(10)), "{rate} Hz, {channels} channels");
        }
    }

    /// Runs `work` in a thread of its own. What comes back gives its answer, or None when there is none within
    /// five seconds: half the time a waiting decoder takes to give up on a device by itself.
    fn within_five_seconds<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> impl FnOnce() -> Option<T> {
        let (done, answer) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(work());
        });
        move || answer.recv_timeout(Duration::from_secs(5)).ok()
    }

    #[test]
    fn a_decoder_waiting_on_a_full_queue_is_woken_as_soon_as_there_is_room() {
        let feed = small_feed();
        feed.push(&[0; 16]).unwrap();
        let pushed = within_five_seconds({
            let feed = feed.clone();
            move || feed.push(&[1, 2, 3])
        });
        // Time for it to be waiting.
        std::thread::sleep(Duration::from_millis(50));
        let mut out = [9i32; 4];
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!(pushed(), Some(Ok(())), "it must not sleep on until it gives up on the device");
        assert_eq!(feed.waiting(), 15);
    }

    #[test]
    fn the_end_is_known_as_soon_as_the_device_has_taken_the_last_sample() {
        let feed = small_feed();
        feed.push(&[1, 2, 3]).unwrap();
        let finished = within_five_seconds({
            let feed = feed.clone();
            move || feed.finish()
        });
        while !feed.is_ending() {
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(50));
        let mut out = [9i32; 4];
        assert_eq!(feed.pull(&mut out, |sample| sample), 3);
        assert_eq!(finished(), Some(Ok(())));
    }

    #[test]
    fn a_failure_wakes_whoever_is_waiting_at_once() {
        // A decoder waiting on a full queue.
        let feed = small_feed();
        feed.push(&[0; 16]).unwrap();
        let pushed = within_five_seconds({
            let feed = feed.clone();
            move || feed.push(&[1, 2, 3])
        });
        std::thread::sleep(Duration::from_millis(50));
        feed.fail("the device went away".into());
        assert_eq!(pushed(), Some(Err("the device went away".to_string())));
        // The end of the playing, waiting for the last samples to go out.
        let feed = small_feed();
        feed.push(&[1]).unwrap();
        let finished = within_five_seconds({
            let feed = feed.clone();
            move || feed.finish()
        });
        while !feed.is_ending() {
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(50));
        feed.fail("the device went away".into());
        assert_eq!(finished(), Some(Err("the device went away".to_string())));
    }

    #[test]
    fn a_device_that_stops_asking_is_given_up_on() {
        let patience = Duration::from_millis(100);
        // In the middle of a song: the queue is full and stays full.
        let feed = Feed::with_patience(8, 1, patience);
        feed.push(&[0; 16]).unwrap();
        let pushed = within_five_seconds({
            let feed = feed.clone();
            move || feed.push(&[1])
        });
        assert_eq!(pushed(), Some(Err("the device stopped taking samples".to_string())));
        assert_eq!(feed.waiting(), 16);
        // At the end of one: what is queued is never taken.
        let feed = Feed::with_patience(8, 1, patience);
        feed.push(&[1, 2, 3]).unwrap();
        let finished = within_five_seconds(move || feed.finish());
        assert_eq!(finished(), Some(Err("the device stopped taking samples".to_string())));
    }

    #[test]
    fn a_queue_that_empties_just_as_the_device_is_filled_still_shows_the_gap_after_it() {
        // Blocks of music and what a device asks for are both round numbers, so this is the usual way to run dry.
        let feed = small_feed();
        feed.push(&[1, 2, 3, 4]).unwrap();
        let mut out = [9i32; 4];
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!((feed.waiting(), feed.gaps()), (0, 0), "nothing is wrong yet: the device got all it asked for");
        assert_eq!(feed.pull(&mut out, |sample| sample), 0);
        assert_eq!(out, [0; 4]);
        feed.push(&[5, 6, 7, 8]).unwrap();
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!(feed.gaps(), 1);
    }

    #[test]
    fn silence_after_the_last_sample_is_not_a_gap() {
        let feed = small_feed();
        feed.push(&[1, 2, 3, 4, 5, 6]).unwrap();
        let mut out = [9i32; 4];
        assert_eq!(feed.pull(&mut out, |sample| sample), 4);
        assert_eq!(feed.pull(&mut out, |sample| sample), 2);
        // The song is over, and the device goes on asking for a while before the end is called.
        feed.pull(&mut out, |sample| sample);
        let device = {
            let feed = feed.clone();
            std::thread::spawn(move || {
                let mut out = [9i32; 4];
                while !feed.is_ending() {
                    std::thread::yield_now();
                }
                feed.pull(&mut out, |sample| sample)
            })
        };
        feed.finish().unwrap();
        assert_eq!(device.join().unwrap(), 0);
        assert_eq!((feed.handed_over(), feed.gaps()), (6, 0));
    }

    #[test]
    fn the_end_is_played_out_without_a_head_start_and_without_a_gap() {
        let feed = small_feed();
        feed.push(&[1]).unwrap();
        let device = {
            let feed = feed.clone();
            std::thread::spawn(move || {
                let mut heard = Vec::new();
                let mut out = [0i32; 4];
                loop {
                    // Asked before the pull: once the end is called, a pull that finds nothing is the last.
                    let ending = feed.is_ending();
                    let real = feed.pull(&mut out, |sample| sample);
                    heard.extend_from_slice(&out[..real]);
                    if ending && real == 0 {
                        return heard;
                    }
                    std::thread::yield_now();
                }
            })
        };
        feed.finish().unwrap();
        assert_eq!(device.join().unwrap(), [1]);
        assert_eq!(feed.gaps(), 0);
    }

    #[test]
    fn a_full_queue_makes_the_decoder_wait_not_lose_samples() {
        let feed = small_feed();
        let all: Vec<i32> = (1..=1_000).collect();
        let device = {
            let feed = feed.clone();
            std::thread::spawn(move || {
                let mut heard = Vec::new();
                let mut out = [0i32; 5];
                loop {
                    // A real device asks a few hundred times a second, and decoding is far faster than that.
                    // This loop is faster than both, so it asks only when what it wants is there.
                    let ending = feed.is_ending();
                    if feed.waiting() >= out.len() || ending {
                        let real = feed.pull(&mut out, |sample| sample);
                        heard.extend_from_slice(&out[..real]);
                        if ending && real == 0 {
                            return heard;
                        }
                    }
                    std::thread::yield_now();
                }
            })
        };
        feed.push(&all).unwrap();
        assert!(feed.waiting() <= 16);
        feed.finish().unwrap();
        assert_eq!(device.join().unwrap(), all);
        assert_eq!((feed.handed_over(), feed.gaps()), (1_000, 0));
    }

    #[test]
    fn a_device_that_fails_stops_the_decoder_with_the_reason() {
        let feed = small_feed();
        feed.push(&[0; 16]).unwrap();
        let waiting = {
            let feed = feed.clone();
            std::thread::spawn(move || feed.push(&[1, 2, 3]))
        };
        std::thread::sleep(Duration::from_millis(50));
        feed.fail("the device went away".into());
        feed.fail("a second reason is not the reason".into());
        assert_eq!(waiting.join().unwrap(), Err("the device went away".to_string()));
        assert_eq!(feed.push(&[1]), Err("the device went away".to_string()));
        assert_eq!(feed.finish(), Err("the device went away".to_string()));
    }
}
