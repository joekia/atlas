//! A song at another rate, for a mix between two songs that do not have the same one.
//!
//! Each new sample is worked out from the hundred or more old ones around it (a windowed sinc). What is left out is
//! more than 100 dB down, below what 16 bits can hold, and all that can be heard is kept. The places of the new samples
//! are counted from the song's first, wherever the reading starts. So a song that is read again from another place gives
//! the very same samples.

use std::f64::consts::PI;

/// How many of the slower rate's samples to either side go into a new one.
const REACH: f64 = 56.0;
/// The window's shape (Kaiser's beta, for 110 dB) and where the pitches end, as a share of the slower rate's half.
const SHAPE: f64 = 11.16;
const TOP: f64 = 0.97;

pub struct Rate {
    /// The new rate over the old one, in the smallest whole numbers.
    up: u64,
    down: u64,
    channels: usize,
    /// How many old samples to either side.
    half: i64,
    /// How much each old sample counts, for each of the `up` places a new one can have between two old ones.
    counts: Vec<f32>,
    /// The old frames that are still needed, and which one the first of them is.
    held: Vec<f32>,
    held_from: i64,
    /// The next new frame.
    next: u64,
    /// The song's last old frame, once it is known.
    end: Option<i64>,
}

fn shared(one: u64, other: u64) -> u64 {
    if other == 0 { one } else { shared(other, one % other) }
}

/// The Bessel function the window is made of.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut part, mut nth) = (1.0, 1.0, 1.0);
    while part > sum * 1e-12 {
        part *= (x / 2.0 / nth).powi(2);
        sum += part;
        nth += 1.0;
    }
    sum
}

impl Rate {
    pub fn new(old: u32, new: u32, channels: usize) -> Rate {
        let by = shared(u64::from(old), u64::from(new));
        let (up, down) = (u64::from(new) / by, u64::from(old) / by);
        // Going down, what the new rate can't hold has to go, so the reach is counted in new samples.
        let slower = (up as f64 / down as f64).min(1.0);
        let half = (REACH / slower).ceil() as i64;
        let mut counts = Vec::with_capacity((up as i64 * half * 2) as usize);
        for place in 0..up {
            let from = counts.len();
            for tap in 1 - half..=half {
                let apart = tap as f64 - place as f64 / up as f64;
                let x = PI * TOP * slower * apart;
                let sinc = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
                let window = bessel(SHAPE * (1.0 - (apart / (half as f64 + 1.0)).powi(2)).max(0.0).sqrt()) / bessel(SHAPE);
                counts.push(sinc * window);
            }
            // A steady level stays at exactly that level.
            let sum: f64 = counts[from..].iter().sum();
            counts[from..].iter_mut().for_each(|count| *count /= sum);
        }
        Rate { up, down, channels, half, counts: counts.into_iter().map(|count: f64| count as f32).collect(), held: Vec::new(), held_from: 0, next: 0, end: None }
    }

    /// How many new frames so many old ones are.
    pub fn frames(&self, old: u64) -> u64 {
        (old * self.up).div_ceil(self.down)
    }

    /// Starts again at a new frame. Gives the old frame the reading has to start from.
    pub fn seek(&mut self, frame: u64) -> u64 {
        let first = (frame * self.down / self.up) as i64 + 1 - self.half;
        self.held.clear();
        // What would lie before the song is silence.
        self.held.resize((-first).max(0) as usize * self.channels, 0.0);
        (self.held_from, self.next, self.end) = (first, frame, None);
        first.max(0) as u64
    }

    /// Takes in the next old frames.
    pub fn add(&mut self, block: &[i32]) {
        self.held.extend(block.iter().map(|&sample| (f64::from(sample) / 2_147_483_648.0) as f32));
    }

    /// Says the song has no more: what comes after it is silence.
    pub fn finish(&mut self) {
        if self.end.is_none() {
            self.end = Some(self.held_from + (self.held.len() / self.channels) as i64);
            self.held.resize(self.held.len() + self.half as usize * self.channels, 0.0);
        }
    }

    /// Puts the new frames that can be worked out by now in `out`, after what is there. Gives which one the first is.
    pub fn take(&mut self, out: &mut Vec<i32>) -> u64 {
        let first = self.next;
        let have = self.held_from + (self.held.len() / self.channels) as i64;
        let taps = (self.half * 2) as usize;
        loop {
            let (at, place) = ((self.next * self.down / self.up) as i64, (self.next * self.down % self.up) as usize);
            if at + self.half >= have || self.end.is_some_and(|end| at >= end) {
                break;
            }
            let from = (at + 1 - self.half - self.held_from) as usize * self.channels;
            let counts = &self.counts[place * taps..(place + 1) * taps];
            for channel in 0..self.channels {
                let sum: f64 = self.held[from + channel..].iter().step_by(self.channels).zip(counts).map(|(sample, count)| f64::from(sample * count)).sum();
                out.push(super::whole(sum));
            }
            self.next += 1;
        }
        // The old frames no new one needs any more.
        let keep = (self.next * self.down / self.up) as i64 + 1 - self.half;
        let gone = ((keep - self.held_from).max(0) as usize * self.channels).min(self.held.len());
        if gone > 0 {
            self.held.drain(..gone);
            self.held_from += (gone / self.channels) as i64;
        }
        first
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, hertz: f64, frames: usize) -> Vec<i32> {
        (0..frames).flat_map(|at| [0.5, 0.25].map(|loud| super::super::whole(loud * (2.0 * PI * hertz * at as f64 / f64::from(rate)).sin()))).collect()
    }

    fn turned(old: u32, new: u32, song: &[i32], block: usize) -> Vec<i32> {
        let (mut rate, mut out) = (Rate::new(old, new, 2), Vec::new());
        rate.seek(0);
        for part in song.chunks(block) {
            rate.add(part);
            rate.take(&mut out);
        }
        rate.finish();
        rate.take(&mut out);
        assert_eq!(out.len() as u64 / 2, rate.frames(song.len() as u64 / 2));
        out
    }

    /// How far below the tone what does not belong lies, in dB.
    fn clean(old: u32, new: u32, hertz: f64) -> f64 {
        let (is, should) = (turned(old, new, &tone(old, hertz, old as usize / 4), 2048), tone(new, hertz, new as usize / 4));
        // Not where the tone starts and stops.
        let inside = new as usize / 20 * 2..is.len() - new as usize / 20 * 2;
        let (mut off, mut all) = (0.0, 0.0);
        for (is, should) in is[inside.clone()].iter().zip(&should[inside]) {
            (off, all) = (off + (f64::from(*is) - f64::from(*should)).powi(2), all + f64::from(*should).powi(2));
        }
        10.0 * (all / off.max(1.0)).log10()
    }

    #[test]
    fn a_tone_is_the_same_tone_at_another_rate() {
        for (old, new) in [(44_100, 48_000), (48_000, 44_100), (44_100, 96_000), (96_000, 44_100), (192_000, 48_000), (88_200, 44_100)] {
            for hertz in [60.0, 1_000.0, 15_000.0, 20_000.0] {
                let clean = clean(old, new, hertz);
                assert!(clean > 98.0, "{old} to {new} at {hertz}: {clean:.0} dB");
            }
        }
    }

    #[test]
    fn what_the_new_rate_can_not_hold_is_left_out() {
        let left = turned(96_000, 44_100, &tone(96_000, 30_000.0, 24_000), 999);
        assert!(left[4_000..left.len() - 4_000].iter().all(|sample| sample.unsigned_abs() < 20_000));
    }

    #[test]
    fn it_is_the_same_samples_wherever_the_reading_starts() {
        let song = tone(44_100, 440.0, 30_000);
        let whole = turned(44_100, 96_000, &song, 1_000);
        for frame in [0u64, 1, 57, 12_345, 60_001] {
            let (mut rate, mut out) = (Rate::new(44_100, 96_000, 2), Vec::new());
            let from = rate.seek(frame) as usize;
            rate.add(&song[from * 2..]);
            assert_eq!(rate.take(&mut out), frame);
            rate.finish();
            rate.take(&mut out);
            assert!(out == whole[frame as usize * 2..], "from {frame}");
        }
    }
}
