#![cfg(feature = "navidrome")]
//! When the picture for the whole screen comes, when it goes, and when the screen is kept on.

use std::time::{Duration, Instant};

use audio_probe::room::{Does, Machine, Page, Room, SILENCE, Setting};

const MINUTE: u64 = 60_000;

/// Music plays, ATLAS is in front, on the mains, and nobody has touched anything for this many ms.
fn alone(still: u64) -> (Page, Machine) {
    (
        Page { music: true, still, ..Page::default() },
        Machine { still: Some(Duration::from_millis(still)), front: true, plugged: true },
    )
}

fn shown() -> (Page, Machine) {
    let (page, machine) = alone(30 * MINUTE);
    (Page { shown: true, ..page }, machine)
}

#[test]
fn it_comes_after_the_minutes_that_were_chosen() {
    let mut room = Room::default();
    let now = Instant::now();
    let mut asks = |still| {
        let (page, machine) = alone(still);
        room.ask(now, &page, &machine)
    };
    assert_eq!(asks(0), (Does::Stay, true));
    assert_eq!(asks(3 * MINUTE - 1), (Does::Stay, true));
    assert_eq!(asks(3 * MINUTE), (Does::Come, true));
    room.setting = Setting::new(true, 10, "both");
    let (page, machine) = alone(9 * MINUTE);
    assert_eq!(room.ask(now, &page, &machine).0, Does::Stay);
}

#[test]
fn it_does_not_come_when_it_would_be_in_the_way() {
    let now = Instant::now();
    let (page, machine) = alone(20 * MINUTE);
    let asks = |setting: Setting, page: Page, machine: Machine| Room::with(setting).ask(now, &page, &machine);
    let on = Setting::default();
    // Nothing of it keeps the screen on, either.
    let nothing = (Does::Stay, false);
    assert_eq!(asks(Setting { on: false, ..on }, page.clone(), machine.clone()), nothing);
    assert_eq!(asks(on, Page { music: false, ..page.clone() }, machine.clone()), nothing);
    assert_eq!(asks(on, page.clone(), Machine { front: false, ..machine.clone() }), nothing);
    assert_eq!(asks(on, Page { busy: true, ..page.clone() }, machine.clone()), nothing);
    assert_eq!(asks(on, Page { sleeps: true, ..page.clone() }, machine.clone()), nothing);
    assert_eq!(asks(on, page, machine), (Does::Come, true));
}

#[test]
fn a_touch_anywhere_counts() {
    let mut room = Room::default();
    let now = Instant::now();
    let (page, machine) = alone(20 * MINUTE);
    // The mouse was moved on another screen, or the window was pressed and the system has not said so.
    assert_eq!(room.ask(now, &page, &Machine { still: Some(Duration::from_secs(2)), ..machine.clone() }).0, Does::Stay);
    assert_eq!(room.ask(now, &Page { still: 2000, ..page.clone() }, &machine).0, Does::Stay);
    // A system that says nothing leaves it to the page.
    assert_eq!(room.ask(now, &page, &Machine { still: None, ..machine }).0, Does::Come);
}

#[test]
fn it_goes_when_the_music_has_been_over_for_a_while() {
    let mut room = Room::default();
    let start = Instant::now();
    let (page, machine) = shown();
    let silent = Page { music: false, ..page.clone() };
    assert_eq!(room.ask(start, &page, &machine), (Does::Stay, true));
    assert_eq!(room.ask(start, &silent, &machine), (Does::Stay, false));
    assert_eq!(room.ask(start + SILENCE / 2, &silent, &machine).0, Does::Stay);
    // It went on again, so the next silence counts from its own start.
    assert_eq!(room.ask(start + SILENCE / 2, &page, &machine), (Does::Stay, true));
    assert_eq!(room.ask(start + SILENCE, &silent, &machine).0, Does::Stay);
    assert_eq!(room.ask(start + SILENCE * 2, &silent, &machine), (Does::Go, false));
}

#[test]
fn it_makes_room_for_another_window_but_not_when_it_was_called() {
    let mut room = Room::default();
    let now = Instant::now();
    let (page, machine) = shown();
    let behind = Machine { front: false, ..machine };
    assert_eq!(room.ask(now, &page, &behind), (Does::Go, false));
    assert_eq!(room.ask(now, &Page { by_hand: true, ..page }, &behind), (Does::Stay, true));
}

#[test]
fn a_battery_is_spared() {
    let mut room = Room::default();
    let now = Instant::now();
    let (page, machine) = shown();
    let battery = Machine { plugged: false, ..machine };
    assert_eq!(room.ask(now, &page, &battery), (Does::Stay, false));
    assert_eq!(room.ask(now, &Page { by_hand: true, ..page }, &battery), (Does::Stay, true));
    let (page, machine) = alone(3 * MINUTE);
    assert_eq!(room.ask(now, &page, &Machine { plugged: false, ..machine }), (Does::Come, false));
}

#[test]
fn the_setting_is_kept_and_read_again() {
    let mine = Setting::new(false, 5, "covers");
    assert_eq!(Setting::read(&mine.keep()), mine);
    assert_eq!(Setting::read(""), Setting::default());
    assert_eq!(Setting::read(r#"{"minutes": 7, "shows": "nothing"}"#), Setting::default());
    assert_eq!(Setting::read(r#"{"minutes": 10}"#), Setting::new(true, 10, "both"));
    assert_eq!(Setting::read(r#"{"shows": "videos"}"#), Setting::new(true, 3, "videos"));
    let told = mine.told();
    assert_eq!((told["minutes"].as_u64(), told["choices"][0].as_u64()), (Some(5), Some(1)));
}
