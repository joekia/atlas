//! When a phone's sound is let go, and when it is started again.

use std::time::{Duration, Instant};

use audio_probe::rests::{Does, LET_GO, Rests, SILENT};

const LOOK: Duration = Duration::from_millis(50);

/// A device and the one who looks after it, on a clock of their own.
struct Bench {
    rests: Rests,
    now: Instant,
    asks: u64,
}

impl Bench {
    fn new() -> Bench {
        let now = Instant::now();
        Bench { rests: Rests::new(0, now), now, asks: 0 }
    }

    /// Looks for this long. What was to be done first, and after how long.
    fn goes(&mut self, held: bool, asks: bool, long: Duration) -> Option<(Does, Duration)> {
        let began = self.now;
        while self.now - began < long {
            self.now += LOOK;
            self.asks += u64::from(asks);
            match self.rests.look(held, false, self.asks, self.now) {
                Does::Nothing => {}
                does => return Some((does, self.now - began)),
            }
        }
        None
    }
}

#[test]
fn a_song_that_plays_and_a_short_pause_are_left_alone() {
    let mut bench = Bench::new();
    assert_eq!(bench.goes(false, true, Duration::from_secs(600)), None);
    assert_eq!(bench.goes(true, true, LET_GO - LOOK), None);
    assert_eq!(bench.goes(false, true, Duration::from_secs(5)), None);
    // Each pause is counted by itself.
    assert_eq!(bench.goes(true, true, LET_GO - LOOK), None);
}

#[test]
fn a_long_pause_lets_the_sound_go_once_and_the_song_wakes_it() {
    let mut bench = Bench::new();
    let (does, after) = bench.goes(true, true, Duration::from_secs(60)).unwrap();
    assert!(does == Does::Rest && after >= LET_GO && after <= LET_GO + LOOK * 2, "{after:?}");
    assert!(bench.rests.is_resting());
    assert_eq!(bench.goes(true, false, Duration::from_secs(3600)), None);
    assert_eq!(bench.goes(false, false, SILENT), Some((Does::Wake, LOOK)));
}

/// A call: iOS stops the device, the app has the song stand, and it goes on a moment after the call.
#[test]
fn a_device_that_was_stopped_while_the_song_stood_is_started_at_once() {
    let mut bench = Bench::new();
    assert_eq!(bench.goes(false, true, Duration::from_secs(5)), None);
    assert_eq!(bench.goes(true, false, Duration::from_secs(5)), None);
    assert_eq!(bench.goes(false, false, SILENT), Some((Does::Wake, LOOK)));
}

#[test]
fn a_device_that_stops_in_the_middle_of_a_song_is_started_again() {
    let mut bench = Bench::new();
    assert_eq!(bench.goes(false, true, Duration::from_secs(5)), None);
    let (does, after) = bench.goes(false, false, Duration::from_secs(5)).unwrap();
    assert!(does == Does::Again && after >= SILENT && after <= SILENT + LOOK * 2, "{after:?}");
}

/// iOS puts an app to sleep and wakes it up: the time in between says nothing about the device.
#[test]
fn a_sleep_is_not_taken_for_a_stop() {
    let mut bench = Bench::new();
    assert_eq!(bench.goes(false, true, Duration::from_secs(5)), None);
    bench.now += Duration::from_secs(3600);
    assert_eq!(bench.rests.look(false, false, bench.asks, bench.now), Does::Nothing);
    assert_eq!(bench.goes(false, true, Duration::from_secs(5)), None);
}

/// Headphones come out in a pause: it is not started again on the old terms. While the song goes, that is for the deck.
#[test]
fn another_way_out_in_a_pause_lets_the_sound_go_at_once() {
    let mut bench = Bench::new();
    assert_eq!(bench.rests.look(false, true, 1, bench.now), Does::Nothing);
    assert_eq!(bench.rests.look(true, true, 2, bench.now), Does::Rest);
    assert_eq!(bench.rests.look(true, true, 2, bench.now), Does::Nothing);
    assert_eq!(bench.rests.look(false, true, 2, bench.now), Does::Wake);
}
