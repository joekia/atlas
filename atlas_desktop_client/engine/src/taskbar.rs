//! The three keys under ATLAS's picture in Windows' taskbar (Joey, Dec 30, 2026: "Can we add this feature that's on windows?"):
//! Previous, Play or Pause, Next. Windows takes a small picture for each and nothing else, so ATLAS draws them here, with the
//! signs of its own player bar. `app/src/pc.rs` hands them over.

use serde_json::Value as Json;

use crate::system::Press;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sign {
    Previous,
    Play,
    Pause,
    Next,
}

/// One of the keys: what it shows, what it is in words, and whether it can be pressed.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    pub sign: Sign,
    pub words: String,
    pub can: bool,
}

/// The keys, from left to right, as the player stands (`Playing::stands`): the same as in its bar. `film` is whether the music
/// video on show goes, if there is one: Play and Pause are its then, and the song under it stands.
pub fn keys(stands: &Json, film: Option<bool>) -> [Key; 3] {
    ["previous", "play", "next"].map(|name| {
        let key = &stands["keys"][name];
        let (words, can) = (key["words"].as_str().unwrap_or_default().to_string(), key["can"] == true);
        match (name, film.unwrap_or(key["sign"] == "pause")) {
            ("previous", _) => Key { sign: Sign::Previous, words, can },
            ("next", _) => Key { sign: Sign::Next, words, can },
            (_, true) => Key { sign: Sign::Pause, words: "Pause".to_string(), can: can || film.is_some() },
            (_, false) => Key { sign: Sign::Play, words: "Play".to_string(), can: can || film.is_some() },
        }
    })
}

/// What a press on the key at this place does.
pub fn press(place: usize) -> Option<Press> {
    [Press::Previous, Press::Toggle, Press::Next].get(place).copied()
}

/// The picture of a key, `side` dots wide and high, row by row, four bytes a dot: red, green, blue and how solid. Light on a
/// dark taskbar, dark on a light one, and faint when it can't be pressed.
pub fn picture(sign: Sign, side: usize, on_light: bool, can: bool) -> Vec<u8> {
    let ink = if on_light { [0x1b, 0x1b, 0x1b] } else { [0xf0, 0xf1, 0xf3] };
    let strength = if can { 255.0 } else { 100.0 };
    // Drawn on 16 by 16. What stands upright begins and ends on a whole dot, or it would be blurred.
    let at = |place: f64| (place * side as f64 / 16.0).round();
    let (top, foot, middle) = (at(3.0), side as f64 - at(3.0), side as f64 / 2.0);
    let bar = |x: f64, from: f64, to: f64| x > at(from) && x < at(to);
    // From its upright side to its tip.
    let arrow = |x: f64, y: f64, from: f64, tip: f64| {
        let far = (x - at(from)) / (at(tip) - at(from));
        (0.0..=1.0).contains(&far) && (y - middle).abs() <= (foot - middle) * (1.0 - far)
    };
    let inside = |x: f64, y: f64| {
        // Next is Previous seen in a mirror.
        let x = if sign == Sign::Next { side as f64 - x } else { x };
        y > top && y < foot
            && match sign {
                Sign::Previous | Sign::Next => bar(x, 3.0, 5.0) || arrow(x, y, 13.0, 5.0),
                Sign::Play => arrow(x, y, 4.0, 13.0),
                Sign::Pause => bar(x, 4.0, 7.0) || bar(x, 9.0, 12.0),
            }
    };
    let mut dots = Vec::with_capacity(side * side * 4);
    for dot in 0..side * side {
        // Each dot is looked at in 64 places, which makes the slanted edges soft.
        let hit = (0..64).filter(|one| inside((dot % side) as f64 + ((one % 8) as f64 + 0.5) / 8.0, (dot / side) as f64 + ((one / 8) as f64 + 0.5) / 8.0)).count();
        dots.extend(ink);
        dots.push((hit as f64 / 64.0 * strength).round() as u8);
    }
    dots
}
