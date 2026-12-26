//! A device that ATLAS can have to itself, or share: which of the two it is, and what is said about it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use audio_probe::alone::{self, Either};
use audio_probe::play::{Feed, Offer, Output, Plan, Wire};

/// A device that notes how often it was started and stopped.
#[derive(Clone)]
struct Way {
    offers: Result<Vec<Offer>, String>,
    refuses: Option<&'static str>,
    rate: Option<u32>,
    never: Option<&'static str>,
    started: Arc<AtomicU32>,
    stopped: Arc<AtomicU32>,
}

fn at(rate: u32, wire: Wire) -> Offer {
    Offer { channels: 2, min_rate: rate, max_rate: rate, wire }
}

fn way(offers: Vec<Offer>) -> Way {
    Way { offers: Ok(offers), refuses: None, rate: None, never: None, started: Arc::default(), stopped: Arc::default() }
}

fn shared() -> Way {
    Way { rate: Some(48_000), never: Some("cpal's own words"), ..way(vec![at(44_100, Wire::F32), at(96_000, Wire::F32)]) }
}

impl Output for Way {
    fn name(&self) -> String {
        "Scarlett Solo".to_string()
    }

    fn offers(&self) -> Result<Vec<Offer>, String> {
        self.offers.clone()
    }

    fn start(&mut self, plan: &Plan, _: Arc<Feed>) -> Result<Option<u32>, String> {
        self.started.fetch_add(1, Ordering::SeqCst);
        self.refuses.map_or(Ok(Some(plan.rate)), |why| Err(why.to_string()))
    }

    fn stop(&mut self) {
        self.stopped.fetch_add(1, Ordering::SeqCst);
    }

    fn rate_now(&self) -> Option<u32> {
        self.rate
    }

    fn never_exact(&self) -> Option<&'static str> {
        self.never
    }
}

const PLAN: Plan = Plan { rate: 96_000, device_channels: 2, file_channels: 2, wire: Wire::I24 };

#[test]
fn a_device_is_asked_for_the_best_way_at_each_rate() {
    // As a USB device often is: 24-bit numbers in three bytes, and the highest rates in 16 bits only.
    let mut asked = 0;
    let found = alone::offers(&[2, 2], |channels, rate, wire| {
        asked += 1;
        channels == 2 && (wire == Wire::I24 && rate <= 96_000 || wire == Wire::I16 && rate <= 192_000)
    });
    let expected = [(44_100, Wire::I24), (48_000, Wire::I24), (88_200, Wire::I24), (96_000, Wire::I24), (176_400, Wire::I16), (192_000, Wire::I16)];
    assert_eq!(found, expected.map(|(rate, wire)| at(rate, wire)));
    assert_eq!(asked, 4 * 3 + 4 * 4, "the same count of channels is asked about once, and nothing more once a way was found");
    // As many channels as the device has are asked about too, after the usual two.
    let wide = alone::offers(&[2, 6], |channels, rate, wire| rate == 48_000 && wire == Wire::I32 && channels > 0);
    assert_eq!(wide.iter().map(|offer| offer.channels).collect::<Vec<_>>(), [2, 6]);
    assert!(alone::offers(&[2, 0], |_, _, _| false).is_empty());
}

#[test]
fn a_buffer_is_as_long_as_windows_counts_it() {
    assert_eq!((alone::lasts(441, 44_100), alone::lasts(480, 48_000)), (100_000, 100_000));
    // Rounded to the nearest, as in Windows' own example: 448 at 44.1 kHz.
    assert_eq!(alone::lasts(448, 44_100), 101_587);
    assert_eq!((alone::time(100_000), alone::time(-1)), (Duration::from_millis(10), Duration::ZERO));
    assert_eq!([1, 2, 4, 6, 8, 3].map(alone::speakers), [0x4, 0x3, 0x33, 0x3f, 0x63f, 0x7]);
}

#[test]
fn to_itself_nothing_stands_against_bit_perfect() {
    let (alone, others) = (way(vec![at(96_000, Wire::I24)]), shared());
    let mut device = Either::new(Box::new(others.clone()), Some(Box::new(alone.clone())));
    assert_eq!((device.name().as_str(), device.offers(), device.never_exact()), ("Scarlett Solo", Ok(vec![at(96_000, Wire::I24)]), None));
    assert_eq!(device.rate_now(), Some(48_000), "until it is open it runs as the others have it");
    assert_eq!(device.start(&PLAN, Feed::new(96_000, 2)), Ok(Some(96_000)));
    device.stop();
    let counts = |way: &Way| (way.started.load(Ordering::SeqCst), way.stopped.load(Ordering::SeqCst));
    assert_eq!((counts(&alone), counts(&others)), ((1, 1), (0, 0)));
}

#[test]
fn when_it_cant_be_had_it_is_shared_and_says_why() {
    let (alone, others) = (Way { refuses: Some("another program has it to itself"), ..way(vec![at(96_000, Wire::I24)]) }, shared());
    let mut device = Either::new(Box::new(others.clone()), Some(Box::new(alone)));
    assert!(device.start(&PLAN, Feed::new(96_000, 2)).is_err());
    assert!(device.other_way());
    assert_eq!(device.offers(), others.offers);
    assert!(device.never_exact().unwrap().contains("could not have the device to itself"));
    assert!(device.start(&PLAN, Feed::new(96_000, 2)).is_ok());
    assert!(!device.other_way(), "there are two ways and no third");
}

#[test]
fn a_device_that_is_never_given_to_one_program_is_shared_from_the_start() {
    for offers in [Ok(Vec::new()), Err("it went away".to_string())] {
        let mut device = Either::new(Box::new(shared()), Some(Box::new(Way { offers, ..way(Vec::new()) })));
        assert_eq!(device.offers(), shared().offers);
        assert!(device.never_exact().unwrap().contains("does not give this device to one program"));
        assert!(!device.other_way());
    }
    let device = Either::new(Box::new(shared()), None);
    assert!(device.never_exact().unwrap().contains("exclusive mode is off in Settings"));
}
