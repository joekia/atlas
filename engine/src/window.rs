//! The top of the window. It has no title bar. On the Mac the system's three buttons, to close, shrink and enlarge it, stand
//! in ATLAS's own top row, before the back key. Windows has no buttons to lend, so there the page draws three keys of its
//! own at the right end of the row, where Windows has them.
//!
//! This file holds the rule: where the Mac's buttons stand, what a double click on the row does there, and where on the
//! screen a key of the page's is. And when a page that died is loaded again (`app/src/pc.rs`). The windows are the app's
//! (`app/src/row.rs`), and the row is the page's (`app/ui/window-row.js`).
//!
//! Everything is in the units a page has: a point on the Mac, however many dots of the screen that is.

use std::time::Duration;

/// The height of the top row: a share of the window's height, and never less or more than this. The page has the same numbers
/// (`--header` in app/ui/orbits.css), and tools/check-pages.py compares them.
const HEADER: (f64, f64, f64) = (64.0, 9.1, 90.0);
/// How far from the window's edge the page begins, as a share of its width (`--edge` there).
const EDGE: (f64, f64, f64) = (24.0, 3.1, 66.0);

fn share((least, part, most): (f64, f64, f64), of: f64) -> f64 {
    (of * part / 100.0).clamp(least, most).round()
}

/// Where the three buttons stand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Buttons {
    /// How high the row is that they stand in the middle of.
    pub row: f64,
    /// The left edge of each: close, shrink, enlarge.
    pub x: [f64; 3],
    /// From the row's top to theirs, and as far from its foot.
    pub y: f64,
}

/// The places of the buttons in a window of this size. They are as large and as far apart as the system made them.
pub fn buttons(window: (f64, f64), button_high: f64, step: f64) -> Buttons {
    let (row, edge) = (share(HEADER, window.1), share(EDGE, window.0));
    Buttons { row, x: [0.0, 1.0, 2.0].map(|nth| edge + nth * step), y: ((row - button_high) / 2.0).round() }
}

/// What a double click on the top of a window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Twice {
    Enlarge,
    Shrink,
    Nothing,
}

/// By the setting in the Mac's System Settings, under Desktop & Dock. `kept` is the word the Mac keeps for it. It keeps none
/// until somebody has changed it.
pub fn twice(kept: Option<&str>) -> Twice {
    match kept {
        Some("Minimize") => Twice::Shrink,
        Some("None") => Twice::Nothing,
        // "Maximize", and "Fill" on newer ones: a window that was enlarged goes back the same way.
        _ => Twice::Enlarge,
    }
}

/// How long until a page whose browser died is loaded again. `since` is how long ago that was done last: at once the first time,
/// and then once a minute at most, for one that dies every time.
pub fn again_in(since: Option<Duration>) -> Duration {
    since.map_or(Duration::ZERO, |since| Duration::from_secs(60).saturating_sub(since))
}

/// Where a key of the page's stands in the window, in whole dots of the screen: left, top, width and height. The page's own
/// count has parts of a dot. One that the key only touches is the key's. None for something that is not there.
pub fn dots(key: [f64; 4]) -> Option<[i32; 4]> {
    let [left, top, width, height] = key;
    let there = [left, top, width, height].iter().all(|one| one.is_finite() && one.abs() < 100_000.0) && width >= 1.0 && height >= 1.0;
    there.then(|| {
        let (x, y) = (left.floor(), top.floor());
        [x, y, (left + width).ceil() - x, (top + height).ceil() - y].map(|one| one as i32)
    })
}
