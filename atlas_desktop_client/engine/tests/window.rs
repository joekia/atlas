//! Where the Mac's three buttons stand in the top row, what a double click on it does, and where a key of Windows' row is.

use std::time::Duration;

use audio_probe::window::{Buttons, Twice, again_in, buttons, dots, twice};

#[test]
fn a_page_that_died_is_loaded_again_at_once_and_then_once_a_minute_at_most() {
    assert_eq!(again_in(None), Duration::ZERO);
    assert_eq!(again_in(Some(Duration::from_secs(10))), Duration::from_secs(50));
    assert_eq!(again_in(Some(Duration::from_secs(3600))), Duration::ZERO);
}

#[test]
fn the_buttons_stand_in_the_middle_of_the_row_and_in_line_with_the_page() {
    // The window as it opens: 9.1 hundredths of 828 is 75, 3.1 of 1280 is 40.
    assert_eq!(buttons((1280.0, 828.0), 16.0, 20.0), Buttons { row: 75.0, x: [40.0, 60.0, 80.0], y: 30.0 });
    // Another Mac has them larger and further apart.
    assert_eq!(buttons((1280.0, 828.0), 14.0, 23.0), Buttons { row: 75.0, x: [40.0, 63.0, 86.0], y: 31.0 });
}

#[test]
fn the_row_has_a_least_and_a_most_as_the_page_has() {
    let small = buttons((900.0, 600.0), 16.0, 20.0);
    assert_eq!((small.row, small.x[0], small.y), (64.0, 28.0, 24.0));
    let least = buttons((600.0, 400.0), 16.0, 20.0);
    assert_eq!((least.row, least.x[0]), (64.0, 24.0));
    let large = buttons((3440.0, 1440.0), 16.0, 20.0);
    assert_eq!((large.row, large.x[0], large.y), (90.0, 66.0, 37.0));
}

#[test]
fn a_double_click_does_what_the_mac_is_set_to() {
    assert_eq!([None, Some("Maximize"), Some("Fill"), Some("Minimize"), Some("None")].map(twice), [Twice::Enlarge, Twice::Enlarge, Twice::Enlarge, Twice::Shrink, Twice::Nothing]);
}

#[test]
fn a_key_of_the_page_is_found_on_a_screen_of_any_sharpness() {
    assert_eq!(dots([1160.0, 0.0, 36.0, 75.0]), Some([1160, 0, 36, 75]));
    // At 150%, and at 125%, where its edges fall between two dots: those are the key's too.
    assert_eq!(dots([1160.0, 0.0, 36.0, 75.0].map(|one| one * 1.5)), Some([1740, 0, 54, 113]));
    assert_eq!(dots([1161.0, 0.0, 36.0, 75.0].map(|one| one * 1.25)), Some([1451, 0, 46, 94]));
}

#[test]
fn a_key_that_is_not_there_has_no_place() {
    assert_eq!([[0.0; 4], [10.0, 10.0, 0.4, 30.0], [f64::NAN, 0.0, 36.0, 75.0], [1e9, 0.0, 36.0, 75.0]].map(dots), [None; 4]);
}
