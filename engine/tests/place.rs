//! The large window on Windows: it opens where it was left (`audio_probe::place`).
#![cfg(feature = "navidrome")]

use audio_probe::mini::{Area, Screen};
use audio_probe::place::Place;

/// A screen with a dot to each unit and the taskbar under it, and at its right a finer one.
const OWN: Screen = Screen { room: Area { x: 0.0, y: 0.0, width: 1920.0, height: 1032.0 }, scale: 1.0 };
const FINE: Screen = Screen { room: Area { x: 1920.0, y: 0.0, width: 3840.0, height: 2088.0 }, scale: 1.5 };
const BOTH: [Screen; 2] = [OWN, FINE];

fn left(at: (f64, f64), size: (f64, f64)) -> Place {
    Place { at, size, large: false }
}

#[test]
fn it_opens_where_it_was_left_and_as_large() {
    for (screen, at, size) in [
        (OWN, (100.0, 50.0), (1280.0, 828.0)),
        // Against the left edge and the right one, each half of the screen: the frame that nobody sees lies outside.
        (OWN, (-7.0, 0.0), (960.0, 1032.0)),
        (OWN, (953.0, 0.0), (960.0, 1032.0)),
        (FINE, (2100.0, 300.0), (1280.0, 828.0)),
    ] {
        for usual in [None, Some(0), Some(1)] {
            assert_eq!(left(at, size).opens(&BOTH, usual), Some((screen, at, size)), "{at:?}");
        }
    }
    // One that filled its screen goes back to the size it had before, on that screen.
    let large = Place { large: true, ..left((2100.0, 300.0), (1280.0, 828.0)) };
    assert_eq!(large.opens(&BOTH, Some(0)), Some((FINE, (2100.0, 300.0), (1280.0, 828.0))));
}

#[test]
fn one_that_fills_its_screen_goes_back_to_its_size_there() {
    let mut place = left((100.0, 50.0), (1280.0, 828.0));
    place.fills(&OWN);
    assert_eq!(place, Place { large: true, ..left((100.0, 50.0), (1280.0, 828.0)) });
    // Windows and Shift and an arrow move it to the other screen as large as it is.
    place.fills(&FINE);
    assert_eq!(place, Place { large: true, ..left((2880.0, 423.0), (1280.0, 828.0)) });
    assert_eq!(place.opens(&BOTH, Some(0)), Some((FINE, (2880.0, 423.0), (1280.0, 828.0))));
}

#[test]
fn with_its_screen_gone_it_stands_in_the_middle_of_the_main_one() {
    let place = left((2100.0, 300.0), (1280.0, 828.0));
    assert_eq!(place.opens(&[OWN], Some(0)), Some((OWN, (320.0, 102.0), (1280.0, 828.0))));
    // Shrunk to the taskbar, Windows says it stands far away from every screen. That is never kept, and would be no harm.
    let place = left((-32000.0, -32000.0), (1280.0, 828.0));
    assert_eq!(place.opens(&BOTH, Some(1)).unwrap().0, FINE);
    assert_eq!(place.opens(&BOTH, None).unwrap().0, OWN);
    assert_eq!(place.opens(&[], None), None);
}

#[test]
fn a_part_that_is_off_the_screen_comes_back_onto_it() {
    // The top row can't be reached any more, or it hangs over an edge.
    assert_eq!(left((100.0, -400.0), (1280.0, 828.0)).opens(&[OWN], Some(0)).unwrap().1, (100.0, 0.0));
    assert_eq!(left((1500.0, 900.0), (1280.0, 828.0)).opens(&[OWN], Some(0)).unwrap().1, (634.0, 206.0));
    // The screen is smaller than it was, or its scale is larger: no window is larger than its screen.
    let small = Screen { room: Area { width: 1366.0, height: 728.0, ..OWN.room }, scale: 1.0 };
    assert_eq!(left((100.0, 50.0), (1800.0, 1000.0)).opens(&[small], Some(0)), Some((small, (-6.0, 2.0), (1366.0, 728.0))));
    let finer = Screen { scale: 1.5, ..OWN };
    assert_eq!(left((100.0, 50.0), (1000.0, 600.0)).opens(&[finer], Some(0)), Some((finer, (100.0, 50.0), (1000.0, 600.0))), "as large to the eye as before");
}

#[test]
fn how_it_was_left_is_kept() {
    for place in [left((-7.0, 0.0), (960.5, 1032.0)), Place { large: true, ..left((2100.0, 300.0), (1280.0, 828.0)) }] {
        assert_eq!(Place::read(&place.keep()), Some(place));
    }
    for broken in ["", "no", "[]", r#"{"x":1,"y":2}"#, r#"{"x":1,"y":2,"width":0,"height":0}"#, r#"{"x":1,"y":2,"width":1e9,"height":800}"#] {
        assert_eq!(Place::read(broken), None, "{broken}");
    }
}
