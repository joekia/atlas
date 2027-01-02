//! The large window on Windows, from one run of ATLAS to the next: where it stands, how large it is, and whether it fills its
//! screen. The Mac does this by itself.
//!
//! This file holds the rule. The window is the app's (`app/src/main.rs`). Windows' screens lie side by side in dots, and one may
//! have more of them to a page's unit than the next (`mini::Screen`). So the place is kept in dots, and the size in units: on a
//! screen with another scale the window is as large to the eye as it was.

use serde_json::{Value as Json, json};

use crate::mini::{Area, Screen};

/// The frame that Windows reckons with and nobody sees, in units: a window at the edge of its screen begins this far outside it.
/// And how far over an edge it may be, as Windows puts one that is given half of the screen.
const FRAME: f64 = 8.0;
const OVER: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Its top left corner, in dots.
    pub at: (f64, f64),
    /// The page in it, in units.
    pub size: (f64, f64),
    /// It fills its screen. The place and the size are the ones it goes back to then.
    pub large: bool,
}

impl Place {
    /// What `keep` wrote, or nothing when that can't be a window.
    pub fn read(text: &str) -> Option<Place> {
        let kept: Json = serde_json::from_str(text).ok()?;
        let number = |name: &str, least: f64| kept[name].as_f64().filter(|number| (least..100_000.0).contains(number));
        Some(Place {
            at: (number("x", -100_000.0)?, number("y", -100_000.0)?),
            size: (number("width", 100.0)?, number("height", 100.0)?),
            large: kept["large"] == true,
        })
    }

    pub fn keep(&self) -> String {
        json!({"x": self.at.0, "y": self.at.1, "width": self.size.0, "height": self.size.1, "large": self.large}).to_string()
    }

    /// It fills this screen now. One that came here from another screen goes back to its size in the middle of this one.
    pub fn fills(&mut self, screen: &Screen) {
        self.large = true;
        if screen.has(self.at, self.size) < self.size.0 * self.size.1 / 2.0 {
            self.at = screen.dots(middle(&screen.units(), self.size));
        }
    }

    /// Where it opens: the screen, its corner there in dots, and its size in units. On the screen that has the most of it, and on
    /// that one whole. With that screen gone it stands in the middle of `usual`, the one that Windows calls the main one. None
    /// when there is no screen to go by.
    pub fn opens(&self, screens: &[Screen], usual: Option<usize>) -> Option<(Screen, (f64, f64), (f64, f64))> {
        let much = screens.iter().map(|screen| (screen, screen.has(self.at, self.size))).filter(|(_, much)| *much > 0.0);
        let left_on = much.max_by(|(_, one), (_, other)| one.total_cmp(other)).map(|(screen, _)| screen);
        let screen = left_on.or_else(|| screens.get(usual?)).or(screens.first())?;
        let room = screen.units();
        let size = (self.size.0.min(room.width), self.size.1.min(room.height));
        let at = match left_on {
            Some(_) => {
                let around = Area { x: room.x - FRAME, width: room.width + FRAME + OVER, height: room.height + OVER, ..room };
                around.holds(&Area::new(screen.on(self.at), (size.0 + FRAME, size.1)))
            }
            None => middle(&room, size),
        };
        Some((*screen, screen.dots(at), size))
    }
}

fn middle(room: &Area, size: (f64, f64)) -> (f64, f64) {
    (room.x + (room.width - size.0) / 2.0, room.y + (room.height - size.1) / 2.0)
}
