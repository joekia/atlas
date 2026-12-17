//! What the system's media controls are told, and what their presses do.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

use std::time::{Duration, Instant};

use audio_probe::system::{Do, GRACE, Press, Shown, Tell, Watch, press, shown};
use serde_json::{Value, json};

/// A queue of three songs with the one at `at` current.
fn queue(at: usize, repeat: &str) -> Value {
    json!({
        "songs": [
            {"id": "s-a", "title": "Alison", "artist": "Slowdive", "album": "Souvlaki", "cover": "al-1", "seconds": 231.0},
            {"id": "s-b", "title": "", "artist": "Slowdive", "album": "Souvlaki", "seconds": 200.0},
            {"id": "s-c", "title": "Dagger", "artist": "Slowdive", "album": "Souvlaki", "cover": "al-1"},
        ],
        "at": at,
        "repeat": repeat,
        "shuffle": false,
        "then": "stay",
    })
}

/// What the deck says of a song.
fn deck(state: &str, song: &str) -> Value {
    json!({"state": state, "play": 4, "song": song, "follows": null, "readout": null, "at": 12.5, "length": 230.4, "jumpable": true, "lines": [], "upto": 0})
}

fn alison() -> Shown {
    Shown {
        id: "s-a".to_string(),
        title: "Alison".to_string(),
        artist: "Slowdive".to_string(),
        album: "Souvlaki".to_string(),
        cover: "al-1".to_string(),
        playing: true,
        at: 12.5,
        length: Some(230.4),
        can_next: true,
        can_jump: true,
        shuffle: false,
        repeat: "off".to_string(),
    }
}

#[test]
fn the_engines_song_is_shown_with_the_queues_words_and_the_engines_place() {
    assert_eq!(shown(&queue(0, "off"), &deck("playing", "s-a")), Some(alison()));
    // A pause shows as one. A song that is being opened shows as playing.
    assert_eq!(shown(&queue(0, "off"), &deck("paused", "s-a")), Some(Shown { playing: false, ..alison() }));
    assert_eq!(shown(&queue(0, "off"), &deck("opening", "s-a")), Some(alison()));
}

#[test]
fn what_is_not_known_yet_is_filled_in_or_left_out() {
    // While the song is opened the engine knows neither place nor length: Navidrome's length stands in.
    let mut opening = deck("opening", "s-a");
    (opening["at"], opening["length"], opening["jumpable"]) = (Value::Null, Value::Null, json!(false));
    assert_eq!(shown(&queue(0, "off"), &opening), Some(Shown { at: 0.0, length: Some(231.0), can_jump: false, ..alison() }));
    // A song with no title, no cover, and no length from anyone.
    let mut bare = deck("playing", "s-c");
    bare["length"] = Value::Null;
    let told = shown(&queue(2, "off"), &bare).unwrap();
    assert_eq!((told.title.as_str(), told.cover.as_str(), told.length), ("Dagger", "al-1", None));
    let told = shown(&queue(1, "off"), &deck("playing", "s-b")).unwrap();
    assert_eq!((told.title.as_str(), told.cover.as_str()), ("No title", ""));
}

#[test]
fn next_can_be_pressed_unless_the_last_song_plays_and_nothing_repeats() {
    let can = |at: usize, repeat: &str| shown(&queue(at, repeat), &deck("playing", ["s-a", "s-b", "s-c"][at])).unwrap().can_next;
    assert!(can(0, "off") && can(1, "off") && !can(2, "off"));
    assert!(can(2, "all"));
    assert!(!can(2, "one"));
}

#[test]
fn shuffle_and_repeat_are_shown_as_the_queue_has_them() {
    let mut shuffled = queue(0, "one");
    shuffled["shuffle"] = json!(true);
    let told = shown(&shuffled, &deck("playing", "s-a")).unwrap();
    assert_eq!((told.shuffle, told.repeat.as_str()), (true, "one"));
    let told = shown(&queue(0, "all"), &deck("playing", "s-a")).unwrap();
    assert_eq!((told.shuffle, told.repeat.as_str()), (false, "all"));
}

#[test]
fn nothing_is_shown_when_the_engine_has_no_song_or_not_the_queues() {
    for state in ["idle", "ended", "stopped", "declined", "failed"] {
        assert_eq!(shown(&queue(0, "off"), &deck(state, "s-a")), None, "{state}");
    }
    // The queue moved on, and the engine still has the song before.
    assert_eq!(shown(&queue(1, "off"), &deck("playing", "s-a")), None);
    // No current song, and an empty queue.
    assert_eq!(shown(&json!({"songs": [], "at": null, "repeat": "off"}), &deck("playing", "s-a")), None);
    assert_eq!(shown(&json!({"songs": queue(0, "off")["songs"], "at": 7, "repeat": "off"}), &deck("playing", "s-a")), None);
}

#[test]
fn the_controls_are_cleared_once_when_the_engine_has_had_no_song_for_a_while() {
    let mut watch = Watch::new();
    let start = Instant::now();
    let after = |millis: u64| start + Duration::from_millis(millis);
    // Nothing was ever shown: nothing to clear.
    assert_eq!(watch.look(&queue(0, "off"), &deck("idle", ""), start), Tell::Nothing);
    assert_eq!(watch.look(&queue(0, "off"), &deck("idle", ""), after(5_000)), Tell::Nothing);
    assert_eq!(watch.look(&queue(0, "off"), &deck("playing", "s-a"), after(6_000)), Tell::Show(alison()));
    // The song is shown at every look: whoever is told sees what changed.
    assert_eq!(watch.look(&queue(0, "off"), &deck("playing", "s-a"), after(6_500)), Tell::Show(alison()));
    // Between two songs the engine has none for a moment. The controls are left alone.
    assert_eq!(watch.look(&queue(1, "off"), &deck("stopped", "s-a"), after(7_000)), Tell::Nothing);
    assert_eq!(watch.look(&queue(1, "off"), &deck("opening", "s-a"), after(7_000 + GRACE.as_millis() as u64 - 1)), Tell::Nothing);
    assert!(matches!(watch.look(&queue(1, "off"), &deck("opening", "s-b"), after(9_000)), Tell::Show(_)));
    // The wait starts anew each time the song goes.
    assert_eq!(watch.look(&queue(1, "off"), &deck("ended", "s-b"), after(20_000)), Tell::Nothing);
    assert_eq!(watch.look(&queue(1, "off"), &deck("ended", "s-b"), after(20_000 + GRACE.as_millis() as u64 - 1)), Tell::Nothing);
    assert_eq!(watch.look(&queue(1, "off"), &deck("ended", "s-b"), after(20_000 + GRACE.as_millis() as u64)), Tell::Clear);
    // Cleared once, and not again.
    assert_eq!(watch.look(&queue(1, "off"), &deck("ended", "s-b"), after(60_000)), Tell::Nothing);
}

#[test]
fn while_the_engine_has_a_song_play_pause_and_a_jump_go_straight_to_it() {
    for state in ["playing", "opening"] {
        assert_eq!(press(Press::Pause, state), Do::Pause, "{state}");
        assert_eq!(press(Press::Stop, state), Do::Pause, "{state}");
        assert_eq!(press(Press::Toggle, state), Do::Pause, "{state}");
        assert_eq!(press(Press::Play, state), Do::Nothing, "it plays already: {state}");
        assert_eq!(press(Press::Jump(61.5), state), Do::Jump(61.5), "{state}");
    }
    assert_eq!(press(Press::Play, "paused"), Do::GoOn);
    assert_eq!(press(Press::Toggle, "paused"), Do::GoOn);
    assert_eq!(press(Press::Pause, "paused"), Do::Nothing, "it is paused already");
    assert_eq!(press(Press::Stop, "paused"), Do::Nothing);
    assert_eq!(press(Press::Jump(0.0), "paused"), Do::Jump(0.0));
    // A place that is no place.
    for place in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(press(Press::Jump(place), "playing"), Do::Nothing);
        assert_eq!(press(Press::Jump(place), "idle"), Do::Nothing);
    }
}

#[test]
fn next_and_previous_are_always_the_pages_and_so_is_every_press_when_the_engine_has_no_song() {
    for state in ["playing", "paused", "opening", "idle", "ended", "stopped", "declined", "failed"] {
        assert_eq!(press(Press::Next, state), Do::Page(json!({"press": "next"})), "{state}");
        assert_eq!(press(Press::Previous, state), Do::Page(json!({"press": "previous"})), "{state}");
        assert_eq!(press(Press::Shuffle(true), state), Do::Page(json!({"press": "shuffle", "on": true})), "{state}");
        assert_eq!(press(Press::Shuffle(false), state), Do::Page(json!({"press": "shuffle", "on": false})), "{state}");
        assert_eq!(press(Press::Repeat("all"), state), Do::Page(json!({"press": "repeat", "mode": "all"})), "{state}");
    }
    for state in ["idle", "ended", "stopped", "declined", "failed"] {
        assert_eq!(press(Press::Play, state), Do::Page(json!({"press": "play"})), "{state}");
        assert_eq!(press(Press::Pause, state), Do::Page(json!({"press": "pause"})), "{state}");
        assert_eq!(press(Press::Stop, state), Do::Page(json!({"press": "pause"})), "{state}");
        assert_eq!(press(Press::Toggle, state), Do::Page(json!({"press": "toggle"})), "{state}");
        assert_eq!(press(Press::Jump(30.0), state), Do::Page(json!({"press": "jump", "seconds": 30.0})), "{state}");
    }
}
