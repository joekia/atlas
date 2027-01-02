//! The system's own media controls: the Mac's Now Playing panel and Windows' media flyout, the keyboard's
//! play, next and previous keys, and headphone buttons.
//!
//! This file holds the rule and nothing of the system: what the controls are told (`Watch::look`), and
//! what presses there are (`Press`). What each does is the player's to say (`playing::Playing::press`). The app holds the
//! calls to the library that talks to the system. So the rule is tested on the NAS, and the library can be changed without
//! touching it.
//!
//! The controls are told from here only while the engine has the queue's song. A song the web view's
//! player plays is told by the web view itself.

use std::time::{Duration, Instant};

use serde_json::Value as Json;

/// The song in the controls.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// The id of its cover in Navidrome, or nothing when it has none.
    pub cover: String,
    /// False in a pause.
    pub playing: bool,
    /// Where the song is, in seconds.
    pub at: f64,
    /// How long it is, in seconds, when that is known.
    pub length: Option<f64>,
    /// True when a press on Next would go to another song.
    pub can_next: bool,
    /// True when the song can be jumped in.
    pub can_jump: bool,
    /// True while the queue is shuffled.
    pub shuffle: bool,
    /// How the queue repeats: "off", "all" or "one".
    pub repeat: String,
}

/// What the controls are told at one look.
#[derive(Debug, Clone, PartialEq)]
pub enum Tell {
    /// This song, as it stands now.
    Show(Shown),
    /// Nothing plays here any more.
    Clear,
    /// Nothing new.
    Nothing,
}

/// The engine has had no song for this long before the controls are cleared. Between two songs that do
/// not follow by themselves (a press on Next, a song pressed) it has none for a moment, and the controls
/// should not flicker.
pub const GRACE: Duration = Duration::from_millis(1500);

/// True when the engine has a song in hand, going by how the deck says it stands.
fn has_song(state: &str) -> bool {
    matches!(state, "opening" | "playing" | "paused")
}

/// The song the engine has, as the controls should show it: None when the engine has none, or when its
/// song is not the queue's current one (the queue was changed, and the page is about to put that right).
/// `queue` is what `Queue::told` gives and `deck` what `Deck::told` gives.
pub fn shown(queue: &Json, deck: &Json) -> Option<Shown> {
    let state = deck["state"].as_str()?;
    if !has_song(state) {
        return None;
    }
    let songs = queue["songs"].as_array()?;
    let at = usize::try_from(queue["at"].as_u64()?).ok()?;
    let song = songs.get(at)?;
    let id = song["id"].as_str()?;
    if deck["song"].as_str() != Some(id) {
        return None;
    }
    let text = |field: &str| song[field].as_str().unwrap_or("").to_string();
    let title = Some(text("title")).filter(|title| !title.is_empty()).unwrap_or_else(|| "No title".to_string());
    // The engine knows the length once the song is open. Until then, what Navidrome said.
    let length = deck["length"].as_f64().or_else(|| song["seconds"].as_f64()).filter(|length| *length > 0.0);
    Some(Shown {
        id: id.to_string(),
        title,
        artist: text("artist"),
        album: text("album"),
        cover: text("cover"),
        playing: state != "paused",
        at: deck["at"].as_f64().unwrap_or(0.0),
        length,
        can_next: at + 1 < songs.len() || queue["repeat"] == "all",
        can_jump: deck["jumpable"] == true,
        shuffle: queue["shuffle"] == true,
        repeat: queue["repeat"].as_str().unwrap_or("off").to_string(),
    })
}

/// Looks now and then at how things stand, and says what the controls should be told.
#[derive(Debug, Default)]
pub struct Watch {
    /// True while the controls show a song from here.
    showing: bool,
    /// Since when the engine has had no song, while the controls still show one.
    empty_since: Option<Instant>,
}

impl Watch {
    pub fn new() -> Watch {
        Watch::default()
    }

    /// One look, at `now`. While the engine has the queue's song, that song as it stands: the library
    /// that is told sees for itself what changed. Once it has had none for `GRACE`, a clear, once.
    pub fn look(&mut self, queue: &Json, deck: &Json, now: Instant) -> Tell {
        match shown(queue, deck) {
            Some(song) => {
                (self.showing, self.empty_since) = (true, None);
                Tell::Show(song)
            }
            None if self.showing => {
                let since = *self.empty_since.get_or_insert(now);
                if now.duration_since(since) >= GRACE {
                    (self.showing, self.empty_since) = (false, None);
                    Tell::Clear
                } else {
                    Tell::Nothing
                }
            }
            None => Tell::Nothing,
        }
    }
}

/// A cover that did not come is first asked for again after this long, and after twice as long each time it still does not.
pub const COVER_AGAIN: Duration = Duration::from_secs(2);
/// After so many times it is given up, until the next song.
pub const COVER_ASKS: u32 = 6;

/// When the picture for the controls is fetched: once for each cover, and again when it did not come. The songs of an album have
/// the same one, so without that a line that is away for a moment would take the picture from all of them.
#[derive(Debug, Default)]
pub struct Cover {
    song: String,
    cover: String,
    /// How often it did not come: 0 once it is here, or when the song has none.
    missed: u32,
    last: Option<Instant>,
}

impl Cover {
    /// True when the cover of this song is to be fetched now. `up` is whether Navidrome can be reached: while it can't, what did
    /// not come is not asked for again, because an answer can take long then, and the controls wait for it.
    pub fn asks(&mut self, song: &Shown, up: bool, now: Instant) -> bool {
        if self.cover != song.cover || (self.missed > 0 && self.song != song.id) {
            *self = Cover { song: song.id.clone(), cover: song.cover.clone(), missed: 0, last: None };
            return true;
        }
        let waits = COVER_AGAIN * (1 << self.missed.saturating_sub(1).min(COVER_ASKS));
        up && (1..COVER_ASKS).contains(&self.missed) && self.last.is_some_and(|last| now.duration_since(last) >= waits)
    }

    /// What came of it.
    pub fn came(&mut self, here: bool, now: Instant) {
        self.missed = if here || self.cover.is_empty() { 0 } else { self.missed + 1 };
        self.last = Some(now);
    }
}

/// A press on the system's controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Press {
    Play,
    Pause,
    /// The one key that is both.
    Toggle,
    Stop,
    Next,
    Previous,
    /// To this place in the song, in seconds.
    Jump(f64),
    /// Shuffle on or off.
    Shuffle(bool),
    /// Repeat "off", "all" or "one".
    Repeat(&'static str),
}

/// For this long after it was told of a change, Windows may still go by what was before.
pub const HEARS_LATE: Duration = Duration::from_millis(250);
/// No hand presses one key twice in less than this. What comes sooner is a key that is held down.
pub const ONE_PRESS: Duration = Duration::from_millis(60);

/// What Windows was told of Play and Pause, and when. A keyboard has one key for the two. The Mac says that it was pressed.
/// Windows makes Play or Pause of it by itself, by what it was told last: a press that comes before it has heard of the one
/// before arrives as the same word again, and would do nothing.
#[derive(Debug, Default)]
pub struct Heard {
    going: Option<bool>,
    since: Option<Instant>,
    pressed: Option<Instant>,
}

impl Heard {
    /// Windows was told that the music goes, or that it stands.
    pub fn tell(&mut self, going: bool, now: Instant) {
        if self.going.replace(going) != Some(going) {
            self.since = Some(now);
        }
    }

    /// What a press that came at `now` is to do while the music goes, or stands (`goes`). One that asks for what is so already is the key once
    /// more, as long as Windows can't know better. After that it is meant as it is said: earphones that are taken out ask for
    /// a pause, also when there is one. None: the key is only being held down.
    pub fn meant(&mut self, press: Press, goes: bool, now: Instant) -> Option<Press> {
        let asks = match press {
            Press::Play => true,
            Press::Pause => false,
            _ => return Some(press),
        };
        if self.pressed.replace(now).is_some_and(|last| now.duration_since(last) < ONE_PRESS) {
            return None;
        }
        let late = self.going.is_some_and(|told| told != goes) || self.since.is_some_and(|since| now.duration_since(since) < HEARS_LATE);
        Some(if asks == goes && late { if goes { Press::Pause } else { Press::Play } } else { press })
    }
}

impl Press {
    /// The press in a word, for the record.
    pub fn word(self) -> &'static str {
        match self {
            Press::Play => "play",
            Press::Pause | Press::Stop => "pause",
            Press::Toggle => "toggle",
            Press::Next => "next",
            Press::Previous => "previous",
            Press::Jump(_) => "jump",
            Press::Shuffle(_) => "shuffle",
            Press::Repeat(_) => "repeat",
        }
    }

    /// The press for a page, which gives it to the music video that is on show: `{press}`, with the `seconds` of a jump.
    /// Shuffle and repeat are the queue's all the same, so there are no words for them.
    pub fn for_video(self) -> Option<Json> {
        match self {
            Press::Shuffle(_) | Press::Repeat(_) => None,
            Press::Jump(seconds) => Some(serde_json::json!({"press": "jump", "seconds": seconds})),
            press => Some(serde_json::json!({"press": press.word()})),
        }
    }
}
