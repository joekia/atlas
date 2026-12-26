//! The number on the app's icon where the system draws none: Windows' taskbar.

use audio_probe::badge::{SIDE, picture};

/// The picture in letters: `.` nothing, `o` the dot, `#` a figure.
fn drawn(count: i64) -> Vec<String> {
    let dots = picture(count).unwrap();
    let letter = |dot: &[u8]| if dot == [255; 4] { '#' } else if dot[3] < 128 { '.' } else { 'o' };
    dots.chunks_exact(SIDE * 4).map(|row| row.chunks_exact(4).map(letter).collect()).collect()
}

#[test]
fn none_waiting_is_no_picture() {
    assert_eq!((picture(0), picture(-3)), (None, None));
}

#[test]
fn a_seven_is_a_seven_in_the_middle_of_a_round_dot() {
    let rows = drawn(7);
    assert_eq!((rows.len(), rows[0].len()), (32, 32));
    // The corners are empty, and the dot reaches all four edges.
    assert!(rows[0].starts_with("........") && rows[0].contains('o') && rows[31].contains('o') && rows[16].starts_with('o') && rows[16].ends_with('o'));
    // Three dots of the screen for each of the figure's.
    assert_eq!(&rows[5][8..23], "###############");
    assert_eq!(&rows[8][8..23], "oooooooooooo###");
    assert_eq!(&rows[25][8..23], "oooooo###oooooo");
    assert!(!rows[4].contains('#') && !rows[26].contains('#'));
}

#[test]
fn two_figures_fit_and_more_than_99_say_so() {
    for count in [10, 42, 99] {
        let rows = drawn(count);
        // Nothing of the figures lies outside the dot.
        assert!(rows.iter().all(|row| !row.contains(".#") && !row.contains("#.")), "{count}");
    }
    assert_eq!(picture(100), picture(5000));
    assert_ne!(picture(99), picture(100));
    let all: std::collections::HashSet<_> = (1..=100).map(picture).collect();
    assert_eq!(all.len(), 100);
}
