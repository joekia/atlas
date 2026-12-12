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
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use symphonia::core::io::MediaSource;

use crate::decode::{self, Checksum, Decoder, Format};
use crate::source::Tally;

/// How samples are handed to a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    /// 32-bit floats. What the Mac takes.
    F32,
    /// 32-bit whole numbers.
    I32,
    /// 16-bit whole numbers.
    I16,
}

impl Wire {
    /// How many bits of a sample get through this way. A 32-bit float holds 24 exactly.
    pub fn carries(self) -> u32 {
        match self {
            Wire::F32 => 24,
            Wire::I32 => 32,
            Wire::I16 => 16,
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
/// The rate is never bargained over: if the device doesn't offer the file's rate, the song is not played.
/// Playing it at another rate would mean changing every sample, which is the one thing this engine is not for.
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
            Wire::I16 => 2,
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
/// With `wanted`: the one device whose name holds those letters, in upper or lower case. Without: the first
/// with "Scarlett" in its name, or else the default. The second part of the answer is a line to tell the user,
/// when the choice is one they may not expect. An error is a sentence without its full stop.
pub fn pick(names: &[String], default: Option<usize>, wanted: Option<&str>) -> Result<(usize, Option<String>), String> {
    let holds = |name: &String, letters: &str| name.to_lowercase().contains(&letters.to_lowercase());
    if names.is_empty() {
        return Err("there is no sound output device to play to".to_string());
    }
    let default = default.filter(|at| *at < names.len());
    let Some(wanted) = wanted else {
        if let Some(at) = names.iter().position(|name| holds(name, "scarlett")) {
            return Ok((at, None));
        }
        return match default {
            Some(at) => Ok((at, Some(format!("No device with \"Scarlett\" in its name is connected. Playing to the default output, {}.", names[at])))),
            None => Err(format!(
                "no device has \"Scarlett\" in its name, and the system names no default output. Choose one with --device. The devices are: {}",
                names.join(", ")
            )),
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
/// How long `push` and `finish` wait for a device that has stopped asking for samples.
const STALLED: Duration = Duration::from_secs(10);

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
    /// How many samples must be waiting before the device is fed.
    head_start: usize,
    /// How long `push` and `finish` wait for a device that has stopped asking for samples.
    patience: Duration,
}

struct FeedState {
    queue: VecDeque<i32>,
    /// True while the device is being fed. It starts once enough is waiting, and stops when the queue runs dry.
    flowing: bool,
    /// True once nothing more is coming: the device plays out what is queued.
    ending: bool,
    /// True once the end has been called and the device has taken the last sample.
    played_out: bool,
    /// Samples handed to the device.
    handed_over: u64,
    /// True while the last thing the device was given is silence that came after music.
    silent_after_music: bool,
    /// Times the device was given silence between music and more music.
    gaps: u64,
    /// Times the device said it fell behind while it was being given music.
    overloads: u64,
    /// Why playing can't go on, once the device has said so.
    failed: Option<String>,
}

impl Feed {
    /// A queue for a device opened at this rate with this many channels.
    pub fn new(rate: u32, channels: u16) -> Arc<Feed> {
        Feed::with_patience(rate, channels, STALLED)
    }

    fn with_patience(rate: u32, channels: u16, patience: Duration) -> Arc<Feed> {
        let second = rate as usize * usize::from(channels);
        Arc::new(Feed {
            state: Mutex::new(FeedState {
                queue: VecDeque::with_capacity(second * QUEUE_SECONDS as usize),
                flowing: false,
                ending: false,
                played_out: false,
                handed_over: 0,
                silent_after_music: false,
                gaps: 0,
                overloads: 0,
                failed: None,
            }),
            changed: Condvar::new(),
            room: second * QUEUE_SECONDS as usize,
            head_start: second / HEAD_START as usize,
            patience,
        })
    }

    fn state(&self) -> MutexGuard<'_, FeedState> {
        // A lock is "poisoned" when a thread stopped with an error while holding it. The numbers behind it are
        // still whole here, and the device must never be stopped by another thread's trouble.
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Queues samples for the device, waiting while the queue is full. An error is why playing can't go on.
    pub fn push(&self, mut samples: &[i32]) -> Result<(), String> {
        let mut state = self.state();
        while !samples.is_empty() {
            if let Some(why) = &state.failed {
                return Err(why.clone());
            }
            let space = self.room.saturating_sub(state.queue.len());
            if space == 0 {
                let (next, waited) = self.changed.wait_timeout(state, self.patience).unwrap_or_else(|poisoned| poisoned.into_inner());
                state = next;
                if waited.timed_out() && state.queue.len() >= self.room && state.failed.is_none() {
                    return Err("the device stopped taking samples".to_string());
                }
                continue;
            }
            let (now, later) = samples.split_at(space.min(samples.len()));
            state.queue.extend(now);
            samples = later;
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

    /// The device's side, for a device that takes 32-bit floats: fills `out` with the next samples. Where there
    /// are none, `out` gets silence. Returns how many real samples went in.
    ///
    /// There is one of these for each kind of number a device can take, and each brings its own conversion.
    /// So the code that talks to a real device, which no test can run, has no conversion to get wrong.
    pub fn pull_f32(&self, out: &mut [f32]) -> usize {
        self.pull(out, decode::to_f32)
    }

    /// The device's side, for a device that takes 32-bit whole numbers.
    pub fn pull_i32(&self, out: &mut [i32]) -> usize {
        self.pull(out, |sample| sample)
    }

    /// The device's side, for a device that takes 16-bit whole numbers.
    pub fn pull_i16(&self, out: &mut [i16]) -> usize {
        self.pull(out, to_i16)
    }

    /// Fills `out` with the next samples, each turned into the device's kind of number by `convert`.
    ///
    /// The device is not fed until a head start is waiting (or the end is). If it is then left short, it waits
    /// for a head start again. If music does come again, the silence in between is one gap.
    fn pull<T>(&self, out: &mut [T], convert: impl Fn(i32) -> T) -> usize {
        let mut state = self.state();
        if !state.flowing && (state.queue.len() >= self.head_start || state.ending) && !state.queue.is_empty() {
            state.flowing = true;
        }
        let real = if state.flowing { out.len().min(state.queue.len()) } else { 0 };
        for (slot, sample) in out.iter_mut().zip(state.queue.drain(..real)) {
            *slot = convert(sample);
        }
        for slot in &mut out[real..] {
            *slot = convert(0);
        }
        if real > 0 && state.silent_after_music {
            // Music again, after silence that followed music.
            state.gaps += 1;
            state.silent_after_music = false;
        }
        state.handed_over += real as u64;
        if real < out.len() {
            // The device was left short, and got silence for the rest.
            state.silent_after_music = state.handed_over > 0;
            state.flowing = false;
        }
        if state.ending && state.queue.is_empty() {
            state.played_out = true;
        }
        drop(state);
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

    /// How many times the device was given silence between music and more music.
    pub fn gaps(&self) -> u64 {
        self.state().gaps
    }

    /// How many times the device said it fell behind while it was being given music.
    pub fn overloads(&self) -> u64 {
        self.state().overloads
    }

    /// How many samples have been handed to the device.
    pub fn handed_over(&self) -> u64 {
        self.state().handed_over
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
    /// Closes the device, if it is open.
    fn stop(&mut self);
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

/// Plays songs one after another through one device.
///
/// The device stays open from one song to the next when both ask the same of it, so their samples follow on
/// with nothing in between: that is all "gapless" means here. When the next song has another rate, the device
/// plays out what it has, is closed, and is opened again at the new rate.
pub struct Player<'a> {
    output: &'a mut dyn Output,
    open: Option<Open>,
    gaps: u64,
    overloads: u64,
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
}

impl<'a> Player<'a> {
    pub fn new(output: &'a mut dyn Output) -> Player<'a> {
        Player { output, open: None, gaps: 0, overloads: 0, songs: 0, broke_off: false }
    }

    /// Decodes one song into the queue for the device, waiting whenever the queue is full. Lines for the user
    /// go to `say`. Returns true when nothing was wrong with the song or with playing it, and it went to the
    /// device bit-perfect.
    ///
    /// When this returns, the end of the song is still on its way to the device: `finish` waits for it.
    pub fn play(&mut self, song: Song, say: &mut dyn FnMut(&str)) -> bool {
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
        loop {
            match decoder.next_block(&mut block) {
                Ok(true) => {}
                Ok(false) => break,
                Err(_) if song.tally.bytes().read_failed => return problem(say, "  ", song.if_cut_off),
                Err(err) => return problem(say, "  ", &err.to_string()),
            }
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
                self.gaps += feed.gaps();
                self.overloads += feed.overloads();
                self.open = None;
                self.broke_off = true;
                self.output.stop();
                return problem(say, "  ", &format!("{why}. Playing stopped"));
            }
        }
        let found = decoder.finish();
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
                Ok(device_rate) => self.open = Some(Open { plan: *plan, feed, device_rate }),
                Err(why) => {
                    problem(say, "  ", &format!("{}: the device could not be opened: {why}. Not played", format.readout()));
                    return Err(());
                }
            }
        }
        let Some(open) = self.open.as_ref() else { return Err(()) };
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
        if good && !self.broke_off && self.songs > 0 {
            say("The device was never left waiting for samples: no gaps.");
        }
        good
    }

    /// Plays out what is queued and closes the device. True when that went well. `whose` names the song whose
    /// end is lost when it did not.
    fn close(&mut self, say: &mut dyn FnMut(&str), indent: &str, whose: &str) -> bool {
        let Some(open) = self.open.take() else { return true };
        let played_out = open.feed.finish();
        self.gaps += open.feed.gaps();
        self.overloads += open.feed.overloads();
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
    fn the_scarlett_is_played_to_unless_another_device_is_named() {
        let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let three = names(&["MacBook Pro Speakers", "Scarlett Solo USB", "Scarlett 2i2 USB"]);
        assert_eq!(pick(&three, Some(0), None), Ok((1, None)), "the first Scarlett, whatever the default is");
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
        // No Scarlett: the default, and the user is told.
        let plain = names(&["Display Audio", "MacBook Pro Speakers"]);
        assert_eq!(
            pick(&plain, Some(1), None),
            Ok((1, Some("No device with \"Scarlett\" in its name is connected. Playing to the default output, MacBook Pro Speakers.".into())))
        );
        // No Scarlett and no default: there are devices, so the user is asked to choose.
        let choose = "no device has \"Scarlett\" in its name, and the system names no default output. Choose one with --device. The devices are: Display Audio, MacBook Pro Speakers";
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
        assert_eq!(
            pick(&twins, Some(2), None),
            Ok((2, Some("No device with \"Scarlett\" in its name is connected. Playing to the default output, AirPods Max.".into())))
        );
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
        assert_eq!(feed.pull_f32(&mut floats), 2);
        assert_eq!(floats, [-1.0, 0.5]);
        let mut whole = [9i32; 2];
        assert_eq!(feed.pull_i32(&mut whole), 2);
        assert_eq!(whole, [0x1234_5678, -0x1234_5678]);
        let mut short = [9i16; 3];
        assert_eq!(feed.pull_i16(&mut short), 2);
        assert_eq!(short, [0, 0x7fff, 0], "the top 16 bits, and silence where there is nothing");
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
