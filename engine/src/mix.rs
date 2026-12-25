//! Songs that mix into each other (Joey, Dec 22: "song mixing + blending where it tunes tempo down/up to mix into the
//! next song"). Off until it is switched on: then every sample goes out as it did before there was this.
//!
//! Two songs meet in one of three ways:
//!
//! - **On the beat** (`Kind::Beat`), when their keys go together, their tempos are at most `smart::MIXED_APART` apart (half and
//!   double time count as the same) and the beats of both can be heard clearly. The song that ends eases into the
//!   tempo of the next one, at its own pitch (`pace`). Then the two run beat on beat and bar on bar while the one goes
//!   and the other comes, and the bass changes over in the middle, so that there are never two. The next song is never
//!   touched but for its fading in: it has its own tempo from its first sample.
//! - **As the last one rings out** (`Kind::Flow`), when that does not work: the next song starts over the last quiet
//!   seconds of this one, or a breath after an end that is cold. Nothing loud lies over anything loud, so the keys do
//!   not matter.
//! - **As they are**, when there is nothing to gain, and always between two songs that follow each other on an album
//!   (whoever asks for a mix sees to that).
//!
//! The song that ends plays on while this is worked out (`Reached`). When little of it is left, after a jump to near its
//! end or with a next song that was lined up late, the mix is one that can still be made: over fewer beats, with less
//! time for the tempo, or as what is left of the song rings out (Joey, Dec 25: "Mixing is touch and go").
//!
//! What was sung last in the one song and first in the other is never sung at once, where the words' times are known.
//!
//! A mix is worked out ahead of time, on a thread of its own, and all of it is samples then: from one frame of the song
//! that ends to one frame of the next (`Blend`). Whoever plays puts them between the two (`deck`). Before and after it
//! both songs are as they always were. Two songs that do not have the same rate can only be mixed at one: the next song
//! then goes on at the rate the device has (`Stream`, `rate`).

pub mod ear;
mod pace;
mod rate;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::decode::{DecodeError, Decoder, Format};
use crate::smart::{Key, MIXED_APART};
use ear::{Beats, Heard, Thin};
use rate::Rate;
/// How much of a song's end, and of the next one's start, is listened to, in seconds.
const TAIL: u64 = 100;
const HEAD: u64 = 75;
/// With less than this left of the song that ends, only what is left of it is listened to, and as much of the next one as
/// can still be mixed: there is no time for more. But never less than this, or no beat is found.
const HURRY: f64 = 30.0;
const LEAST: f64 = 20.0;
/// A song shorter than this is never mixed.
const SHORTEST: u64 = 45;
/// How many beats a mix can take, the most first. Without the words' times it takes the second at most.
const BEATS: [usize; 3] = [32, 16, 8];
/// The longest a mix takes, in seconds, and the longest the tempo takes to ease over before it.
const LONGEST: f64 = 21.0;
const EASE: f64 = 9.0;
/// The least time it takes to, and how much more for each hundredth that the tempos are apart, in seconds.
const EASE_LEAST: f64 = 1.0;
const EASE_MORE: f64 = 0.5;
/// How many of the beats something has to start on, and how uneven they may be, in seconds.
const SURE: f64 = 0.62;
const UNEVEN: f64 = 0.032;
/// How much alike the strokes of the two songs have to fall when their beats are laid over each other, 0 to 1.
const TOGETHER: f64 = 0.3;
/// How alike they have to fall with everything counted alike, as a share of how alike they would somewhere else.
const ALL_OF_IT: f64 = 0.9;
/// How far apart they may fall, in seconds, in any part of the mix: more is heard as two drummers.
const APART: f64 = 0.018;
/// How much of its end, before it goes quiet, a song can lose so that it is mixed where it still has a beat, and how
/// much in all, in seconds.
const SOONER: f64 = 8.0;
const LOST: f64 = 14.0;
/// How far a song may ring out below the next one, and the pause that is left after a cold end, in seconds.
const RINGS: f64 = 6.0;
const BREATH: f64 = 0.3;
/// How long it has to ring out for the next one to come in over it, in seconds, and how long at the least where there is
/// no pause to leave out either.
const RINGS_OUT: f64 = 1.0;
const RINGS_LEAST: f64 = 0.3;
/// The bass, which only one song has at a time, is all below this, in Hz.
const BASS: f64 = 170.0;

fn whole(sample: f64) -> i32 {
    (sample * 2_147_483_648.0).round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

/// A song being decoded, at the rate the device runs at. When that is the song's own, this is the decoder and nothing
/// else. Every place in it is counted in frames of that rate.
pub struct Stream {
    decoder: Decoder,
    turned: Option<Rate>,
    /// True when the device has no better rate for it: then it is at this one with or without a mix.
    bound: bool,
    rate: u32,
    native: Vec<i32>,
    block_start: u64,
    over: bool,
}

impl Stream {
    /// The song as it is.
    pub fn new(decoder: Decoder) -> Stream {
        let rate = decoder.format().sample_rate;
        Stream { decoder, turned: None, bound: false, rate, native: Vec::new(), block_start: 0, over: false }
    }

    /// The song at this rate, from its start.
    pub fn at_rate(mut self, rate: u32) -> Result<Stream, DecodeError> {
        if rate != self.rate {
            self.turn(rate);
            self.seek(0)?;
        }
        Ok(self)
    }

    /// The same for a song of which nothing but the first block has been read, which is `first`. Nothing is read again,
    /// so it does for a song that can't be moved about in too.
    pub fn at_rate_after(mut self, rate: u32, first: &[i32]) -> Stream {
        if rate != self.rate {
            self.turn(rate);
            if let Some(turned) = &mut self.turned {
                turned.seek(0);
                turned.add(first);
            }
        }
        self
    }

    fn turn(&mut self, rate: u32) {
        let format = self.decoder.format();
        self.turned = (rate != format.sample_rate).then(|| Rate::new(format.sample_rate, rate, format.channels));
        self.rate = rate;
    }

    /// Says whether the device has no better rate for the song than the one it is at.
    pub fn bind(&mut self, bound: bool) {
        self.bound = bound;
    }

    /// True when the song is not at its own rate because the device doesn't have that.
    pub fn is_bound(&self) -> bool {
        self.bound && self.is_turned()
    }

    /// What the file is. Its rate is the song's own.
    pub fn format(&self) -> &Format {
        self.decoder.format()
    }

    /// The rate the samples come at.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// True when that is not the song's own.
    pub fn is_turned(&self) -> bool {
        self.turned.is_some()
    }

    /// How many frames the song has, when the file says.
    pub fn frames(&self) -> Option<u64> {
        let frames = self.decoder.format().frames;
        match &self.turned {
            Some(turned) => frames.map(|frames| turned.frames(frames)),
            None => frames,
        }
    }

    /// See `Decoder::seek`.
    pub fn seek(&mut self, frame: u64) -> Result<(), DecodeError> {
        self.over = false;
        match &mut self.turned {
            Some(turned) => {
                let from = turned.seek(frame);
                self.decoder.seek(from)
            }
            None => self.decoder.seek(frame),
        }
    }

    /// See `Decoder::next_block`.
    pub fn next_block(&mut self, out: &mut Vec<i32>) -> Result<bool, DecodeError> {
        let Some(turned) = &mut self.turned else {
            let more = self.decoder.next_block(out)?;
            self.block_start = self.decoder.block_start();
            return Ok(more);
        };
        out.clear();
        while !self.over {
            if self.decoder.next_block(&mut self.native)? {
                turned.add(&self.native);
            } else {
                turned.finish();
                self.over = true;
            }
            self.block_start = turned.take(out);
            if !out.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn block_start(&self) -> u64 {
        self.block_start
    }

    pub fn leave_the_rest(&mut self) {
        self.decoder.leave_the_rest();
    }

    pub fn into_decoder(self) -> Decoder {
        self.decoder
    }
}

/// What is known of the two songs without listening. All of it may be missing.
#[derive(Debug, Clone, Default)]
pub struct Hints {
    /// The tempos in the tags: of the song that ends, and of the next one.
    pub bpm: (Option<f64>, Option<f64>),
    pub key: (Option<Key>, Option<Key>),
    /// When the last word of the one is over and the first of the next one comes, in seconds. A song that is known to
    /// have no words says 0 for its last, and more than it is long for its first.
    pub sung: (Option<f64>, Option<f64>),
}

/// How two songs meet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Beat on beat: the tempo of the song that ends, the one it eases into, and over how many beats they mix.
    Beat { from: f64, to: f64, beats: usize },
    /// The next one starts as this one rings out.
    Flow,
    /// The next one starts a breath after this one is over: the silence between them is left out.
    Breath,
}

/// How far whoever plays has got in the song that ends, and how much sooner than it starts a mix has to be there.
#[derive(Debug, Clone, Default)]
pub struct Reached {
    frame: Arc<AtomicU64>,
    /// In seconds.
    pub lead: f64,
}

impl Reached {
    pub fn with_lead(lead: f64) -> Reached {
        Reached { frame: Arc::default(), lead }
    }

    /// Says that whoever plays has got to this frame, at the rate the device runs at.
    pub fn at(&self, frame: u64) {
        self.frame.store(frame, Ordering::SeqCst);
    }

    /// How far that is, in seconds.
    fn seconds(&self, rate: u32) -> f64 {
        self.frame.load(Ordering::SeqCst) as f64 / f64::from(rate)
    }
}

/// What came of working out a mix.
pub enum Found {
    Mix(Blend),
    /// They are to meet as they are.
    Nothing,
    /// The next one has another rate, and would have to be played at this one's to its end for a few quiet seconds.
    OtherRate,
    /// There was something, and no time left for it.
    Late,
}

impl Found {
    pub fn mix(self) -> Option<Blend> {
        match self {
            Found::Mix(blend) => Some(blend),
            _ => None,
        }
    }
}

/// One song going over into the next, worked out.
pub struct Blend {
    pub kind: Kind,
    /// The frame of the song that ends where this takes over.
    pub from: u64,
    /// The samples from there on, as many to a frame as the songs have channels.
    pub samples: Vec<i32>,
    /// From this frame of it on, the next song is the one that plays, and where that song is then, in seconds.
    pub turn: usize,
    pub turn_at: f64,
    /// The frames of it in which the two are mixed, or the tempo changes: outside of these the samples are a song's own.
    pub changed: (usize, usize),
    /// Where the song that ends is, in seconds, at some of the frames up to the turn.
    pub course: Vec<(usize, f64)>,
}

/// Where the songs meet, as it was decided: every moment in seconds from the start of its song.
#[derive(Debug, Clone)]
enum Meets {
    Beat { ease: f64, pairs: Vec<(f64, f64)>, tempo: f64, speed: f64, beats: usize },
    Flow { from: f64, gone: f64, pause: f64, next: f64 },
}

/// A song's end or start, listened to.
struct Side {
    heard: Heard,
    /// Where the stretch starts, in seconds.
    from: f64,
    /// How loud the song is in it, for the most part.
    body: f32,
}

impl Side {
    fn new(thin: &Thin, from: f64) -> Side {
        let heard = ear::listen(thin);
        let mut loud = heard.loud.clone();
        loud.sort_by(f32::total_cmp);
        let body = loud.get(loud.len() * 4 / 5).copied().unwrap_or(0.0);
        Side { heard, from, body }
    }

    /// The first and the last look with more than so many dB below the body.
    fn above(&self, row: &[f32], db: f64) -> Option<(f64, f64)> {
        let least = (f64::from(self.body) * 10f64.powf(-db / 20.0)).max(3e-5) as f32;
        let (first, last) = (row.iter().position(|loud| *loud > least)?, row.iter().rposition(|loud| *loud > least)?);
        Some((self.from + first as f64 * self.heard.step, self.from + (last + 1) as f64 * self.heard.step))
    }
}

/// Works out how one song goes over into the next. `now` is a reading of the song that ends, of its own: not the one
/// that plays. Both are at the rate the device runs at. The next song goes on right after what is given back. `hints` is
/// asked once both have been listened to, and told how many seconds of the song are left then. `stop` is looked at now
/// and then.
pub fn prepare(now: &mut Stream, next: &mut Stream, hints: impl FnOnce(f64) -> Hints, reached: &Reached, stop: &AtomicBool) -> Result<Found, DecodeError> {
    let rate = now.rate();
    let (channels, second) = (now.format().channels, f64::from(rate));
    let long = |stream: &Stream| stream.frames().filter(|frames| *frames >= SHORTEST * u64::from(rate));
    let (Some(frames), Some(_), true) = (long(now), long(next), next.rate() == rate && next.format().channels == channels) else { return Ok(Found::Nothing) };
    let length = frames as f64 / second;
    let left = || length - reached.seconds(rate);
    let (tail, head) = if left() < HURRY { (left().max(LEAST), HURRY) } else { (TAIL as f64, HEAD as f64) };
    let from = frames.saturating_sub((tail * second) as u64);
    now.seek(from)?;
    let end = listen(now, u64::MAX, stop)?;
    // Whoever opened it may have read some of it.
    next.seek(0)?;
    let start = listen(next, (head * second) as u64, stop)?;
    let (Some(end), Some(start)) = (end, start) else { return Ok(Found::Nothing) };
    let (end, start) = (Side::new(&end, from as f64 / second), Side::new(&start, 0.0));
    let hints = hints(left());
    let suits = |earliest: f64| meet(&end, &start, length, earliest, &hints);
    let meets = suits(reached.seconds(rate) + reached.lead);
    if stop.load(Ordering::SeqCst) {
        return Ok(Found::Nothing);
    }
    match meets {
        Some(Meets::Beat { ease, pairs, tempo, speed, beats }) => on_the_beat(now, next, &end, ease, &pairs, (tempo, speed, beats)).map(Found::Mix),
        // A song that could have its own rate is not taken to another for a few quiet seconds.
        Some(Meets::Flow { .. }) if next.is_turned() && !next.is_bound() => Ok(Found::OtherRate),
        Some(Meets::Flow { from, gone, pause, next: enters }) => flow(now, next, (from, gone, pause, enters)).map(Found::Mix),
        None if suits(0.0).is_some() => Ok(Found::Late),
        None => Ok(Found::Nothing),
    }
}

/// Listens to so many frames of a song from where it is. None when it was stopped.
fn listen(stream: &mut Stream, frames: u64, stop: &AtomicBool) -> Result<Option<Thin>, DecodeError> {
    let channels = stream.format().channels;
    let mut thin = Thin::new(stream.rate(), channels);
    let (mut block, mut taken) = (Vec::new(), 0);
    while taken < frames && stream.next_block(&mut block)? {
        if stop.load(Ordering::SeqCst) {
            return Ok(None);
        }
        thin.add(&block);
        taken += (block.len() / channels) as u64;
    }
    Ok(Some(thin))
}

/// Decides how a song's end and the next one's start meet. `length` is how long the song that ends is, and before
/// `earliest` nothing of it can be changed any more.
fn meet(end: &Side, start: &Side, length: f64, earliest: f64, hints: &Hints) -> Option<Meets> {
    let ((_, gone), (enters, _)) = (end.above(&end.heard.level, 42.0)?, start.above(&start.heard.level, 42.0)?);
    if let Some(beat) = on_beats(end, start, gone, enters, earliest, hints) {
        return Some(beat);
    }
    // Where it has become quiet for good.
    let ebbs = end.above(&end.heard.loud, 15.0)?.1.max(gone - RINGS).min(gone);
    let from = ebbs.max(earliest);
    let rings = Meets::Flow { from, gone, pause: 0.0, next: enters };
    if gone - from >= RINGS_OUT {
        return Some(rings);
    }
    let still = (length - gone).max(0.0) + enters;
    if still > BREATH + 0.05 && gone >= earliest {
        return Some(Meets::Flow { from: gone, gone, pause: BREATH, next: enters });
    }
    (gone - from >= RINGS_LEAST).then_some(rings)
}

/// How the two meet on the beat, when they can.
fn on_beats(end: &Side, start: &Side, gone: f64, enters: f64, earliest: f64, hints: &Hints) -> Option<Meets> {
    if !hints.key.0?.goes_with(hints.key.1?) {
        return None;
    }
    let (theirs, ours) = (end.heard.beats(hints.bpm.0)?, start.heard.beats(hints.bpm.1)?);
    // The last beat before the song goes quiet. With a long quiet end there is an ending to hear, and no mix over it.
    let ebbs = end.above(&end.heard.loud, 9.0)?.1.min(gone);
    if gone - ebbs > LOST {
        return None;
    }
    let last = theirs.at.iter().rposition(|at| end.from + at <= ebbs + 0.1)?;
    let first = ours.bar_after(enters - 0.04)?;
    // Every place where it can be done, and then the one where the strokes fall together best. A mix that is longer, or
    // that leaves more of the song that ends, counts for a little.
    let all = BEATS.into_iter().filter_map(|beats| {
        let latest = (0..=last.checked_sub(beats)?).rev().find(|from| from % 4 == theirs.bar)?;
        let late_enough = |from: &usize| {
            let over = end.from + theirs.at[from + beats];
            ebbs - over <= SOONER && gone - over <= LOST
        };
        let sooner = (0..).map_while(|bars| latest.checked_sub(bars * 4)).take_while(late_enough);
        let good = |from: usize| {
            let (meets, how) = lay_over(end, start, (&theirs, from), (&ours, first), beats, earliest, hints)?;
            Some((meets, how + 0.05 * (beats as f64 / 8.0).log2() - 0.01 * (latest - from) as f64 / 4.0))
        };
        sooner.filter_map(good).max_by(|one, other| one.1.total_cmp(&other.1))
    });
    all.max_by(|one, other| one.1.total_cmp(&other.1)).map(|(meets, _)| meets)
}

/// Lays the beats of the song that ends, from one of them on, over those of the next one. None when it can't be done
/// well there. `beats` is how many the song that ends counts; the next one counts as many, or twice or half as many.
/// Gives how alike the strokes of the two fall as well.
fn lay_over(end: &Side, start: &Side, (theirs, from): (&Beats, usize), (ours, first): (&Beats, usize), beats: usize, earliest: f64, hints: &Hints) -> Option<(Meets, f64)> {
    let apart = (theirs.at[from + beats] - theirs.at[from]) / beats as f64;
    let speeds = [beats, beats * 2, beats / 2].into_iter().filter_map(|count| {
        let to = ours.at.get(first + count)?;
        Some((apart * beats as f64 / (to - ours.at[first]), count))
    });
    let (speed, count) = speeds.min_by(|one, other| one.0.ln().abs().total_cmp(&other.0.ln().abs()))?;
    let (begins, takes) = (ours.at[first], ours.at[first + count] - ours.at[first]);
    // The tempo has to be there when the two meet, and it takes a moment to go there unheard.
    let least = EASE_LEAST + EASE_MORE * (speed - 1.0).abs() * 100.0;
    if (speed - 1.0).abs() > MIXED_APART || takes > LONGEST || (earliest > 0.0 && end.from + theirs.at[from] - least < earliest) {
        return None;
    }
    let clear = |beats: &Beats, from: usize, to: usize| beats.sure(from, to) >= SURE && beats.uneven(from, to) <= UNEVEN;
    if !clear(theirs, from, from + beats) || !clear(ours, first, first + count) {
        return None;
    }
    let both = beats.min(count);
    let mut pairs: Vec<(f64, f64)> = (0..=both).map(|nth| (theirs.at[from + nth * beats / both], ours.at[first + nth * count / both])).collect();
    // Are the strokes together then? Half a beat aside is the slip a listener for beats makes most.
    let (aside, how) = together(&end.heard, &start.heard, &pairs, takes / count as f64)?;
    pairs.iter_mut().for_each(|(theirs, _)| *theirs += aside);
    pairs.iter_mut().for_each(|(theirs, _)| *theirs += end.from);
    // Two voices at once is worse than a short mix.
    let sung = match hints.sung {
        (Some(over), Some(comes)) => over <= pairs[0].0 || begins + (over - pairs[0].0) / speed <= comes + 0.25,
        _ => beats <= BEATS[1],
    };
    if !sung {
        return None;
    }
    let ease = (pairs[0].0 - (16.0 * apart).min(EASE)).max(end.from + 0.5).max(earliest);
    Some((Meets::Beat { ease, pairs, tempo: 60.0 / apart, speed, beats }, how))
}

/// How far the song that ends has to be moved, in seconds, for the strokes of the two to fall together, and how alike
/// they fall then. None when they do not, wherever it is put, or not all the way through.
fn together(end: &Heard, start: &Heard, pairs: &[(f64, f64)], apart: f64) -> Option<(f64, f64)> {
    let (from, to) = (pairs[0].1, pairs[pairs.len() - 1].1);
    // How alike the strokes fall in a part of the mix, with the song that ends moved by so much.
    let falls = |from: f64, to: f64, aside: f64, stroke: fn(&Heard, f64) -> f64| {
        let (mut both, mut one, mut other, mut nth) = (0.0, 1e-9, 1e-9, 0);
        for look in 0..((to - from) / start.step) as usize {
            let ours = from + look as f64 * start.step;
            while nth + 2 < pairs.len() && pairs[nth + 1].1 <= ours {
                nth += 1;
            }
            let ((a, b), (c, d)) = (pairs[nth], pairs[nth + 1]);
            // Strokes only: what lies between them says nothing.
            let (theirs, ours) = (stroke(end, a + (ours - b) / (d - b) * (c - a) + aside), stroke(start, ours));
            (both, one, other) = (both + theirs * ours, one + theirs * theirs, other + ours * ours);
        }
        both / (one * other).sqrt()
    };
    let alike = |from: f64, to: f64, aside: f64| falls(from, to, aside, Heard::stroke);
    let best = |from: f64, to: f64, near: f64, wide: f64| {
        let tries = (wide / 0.005).round() as i32;
        (-tries..=tries).map(|by| near + f64::from(by) * 0.005).map(|aside| (aside, alike(from, to, aside))).max_by(|one, other| one.1.total_cmp(&other.1))
    };
    let on = best(from, to, 0.0, 0.03)?;
    let half = [-0.5, 0.5].into_iter().filter_map(|by| best(from, to, by * apart, 0.03)).max_by(|one, other| one.1.total_cmp(&other.1))?;
    let (aside, how) = if half.1 > on.1 * 1.25 { half } else { on };
    // Nowhere else may they fall together much better.
    let elsewhere = best(from, to, 0.0, apart * 0.6)?;
    if how < TOGETHER || elsewhere.1 * 0.9 > how {
        return None;
    }
    // Nor when the bass counts no more than the rest: the basses can fall together with everything else beside them.
    let all = |aside: f64| falls(from, to, aside, Heard::stroke_of_all);
    let tries = (apart * 0.6 / 0.005).round() as i32;
    if (-tries..=tries).any(|by| all(f64::from(by) * 0.005) * ALL_OF_IT > all(aside)) {
        return None;
    }
    // And in each part of the mix by itself they fall where they do on the whole.
    let part = (to - from) / 4.0;
    (0..4).all(|nth| {
        let (from, to) = (from + part * f64::from(nth), from + part * f64::from(nth + 1));
        best(from, to, aside, 0.05).is_some_and(|(there, how)| how < TOGETHER || (there - aside).abs() <= APART || alike(from, to, aside) >= how * 0.9)
    })
    .then_some((aside, how))
}

/// How far a change has got, eased in and out.
fn eased(part: f64) -> f64 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Reads so many frames of a song from one frame on, each channel by itself. What the song does not have is silence.
fn read(stream: &mut Stream, from: u64, frames: usize) -> Result<Vec<Vec<f32>>, DecodeError> {
    let channels = stream.format().channels;
    let mut out = vec![Vec::with_capacity(frames); channels];
    let mut block = Vec::new();
    let has = stream.frames().is_none_or(|has| from < has);
    if has && frames > 0 {
        stream.seek(from)?;
    }
    while has && out[0].len() < frames && stream.next_block(&mut block)? {
        for frame in block.chunks_exact(channels) {
            out.iter_mut().zip(frame).for_each(|(out, sample)| out.push((f64::from(*sample) / 2_147_483_648.0) as f32));
        }
    }
    out.iter_mut().for_each(|out| out.resize(frames, 0.0));
    Ok(out)
}

/// What the song before adds to the next one's start: `(frame of the blend, channel, the next one's sample) -> both`.
type Mixes<'a> = &'a mut dyn FnMut(usize, usize, f64) -> f64;

/// Reads the next song from a frame on and mixes the song before into its first `mixed` frames. What is left of the
/// last block is the song's own, sample for sample, so that the song goes on right after.
fn go_on(next: &mut Stream, from: u64, mixed: usize, samples: &mut Vec<i32>, mix: Mixes) -> Result<(), DecodeError> {
    let channels = next.format().channels;
    next.seek(from)?;
    let (mut block, mut at) = (Vec::new(), 0);
    let mut both = Vec::new();
    while at < mixed && next.next_block(&mut block)? {
        for frame in block.chunks_exact(channels) {
            if at < mixed {
                both.extend(frame.iter().enumerate().map(|(channel, sample)| mix(at, channel, f64::from(*sample) / 2_147_483_648.0)));
            } else {
                if at == mixed {
                    held_down(&mut both, channels, next.rate());
                    samples.extend(both.drain(..).map(whole));
                }
                samples.extend_from_slice(frame);
            }
            at += 1;
        }
    }
    if at <= mixed {
        held_down(&mut both, channels, next.rate());
        samples.extend(both.drain(..).map(whole));
    }
    Ok(())
}

/// Two songs at once can be louder than there is room for. Where they are, both are turned down for that moment, a
/// little ahead of it and slowly back up, and all the way up again at the end.
fn held_down(both: &mut [f64], channels: usize, rate: u32) {
    const ROOM: f64 = 0.99;
    let ahead = (rate / 200) as usize;
    let frames = both.len() / channels;
    let mut need: Vec<f64> = both.chunks_exact(channels).map(|frame| ROOM / frame.iter().fold(ROOM, |most, sample| most.max(sample.abs()))).collect();
    if need.iter().all(|need| *need >= 1.0) {
        return;
    }
    // Down along a straight line that is there in time, and up again in a fifth of a second.
    for at in (0..frames.saturating_sub(1)).rev() {
        need[at] = need[at].min(need[at + 1] + 1.0 / ahead as f64);
    }
    for at in 1..frames {
        need[at] = need[at].min(need[at - 1] + 5.0 / f64::from(rate));
    }
    for (at, frame) in both.chunks_exact_mut(channels).enumerate() {
        frame.iter_mut().for_each(|sample| *sample *= need[at]);
    }
}

/// The bass of a channel, with nothing of it moved in time: the filter runs over it forwards and backwards.
fn bass(song: &[f32], rate: u32) -> Vec<f32> {
    let turn = (std::f64::consts::PI * BASS / f64::from(rate)).tan();
    let over = 1.0 + std::f64::consts::SQRT_2 * turn + turn * turn;
    let (into, back, further) = (turn * turn / over, 2.0 * (turn * turn - 1.0) / over, (1.0 - std::f64::consts::SQRT_2 * turn + turn * turn) / over);
    let pass = |row: &mut dyn Iterator<Item = f64>| -> Vec<f64> {
        let (mut x, mut y) = ((0.0, 0.0), (0.0, 0.0));
        row.map(|sample| {
            let out = into * (sample + 2.0 * x.0 + x.1) - back * y.0 - further * y.1;
            (x, y) = ((sample, x.0), (out, y.0));
            out
        })
        .collect()
    };
    let there = pass(&mut song.iter().map(|sample| f64::from(*sample)));
    let mut again = pass(&mut there.into_iter().rev());
    again.reverse();
    again.into_iter().map(|sample| sample as f32).collect()
}

/// Works out a mix on the beat.
fn on_the_beat(now: &mut Stream, next: &mut Stream, end: &Side, ease: f64, pairs: &[(f64, f64)], (tempo, speed, beats): (f64, f64, usize)) -> Result<Blend, DecodeError> {
    let rate = now.rate();
    let second = f64::from(rate);
    let from = (ease * second).round();
    let ((theirs, ours), (_, over)) = (pairs[0], pairs[pairs.len() - 1]);
    // While the tempo eases over, the song goes on at the mean of the two for so many frames.
    let eases = ((theirs * second - from) / (1.0 + (speed - 1.0) / 2.0)).round();
    let begins = (ours * second).round();
    let mixed = (over * second - begins).round();
    let place = |frame: usize| {
        let frame = frame as f64;
        if frame < eases {
            let part = frame / eases;
            return frame + (speed - 1.0) * eases * (part.powi(3) - part.powi(4) / 2.0);
        }
        let ours = (begins + frame - eases) / second;
        let nth = pairs.partition_point(|(_, at)| *at <= ours).clamp(1, pairs.len() - 1);
        let ((a, b), (c, d)) = (pairs[nth - 1], pairs[nth]);
        (a + (ours - b) / (d - b) * (c - a)) * second - from
    };
    let frames = (eases + mixed) as usize;
    let song = read(now, from as u64, place(frames) as usize + rate as usize / 5)?;
    let starts = |frame: usize| end.heard.stroke(ease + frame as f64 / second - end.from) as f32;
    let copy = pace::paced(&song, rate, frames, place, starts);
    drop(song);
    let (eases, mixed) = (eases as usize, mixed as usize);
    let channels = copy.len();
    let mut samples: Vec<i32> = Vec::with_capacity((frames + 8192) * channels);
    for frame in 0..eases {
        samples.extend(copy.iter().map(|copy| whole(f64::from(copy[frame]))));
    }
    let theirs: Vec<Vec<f32>> = copy.iter().map(|copy| bass(&copy[eases..], rate)).collect();
    let coming: Vec<Vec<f32>> = read(next, begins as u64, mixed)?.iter().map(|song| bass(song, rate)).collect();
    // The bass takes four beats to change over, in the middle.
    let swap = (beats as f64 / 4.0).max(2.0);
    let turn = |part: f64| (eased(part) * std::f64::consts::FRAC_PI_2).sin_cos();
    go_on(next, begins as u64, mixed, &mut samples, &mut |at, channel, sample| {
        let part = at as f64 / mixed as f64;
        let ((comes, goes), (bass_comes, bass_goes)) = (turn(part), turn((part - 0.5) * swap + 0.5));
        let (low, their_low) = (f64::from(coming[channel][at]), f64::from(theirs[channel][at]));
        (sample - low) * comes + low * bass_comes + (f64::from(copy[channel][eases + at]) - their_low) * goes + their_low * bass_goes
    })?;
    let turn = eases + mixed / 2;
    let course = (0..=32).map(|nth| turn * nth / 32).map(|frame| (frame, (place(frame) + from) / second)).collect();
    Ok(Blend {
        kind: Kind::Beat { from: tempo, to: tempo * speed, beats },
        from: from as u64,
        samples,
        turn,
        turn_at: (begins + (mixed / 2) as f64) / second,
        changed: (0, frames),
        course,
    })
}

/// Has the next song start as this one rings out, or a breath after its end.
fn flow(now: &mut Stream, next: &mut Stream, (from, gone, pause, enters): (f64, f64, f64, f64)) -> Result<Blend, DecodeError> {
    let rate = now.rate();
    let frames = |seconds: f64| (seconds * f64::from(rate)).round() as usize;
    let (start, rings, pause) = (frames(from), frames(gone - from), frames(pause));
    // A hair before the first sound of it, so that its very start is there.
    let begins = frames((enters - 0.02).max(0.0));
    let fade = if begins > 0 { frames(0.01) } else { 0 };
    let song = read(now, start as u64, rings)?;
    let mut samples = vec![0; pause * song.len()];
    go_on(next, begins as u64, rings.max(fade), &mut samples, &mut |at, channel, sample| {
        let comes = if at < fade { eased(at as f64 / fade as f64) } else { 1.0 };
        let goes = if at < rings { (eased(at as f64 / rings as f64) * std::f64::consts::FRAC_PI_2).cos() } else { 0.0 };
        sample * comes + song[channel].get(at).map_or(0.0, |theirs| f64::from(*theirs)) * goes
    })?;
    Ok(Blend {
        kind: if rings > 0 { Kind::Flow } else { Kind::Breath },
        from: start as u64,
        samples,
        turn: pause,
        turn_at: begins as f64 / f64::from(rate),
        changed: (0, pause + rings.max(fade)),
        course: vec![(0, from), (pause, from)],
    })
}
