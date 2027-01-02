//! What the system's media controls are told, and what their presses do.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

use std::time::{Duration, Instant};

use audio_probe::queue::{Queue, Then};
use audio_probe::system::{COVER_AGAIN, COVER_ASKS, Cover, GRACE, HEARS_LATE, Heard, ONE_PRESS, Press, Shown, Tell, Watch, shown};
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
fn a_cover_is_fetched_once_for_an_album_and_again_when_it_did_not_come() {
    let (song, next, start) = (alison(), Shown { id: "s-c".to_string(), ..alison() }, Instant::now());
    let mut cover = Cover::default();
    assert!(cover.asks(&song, true, start));
    cover.came(true, start);
    assert!(!cover.asks(&song, true, start + Duration::from_secs(600)) && !cover.asks(&next, true, start));
    // Another one, which does not come: a little later, and not while the line is away.
    let (song, next) = (Shown { cover: "al-2".to_string(), ..song }, Shown { cover: "al-2".to_string(), ..next });
    assert!(cover.asks(&song, true, start));
    cover.came(false, start);
    assert!(!cover.asks(&song, true, start + COVER_AGAIN / 2));
    assert!(!cover.asks(&song, false, start + COVER_AGAIN) && cover.asks(&song, true, start + COVER_AGAIN));
    cover.came(false, start + COVER_AGAIN);
    assert!(!cover.asks(&song, true, start + COVER_AGAIN * 2) && cover.asks(&song, true, start + COVER_AGAIN * 3));
    // The next song of the album asks at once. Nobody asks for ever.
    assert!(cover.asks(&next, false, start + COVER_AGAIN * 2));
    let (mut now, mut asked) = (start, 1);
    cover.came(false, now);
    for _ in 0..3600 {
        now += Duration::from_secs(1);
        if cover.asks(&next, true, now) {
            asked += 1;
            cover.came(false, now);
        }
    }
    assert_eq!(asked, COVER_ASKS);
}

#[test]
fn a_song_without_a_cover_takes_the_last_one_away_and_asks_for_none() {
    let (bare, start) = (Shown { cover: String::new(), ..alison() }, Instant::now());
    let mut cover = Cover::default();
    assert!(!cover.asks(&bare, true, start));
    assert!(cover.asks(&alison(), true, start));
    cover.came(true, start);
    assert!(cover.asks(&bare, true, start));
    cover.came(false, start);
    assert!(!cover.asks(&bare, true, start + COVER_AGAIN * 100));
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
fn a_press_has_words_for_the_video_that_is_on_show_and_shuffle_stays_the_queues() {
    let word = |press: Press| press.for_video().map(|words| words["press"].as_str().unwrap().to_string());
    assert_eq!([Press::Play, Press::Pause, Press::Stop, Press::Toggle, Press::Next, Press::Previous].map(|press| word(press).unwrap()), ["play", "pause", "pause", "toggle", "next", "previous"]);
    assert_eq!(Press::Jump(30.0).for_video(), Some(json!({"press": "jump", "seconds": 30.0})));
    assert_eq!((word(Press::Shuffle(true)), word(Press::Repeat("all"))), (None, None));
}

/// Presses one key again and again, as Windows hands it on: as Pause when it believes that music plays, and as Play when not.
/// It hears of a change `late` after that was made. Gives whether the music goes after each press.
fn one_key(presses: &[u64], late: u64) -> Vec<bool> {
    let (start, ms) = (Instant::now(), Duration::from_millis);
    let (mut heard, mut goes) = (Heard::default(), true);
    heard.tell(true, start);
    // What was changed, and when Windows knows of it.
    let mut knows = vec![(0, true)];
    let mut after = Vec::new();
    for at in presses {
        let believes = knows.iter().rev().find(|(since, _)| since <= at).unwrap().1;
        let now = start + ms(*at);
        match heard.meant(if believes { Press::Pause } else { Press::Play }, goes, now) {
            Some(Press::Play) => goes = true,
            Some(Press::Pause) => goes = false,
            other => assert_eq!(other, None),
        }
        heard.tell(goes, now);
        knows.push((at + late, goes));
        after.push(goes);
    }
    after
}

#[test]
fn every_press_of_the_one_key_counts_however_late_windows_hears() {
    let (slow, fast): (Vec<u64>, Vec<u64>) = ((1..=8).map(|n| 1000 * n).collect(), (1..=8).map(|n| 1000 + 90 * n).collect());
    for presses in [slow, fast] {
        for late in [0, 5, 80, 170, 249] {
            assert_eq!(one_key(&presses, late), [false, true, false, true, false, true, false, true], "{presses:?} {late}");
        }
    }
    // Held down it is one press.
    let held: Vec<u64> = (0..30).map(|n| 1000 + 33 * n).collect();
    assert_eq!(one_key(&held, 5), [false; 30]);
}

#[test]
fn a_pause_is_a_pause_when_windows_knows_that_there_is_one() {
    let start = Instant::now();
    let mut heard = Heard::default();
    // Nothing was told yet.
    assert_eq!(heard.meant(Press::Play, true, start), Some(Press::Play));
    heard.tell(true, start);
    let now = start + Duration::from_secs(9);
    assert_eq!(heard.meant(Press::Pause, true, now), Some(Press::Pause));
    heard.tell(false, now);
    // Told again and again, it is no news.
    heard.tell(false, now + HEARS_LATE / 2);
    // Earphones that are taken out.
    assert_eq!(heard.meant(Press::Pause, false, now + HEARS_LATE), Some(Press::Pause));
    // Stopped in ATLAS, and Windows was not told yet: the key goes on.
    heard.tell(true, now + HEARS_LATE);
    assert_eq!(heard.meant(Press::Pause, false, now + 9 * HEARS_LATE), Some(Press::Play));
    // The other keys are as they are, however fast.
    for press in [Press::Next, Press::Next, Press::Previous, Press::Toggle, Press::Jump(3.0)] {
        assert_eq!(heard.meant(press, false, now + 9 * HEARS_LATE + ONE_PRESS / 9), Some(press));
    }
}

#[test]
fn two_songs_of_a_long_queue_say_all_that_the_controls_show() {
    let songs: Vec<Value> = (0..5000).map(|n| json!({"id": format!("s-{n}"), "title": format!("Song {n}"), "artist": "Slowdive", "album": "Souvlaki", "cover": "al-1", "seconds": 200.0 + n as f64})).collect();
    let mut queue = Queue::default();
    assert_eq!(shown(&queue.for_controls(), &deck("playing", "s-0")), None, "nothing is lined up");
    for (at, repeat) in [(0, "off"), (2500, "off"), (4998, "off"), (4999, "off"), (4999, "all"), (4999, "one")] {
        queue.play(&json!(songs), at).unwrap();
        queue.set_repeat(repeat).unwrap();
        let (near, song) = (queue.for_controls(), deck("playing", &format!("s-{at}")));
        assert_eq!(near["songs"].as_array().unwrap().len(), if at == 4999 { 1 } else { 2 });
        let told = shown(&near, &song);
        assert!(told.is_some());
        assert_eq!(told, shown(&queue.told(Then::Stay), &song), "{at}, {repeat}");
    }
}
