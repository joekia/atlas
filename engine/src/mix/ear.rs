//! Listening to a stretch of a song: how loud it is from moment to moment, and where its beats fall.
//!
//! The stretch is thinned to one channel at 22 to 24 thousand samples a second. From that come, two hundred times a
//! second, how much new sound starts (the onsets), over all pitches and in the bass alone. The beats are the row of
//! moments that lie an even time apart and meet the most onsets: found by going through all rows at once and keeping
//! the best way to each moment (dynamic programming, as Daniel Ellis described it in 2007), and then smoothed over
//! their neighbours, which follows a drummer who drifts and leaves a machine's beat as even as it is.
//!
//! A song's tempo is known from its tags, but it can be half or double what one would tap, and no tag says where the
//! beats fall. So the tag is a hint, and the sound decides.

/// How many times a second onsets are looked for, about.
const LOOKS: f64 = 200.0;
/// How many thinned samples a look goes over: a power of two, about 23 thousandths of a second.
const WINDOW: usize = 512;
/// How many bands of pitch the onsets are looked for in, and how many of the lowest are the bass.
const BANDS: usize = 26;
const BASS: usize = 4;
/// Beats lie this many seconds apart: 200 down to 55 in a minute.
const QUICKEST: f64 = 0.3;
const SLOWEST: f64 = 1.09;
/// How many beats to either side a beat is smoothed over.
const AROUND: usize = 8;

/// A stretch of a song being taken in, thinned as it comes.
pub struct Thin {
    /// Samples a second after the thinning.
    pub rate: f64,
    pub samples: Vec<f32>,
    channels: usize,
    every: usize,
    sum: f64,
    taken: usize,
}

impl Thin {
    pub fn new(rate: u32, channels: usize) -> Thin {
        let every = (f64::from(rate) / 24_000.0).round().max(1.0) as usize;
        Thin { rate: f64::from(rate) / every as f64, samples: Vec::new(), channels, every, sum: 0.0, taken: 0 }
    }

    pub fn add(&mut self, block: &[i32]) {
        for frame in block.chunks_exact(self.channels) {
            self.sum += frame.iter().map(|&sample| f64::from(sample)).sum::<f64>();
            self.taken += 1;
            if self.taken == self.every {
                self.samples.push((self.sum / (self.every * self.channels) as f64 / 2_147_483_648.0) as f32);
                (self.sum, self.taken) = (0.0, 0);
            }
        }
    }
}

/// What was heard in a stretch of a song. Every time in it is in seconds from the start of the stretch.
pub struct Heard {
    /// How far apart two looks are, in seconds.
    pub step: f64,
    /// How much new sound starts at each look: 0 on the whole, and 1 for what is usual above that.
    pub onsets: Vec<f32>,
    /// The same for the bass alone.
    pub bass: Vec<f32>,
    /// How loud it is at each look, over four tenths of a second around it: 1 is as loud as can be.
    pub loud: Vec<f32>,
    /// How loud it is within a hundredth of a second of each look.
    pub level: Vec<f32>,
    /// How much the chord changes at each look, against the half second before.
    turns: Vec<f32>,
}

/// The beats of a stretch.
#[derive(Debug, Clone)]
pub struct Beats {
    pub at: Vec<f64>,
    /// Which of the first four beats starts a bar.
    pub bar: usize,
    /// How far each beat as it was found lies from the even row, in seconds.
    off: Vec<f64>,
    /// For each beat, whether something starts on it.
    pub met: Vec<bool>,
}

impl Beats {
    /// How far the beats from one to another lie from an even row as they were found, on the whole, in seconds.
    pub fn uneven(&self, from: usize, to: usize) -> f64 {
        let off = &self.off[from.min(self.off.len())..to.min(self.off.len())];
        (off.iter().map(|off| off * off).sum::<f64>() / off.len().max(1) as f64).sqrt()
    }

    /// How sure the beats from one to another are, 0 to 1: how many of them something starts on.
    pub fn sure(&self, from: usize, to: usize) -> f64 {
        let met = &self.met[from.min(self.met.len())..to.min(self.met.len())];
        met.iter().filter(|met| **met).count() as f64 / met.len().max(1) as f64
    }

    /// The first beat at or after a moment that starts a bar.
    pub fn bar_after(&self, seconds: f64) -> Option<usize> {
        (0..self.at.len()).find(|nth| self.at[*nth] >= seconds && nth % 4 == self.bar)
    }
}

/// Listens to a stretch.
pub fn listen(thin: &Thin) -> Heard {
    let hop = (thin.rate / LOOKS).round().max(1.0) as usize;
    let step = hop as f64 / thin.rate;
    let looks = thin.samples.len() / hop;
    let edges = bands(thin.rate);
    let fft = Fft::new(WINDOW);
    let window: Vec<f32> = (0..WINDOW).map(|at| (0.5 - 0.5 * (std::f64::consts::TAU * at as f64 / WINDOW as f64).cos()) as f32).collect();
    let (mut before, mut onsets, mut bass, mut chords) = (Vec::<[f32; BANDS]>::with_capacity(looks), vec![0.0f32; looks], vec![0.0f32; looks], Vec::with_capacity(looks));
    let mut power = vec![0.0f32; WINDOW / 2];
    for look in 0..looks {
        // The look is around its moment: as much before it as after.
        let from = (look * hop) as i64 - WINDOW as i64 / 2;
        let block: Vec<f32> = (0..WINDOW as i64).map(|at| usize::try_from(from + at).ok().and_then(|at| thin.samples.get(at)).copied().unwrap_or(0.0) * window[at as usize]).collect();
        fft.power(&block, &mut power);
        let mut now = [0.0f32; BANDS];
        for (band, level) in now.iter_mut().enumerate() {
            let bins = &power[edges[band]..edges[band + 1]];
            *level = (1.0 + 3_000.0 * (bins.iter().sum::<f32>() / bins.len() as f32).sqrt() / WINDOW as f32).ln();
        }
        // Against two looks before: a start takes a hundredth of a second or so.
        if let Some(then) = look.checked_sub(2).map(|then| &before[then]) {
            let rise: Vec<f32> = now.iter().zip(then).map(|(now, then)| (now - then).max(0.0)).collect();
            onsets[look] = rise.iter().sum::<f32>() / BANDS as f32;
            bass[look] = rise[..BASS].iter().sum::<f32>() / BASS as f32;
        }
        before.push(now);
        chords.push(chord(&power, thin.rate));
    }
    // How loud: from the sums so far, so that a long window costs nothing.
    let mut sums = vec![0.0f64];
    for sample in &thin.samples {
        sums.push(sums[sums.len() - 1] + f64::from(*sample) * f64::from(*sample));
    }
    let loud = |around: f64| -> Vec<f32> {
        let wide = (around * thin.rate) as usize;
        (0..looks)
            .map(|look| {
                let (from, to) = ((look * hop).saturating_sub(wide), (look * hop + wide).min(thin.samples.len()));
                ((sums[to] - sums[from]) / (to - from).max(1) as f64).max(0.0).sqrt() as f32
            })
            .collect()
    };
    let (loud, near) = (loud(0.2), loud(0.01));
    let turns = turns(&chords, (0.5 / step) as usize);
    Heard { step, onsets: level(&onsets, step), bass: level(&bass, step), loud, level: near, turns }
}

/// The edges of the bands, as places in a look's row of pitches: narrow ones low down, wide ones high up.
fn bands(rate: f64) -> Vec<usize> {
    let bin = rate / WINDOW as f64;
    let top = (rate / 2.0).min(10_000.0);
    let mut edges = vec![1];
    for band in 1..=BANDS {
        let to = 40.0 * (top / 40.0f64).powf(band as f64 / BANDS as f64);
        let next = ((to / bin).round() as usize).max(edges[band - 1] + 1);
        edges.push(next.min(WINDOW / 2 - (BANDS - band)));
    }
    edges
}

/// How much of each of the twelve notes there is.
fn chord(power: &[f32], rate: f64) -> [f32; 12] {
    let mut notes = [0.0f32; 12];
    for (bin, power) in power.iter().enumerate() {
        let pitch = bin as f64 * rate / WINDOW as f64;
        if (180.0..2_000.0).contains(&pitch) {
            notes[(12.0 * (pitch / 440.0).log2()).round().rem_euclid(12.0) as usize % 12] += power.sqrt();
        }
    }
    notes
}

/// How unlike the notes after each look are to the ones before it, over so many looks: 0 the same, 1 nothing shared.
fn turns(chords: &[[f32; 12]], over: usize) -> Vec<f32> {
    let mut sums = vec![[0.0f64; 12]];
    for chord in chords {
        let mut sum = sums[sums.len() - 1];
        sum.iter_mut().zip(chord).for_each(|(sum, note)| *sum += f64::from(*note));
        sums.push(sum);
    }
    (0..chords.len())
        .map(|look| {
            let (from, to) = (look.saturating_sub(over), (look + over).min(chords.len()));
            let (mut both, mut one, mut other) = (0.0, 0.0, 0.0);
            for note in 0..12 {
                let (then, after) = (sums[look][note] - sums[from][note], sums[to][note] - sums[look][note]);
                (both, one, other) = (both + then * after, one + then * then, other + after * after);
            }
            if one * other > 0.0 { (1.0 - both / (one * other).sqrt()) as f32 } else { 0.0 }
        })
        .collect()
}

/// Takes what is usual around each look off it, softens it over three looks, and brings it to one measure.
fn level(raw: &[f32], step: f64) -> Vec<f32> {
    if raw.len() < 3 {
        return vec![0.0; raw.len()];
    }
    let soft: Vec<f32> = (0..raw.len()).map(|at| (raw[at.saturating_sub(1)] + 2.0 * raw[at] + raw[(at + 1).min(raw.len() - 1)]) / 4.0).collect();
    let mut sums = vec![0.0f64];
    for one in &soft {
        sums.push(sums[sums.len() - 1] + f64::from(*one));
    }
    let wide = (0.5 / step) as usize;
    let mut out: Vec<f32> = (0..soft.len())
        .map(|at| {
            let (from, to) = (at.saturating_sub(wide), (at + wide).min(soft.len()));
            soft[at] - ((sums[to] - sums[from]) / (to - from) as f64) as f32
        })
        .collect();
    let spread = (out.iter().map(|one| f64::from(*one) * f64::from(*one)).sum::<f64>() / out.len() as f64).sqrt() as f32;
    if spread > 0.0 {
        out.iter_mut().for_each(|one| *one /= spread);
    }
    out
}

/// A row's value between two of its places.
fn between(row: &[f32], at: f64) -> f64 {
    let (low, part) = (at.floor(), at - at.floor());
    let one = |at: f64| if at < 0.0 { 0.0 } else { f64::from(row.get(at as usize).copied().unwrap_or(0.0)) };
    one(low) * (1.0 - part) + one(low + 1.0) * part
}

impl Heard {
    /// How strongly something starts around a moment: the most within two hundredths of a second of it.
    fn strike(&self, row: &[f32], seconds: f64) -> f64 {
        let look = seconds / self.step;
        (-4..=4).map(|by| between(row, look + f64::from(by))).fold(f64::MIN, f64::max)
    }

    /// How hard something is struck at a moment, the bass counting most: 0 where nothing is.
    pub fn stroke(&self, seconds: f64) -> f64 {
        let look = seconds / self.step;
        (between(&self.onsets, look) + between(&self.bass, look) - 0.5).max(0.0)
    }

    /// The same with the bass counting no more than anything else.
    pub fn stroke_of_all(&self, seconds: f64) -> f64 {
        (between(&self.onsets, seconds / self.step) - 0.25).max(0.0)
    }

    /// How far apart the beats are, in seconds, from how the onsets repeat. `hint` is the tempo of the tags.
    fn pace(&self, hint: Option<f64>) -> Option<f64> {
        let most = (SLOWEST * 4.0 / self.step) as usize + 2;
        if self.onsets.len() < most * 2 {
            return None;
        }
        let same: Vec<f32> = (0..most)
            .map(|lag| {
                let pairs = self.onsets.len() - lag;
                (self.onsets[lag..].iter().zip(&self.onsets).map(|(one, other)| f64::from(one * other)).sum::<f64>() / pairs as f64) as f32
            })
            .collect();
        let quarter = |apart: f64| (1..=4).map(|times| between(&same, apart * f64::from(times) / self.step)).sum::<f64>();
        let likely = |apart: f64| match hint.filter(|bpm| (30.0..400.0).contains(bpm)) {
            // Near the tag's tempo, or half or double that.
            Some(bpm) => [0.5, 1.0, 2.0].map(|times| (-(apart * bpm / 60.0 * times).log2().powi(2) / (2.0 * 0.05f64.powi(2))).exp() * if times == 1.0 { 1.0 } else { 0.8 }).into_iter().fold(0.02, f64::max),
            None => (-(apart * 2.0).log2().powi(2) / 2.0).exp(),
        };
        let tries = ((SLOWEST / QUICKEST).ln() / 0.0025) as usize;
        let (pace, how) = (0..=tries).map(|nth| QUICKEST * (0.0025 * nth as f64).exp()).map(|apart| (apart, quarter(apart) * likely(apart))).max_by(|one, other| one.1.total_cmp(&other.1))?;
        (how > 0.0).then_some(pace)
    }

    /// The beats of the stretch. None when nothing in it repeats evenly.
    pub fn beats(&self, hint: Option<f64>) -> Option<Beats> {
        let pace = self.pace(hint)?;
        let apart = pace / self.step;
        // The bass says more about the beat than all the rest.
        let strike: Vec<f64> = self.onsets.iter().zip(&self.bass).map(|(all, bass)| f64::from(*all) + 0.5 * f64::from(*bass)).collect();
        let (nearest, farthest) = ((apart * 0.75) as usize, (apart * 1.35) as usize);
        let cost: Vec<f64> = (nearest..=farthest).map(|lag| 180.0 * (lag as f64 / apart).ln().powi(2)).collect();
        let (mut best, mut from) = (vec![0.0f64; strike.len()], vec![usize::MAX; strike.len()]);
        for at in 0..strike.len() {
            let mut way = (0.0, usize::MAX);
            for (nth, cost) in cost.iter().enumerate() {
                let Some(then) = at.checked_sub(nearest + nth) else { break };
                if best[then] - cost > way.0 {
                    way = (best[then] - cost, then);
                }
            }
            (best[at], from[at]) = (strike[at] + way.0, way.1);
        }
        let last = strike.len().saturating_sub(farthest + 1);
        let mut at = (last..strike.len()).max_by(|one, other| best[*one].total_cmp(&best[*other]))?;
        let mut raw = Vec::new();
        while at != usize::MAX {
            raw.push(at as f64 * self.step);
            at = from[at];
        }
        raw.reverse();
        // The row runs on into the quiet before and after the song, where nothing says where a beat is. Those would
        // bend the row at its ends.
        let met = |at: f64| self.strike(&self.onsets, at) > 0.6 || self.strike(&self.bass, at) > 1.0;
        let (Some(first), Some(last)) = (raw.iter().position(|at| met(*at)), raw.iter().rposition(|at| met(*at))) else { return None };
        let raw = &raw[first..=last];
        if raw.len() < 2 * AROUND {
            return None;
        }
        let at: Vec<f64> = (0..raw.len()).map(|nth| even(raw, nth)).collect();
        let off = raw.iter().zip(&at).map(|(raw, even)| raw - even).collect();
        let met = at.iter().map(|at| met(*at)).collect();
        let bar = self.bar(&at);
        Some(Beats { at, bar, off, met })
    }

    /// Which of the first four beats starts a bar: the one of each four where the bass strikes and the chord turns.
    /// The strike high up is the snare's, on the second and the fourth.
    fn bar(&self, at: &[f64]) -> usize {
        let mean = |row: &dyn Fn(f64) -> f64, nth: usize| {
            let some: Vec<f64> = at.iter().skip(nth).step_by(4).map(|at| row(*at)).collect();
            some.iter().sum::<f64>() / some.len().max(1) as f64
        };
        let bass = |at: f64| self.strike(&self.bass, at);
        let high = |at: f64| self.strike(&self.onsets, at);
        let turn = |at: f64| between(&self.turns, at / self.step);
        let share = |row: &dyn Fn(f64) -> f64| {
            let four: Vec<f64> = (0..4).map(|nth| mean(row, nth)).collect();
            let middle = four.iter().sum::<f64>() / 4.0;
            let spread = (four.iter().map(|one| (one - middle).powi(2)).sum::<f64>() / 4.0).sqrt().max(1e-9);
            // By how much they differ too: four that are all alike say nothing.
            let says = (spread / middle.abs().max(0.05)).min(1.0);
            four.into_iter().map(move |one| (one - middle) / spread * says).collect::<Vec<f64>>()
        };
        let (bass, high, turn) = (share(&bass), share(&high), share(&turn));
        (0..4).max_by(|one, other| (bass[*one] - 0.3 * high[*one] + 1.2 * turn[*one]).total_cmp(&(bass[*other] - 0.3 * high[*other] + 1.2 * turn[*other]))).unwrap_or(0)
    }
}

/// Where a beat falls when it lies in an even row with its neighbours: on the line through them.
fn even(raw: &[f64], nth: usize) -> f64 {
    let (from, to) = (nth.saturating_sub(AROUND), (nth + AROUND + 1).min(raw.len()));
    let near = &raw[from..to];
    let (count, x) = (near.len() as f64, (from + to - 1) as f64 / 2.0);
    let y = near.iter().sum::<f64>() / count;
    let (mut slope, mut over) = (0.0, 0.0);
    for (at, raw) in near.iter().enumerate() {
        let by = (from + at) as f64 - x;
        slope += by * (raw - y);
        over += by * by;
    }
    y + slope / over * (nth as f64 - x)
}

/// The fast Fourier transform, for a row whose length is a power of two.
struct Fft {
    turned: Vec<usize>,
    waves: Vec<(f32, f32)>,
}

impl Fft {
    fn new(size: usize) -> Fft {
        let bits = size.trailing_zeros();
        Fft {
            turned: (0..size).map(|at| at.reverse_bits() >> (usize::BITS - bits)).collect(),
            waves: (0..size / 2).map(|at| (std::f64::consts::TAU * at as f64 / size as f64).sin_cos()).map(|(sin, cos)| (cos as f32, -sin as f32)).collect(),
        }
    }

    /// How much there is of each pitch, squared.
    fn power(&self, block: &[f32], out: &mut [f32]) {
        let size = self.turned.len();
        let mut row: Vec<(f32, f32)> = self.turned.iter().map(|at| (block[*at], 0.0)).collect();
        let mut half = 1;
        while half < size {
            let every = size / 2 / half;
            for start in (0..size).step_by(half * 2) {
                for at in 0..half {
                    let (cos, sin) = self.waves[at * every];
                    let (one, other) = (row[start + at], row[start + at + half]);
                    let turned = (other.0 * cos - other.1 * sin, other.0 * sin + other.1 * cos);
                    row[start + at] = (one.0 + turned.0, one.1 + turned.1);
                    row[start + at + half] = (one.0 - turned.0, one.1 - turned.1);
                }
            }
            half *= 2;
        }
        out.iter_mut().zip(&row).for_each(|(out, (real, other))| *out = real * real + other * other);
    }
}
