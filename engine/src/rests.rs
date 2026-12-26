//! When a phone's sound rests, and when it is started again: the rule. The talking to iOS is in `phone.rs`, which no test
//! runs.
//!
//! On a computer a device goes on through a pause, on silence. On a phone that would cost battery for as long as the song
//! stands. So after a while it is let go. And iOS stops it by itself: for a call, an
//! alarm, or another app. When the song is to go on after that, the device has to be started anew.

use std::time::{Duration, Instant};

/// How long a pause is before the sound is let go. A shorter one goes on at once.
pub const LET_GO: Duration = Duration::from_secs(10);
/// A device asks for samples many times a second. One that does not for this long has stopped.
pub const SILENT: Duration = Duration::from_secs(1);

/// What is to be done now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    Nothing,
    /// The song has stood for a while, or the sound would go another way now: let it go.
    Rest,
    /// The song goes on, and the sound was let go, or stopped while the song stood.
    Wake,
    /// The device stopped in the middle of the song.
    Again,
}

pub struct Rests {
    rests: bool,
    held_since: Option<Instant>,
    /// How often the device had asked for samples, and when that last changed.
    asks: u64,
    asked_at: Instant,
    looked_at: Instant,
    /// The device has asked for something since the song last went on.
    goes: bool,
}

impl Rests {
    /// The device was just started.
    pub fn new(asks: u64, now: Instant) -> Rests {
        Rests { rests: false, held_since: None, asks, asked_at: now, looked_at: now, goes: true }
    }

    /// Asked many times a second. `held`: the song stands. `elsewhere`: the sound goes another way than when it was opened.
    /// `asks`: how often the device has asked for samples so far.
    pub fn look(&mut self, held: bool, elsewhere: bool, asks: u64, now: Instant) -> Does {
        // iOS had put the whole app to sleep: that the device did not ask meanwhile says nothing.
        if now.saturating_duration_since(self.looked_at) >= SILENT {
            self.asked_at = now;
        }
        self.looked_at = now;
        if asks != self.asks {
            (self.asks, self.asked_at) = (asks, now);
            self.goes |= !held;
        }
        if held {
            self.goes = false;
            let since = *self.held_since.get_or_insert(now);
            if !self.rests && (elsewhere || now.saturating_duration_since(since) >= LET_GO) {
                self.rests = true;
                return Does::Rest;
            }
            return Does::Nothing;
        }
        self.held_since = None;
        if self.rests {
            return Does::Wake;
        }
        if now.saturating_duration_since(self.asked_at) >= SILENT {
            return if self.goes { Does::Again } else { Does::Wake };
        }
        Does::Nothing
    }

    /// True while the sound is let go.
    pub fn is_resting(&self) -> bool {
        self.rests
    }
}
