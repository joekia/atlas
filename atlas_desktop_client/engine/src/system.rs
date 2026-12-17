//! The system's own media controls: the Mac's Now Playing panel and Windows' media flyout, the keyboard's
//! play, next and previous keys, and headphone buttons.
//!
//! This file holds the rule and nothing of the system: what the controls are told (`Watch::look`), and
//! what each of their presses does (`press`). The app holds the calls to the library that talks to the
//! system. So the rule is tested on the NAS, and the library can be changed without touching it.
//!
//! The controls are told from here only while the engine has the queue's song. A song the web view's
//! player plays is told by the web view itself, as before, and its presses are passed to the page.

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

/// What a press does.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// The engine pauses its song.
    Pause,
    /// The engine goes on with its song.
    GoOn,
    /// The engine jumps to this place, in seconds.
    Jump(f64),
    /// The page is told of the press, in these words, and does what its own button does. Next, Previous,
    /// shuffle and repeat always go this way: the page changes the queue and shows it.
    Page(Json),
    Nothing,
}

/// What a press does, with the deck standing as `state`. While the engine has a song, play, pause and a
/// jump go straight to it. With no song in the engine, the press is the page's: the web view's player
/// may have the song.
pub fn press(press: Press, state: &str) -> Do {
    let page = |word: &str| Do::Page(serde_json::json!({"press": word}));
    match press {
        Press::Next => page("next"),
        Press::Previous => page("previous"),
        Press::Shuffle(on) => Do::Page(serde_json::json!({"press": "shuffle", "on": on})),
        Press::Repeat(mode) => Do::Page(serde_json::json!({"press": "repeat", "mode": mode})),
        _ if !has_song(state) => match press {
            Press::Play => page("play"),
            Press::Pause | Press::Stop => page("pause"),
            Press::Toggle => page("toggle"),
            Press::Jump(seconds) if seconds.is_finite() && seconds >= 0.0 => Do::Page(serde_json::json!({"press": "jump", "seconds": seconds})),
            _ => Do::Nothing,
        },
        Press::Play if state == "paused" => Do::GoOn,
        Press::Pause | Press::Stop if state != "paused" => Do::Pause,
        Press::Toggle if state == "paused" => Do::GoOn,
        Press::Toggle => Do::Pause,
        Press::Jump(seconds) if seconds.is_finite() && seconds >= 0.0 => Do::Jump(seconds),
        _ => Do::Nothing,
    }
}
