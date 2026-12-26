//! The mini player: where it stands, and which way it grows (`audio_probe::mini`).
#![cfg(feature = "navidrome")]

use audio_probe::mini::{Area, Aside, GAP, Left, Screen, Shape};

/// A Mac's own screen, under its menu bar and above its Dock, and a second one to the left of it and higher up.
const OWN: Area = Area { x: 0.0, y: 25.0, width: 1440.0, height: 800.0 };
const SECOND: Area = Area { x: -1920.0, y: -400.0, width: 1920.0, height: 1055.0 };
const BOTH: [Area; 2] = [OWN, SECOND];

fn left(shape: Shape, at: (f64, f64)) -> Left {
    Left { shape, at: Some(at), pinned: false }
}

#[test]
fn the_first_time_it_stands_in_the_corner_of_the_screen_the_large_window_is_on() {
    let (wide, high) = Shape::Strip.size();
    assert_eq!(Left::default().opens(&BOTH, Some(OWN)), Some((1440.0 - wide - GAP, 825.0 - high - GAP)));
    assert_eq!(Left::default().opens(&BOTH, Some(SECOND)), Some((-wide - GAP, 655.0 - high - GAP)));
    // Nobody could say which screen that is.
    assert_eq!(Left::default().opens(&BOTH, None), Left::default().opens(&BOTH, Some(OWN)));
    assert_eq!(Left::default().opens(&[], None), None);
}

#[test]
fn it_opens_where_it_was_left() {
    assert_eq!(left(Shape::Strip, (40.0, 60.0)).opens(&BOTH, Some(SECOND)), Some((40.0, 60.0)));
    assert_eq!(left(Shape::Cover, (-900.0, -300.0)).opens(&BOTH, Some(OWN)), Some((-900.0, -300.0)));
}

#[test]
fn a_part_of_it_that_was_off_the_screen_comes_back_onto_it() {
    assert_eq!(left(Shape::Strip, (1400.0, 100.0)).opens(&[OWN], Some(OWN)), Some((1440.0 - Shape::Strip.size().0, 100.0)));
    assert_eq!(left(Shape::Strip, (-200.0, 0.0)).opens(&[OWN], Some(OWN)), Some((0.0, 25.0)));
    assert_eq!(left(Shape::Cover, (100.0, 700.0)).opens(&[OWN], Some(OWN)), Some((100.0, 825.0 - Shape::Cover.size().1)));
    // On two screens it goes to the one that has more of it.
    assert_eq!(left(Shape::Strip, (-300.0, 100.0)).opens(&BOTH, Some(OWN)), Some((-Shape::Strip.size().0, 100.0)));
}

#[test]
fn with_its_screen_gone_it_stands_in_the_corner_again() {
    assert_eq!(left(Shape::Strip, (-900.0, -300.0)).opens(&[OWN], Some(OWN)), Left::default().opens(&[OWN], Some(OWN)));
}

#[test]
fn it_grows_away_from_the_edges_it_stands_at() {
    let ((wide, high), (cover_wide, cover_high)) = (Shape::Strip.size(), Shape::Cover.size());
    // From the bottom right corner up and to the left.
    let corner = (1440.0 - wide - GAP, 825.0 - high - GAP);
    let mut mini = left(Shape::Strip, corner);
    let grown = mini.turns(corner, &BOTH);
    assert_eq!(grown, (1440.0 - cover_wide - GAP, 825.0 - cover_high - GAP));
    assert_eq!(mini, left(Shape::Cover, grown));
    // And back to where it was.
    assert_eq!(mini.turns(grown, &BOTH), corner);
    assert_eq!(mini.shape, Shape::Strip);
    // From the top left corner down and to the right.
    assert_eq!(left(Shape::Strip, (10.0, 40.0)).turns((10.0, 40.0), &BOTH), (10.0, 40.0));
}

#[test]
fn it_never_grows_off_the_screen() {
    // In the middle, a little under it: there is no room for all of the cover above its lower edge on so low a screen.
    let low = Area { x: 0.0, y: 0.0, width: 800.0, height: 430.0 };
    assert_eq!(left(Shape::Strip, (300.0, 200.0)).turns((300.0, 200.0), &[low]), (300.0 + 380.0 - 300.0, 0.0));
    // One that is larger than the screen shows its top left corner.
    let tiny = Area { x: 5.0, y: 7.0, width: 200.0, height: 200.0 };
    assert_eq!(left(Shape::Strip, (20.0, 20.0)).turns((20.0, 20.0), &[tiny]), (5.0, 7.0));
    // On no screen at all, it stays where it is.
    assert_eq!(left(Shape::Strip, (20.0, 20.0)).turns((20.0, 20.0), &[]), (20.0, 20.0));
}

#[test]
fn on_windows_two_screens_that_are_not_as_fine_are_told_apart() {
    // A screen with a dot to each unit, and at its right one with one and a half. In units the second would lie over the first.
    let screens = [
        Screen { room: Area::new((0.0, 0.0), (1920.0, 1032.0)), scale: 1.0 },
        Screen { room: Area::new((1920.0, 0.0), (3840.0, 2088.0)), scale: 1.5 },
    ];
    let (wide, high) = Shape::Strip.size();
    let first = (1920.0 - wide - GAP, 1032.0 - high - GAP);
    let second = (5760.0 - (wide + GAP) * 1.5, 2088.0 - (high + GAP) * 1.5);
    let opens = |left: Left, beside| left.opens_on(&screens, beside);
    assert_eq!(opens(Left::default(), Some(0)), Some((screens[0], first)));
    assert_eq!(opens(Left::default(), Some(1)), Some((screens[1], second)));
    assert_eq!([None, Some(7)].map(|beside| opens(Left::default(), beside)), [Some((screens[0], first)); 2]);
    assert_eq!(screens.map(|screen| screen.corner()), [(0.0, 0.0), (1280.0, 0.0)]);
    // It comes back where it was left, whichever screen the large window is on.
    for (on, at) in [(0, first), (1, second), (1, (2000.0, 300.0))] {
        assert_eq!([0, 1].map(|beside| opens(left(Shape::Strip, at), Some(beside))), [Some((screens[on], at)); 2]);
    }
    assert_eq!(opens(left(Shape::Strip, (5700.0, 300.0)), Some(0)), Some((screens[1], (5760.0 - wide * 1.5, 300.0))));
    assert_eq!(left(Shape::Strip, second).opens_on(&screens[..1], Some(0)), Some((screens[0], first)), "its screen is gone");
    assert_eq!(left(Shape::Strip, first).opens_on(&[], None), None);
    // It grows away from the corner it stands in, on that screen.
    for (screen, corner) in screens.iter().zip([first, second]) {
        let mut mini = left(Shape::Strip, corner);
        let (large, grown) = Shape::Cover.size();
        let to = (corner.0 + (wide - large) * screen.scale, corner.1 + (high - grown) * screen.scale);
        assert_eq!(mini.turns_on(corner, screen), to);
        assert_eq!((mini.shape, mini.at), (Shape::Cover, Some(to)));
    }
}

#[test]
fn how_it_was_left_is_kept() {
    for mini in [Left::default(), left(Shape::Cover, (-12.5, 300.0)), Left { pinned: true, ..left(Shape::Strip, (4.0, 5.0)) }] {
        assert_eq!(Left::read(&mini.keep()), mini);
    }
    for broken in ["", "no", "[]", r#"{"shape":"round","x":"1"}"#, r#"{"x":3}"#] {
        assert_eq!(Left::read(broken), Left::default());
    }
    assert_eq!(Shape::named(Shape::Cover.name()), Shape::Cover);
    // Kept by an ATLAS that knew no pin, and with something in its place that is none.
    for before in [r#"{"shape":"cover","x":-12.5,"y":300.0}"#, r#"{"shape":"cover","x":-12.5,"y":300.0,"pinned":"yes"}"#] {
        assert_eq!(Left::read(before), left(Shape::Cover, (-12.5, 300.0)));
    }
}

#[test]
fn it_is_not_pinned_until_somebody_pins_it_and_its_other_form_is_pinned_too() {
    assert!(!Left::default().pinned);
    let mut mini = Left { pinned: true, ..Left::default() };
    mini.turns((10.0, 40.0), &BOTH);
    assert!(mini.pinned);
}

#[test]
fn without_a_pin_the_large_window_is_left_to_the_system() {
    let mut large = Aside::default();
    assert!(!large.hides(false, true));
    assert!(!large.front(false) && !large.front(true));
}

#[test]
fn with_a_pin_the_large_window_goes_by_itself_and_comes_back_with_atlas() {
    let mut large = Aside::default();
    assert!(large.hides(true, true));
    // A song is skipped on the mini player, twice: the large window stays away.
    assert!(!large.front(true) && !large.front(true));
    // Hidden once more, with only the mini player on show, and not pinned any more: it is still to come back.
    assert!(!large.hides(true, false) && !large.hides(false, false));
    // The Dock, or Command and Tab. It is brought back once.
    assert!(large.front(false));
    assert!(!large.front(false));
}

#[test]
fn a_large_window_that_was_closed_or_is_back_already_is_not_brought_back() {
    let mut large = Aside::default();
    // Closed with the red key before ATLAS was hidden.
    assert!(!large.hides(true, false));
    assert!(!large.front(false));
    // Hidden, and then asked for by "Back to ATLAS" on the mini player.
    assert!(large.hides(true, true));
    large.back();
    assert!(!large.front(false));
}
