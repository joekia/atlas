//! The mini player: a small window with the song that plays, over all other windows.
//!
//! This file holds the rule: how large it is, where on the screens it stands, which way it grows, and what a pinned one
//! means for the large window. The window itself is the app's (`app/src/main.rs`), and what is on it is the page's (`app/ui/mini.js`).
//!
//! Everything is in the units a page has: a point on the Mac, however many dots of the screen that is. The Mac's screens lie
//! side by side in them. Windows' lie side by side in dots, and one may have more of them to a unit than the next: in units
//! two of them would lie over each other. So there the place is kept in dots, and each screen is reckoned with by itself
//! (`Screen`).

use serde_json::{Value as Json, json};

/// How far from the edges of the screen it stands the first time.
pub const GAP: f64 = 24.0;

/// The two forms it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// The cover, and the song and its keys at the right of it.
    #[default]
    Strip,
    /// A large cover, and the song and its keys under it.
    Cover,
}

impl Shape {
    pub fn named(name: &str) -> Shape {
        if name == "cover" { Shape::Cover } else { Shape::Strip }
    }

    pub fn name(self) -> &'static str {
        match self {
            Shape::Strip => "strip",
            Shape::Cover => "cover",
        }
    }

    pub fn other(self) -> Shape {
        match self {
            Shape::Strip => Shape::Cover,
            Shape::Cover => Shape::Strip,
        }
    }

    /// How wide and how high. The page has the same numbers (app/ui/mini.css).
    pub fn size(self) -> (f64, f64) {
        match self {
            Shape::Strip => (380.0, 104.0),
            Shape::Cover => (300.0, 416.0),
        }
    }
}

/// A piece of the desk: a window, or a screen without its menu bar and its Dock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    pub fn new((x, y): (f64, f64), (width, height): (f64, f64)) -> Area {
        Area { x, y, width, height }
    }

    /// How much of `other` lies in it.
    fn shares(&self, other: &Area) -> f64 {
        let wide = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let high = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        wide.max(0.0) * high.max(0.0)
    }

    /// Where a window that is this has to go to be on this screen whole. One that is larger than the screen keeps its
    /// top left corner on it.
    pub(crate) fn holds(&self, window: &Area) -> (f64, f64) {
        let within = |at: f64, long: f64, from: f64, room: f64| at.min(from + room - long).max(from);
        (within(window.x, window.width, self.x, self.width), within(window.y, window.height, self.y, self.height))
    }
}

/// The screen that has the most of a window, or None when it is on none of them.
fn screen_of<'a>(window: &Area, screens: &'a [Area]) -> Option<&'a Area> {
    screens.iter().map(|screen| (screen, screen.shares(window))).filter(|(_, much)| *much > 0.0).max_by(|(_, one), (_, other)| one.total_cmp(other)).map(|(screen, _)| screen)
}

/// How it was left: in which form, with its top left corner where, and whether it is pinned. It is kept from one run of the
/// app to the next.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Left {
    pub shape: Shape,
    pub at: Option<(f64, f64)>,
    /// Pinned, it stays in sight when the whole of ATLAS is hidden (on a Mac: Command and H). Not pinned, it goes along.
    pub pinned: bool,
}

impl Left {
    /// What `keep` wrote. Anything else gives what a new app starts with.
    pub fn read(text: &str) -> Left {
        let kept: Json = serde_json::from_str(text).unwrap_or(Json::Null);
        let at = kept["x"].as_f64().zip(kept["y"].as_f64());
        Left { shape: Shape::named(kept["shape"].as_str().unwrap_or("")), at, pinned: kept["pinned"].as_bool().unwrap_or(false) }
    }

    pub fn keep(&self) -> String {
        json!({"shape": self.shape.name(), "x": self.at.map(|(x, _)| x), "y": self.at.map(|(_, y)| y), "pinned": self.pinned}).to_string()
    }

    /// Where it opens: where it was left, and on the screen whole. With that screen gone, or the first time, in the bottom
    /// right corner of `beside`, the screen the large window is on. None when there is no screen to go by.
    pub fn opens(&self, screens: &[Area], beside: Option<Area>) -> Option<(f64, f64)> {
        let size = self.shape.size();
        if let Some(window) = self.at.map(|at| Area::new(at, size))
            && let Some(screen) = screen_of(&window, screens)
        {
            return Some(screen.holds(&window));
        }
        let screen = beside.or_else(|| screens.first().copied())?;
        let corner = (screen.x + screen.width - size.0 - GAP, screen.y + screen.height - size.1 - GAP);
        Some(screen.holds(&Area::new(corner, size)))
    }

    /// Takes the other form, standing at `now`, and says where it goes with that. The sides that are nearest to the edges
    /// of the screen stay where they are, so from the bottom right corner it grows up and to the left.
    pub fn turns(&mut self, now: (f64, f64), screens: &[Area]) -> (f64, f64) {
        let (before, size) = (Area::new(now, self.shape.size()), self.shape.other().size());
        self.shape = self.shape.other();
        let to = match screen_of(&before, screens) {
            Some(screen) => {
                let goes = |at: f64, long: f64, new: f64, from: f64, room: f64| if at + long / 2.0 > from + room / 2.0 { at + long - new } else { at };
                let corner = (goes(before.x, before.width, size.0, screen.x, screen.width), goes(before.y, before.height, size.1, screen.y, screen.height));
                screen.holds(&Area::new(corner, size))
            }
            None => now,
        };
        self.at = Some(to);
        to
    }
}

/// A screen of Windows': its room without the taskbar, in dots, and how many of those a page's unit has there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub room: Area,
    pub scale: f64,
}

impl Screen {
    /// Its top left corner in units, which is nowhere else on any other screen.
    pub fn corner(&self) -> (f64, f64) {
        self.on((self.room.x, self.room.y))
    }

    /// The same screen in units, and a place on it, and one back.
    pub(crate) fn units(&self) -> Area {
        Area::new(self.corner(), (self.room.width / self.scale, self.room.height / self.scale))
    }

    pub(crate) fn on(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (x / self.scale, y / self.scale)
    }

    pub(crate) fn dots(&self, (x, y): (f64, f64)) -> (f64, f64) {
        ((x * self.scale).round(), (y * self.scale).round())
    }

    /// How much of a window with this size lies on it, when it stands at this dot.
    pub(crate) fn has(&self, at: (f64, f64), size: (f64, f64)) -> f64 {
        self.units().shares(&Area::new(self.on(at), size))
    }
}

impl Left {
    /// As `opens`, on Windows: the place it was left at is in dots, and so is the answer. It says on which screen, too: the
    /// window has to be made there, to have that one's scale. `beside` is one of `screens`.
    pub fn opens_on(&self, screens: &[Screen], beside: Option<usize>) -> Option<(Screen, (f64, f64))> {
        let size = self.shape.size();
        let left_on = self.at.and_then(|at| {
            let much = screens.iter().map(|screen| (screen, screen.has(at, size))).filter(|(_, much)| *much > 0.0);
            much.max_by(|(_, one), (_, other)| one.total_cmp(other)).map(|(screen, _)| (screen, at))
        });
        let (screen, at) = match left_on {
            Some((screen, at)) => (screen, Some(screen.on(at))),
            None => (beside.and_then(|beside| screens.get(beside)).or(screens.first())?, None),
        };
        Left { at, ..*self }.opens(&[screen.units()], Some(screen.units())).map(|to| (*screen, screen.dots(to)))
    }

    /// As `turns`, on Windows: `now` and the answer are in dots, and `screen` is the one the window is on.
    pub fn turns_on(&mut self, now: (f64, f64), screen: &Screen) -> (f64, f64) {
        let to = screen.dots(self.turns(screen.on(now), &[screen.units()]));
        self.at = Some(to);
        to
    }
}

/// The large window while the mini player is pinned.
///
/// ATLAS is hidden as a whole, and a press on the pinned mini player brings it to the front as a whole: the large window
/// would come along each time a song is skipped. So that one is put out of sight by itself, and comes back when ATLAS is
/// brought to the front in any other way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Aside {
    away: bool,
}

impl Aside {
    /// ATLAS is about to be hidden, with the mini player open and pinned or not, and the large window on show or not. True
    /// when the large one has to be put out of sight by itself.
    pub fn hides(&mut self, pinned: bool, on_show: bool) -> bool {
        let goes = pinned && on_show;
        self.away |= goes;
        goes
    }

    /// ATLAS has come to the front, by a press on the mini player or by something else. True when the large window has to
    /// be brought back.
    pub fn front(&mut self, by_mini: bool) -> bool {
        !by_mini && std::mem::take(&mut self.away)
    }

    /// The large window is on show again, whoever asked for it.
    pub fn back(&mut self) {
        self.away = false;
    }
}
