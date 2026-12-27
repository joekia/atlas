//! Across the room: left alone while music plays, ATLAS becomes a picture for the whole screen, with the words large
//! enough to read from the couch. A move of the mouse brings the page back.
//!
//! This file holds the rule: when the picture comes and goes by itself, and when the screen is kept on. What the
//! computer has to say to that is in `awake.rs`, and the picture is the page's (`app/ui/room.js`).

use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

/// How long the music may be silent before the picture goes: long enough for a song that is slow to come, or for a
/// short pause.
pub const SILENCE: Duration = Duration::from_secs(20);

/// The minutes there are to choose from.
pub const MINUTES: [u32; 4] = [1, 3, 5, 10];

/// What the picture is made of, where a song has both: a cover that moves and a video of the artist. With "videos" a song
/// that has a music video has that, and any other one what it has with "both".
pub const SHOWS: [&str; 4] = ["both", "covers", "artists", "videos"];

/// The listener's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting {
    /// Whether it comes by itself.
    pub on: bool,
    /// After how many minutes with nobody there. One of `MINUTES`.
    pub minutes: u32,
    /// One of `SHOWS`.
    pub shows: &'static str,
}

impl Default for Setting {
    fn default() -> Setting {
        Setting { on: true, minutes: 3, shows: SHOWS[0] }
    }
}

impl Setting {
    /// What there is no such choice of becomes what a new app starts with.
    pub fn new(on: bool, minutes: u32, shows: &str) -> Setting {
        let start = Setting::default();
        Setting {
            on,
            minutes: if MINUTES.contains(&minutes) { minutes } else { start.minutes },
            shows: SHOWS.into_iter().find(|one| *one == shows).unwrap_or(start.shows),
        }
    }

    /// What `keep` wrote. Anything else, or a part that is missing, gives what a new app starts with.
    pub fn read(text: &str) -> Setting {
        let kept: Json = serde_json::from_str(text).unwrap_or(Json::Null);
        let minutes = kept["minutes"].as_u64().and_then(|minutes| u32::try_from(minutes).ok()).unwrap_or(0);
        Setting::new(kept["on"].as_bool().unwrap_or(Setting::default().on), minutes, kept["shows"].as_str().unwrap_or(""))
    }

    /// The setting as it is kept in a file.
    pub fn keep(&self) -> String {
        json!({"on": self.on, "minutes": self.minutes, "shows": self.shows}).to_string()
    }

    /// The setting for a page, with what there is to choose from.
    pub fn told(&self) -> Json {
        json!({"on": self.on, "minutes": self.minutes, "shows": self.shows, "choices": MINUTES})
    }
}

/// How the page says it stands.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Page {
    /// Whether music plays.
    pub music: bool,
    /// How long ago the window was last touched, in ms.
    pub still: u64,
    /// Whether the picture is on show.
    pub shown: bool,
    /// Whether it was called by hand.
    pub by_hand: bool,
    /// Whether something waits for an answer, or is held.
    pub busy: bool,
    /// Whether the sleep timer is on.
    pub sleeps: bool,
}

/// How the computer says it stands.
#[derive(Debug, Clone, Default)]
pub struct Machine {
    /// How long nobody has touched it, where it says so. The page hears only of what is done in its own window.
    pub still: Option<Duration>,
    /// Whether ATLAS is the window in front.
    pub front: bool,
    /// Whether it is on the mains.
    pub plugged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    Come,
    Go,
    Stay,
}

impl Does {
    pub fn word(self) -> &'static str {
        match self {
            Does::Come => "come",
            Does::Go => "go",
            Does::Stay => "stay",
        }
    }
}

/// The rule, asked every few seconds.
#[derive(Debug, Default)]
pub struct Room {
    pub setting: Setting,
    /// Since when no music plays under the picture.
    silent: Option<Instant>,
}

impl Room {
    pub fn with(setting: Setting) -> Room {
        Room { setting, silent: None }
    }

    /// What the picture does now, and whether the screen is to be kept on.
    ///
    /// It comes only over ATLAS itself: with another window in front somebody may be reading there. It does not come
    /// while the sleep timer runs, since that is a dark room. The screen is kept on while the picture is there, and
    /// while it is on its way, or a screen that goes off first would never show it. On a battery only a picture that
    /// was called by hand keeps it on.
    pub fn ask(&mut self, now: Instant, page: &Page, machine: &Machine) -> (Does, bool) {
        if page.shown {
            let silent = if page.music { None } else { Some(*self.silent.get_or_insert(now)) };
            self.silent = silent;
            if silent.is_some_and(|since| now.duration_since(since) >= SILENCE) || !(page.by_hand || machine.front) {
                self.silent = None;
                return (Does::Go, false);
            }
            return (Does::Stay, page.music && (page.by_hand || machine.plugged));
        }
        self.silent = None;
        if !(self.setting.on && page.music && machine.front) || page.busy || page.sleeps {
            return (Does::Stay, false);
        }
        let here = Duration::from_millis(page.still);
        let still = machine.still.map_or(here, |all| all.min(here));
        let comes = still >= Duration::from_secs(u64::from(self.setting.minutes) * 60);
        (if comes { Does::Come } else { Does::Stay }, machine.plugged)
    }
}
