//! The keys under ATLAS's picture in Windows' taskbar: what they show, and how they are drawn.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

use audio_probe::bar;
use audio_probe::system::Press;
use audio_probe::taskbar::{Sign, keys, picture, press};
use serde_json::{Value as Json, json};

fn stands(song: bool, songs: usize, going: bool) -> Json {
    json!({"keys": bar::keys(&bar::Keys { song, songs, going, loved: false, can_love: true, shuffle: false, repeat: "off" })})
}

/// Each key in a word, with a dash when it can't be pressed.
fn told(stands: &Json, film: Option<bool>) -> Vec<String> {
    keys(stands, film).iter().map(|key| format!("{}{}", if key.can { "" } else { "-" }, key.words)).collect()
}

#[test]
fn they_stand_as_the_player_bars_own() {
    assert_eq!(told(&stands(false, 0, false), None), ["-Previous", "-Play", "-Next"]);
    assert_eq!(told(&stands(true, 3, false), None), ["Previous", "Play", "Next"]);
    assert_eq!(told(&stands(true, 3, true), None), ["Previous", "Pause", "Next"]);
    // Songs that are lined up and not begun.
    assert_eq!(told(&stands(false, 3, false), None), ["-Previous", "Play", "Next"]);
    assert_eq!(keys(&stands(true, 3, true), None).map(|key| key.sign), [Sign::Previous, Sign::Pause, Sign::Next]);
    // Before anything is known.
    assert!(keys(&json!({}), None).iter().all(|key| !key.can));
}

#[test]
fn under_a_music_video_play_and_pause_are_the_videos() {
    // The song stands meanwhile.
    assert_eq!(told(&stands(true, 3, false), Some(true)), ["Previous", "Pause", "Next"]);
    assert_eq!(told(&stands(true, 3, false), Some(false)), ["Previous", "Play", "Next"]);
    assert_eq!(told(&stands(false, 0, false), Some(true)), ["-Previous", "Pause", "-Next"]);
}

#[test]
fn a_press_is_the_same_as_on_a_keyboard() {
    assert_eq!([0, 1, 2, 3].map(press), [Some(Press::Previous), Some(Press::Toggle), Some(Press::Next), None]);
}

/// The picture in letters: `.` nothing, `+` an edge, `#` full.
fn drawn(sign: Sign, side: usize) -> Vec<String> {
    let dots = picture(sign, side, false, true);
    assert_eq!(dots.len(), side * side * 4);
    dots.chunks_exact(side * 4).map(|row| row.chunks_exact(4).map(|dot| match dot[3] { 0 => '.', 255 => '#', _ => '+' }).collect()).collect()
}

#[test]
fn they_are_sharp_in_the_middle_and_as_large_as_the_screen_asks() {
    assert_eq!(drawn(Sign::Pause, 16)[3], "....###..###....");
    assert_eq!(drawn(Sign::Pause, 16)[2], "................");
    assert_eq!(drawn(Sign::Pause, 16)[12], drawn(Sign::Pause, 16)[3]);
    for side in [16, 20, 24, 28, 32, 40, 48] {
        let [previous, play, pause, next] = [Sign::Previous, Sign::Play, Sign::Pause, Sign::Next].map(|sign| drawn(sign, side));
        // Bars have no soft edge at any size.
        assert!(!pause.concat().contains('+'), "{side}");
        for one in [&previous, &play, &pause, &next] {
            // The upper half is the lower one turned over, and nothing touches the edge.
            assert!(one.iter().eq(one.iter().rev()), "{side}: {one:#?}");
            assert!(one[0].chars().chain(one[side - 1].chars()).all(|dot| dot == '.') && one.iter().all(|row| row.starts_with('.') && row.ends_with('.')), "{side}");
        }
        // Next is Previous seen in a mirror.
        let mirrored: Vec<String> = previous.iter().map(|row| row.chars().rev().collect()).collect();
        assert_eq!(mirrored, next, "{side}");
        // Play points to the right.
        let middle = &play[side / 2];
        assert!(middle.matches('#').count() > side / 3 && play[side * 3 / 16 + 1].matches('#').count() < side / 4, "{side}: {play:#?}");
    }
}

#[test]
fn they_can_be_seen_on_a_dark_and_a_light_taskbar_and_are_faint_when_they_cant_be_pressed() {
    let full = |on_light, can| picture(Sign::Pause, 16, on_light, can).chunks_exact(4).map(|dot| dot.to_vec()).max_by_key(|dot| dot[3]).unwrap();
    assert_eq!(full(false, true), [0xf0, 0xf1, 0xf3, 255]);
    assert_eq!(full(true, true), [0x1b, 0x1b, 0x1b, 255]);
    assert_eq!((full(false, false)[3], full(true, false)[3]), (100, 100));
}
