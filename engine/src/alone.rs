//! A device that ATLAS can have to itself, or share with every other program: the rules for which of the two it is.
//!
//! Only Windows has the two ways. Shared is the usual one: Windows mixes what all programs play and takes it to one rate,
//! so nothing is ever bit-perfect. In exclusive mode one program has the device, and what it sends gets there as it is. No
//! other program is heard meanwhile. The Mac needs none of this: there the device follows the song's rate, shared or not.
//!
//! The device to itself is tried first, when the switch in Settings is on. When it can't be had, the song plays shared, and
//! the bar says why it is not bit-perfect. The talking to Windows is in `exclusive.rs`, which no test on the NAS runs.

use std::sync::Arc;
use std::time::Duration;

use crate::play::{Feed, Offer, Output, Plan, Wire};

/// The rates asked for. Windows gives no list: each has to be asked about by itself.
const RATES: [u32; 8] = [44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000];
/// The ways of sending whole numbers that no bit of a 24-bit song is lost in, the best first.
const WHOLE: [Wire; 3] = [Wire::I32, Wire::I24In32, Wire::I24];

/// Why a song that is played shared is not bit-perfect.
const SWITCHED_OFF: &str = "Windows mixes it with other sounds, because exclusive mode is off in Settings";
const NOT_GIVEN: &str = "Windows does not give this device to one program, so it mixes and resamples";
const NOT_HAD: &str = "ATLAS could not have the device to itself, so Windows mixes and resamples";

/// What a device takes from the one program that has it. `takes` asks it about one way: how many channels, at which rate,
/// sent how. For each rate the best way is enough, and asking takes time: the others are not asked about.
pub fn offers(widths: &[u16], mut takes: impl FnMut(u16, u32, Wire) -> bool) -> Vec<Offer> {
    let mut found = Vec::new();
    for (at, channels) in widths.iter().copied().enumerate() {
        if channels == 0 || widths[..at].contains(&channels) {
            continue;
        }
        for rate in RATES {
            let best = WHOLE.into_iter().chain([Wire::I16]).find(|wire| takes(channels, rate, *wire));
            found.extend(best.map(|wire| Offer { channels, min_rate: rate, max_rate: rate, wire }));
        }
    }
    found
}

/// How long this many samples of each channel last, in the unit Windows counts in: ten-millionths of a second.
pub fn lasts(frames: u32, rate: u32) -> i64 {
    let rate = i64::from(rate.max(1));
    (i64::from(frames) * 10_000_000 + rate / 2) / rate
}

/// The same as a time.
pub fn time(ticks: i64) -> Duration {
    Duration::from_nanos(u64::try_from(ticks).unwrap_or(0).saturating_mul(100))
}

/// Which speaker each channel is for, as Windows numbers them.
pub fn speakers(channels: u16) -> u32 {
    match channels {
        1 => 0x4,
        2 => 0x3,
        4 => 0x33,
        6 => 0x3f,
        8 => 0x63f,
        more => (1u32 << more.min(31)) - 1,
    }
}

/// One device, both ways.
pub struct Either {
    /// The device to itself, and what it takes so. None when that is switched off, or can't be had.
    alone: Option<(Box<dyn Output>, Vec<Offer>)>,
    shared: Box<dyn Output>,
    /// Why it is shared, when it is.
    why: &'static str,
}

impl Either {
    /// `alone` is the way to have it to itself, or None when that is switched off.
    pub fn new(shared: Box<dyn Output>, alone: Option<Box<dyn Output>>) -> Either {
        let why = if alone.is_some() { NOT_GIVEN } else { SWITCHED_OFF };
        let alone = alone.and_then(|alone| alone.offers().ok().filter(|offers| !offers.is_empty()).map(|offers| (alone, offers)));
        Either { alone, shared, why }
    }

    fn now(&mut self) -> &mut dyn Output {
        match &mut self.alone {
            Some((alone, _)) => alone.as_mut(),
            None => self.shared.as_mut(),
        }
    }
}

impl Output for Either {
    fn name(&self) -> String {
        self.shared.name()
    }

    fn offers(&self) -> Result<Vec<Offer>, String> {
        match &self.alone {
            Some((_, offers)) => Ok(offers.clone()),
            None => self.shared.offers(),
        }
    }

    fn start(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.now().start(plan, feed)
    }

    fn start_again(&mut self, plan: &Plan, feed: Arc<Feed>) -> Result<Option<u32>, String> {
        self.now().start_again(plan, feed)
    }

    fn other_way(&mut self) -> bool {
        self.why = NOT_HAD;
        self.alone.take().is_some()
    }

    fn stop(&mut self) {
        self.now().stop();
    }

    fn rate_now(&self) -> Option<u32> {
        self.alone.as_ref().and_then(|(alone, _)| alone.rate_now()).or_else(|| self.shared.rate_now())
    }

    fn moved(&self) -> bool {
        self.shared.moved()
    }

    fn never_exact(&self) -> Option<&'static str> {
        match &self.alone {
            Some((alone, _)) => alone.never_exact(),
            None => Some(self.why),
        }
    }
}
