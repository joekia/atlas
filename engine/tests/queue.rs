//! The queue: what is lined up, what is current, and what the player is told to do after each change.

// The queue needs the JSON library, which is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

use std::collections::BTreeMap;

use audio_probe::queue::{AGAIN_AFTER, MOST, Queue, Then};
use audio_probe::smart::{self, Facts, Key};
use serde_json::{Value, json};

/// Songs named by one letter each, as a page hands them over.
fn songs(names: &str) -> Value {
    names.chars().map(|name| json!({"id": format!("s-{name}"), "title": name.to_string()})).collect()
}

/// The queue's songs as letters, with the current one in brackets: "a[b]c".
fn line(queue: &Queue) -> String {
    let told = queue.told(Then::Stay);
    let at = told["at"].as_u64();
    told["songs"].as_array().unwrap().iter().enumerate().map(|(n, song)| if at == Some(n as u64) { format!("[{}]", song["title"].as_str().unwrap()) } else { song["title"].as_str().unwrap().to_string() }).collect()
}

/// What a page is told of a queue with nothing in it.
fn empty(repeat: &str, then: &str) -> Value {
    json!({"songs": [], "serials": [], "at": null, "repeat": repeat, "shuffle": false, "then": then, "from": null, "sleep": null, "mix": null, "cleared": 0})
}

/// A queue of these songs, with the one at `at` playing.
fn playing(names: &str, at: usize) -> Queue {
    let mut queue = Queue::new();
    assert_eq!(queue.play(&songs(names), at), Ok(Then::Play));
    queue
}

#[test]
fn a_new_queue_is_empty_and_nothing_is_current() {
    let queue = Queue::new();
    assert_eq!(queue.told(Then::Stay), empty("off", "stay"));
    assert_eq!((queue.len(), queue.is_empty(), queue.at(), queue.current()), (0, true, None, None));
}

#[test]
fn playing_a_list_puts_it_in_the_queues_place_and_starts_the_song_pressed() {
    let mut queue = playing("abc", 1);
    assert_eq!(line(&queue), "a[b]c");
    assert_eq!(queue.current().unwrap()["id"], "s-b");
    assert_eq!(queue.play(&songs("xy"), 0), Ok(Then::Play));
    assert_eq!(line(&queue), "[x]y", "the songs before are gone");
    // The last one of a list can be the one pressed. One past it can't, and the queue stays as it was.
    assert_eq!(queue.play(&songs("pqr"), 2), Ok(Then::Play));
    assert_eq!(line(&queue), "pq[r]");
    assert_eq!(queue.play(&songs("lmn"), 3), Err("That song is not in the list.".to_string()));
    assert_eq!(queue.play(&json!([]), 0), Err("There are no songs in that.".to_string()));
    assert_eq!(queue.play(&json!("s-a"), 0), Err("There are no songs in that.".to_string()));
    assert_eq!(line(&queue), "pq[r]");
}

#[test]
fn what_a_page_is_told_says_what_the_player_does_next() {
    let queue = playing("ab", 0);
    for (then, word) in [(Then::Play, "play"), (Then::Stop, "stop"), (Then::Stay, "stay")] {
        let told = queue.told(then);
        assert_eq!((told["then"].as_str(), told["at"].as_u64(), told["repeat"].as_str(), told["songs"].as_array().unwrap().len()), (Some(word), Some(0), Some("off"), 2));
    }
}

#[test]
fn a_song_is_kept_with_the_known_fields_only() {
    let mut queue = Queue::new();
    let whole = json!({"id": "s-1", "title": "Designer", "artist": "Balu Brigada", "album": "Portal", "album_id": "al-portal", "artist_id": "ar-balu", "cover": "mf-s-1_66f1", "seconds": 190, "readout": "FLAC 24/44.1", "track": 1, "disc": 1, "loved": true});
    let mut given = whole.clone();
    given["password"] = json!("open-sesame-42");
    given["address"] = json!("https://music.example.net/rest/stream?u=joey&t=abc");
    queue.play(&json!([given]), 0).unwrap();
    assert_eq!(queue.told(Then::Play)["songs"], json!([whole]), "what is not a song's field is dropped");

    // A field that is missing, or is not a text or a whole number, is kept as nothing.
    queue.play(&json!([{"id": "s-2", "title": ["a", "list"], "seconds": 12.5, "track": -1, "disc": {"n": 1}, "cover": true}]), 0).unwrap();
    assert_eq!(
        queue.told(Then::Play)["songs"][0],
        json!({"id": "s-2", "title": null, "artist": null, "album": null, "album_id": null, "artist_id": null, "cover": null, "seconds": null, "readout": null, "track": null, "disc": null, "loved": false})
    );
    // A favourite is one only when the page says true.
    for not_true in [json!("true"), json!(1), json!(null), json!(false)] {
        queue.play(&json!([{"id": "s-4", "loved": not_true}]), 0).unwrap();
        assert_eq!(queue.told(Then::Play)["songs"][0]["loved"], false);
    }
    // A very long text is cut, by characters.
    queue.play(&json!([{"id": "s-3", "title": "д".repeat(1001), "artist": "д".repeat(1000)}]), 0).unwrap();
    let kept = &queue.told(Then::Play)["songs"][0];
    assert_eq!((kept["title"].as_str().unwrap().chars().count(), kept["artist"].as_str().unwrap().chars().count()), (1000, 1000));
}

#[test]
fn what_is_not_a_song_is_refused_and_the_queue_stays_as_it_was() {
    let mut queue = playing("ab", 0);
    let long = "x".repeat(201);
    let not_songs = [
        json!("s-a"),
        json!(7),
        json!(null),
        json!({}),
        json!({"title": "No id"}),
        json!({"id": ""}),
        json!({"id": 7}),
        json!({"id": long}),
        json!({"id": "two\nlines"}),
    ];
    for not_a_song in not_songs {
        let list = json!([{"id": "good"}, not_a_song]);
        assert_eq!(queue.play(&list, 0), Err("That is not a song the queue can hold.".to_string()), "{not_a_song}");
        assert_eq!(queue.add(&list, false), Err("That is not a song the queue can hold.".to_string()), "{not_a_song}");
        assert_eq!(queue.add(&list, true), Err("That is not a song the queue can hold.".to_string()), "{not_a_song}");
    }
    assert_eq!(line(&queue), "[a]b");
    // An id can be as long as 200 and can hold marks, as Navidrome's do.
    assert_eq!(queue.add(&json!([{"id": "x".repeat(200), "title": "c"}, {"id": "dc-4eMkl6Pw9FZKaj1QCIz41h:1", "title": "d"}]), false), Ok(Then::Stay));
    assert_eq!(line(&queue), "[a]bcd");
}

#[test]
fn songs_are_added_after_the_current_one_or_at_the_end_and_the_sound_carries_on() {
    let mut queue = playing("abc", 1);
    assert_eq!(queue.add(&songs("xy"), true), Ok(Then::Stay));
    assert_eq!(line(&queue), "a[b]xyc", "in the order given, right after the current one");
    assert_eq!(queue.add(&songs("z"), false), Ok(Then::Stay));
    assert_eq!(line(&queue), "a[b]xycz");
    // After the last song, next and the end are the same place.
    let mut queue = playing("ab", 1);
    queue.add(&songs("n"), true).unwrap();
    assert_eq!(line(&queue), "a[b]n");
    // With nothing current, "next" is the front, and nothing starts by itself.
    let mut queue = Queue::new();
    assert_eq!(queue.add(&songs("ab"), false), Ok(Then::Stay));
    assert_eq!(queue.add(&songs("x"), true), Ok(Then::Stay));
    assert_eq!((line(&queue), queue.at()), ("xab".to_string(), None));
    assert_eq!(queue.add(&json!([]), false), Err("There are no songs in that.".to_string()));
}

#[test]
fn songs_added_by_hand_say_so_and_the_queue_knows_where_the_others_come_from() {
    let mut queue = playing("ab", 0);
    assert_eq!(queue.told(Then::Stay)["from"], json!(null));
    queue.come_from(&json!({"kind": "playlist", "id": "pl-1", "name": "Late night", "cover": "pl-1_66f1", "password": "no"}));
    let from = json!({"kind": "playlist", "id": "pl-1", "name": "Late night", "cover": "pl-1_66f1"});
    assert_eq!(queue.told(Then::Stay)["from"], from);
    queue.add(&songs("x"), true).unwrap();
    queue.add(&json!([{"id": "s-y", "title": "y", "auto": true}]), false).unwrap();
    let marks: Vec<(bool, bool)> = queue.songs().iter().map(|song| (song["added"] == true, song["auto"] == true)).collect();
    assert_eq!(marks, [(false, false), (true, false), (false, false), (false, true)]);
    // It is written down with the queue, and gone with the next list.
    let back = audio_probe::queue::kept(&queue.keep("me"), "me").unwrap();
    assert_eq!(back.told(Then::Stay), queue.told(Then::Stay));
    queue.play(&songs("c"), 0).unwrap();
    assert_eq!(queue.told(Then::Stay)["from"], json!(null));
    queue.come_from(&json!({"kind": "vibe", "id": "sad, slow", "name": "Sad, slow", "cover": "al-1"}));
    assert_eq!(queue.told(Then::Stay)["from"]["id"], "sad, slow", "the words lead back to their page");
    queue.come_from(&json!({"kind": "chain", "id": "ar-1 ar-3", "name": "Tall Houses to The Quiet Hours", "cover": "al-1"}));
    assert_eq!(queue.told(Then::Stay)["from"]["id"], "ar-1 ar-3", "so do the two of a chain");
    // A place that is no place is not kept.
    for not_one in [json!("album"), json!({"kind": "bank"}), json!({"name": "Late night"}), json!(null)] {
        queue.come_from(&not_one);
        assert_eq!(queue.told(Then::Stay)["from"], json!(null), "{not_one}");
    }
    queue.come_from(&json!({"kind": "album", "id": 7, "name": "", "cover": "x".repeat(1001)}));
    assert_eq!(queue.told(Then::Stay)["from"], json!({"kind": "album", "id": null, "name": null, "cover": null}));
}

#[test]
fn a_song_can_be_moved_and_the_one_that_plays_plays_on() {
    // (from, to, how it stands then), each on "ab[c]de".
    for (at, to, stands) in [(4, 3, "ab[c]ed"), (3, 4, "ab[c]ed"), (0, 4, "b[c]dea"), (4, 0, "eab[c]d"), (2, 0, "[c]abde"), (2, 4, "abde[c]"), (3, 3, "ab[c]de")] {
        let mut queue = playing("abcde", 2);
        let numbers = queue.stamp();
        assert_eq!(queue.shift(at, to), Ok(Then::Stay));
        assert_eq!(line(&queue), stands, "{at} to {to}");
        // Each song keeps its number.
        assert_eq!(queue.stamp()[to], numbers[at]);
    }
    let mut queue = playing("abc", 0);
    assert!(queue.shift(3, 0).is_err() && queue.shift(0, 3).is_err());
    assert_eq!(line(&queue), "[a]bc");
    // Shuffled songs that were moved go back to where they were lined up.
    queue.shuffle(true, 9);
    queue.shift(2, 1).unwrap();
    queue.shuffle(false, 0);
    assert_eq!(line(&queue), "[a]bc");
}

#[test]
fn what_is_to_come_can_be_cleared_and_brought_back() {
    let mut queue = playing("abcde", 1);
    assert_eq!(queue.clear_rest(), Ok(Then::Stay));
    assert_eq!((line(&queue).as_str(), queue.told(Then::Stay)["cleared"].as_u64()), ("a[b]", Some(3)));
    assert!(queue.clear_rest().is_err(), "nothing is left to clear");
    // Autoplay has lined up songs meanwhile: what comes back goes before them.
    queue.add(&songs("z"), false).unwrap();
    assert_eq!(queue.undo_clear(), Ok(Then::Stay));
    assert_eq!((line(&queue).as_str(), queue.told(Then::Stay)["cleared"].as_u64()), ("a[b]cdez", Some(0)));
    assert!(queue.undo_clear().is_err());
    // Another list leaves nothing to bring back.
    queue.clear_rest().unwrap();
    queue.play(&songs("x"), 0).unwrap();
    assert!(queue.undo_clear().is_err());
    // With nothing current all of it goes.
    let mut queue = playing("ab", 1);
    queue.remove(1).unwrap();
    queue.clear_rest().unwrap();
    assert!(queue.is_empty());
    queue.undo_clear().unwrap();
    assert_eq!(line(&queue), "a");
}

#[test]
fn shuffled_songs_that_were_cleared_come_back_and_still_know_their_order() {
    let mut queue = playing("abcdef", 2);
    queue.shuffle(true, 11);
    let stood = line(&queue);
    queue.clear_rest().unwrap();
    // What is written down holds together without them, and is still shuffled.
    let back = audio_probe::queue::kept(&queue.keep("me"), "me").unwrap();
    assert_eq!((line(&back).as_str(), back.is_shuffled()), ("[c]", true));
    queue.undo_clear().unwrap();
    assert_eq!(line(&queue), stood);
    queue.shuffle(false, 0);
    assert_eq!(line(&queue), "ab[c]def");
    // Shuffled since they were cleared: none is lost.
    queue.clear_rest().unwrap();
    queue.shuffle(true, 3);
    queue.undo_clear().unwrap();
    queue.shuffle(false, 0);
    assert_eq!(sorted(&order(&queue)), "abcdef");
}

#[test]
fn what_follows_is_known_for_the_song_the_engine_is_on_while_the_queue_is_still_at_the_one_before() {
    let mut queue = playing("abc", 0);
    let after = |queue: &Queue, now: &str| queue.follows_on(now).map(|(song, _)| song["title"].as_str().unwrap().to_string());
    assert_eq!([after(&queue, "s-a"), after(&queue, "s-b"), after(&queue, "s-c")], [Some("b".into()), Some("c".into()), None], "one ahead, and never two");
    queue.jump(2).unwrap();
    assert_eq!(after(&queue, "s-c"), None);
    queue.repeat("all").unwrap();
    assert_eq!((after(&queue, "s-c"), after(&queue, "s-a")), (Some("a".into()), Some("b".into())));
    queue.repeat("one").unwrap();
    assert_eq!(after(&queue, "s-c"), Some("c".into()));
    queue.sleep(Some(0), 0).unwrap();
    assert_eq!(after(&queue, "s-c"), None);
    // Whether two belong together goes by the two that meet.
    let mut queue = Queue::new();
    let song = |id: &str, album: &str, track: u64| json!({"id": id, "title": id, "album_id": album, "track": track});
    queue.play(&json!([song("a", "x", 1), song("b", "x", 2), song("c", "y", 1)]), 0).unwrap();
    assert_eq!([queue.follows_on("a").unwrap().1, queue.follows_on("b").unwrap().1], [true, false]);
}

#[test]
fn the_sleep_timer_lets_a_song_end_and_then_stops_with_the_next_one_ready() {
    let sleep = |queue: &Queue| queue.told(Then::Stay)["sleep"].clone();
    let follows = |queue: &Queue| queue.follows().map(|song| song["title"].clone());
    let mut queue = playing("abc", 0);
    assert_eq!(sleep(&queue), json!(null));
    queue.sleep(Some(30), 1000).unwrap();
    assert_eq!(sleep(&queue), json!(2800));
    // Before its time songs follow each other as ever.
    assert!(!queue.look_at_clock(2799));
    assert_eq!((follows(&queue), queue.ended()), (Some(json!("b")), Then::Play));
    // It is up: said once, and the song that plays is the last.
    assert!(queue.look_at_clock(2800) && !queue.look_at_clock(2801));
    assert_eq!((sleep(&queue), follows(&queue)), (json!("song"), None));
    assert_eq!(queue.ended(), Then::Stop);
    assert_eq!((line(&queue).as_str(), sleep(&queue)), ("ab[c]", json!(null)));
    // After this song, whatever repeats. A song chosen meanwhile is played to its end too.
    for repeat in ["off", "all", "one"] {
        let mut queue = playing("ab", 0);
        queue.repeat(repeat).unwrap();
        queue.sleep(Some(0), 5).unwrap();
        assert_eq!(queue.next(), Then::Play);
        assert_eq!((follows(&queue), queue.followed()), (None, Then::Stop), "{repeat}");
        assert_eq!(sleep(&queue), json!(null));
    }
    // Off again, not longer than a day, and not with nothing playing.
    queue.sleep(Some(0), 0).unwrap();
    queue.sleep(None, 0).unwrap();
    assert_eq!(sleep(&queue), json!(null));
    assert!(queue.sleep(Some(24 * 60 + 1), 0).is_err() && Queue::new().sleep(Some(5), 0).is_err());
    // It is not kept for the next run.
    queue.sleep(Some(5), 0).unwrap();
    assert_eq!(sleep(&audio_probe::queue::kept(&queue.keep("me"), "me").unwrap()), json!(null));
}

#[test]
fn next_goes_on_and_stays_put_after_the_last_unless_all_repeat() {
    let mut queue = playing("abc", 0);
    assert_eq!((queue.next(), line(&queue)), (Then::Play, "a[b]c".to_string()));
    assert_eq!((queue.next(), line(&queue)), (Then::Play, "ab[c]".to_string()));
    assert_eq!((queue.next(), line(&queue)), (Then::Stay, "ab[c]".to_string()), "the last song plays on");
    queue.repeat("all").unwrap();
    assert_eq!((queue.next(), line(&queue)), (Then::Play, "[a]bc".to_string()));
    // When one song repeats, a press on Next still goes to the next.
    queue.repeat("one").unwrap();
    assert_eq!((queue.next(), line(&queue)), (Then::Play, "a[b]c".to_string()));
    queue.jump(2).unwrap();
    assert_eq!((queue.next(), line(&queue)), (Then::Stay, "ab[c]".to_string()));
    // With nothing current, Next starts the queue. With nothing in it, nothing happens.
    let mut queue = Queue::new();
    assert_eq!(queue.next(), Then::Stay);
    queue.add(&songs("ab"), false).unwrap();
    assert_eq!((queue.next(), line(&queue)), (Then::Play, "[a]b".to_string()));
}

#[test]
fn a_song_that_ends_is_followed_by_the_next_and_the_last_by_a_stop() {
    let mut queue = playing("abc", 1);
    assert_eq!((queue.ended(), line(&queue)), (Then::Play, "ab[c]".to_string()));
    assert_eq!((queue.ended(), line(&queue)), (Then::Stop, "ab[c]".to_string()), "the last song stays current");
    queue.repeat("all").unwrap();
    assert_eq!((queue.ended(), line(&queue)), (Then::Play, "[a]bc".to_string()));
    queue.repeat("one").unwrap();
    assert_eq!((queue.ended(), line(&queue)), (Then::Play, "[a]bc".to_string()), "the same song again");
    queue.jump(2).unwrap();
    assert_eq!((queue.ended(), line(&queue)), (Then::Play, "ab[c]".to_string()), "the last one too");
    // One song alone, all repeating: it plays again.
    let mut queue = playing("a", 0);
    assert_eq!(queue.ended(), Then::Stop);
    queue.repeat("all").unwrap();
    assert_eq!((queue.ended(), line(&queue)), (Then::Play, "[a]".to_string()));
    // Nothing current: a stop, whatever repeats.
    let mut queue = Queue::new();
    queue.add(&songs("ab"), false).unwrap();
    for mode in ["off", "all", "one"] {
        queue.repeat(mode).unwrap();
        assert_eq!((queue.ended(), queue.at()), (Then::Stop, None), "{mode}");
    }
}

#[test]
fn the_song_that_follows_is_the_one_an_end_would_play() {
    // Every place in a queue of three and of one, with each way of repeating.
    for names in ["abc", "a"] {
        for at in 0..names.len() {
            for mode in ["off", "all", "one"] {
                let mut queue = playing(names, at);
                queue.repeat(mode).unwrap();
                let follows = queue.follows().map(|song| song["id"].clone());
                let mut moved = queue.clone();
                match queue.ended() {
                    Then::Play => {
                        assert_eq!(follows.as_ref(), Some(&queue.current().unwrap()["id"]), "{names} at {at}, repeat {mode}");
                        // Told that the engine went on by itself, the queue moves the same way, and the
                        // player is left alone.
                        assert_eq!((moved.followed(), line(&moved)), (Then::Stay, line(&queue)), "{names} at {at}, repeat {mode}");
                    }
                    then => {
                        assert_eq!((follows, then), (None, Then::Stop), "{names} at {at}, repeat {mode}");
                        assert_eq!((moved.followed(), line(&moved)), (Then::Stop, line(&queue)));
                    }
                }
            }
        }
    }
    // With nothing current, nothing follows.
    let mut queue = Queue::new();
    queue.add(&songs("ab"), false).unwrap();
    assert_eq!(queue.follows(), None);
    assert_eq!((queue.followed(), queue.at()), (Then::Stop, None));
}

#[test]
fn a_song_is_marked_as_a_favourite_at_every_place_it_has_in_the_queue() {
    let mut queue = Queue::new();
    assert_eq!(queue.loved(), None, "nothing is current");
    queue.play(&json!([{"id": "s-a", "title": "a"}, {"id": "s-b", "title": "b", "loved": true}, {"id": "s-a", "title": "a"}]), 0).unwrap();
    assert_eq!(queue.loved(), Some(("s-a".to_string(), false)));
    let loved = |queue: &Queue| queue.told(Then::Stay)["songs"].as_array().unwrap().iter().map(|song| song["loved"] == true).collect::<Vec<_>>();
    assert_eq!((queue.set_loved("s-a", true), loved(&queue), line(&queue)), (Then::Stay, vec![true, true, true], "[a]ba".to_string()));
    assert_eq!(queue.loved(), Some(("s-a".to_string(), true)));
    queue.set_loved("s-b", false);
    assert_eq!(loved(&queue), [true, false, true]);
    // A song that is not in the queue changes nothing.
    queue.set_loved("s-z", false);
    assert_eq!(loved(&queue), [true, false, true]);
    queue.jump(1).unwrap();
    assert_eq!(queue.loved(), Some(("s-b".to_string(), false)));
}

#[test]
fn what_was_learnt_of_a_song_holds_when_a_page_brings_it_in_again_with_older_news() {
    let page = json!([{"id": "s-a", "title": "a"}, {"id": "s-b", "title": "b", "loved": true}, {"id": "s-c", "title": "c", "loved": true}]);
    let mut queue = Queue::new();
    queue.play(&page, 0).unwrap();
    queue.set_loved("s-a", true);
    queue.set_loved("s-b", false);
    let loved = |queue: &Queue| queue.told(Then::Stay)["songs"].as_array().unwrap().iter().map(|song| song["loved"] == true).collect::<Vec<_>>();
    // The page plays its list again: it still says a is not loved and b is.
    queue.play(&page, 1).unwrap();
    assert_eq!(loved(&queue), [true, false, true], "a song nothing was learnt of keeps the page's word");
    // Added, the same.
    queue.clear();
    queue.add(&page, false).unwrap();
    queue.add(&json!([{"id": "s-a", "title": "a"}]), true).unwrap();
    assert_eq!(loved(&queue), [true, true, false, true]);
    // The latest word holds.
    queue.set_loved("s-a", false);
    queue.play(&page, 0).unwrap();
    assert_eq!(loved(&queue), [false, false, true]);
}

// ---- Shuffle

/// The queue's songs as letters, in the order they stand.
fn order(queue: &Queue) -> String {
    line(queue).replace(['[', ']'], "")
}

fn sorted(letters: &str) -> String {
    let mut letters: Vec<char> = letters.chars().collect();
    letters.sort_unstable();
    letters.into_iter().collect()
}

#[test]
fn shuffle_keeps_the_current_song_playing_and_puts_the_others_in_a_new_order_after_it() {
    let mut queue = playing("abcdefghij", 3);
    assert_eq!(queue.told(Then::Stay)["shuffle"], false);
    assert_eq!(queue.shuffle(true, 7), Then::Stay, "the player is left alone");
    assert_eq!((queue.told(Then::Stay)["shuffle"].clone(), queue.is_shuffled()), (json!(true), true));
    let mixed = line(&queue);
    assert!(mixed.starts_with("[d]"), "the current song goes first and stays current: {mixed}");
    assert_eq!(sorted(&order(&queue)), "abcdefghij", "every song is still there, once");
    assert_ne!(order(&queue), "dabcefghij", "the others are in a new order");
    // Turning on what is on changes nothing.
    queue.shuffle(true, 99);
    assert_eq!(line(&queue), mixed);
    // Another seed, another order. The same seed, the same order.
    let mut other = playing("abcdefghij", 3);
    other.shuffle(true, 8);
    assert_ne!(line(&other), mixed);
    let mut same = playing("abcdefghij", 3);
    same.shuffle(true, 7);
    assert_eq!(line(&same), mixed);
    // A seed of nothing still shuffles, and as well as any other: it is taken as the seed 1.
    let (mut zero, mut one) = (playing("abcdefghij", 3), playing("abcdefghij", 3));
    zero.shuffle(true, 0);
    one.shuffle(true, 1);
    assert_eq!(line(&zero), line(&one));
    assert_eq!(sorted(&order(&zero)), "abcdefghij");
}

#[test]
fn every_place_can_be_drawn_for_every_song() {
    // Over many seeds, each of the three songs after the current one lands in each of the three places.
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..200 {
        let mut queue = playing("abcd", 0);
        queue.shuffle(true, seed);
        seen.insert(line(&queue));
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), ["[a]bcd", "[a]bdc", "[a]cbd", "[a]cdb", "[a]dbc", "[a]dcb"]);
}

#[test]
fn turning_shuffle_off_puts_the_songs_back_as_they_were_lined_up() {
    let mut queue = playing("abcdefghij", 3);
    queue.shuffle(true, 7);
    // On to another song, which is then the current one.
    queue.next();
    queue.next();
    let current = queue.current().unwrap()["title"].as_str().unwrap().to_string();
    assert_eq!(queue.shuffle(false, 0), Then::Stay);
    assert_eq!(order(&queue), "abcdefghij");
    assert_eq!(queue.current().unwrap()["title"], current.as_str(), "the same song is still current");
    assert_eq!(queue.told(Then::Stay)["shuffle"], false);
    // Off when it is off changes nothing.
    queue.shuffle(false, 0);
    assert_eq!(order(&queue), "abcdefghij");
}

#[test]
fn songs_added_and_taken_out_while_shuffled_are_in_their_places_when_it_is_turned_off() {
    // The same song twice in the queue: each place is its own.
    let mut queue = playing("abcab", 1);
    queue.shuffle(true, 5);
    assert!(line(&queue).starts_with("[b]"));
    // Added to play next: right after the current song now, and right after it in the straight order.
    queue.add(&songs("x"), true).unwrap();
    assert!(line(&queue).starts_with("[b]x"), "{}", line(&queue));
    // Added at the end: last in both.
    queue.add(&songs("yz"), false).unwrap();
    assert!(line(&queue).ends_with("yz"));
    // The song after "x" is taken out, whichever it is.
    let gone = order(&queue).chars().nth(2).unwrap();
    queue.remove(2).unwrap();
    queue.shuffle(false, 0);
    let expected = match gone {
        'a' => vec!["a[b]xcbyz".to_string(), "[b]xcabyz".to_string()],
        'b' => vec!["a[b]xcayz".to_string()],
        'c' => vec!["a[b]xabyz".to_string()],
        other => panic!("{other}"),
    };
    assert!(expected.contains(&line(&queue)), "{} after {gone} went", line(&queue));
    assert!(line(&queue).contains("[b]x"), "it is the first b that plays, not the second: {}", line(&queue));
}

#[test]
fn a_song_that_was_taken_out_is_put_back_as_it_was() {
    let number = |queue: &Queue, at: usize| queue.told(Then::Stay)["serials"][at].as_u64().unwrap();
    let song = |queue: &Queue, at: usize| queue.told(Then::Stay)["songs"][at].clone();
    let mut queue = playing("abcd", 0);
    let (c, serial) = (song(&queue, 2), number(&queue, 2));
    queue.remove(2).unwrap();
    assert_eq!(queue.put_back(&c, serial, 2), Ok(Then::Stay));
    assert_eq!((line(&queue).as_str(), number(&queue, 2), song(&queue, 2)), ("[a]bcd", serial, c.clone()), "it is not marked as added by hand");
    // Once is enough, and a number nobody gave is no song's.
    assert!(queue.put_back(&c, serial, 2).is_err());
    assert!(queue.put_back(&c, 4_000, 2).is_err());
    assert_eq!(line(&queue), "[a]bcd");

    // The queue went on meanwhile: it comes next, and is not put among what was heard.
    queue.remove(2).unwrap();
    queue.jump(2).unwrap();
    queue.put_back(&c, serial, 1).unwrap();
    assert_eq!(line(&queue), "ab[d]c");
    queue.remove(3).unwrap();
    queue.put_back(&c, serial, 99).unwrap();
    assert_eq!(line(&queue), "ab[d]c");

    // While shuffled: it has its place in the straight order again too.
    let mut queue = playing("abcdefgh", 0);
    queue.shuffle(true, 5);
    let (gone, serial, was) = (song(&queue, 3), number(&queue, 3), line(&queue));
    queue.remove(3).unwrap();
    queue.put_back(&gone, serial, 3).unwrap();
    assert_eq!(line(&queue), was);
    queue.shuffle(false, 0);
    assert_eq!(line(&queue), "[a]bcdefgh");
    // Shuffled since it went: last in the order to go back to, and not lost.
    let (gone, serial) = (song(&queue, 3), number(&queue, 3));
    queue.remove(3).unwrap();
    queue.shuffle(true, 7);
    queue.put_back(&gone, serial, 1).unwrap();
    queue.shuffle(false, 0);
    assert_eq!(line(&queue), "[a]bcefghd");

    // Something else plays by now: it does not go among that.
    let (gone, serial) = (song(&queue, 3), number(&queue, 3));
    queue.remove(3).unwrap();
    queue.play(&songs("xyz"), 0).unwrap();
    assert!(queue.put_back(&gone, serial, 1).is_err());
    assert_eq!(line(&queue), "[x]yz");
}

#[test]
fn a_list_played_while_shuffle_is_on_starts_with_the_song_pressed_and_shuffles_the_rest() {
    let mut queue = Queue::new();
    queue.shuffle(true, 11);
    assert_eq!(queue.play(&songs("abcdefghij"), 4), Ok(Then::Play));
    assert!(line(&queue).starts_with("[e]"), "{}", line(&queue));
    assert_ne!(order(&queue), "eabcdfghij");
    assert_eq!(sorted(&order(&queue)), "abcdefghij");
    // Each list played gets an order of its own.
    let first = line(&queue);
    queue.play(&songs("abcdefghij"), 4).unwrap();
    assert_ne!(line(&queue), first);
    // Played to the end, every song is heard once.
    let mut heard = vec![queue.current().unwrap()["title"].as_str().unwrap().to_string()];
    while queue.ended() == Then::Play {
        heard.push(queue.current().unwrap()["title"].as_str().unwrap().to_string());
    }
    assert_eq!(sorted(&heard.concat()), "abcdefghij");
    queue.shuffle(false, 0);
    assert_eq!(order(&queue), "abcdefghij");
}

#[test]
fn the_rest_of_a_long_list_follows_what_was_on_show_of_it() {
    let rest = |names: &str| songs(names).as_array().unwrap().clone();
    let mut queue = playing("abc", 1);
    let since = queue.since();
    // One that is in the queue already, because the list has moved on meanwhile, does not come twice.
    assert!(queue.goes_on(&rest("cdef"), since, 5));
    assert_eq!(line(&queue), "a[b]cdef");
    assert!(queue.songs().iter().all(|song| song.get("added").is_none()), "nobody added them by hand");
    assert!(!queue.goes_on(&rest("def"), since, 5), "nothing is new in that");

    // What autoplay had lined up, because the list seemed to end, makes room. What was added by hand does not.
    let mut queue = playing("abc", 2);
    queue.add(&json!([{"id": "s-x", "title": "x", "auto": true}]), false).unwrap();
    queue.add(&songs("y"), false).unwrap();
    assert!(queue.goes_on(&rest("de"), queue.since(), 5));
    assert_eq!(line(&queue), "ab[c]yde");

    // Another list was played meanwhile, or what follows was cleared: they come too late.
    let mut queue = playing("abc", 0);
    let since = queue.since();
    queue.play(&songs("xyz"), 0).unwrap();
    assert!(!queue.goes_on(&rest("def"), since, 5));
    assert_eq!(line(&queue), "[x]yz");
    queue.clear_rest().unwrap();
    assert!(!queue.goes_on(&rest("def"), queue.since(), 5));
    assert_eq!(line(&queue), "[x]");

    // Shuffled, they are among the others, and the order to go back to is that of the list.
    let mut queue = Queue::new();
    queue.shuffle(true, 11);
    queue.play(&songs("abc"), 1).unwrap();
    assert!(queue.goes_on(&rest("defghijklm"), queue.since(), 5));
    assert!(line(&queue).starts_with("[b]") && queue.is_shuffled());
    assert!(!order(&queue)[1..].starts_with("ac") && !order(&queue)[1..].starts_with("ca"), "the ones that were on show do not all come first: {}", order(&queue));
    assert_eq!(sorted(&order(&queue)), "abcdefghijklm");
    queue.shuffle(false, 0);
    assert_eq!(line(&queue), "a[b]cdefghijklm");

    // No more than a queue holds.
    let many = |from: usize, to: usize| -> Vec<Value> { (from..to).map(|n| json!({"id": format!("s-{n}")})).collect() };
    let mut queue = Queue::new();
    queue.play(&json!(many(0, 100)), 0).unwrap();
    assert!(queue.goes_on(&many(100, MOST + 50), queue.since(), 5));
    assert_eq!(queue.len(), MOST);
}

#[test]
fn shuffle_with_nothing_current_or_nothing_at_all() {
    let mut queue = Queue::new();
    queue.add(&songs("abcdefgh"), false).unwrap();
    queue.shuffle(true, 3);
    assert_eq!((queue.at(), sorted(&order(&queue))), (None, "abcdefgh".to_string()));
    assert_ne!(order(&queue), "abcdefgh");
    // With nothing current, a song added to play next goes first, in both orders.
    queue.add(&songs("x"), true).unwrap();
    assert!(order(&queue).starts_with('x'));
    queue.shuffle(false, 0);
    assert_eq!((queue.at(), order(&queue)), (None, "xabcdefgh".to_string()));
    // Clearing leaves shuffle on, for the next list.
    queue.shuffle(true, 3);
    assert_eq!(queue.clear(), Then::Stop);
    assert!(queue.is_shuffled());
    queue.add(&songs("ab"), true).unwrap();
    queue.shuffle(false, 0);
    assert_eq!(order(&queue), "ab");
    // One song alone.
    let mut one = playing("a", 0);
    one.shuffle(true, 3);
    assert_eq!(line(&one), "[a]");
}

#[test]
fn previous_starts_the_song_again_once_it_is_three_seconds_in() {
    let mut queue = playing("abc", 1);
    assert_eq!((queue.previous(AGAIN_AFTER), line(&queue)), (Then::Play, "a[b]c".to_string()), "exactly three seconds in");
    assert_eq!((queue.previous(250.0), line(&queue)), (Then::Play, "a[b]c".to_string()));
    assert_eq!((queue.previous(2.99), line(&queue)), (Then::Play, "[a]bc".to_string()));
    // From the first song: the first again, or the last when all repeat.
    assert_eq!((queue.previous(0.0), line(&queue)), (Then::Play, "[a]bc".to_string()));
    queue.repeat("all").unwrap();
    assert_eq!((queue.previous(10.0), line(&queue)), (Then::Play, "[a]bc".to_string()), "three seconds in comes first");
    assert_eq!((queue.previous(0.0), line(&queue)), (Then::Play, "ab[c]".to_string()));
    assert_eq!((queue.previous(0.0), line(&queue)), (Then::Play, "a[b]c".to_string()));
    // A time that is no number counts as the start of the song.
    assert_eq!((queue.previous(f64::NAN), line(&queue)), (Then::Play, "[a]bc".to_string()));
    // Nothing current: nothing happens.
    let mut queue = Queue::new();
    queue.add(&songs("ab"), false).unwrap();
    assert_eq!((queue.previous(0.0), queue.previous(99.0), queue.at()), (Then::Stay, Then::Stay, None));
}

#[test]
fn a_song_in_the_queue_can_be_jumped_to() {
    let mut queue = playing("abc", 0);
    assert_eq!((queue.jump(2), line(&queue)), (Ok(Then::Play), "ab[c]".to_string()));
    assert_eq!((queue.jump(2), line(&queue)), (Ok(Then::Play), "ab[c]".to_string()), "the current one starts again");
    assert_eq!((queue.jump(0), line(&queue)), (Ok(Then::Play), "[a]bc".to_string()));
    assert_eq!((queue.jump(3), line(&queue)), (Err("That song is not in the queue.".to_string()), "[a]bc".to_string()));
    assert_eq!(Queue::new().jump(0), Err("That song is not in the queue.".to_string()));
}

#[test]
fn taking_a_song_out_keeps_the_current_one_current() {
    let mut queue = playing("abcd", 2);
    assert_eq!((queue.remove(0), line(&queue)), (Ok(Then::Stay), "b[c]d".to_string()), "one before it");
    assert_eq!((queue.remove(2), line(&queue)), (Ok(Then::Stay), "b[c]".to_string()), "one after it");
    assert_eq!((queue.remove(2), line(&queue)), (Err("That song is not in the queue.".to_string()), "b[c]".to_string()));
    // With nothing current, nothing starts.
    let mut queue = Queue::new();
    queue.add(&songs("ab"), false).unwrap();
    assert_eq!((queue.remove(0), line(&queue), queue.at()), (Ok(Then::Stay), "b".to_string(), None));
}

#[test]
fn taking_the_current_song_out_plays_the_one_after_it() {
    let mut queue = playing("abc", 1);
    assert_eq!((queue.remove(1), line(&queue)), (Ok(Then::Play), "a[c]".to_string()));
    // The last one: a stop, and no song is current.
    assert_eq!((queue.remove(1), line(&queue), queue.at()), (Ok(Then::Stop), "a".to_string(), None));
    // The last one when all repeat: the first plays.
    let mut queue = playing("abc", 2);
    queue.repeat("all").unwrap();
    assert_eq!((queue.remove(2), line(&queue)), (Ok(Then::Play), "[a]b".to_string()));
    // The only one: a stop, whatever repeats.
    let mut queue = playing("a", 0);
    queue.repeat("all").unwrap();
    assert_eq!((queue.remove(0), queue.told(Then::Stop)), (Ok(Then::Stop), empty("all", "stop")));
    // The first one: the second takes its place and plays.
    let mut queue = playing("abc", 0);
    assert_eq!((queue.remove(0), line(&queue)), (Ok(Then::Play), "[b]c".to_string()));
}

#[test]
fn clearing_empties_the_queue_and_stops_the_sound() {
    let mut queue = playing("abc", 1);
    queue.repeat("one").unwrap();
    assert_eq!(queue.clear(), Then::Stop);
    assert_eq!(queue.told(Then::Stop), empty("one", "stop"), "how it repeats is kept");
    assert_eq!(Queue::new().clear(), Then::Stop);
}

#[test]
fn repeat_takes_three_words_and_no_other() {
    let mut queue = playing("ab", 0);
    for mode in ["all", "one", "off"] {
        assert_eq!(queue.repeat(mode), Ok(Then::Stay));
        assert_eq!(queue.told(Then::Stay)["repeat"], mode);
    }
    queue.repeat("one").unwrap();
    for wrong in ["", "All", "shuffle", "one "] {
        assert_eq!(queue.repeat(wrong), Err("That is not a way to repeat.".to_string()), "{wrong:?}");
    }
    assert_eq!(queue.told(Then::Stay)["repeat"], "one", "a wrong word changes nothing");
}

#[test]
fn the_queue_holds_so_many_songs_and_no_more() {
    let many = |count: usize| -> Value { (0..count).map(|n| json!({"id": format!("s-{n}")})).collect() };
    let mut queue = Queue::new();
    assert_eq!(queue.play(&many(MOST + 1), 0), Err("The queue is full. It holds 10,000 songs.".to_string()));
    assert!(queue.is_empty());
    assert_eq!(queue.play(&many(MOST), MOST - 1), Ok(Then::Play));
    assert_eq!((queue.len(), queue.at()), (MOST, Some(MOST - 1)));
    for next in [true, false] {
        assert_eq!(queue.add(&many(1), next), Err("The queue is full. It holds 10,000 songs.".to_string()));
    }
    assert_eq!(queue.len(), MOST);
    // Room for exactly one more is room.
    queue.remove(0).unwrap();
    assert_eq!(queue.add(&many(1), false), Ok(Then::Stay));
    assert_eq!(queue.add(&many(1), false), Err("The queue is full. It holds 10,000 songs.".to_string()));
    assert_eq!((queue.len(), queue.at()), (MOST, Some(MOST - 2)));
}

#[test]
fn the_song_that_plays_after_the_current_one_is_named_without_changing_the_queue() {
    let id = |queue: &Queue| queue.after().map(|song| song["id"].as_str().unwrap().to_string());
    // Nothing lined up, and nothing current.
    assert_eq!(id(&Queue::new()), None);

    let mut queue = playing("abc", 0);
    let before = queue.clone();
    assert_eq!(id(&queue).as_deref(), Some("s-b"));
    assert_eq!(queue, before, "asking changes nothing");
    assert_eq!(queue.jump(1), Ok(Then::Play));
    assert_eq!(id(&queue).as_deref(), Some("s-c"));
    // After the last song the sound stops, unless all repeat: then the first follows.
    assert_eq!(queue.jump(2), Ok(Then::Play));
    assert_eq!(id(&queue), None);
    queue.repeat("all").unwrap();
    assert_eq!(id(&queue).as_deref(), Some("s-a"));
    assert_eq!(queue.jump(0), Ok(Then::Play));
    assert_eq!(id(&queue).as_deref(), Some("s-b"));
    // One song repeating is followed by itself, which is no other song.
    queue.repeat("one").unwrap();
    assert_eq!(id(&queue), None);
    // It is what `ended` goes to, each time.
    for (names, mode) in [("abc", "off"), ("abc", "all"), ("a", "off"), ("a", "all"), ("ab", "one")] {
        for at in 0..names.len() {
            let mut queue = playing(names, at);
            queue.repeat(mode).unwrap();
            let said = id(&queue);
            let was = queue.current().unwrap()["id"].clone();
            let then = queue.ended();
            let now = queue.current().map(|song| song["id"].clone());
            match said {
                Some(next) => assert_eq!((then, now), (Then::Play, Some(json!(next))), "{names} at {at}, repeat {mode}"),
                None => assert!(then == Then::Stop || now == Some(was), "{names} at {at}, repeat {mode}: it stops, or the same song plays again"),
            }
        }
    }
    // A queue of one song with all repeating: the same song follows, which is no other song.
    let mut alone = playing("a", 0);
    alone.repeat("all").unwrap();
    assert_eq!(id(&alone), None);
    // A current song that was taken out with nothing to follow: nothing is current, nothing follows.
    let mut emptied = playing("ab", 1);
    emptied.remove(1).unwrap();
    assert_eq!((emptied.at(), id(&emptied)), (None, None));
}

/// Sixty songs as a page hands them over: thirty of one kind and thirty of another, turn about, six
/// artists to a kind.
fn two_kinds() -> Value {
    (0..60)
        .map(|n| {
            let (kind, bpm, genre) = if n % 2 == 0 { ("house", 122, "House") } else { ("polka", 85, "Polka") };
            json!({"id": format!("{kind}{n}"), "title": format!("{kind} {n}"), "artist": format!("{kind} artist {}", n % 12), "bpm": bpm, "genres": [genre]})
        })
        .collect()
}

/// The ids of the queue's songs, in order.
fn ids(queue: &Queue) -> Vec<String> {
    queue.told(Then::Stay)["songs"].as_array().unwrap().iter().map(|song| song["id"].as_str().unwrap().to_string()).collect()
}

/// How often a song of one kind is followed by a song of the other.
fn turns(ids: &[String]) -> usize {
    ids.windows(2).filter(|pair| pair[0].starts_with("house") != pair[1].starts_with("house")).count()
}

#[test]
fn a_song_keeps_its_tempo_and_genres_when_the_page_knows_them() {
    let mut queue = Queue::new();
    let given = json!([
        {"id": "a", "title": "a", "bpm": 120, "genres": ["House", "Deep House"]},
        {"id": "b", "title": "b"},
        {"id": "c", "title": "c", "bpm": 0, "genres": []},
        {"id": "d", "title": "d", "bpm": "fast", "genres": "House"},
        {"id": "e", "title": "e", "bpm": 5000, "genres": ["", 7, "x".repeat(101), "Ok"]},
        {"id": "f", "title": "f", "genres": (0..30).map(|n| format!("g{n}")).collect::<Vec<_>>()},
    ]);
    queue.play(&given, 0).unwrap();
    let told = queue.told(Then::Stay);
    let song = |at: usize| told["songs"][at].clone();
    assert_eq!((song(0)["bpm"].clone(), song(0)["genres"].clone()), (json!(120), json!(["House", "Deep House"])));
    // What is not known, or is not a tempo or a list of names, is left out.
    for at in 1..=3 {
        assert!(song(at).get("bpm").is_none() && song(at).get("genres").is_none(), "{}", song(at));
    }
    assert_eq!((song(4).get("bpm"), song(4)["genres"].clone()), (None, json!(["Ok"])));
    assert_eq!(song(5)["genres"].as_array().unwrap().len(), 20);
}

#[test]
fn with_a_fit_set_shuffle_keeps_songs_that_go_together_near_each_other() {
    let (mut smart, mut plain) = (0, 0);
    for seed in 1..=20 {
        let mut queue = Queue::new();
        queue.play(&two_kinds(), 0).unwrap();
        let mut by_chance = queue.clone();
        queue.set_fit(100);
        assert_eq!(queue.fit(), 100);
        assert_eq!(queue.shuffle(true, seed * 7_777), Then::Stay);
        by_chance.shuffle(true, seed * 7_777);
        let order = ids(&queue);
        assert_eq!(order[0], "house0", "the current song goes first and stays current");
        assert_eq!(queue.at(), Some(0));
        let mut all = order.clone();
        all.sort();
        let mut given = ids(&by_chance);
        given.sort();
        assert_eq!(all, given, "every song is still there, once");
        smart += turns(&order);
        plain += turns(&ids(&by_chance));
    }
    // By chance alone the kind changes at about every other song: some 30 times in 59. With the fit at
    // full it changes a few times in a whole queue.
    assert!(plain > 20 * 22, "{plain}");
    assert!(smart < 20 * 8, "{smart}");
}

#[test]
fn a_fit_of_nothing_shuffles_by_chance_alone_as_before() {
    let mut queue = Queue::new();
    queue.play(&two_kinds(), 0).unwrap();
    let mut set = queue.clone();
    set.set_fit(0);
    queue.shuffle(true, 5);
    set.shuffle(true, 5);
    assert_eq!(ids(&queue), ids(&set));
    // Over 100 is 100.
    set.set_fit(500);
    assert_eq!(set.fit(), 100);
}

#[test]
fn smart_shuffle_does_not_play_one_artist_twice_running_where_it_can_be_helped() {
    // Thirty songs that all go together, by three artists.
    let songs: Value = (0..30).map(|n| json!({"id": format!("s{n}"), "title": format!("s {n}"), "artist": format!("artist {}", n % 3), "bpm": 120, "genres": ["House"]})).collect();
    let artist_of = |queue: &Queue| -> Vec<String> { queue.told(Then::Stay)["songs"].as_array().unwrap().iter().map(|song| song["artist"].as_str().unwrap().to_string()).collect() };
    let (mut smart, mut plain) = (0, 0);
    for seed in 1..=20 {
        let mut queue = Queue::new();
        queue.play(&songs, 0).unwrap();
        let mut by_chance = queue.clone();
        queue.set_fit(60);
        queue.shuffle(true, seed * 31);
        by_chance.shuffle(true, seed * 31);
        smart += artist_of(&queue).windows(2).filter(|pair| pair[0] == pair[1]).count();
        plain += artist_of(&by_chance).windows(2).filter(|pair| pair[0] == pair[1]).count();
    }
    // By chance about a third of the 29 pairs are one artist twice. Smart, only the end of a queue can be,
    // when one artist's songs are all that is left.
    assert!(plain > 20 * 5, "{plain}");
    assert!(smart <= 20, "{smart}");
}

#[test]
fn smart_shuffle_takes_songs_nothing_is_known_of_and_goes_back_to_the_order_they_were_lined_up_in() {
    let mut queue = playing("abcdefghij", 3);
    queue.set_fit(80);
    queue.shuffle(true, 7);
    assert!(line(&queue).starts_with("[d]"));
    assert_eq!(sorted(&order(&queue)), "abcdefghij");
    assert_ne!(order(&queue), "dabcefghij");
    // The same seed, the same order. Another seed, another.
    let (mut same, mut other) = (playing("abcdefghij", 3), playing("abcdefghij", 3));
    same.set_fit(80);
    other.set_fit(80);
    same.shuffle(true, 7);
    other.shuffle(true, 8);
    assert_eq!(line(&same), line(&queue));
    assert_ne!(line(&other), line(&queue));
    queue.shuffle(false, 0);
    assert_eq!(line(&queue), "abc[d]efghij");
    // A list played while it is on starts with the song pressed.
    queue.shuffle(true, 9);
    queue.play(&two_kinds(), 5).unwrap();
    assert_eq!((ids(&queue)[0].as_str(), queue.at(), queue.len()), ("polka5", Some(0), 60));
    // Nothing lined up, or one song: nothing to do, and no harm.
    let mut empty = Queue::new();
    empty.set_fit(80);
    empty.shuffle(true, 3);
    assert!(empty.is_empty() && empty.is_shuffled());
}

#[test]
fn the_songs_keys_count_in_a_smart_shuffle_once_they_are_given() {
    // Forty songs alike in all but the key: twenty in A minor, twenty a long way off in E flat minor.
    let songs: Value = (0..40).map(|n| json!({"id": format!("{}{n}", if n % 2 == 0 { "near" } else { "far" }), "title": format!("t{n}"), "artist": format!("artist {n}"), "bpm": 120, "genres": ["House"]})).collect();
    let keys: std::collections::BTreeMap<String, String> = (0..40).map(|n| if n % 2 == 0 { (format!("near{n}"), "Am 8A".to_string()) } else { (format!("far{n}"), "Ebm 2A".to_string()) }).collect();
    let changes = |ids: &[String]| ids.windows(2).filter(|pair| pair[0].starts_with("near") != pair[1].starts_with("near")).count();
    let (mut with, mut without) = (0, 0);
    for seed in 1..=20 {
        let mut queue = Queue::new();
        queue.play(&songs, 0).unwrap();
        queue.set_fit(100);
        let mut keyed = queue.clone();
        assert!(!keyed.has_keys());
        keyed.set_keys(keys.clone());
        assert!(keyed.has_keys());
        queue.shuffle(true, seed * 911);
        keyed.shuffle(true, seed * 911);
        without += changes(&ids(&queue));
        with += changes(&ids(&keyed));
    }
    // The key counts half as much as the tempo or the genres, so it leans the order and does not rule it:
    // the key changes clearly less often, not never.
    assert!(with * 4 < without * 3, "{with} with keys, {without} without");
}

#[test]
fn a_full_queue_is_mixed_smartly_with_every_song_kept() {
    let songs: Value = (0..MOST).map(|n| json!({"id": format!("s{n}"), "title": format!("s{n}"), "artist": format!("artist {}", n % 400), "bpm": 60 + n % 120, "genres": [format!("genre {}", n % 9), "Other"]})).collect();
    let mut queue = Queue::new();
    queue.play(&songs, 4_321).unwrap();
    queue.set_fit(70);
    let started = std::time::Instant::now();
    queue.shuffle(true, 12_345);
    // A press on Shuffle must not be felt, also in a build that is not tuned for speed.
    eprintln!("smart shuffle of {MOST}: {:?}", started.elapsed());
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
    let mut all = ids(&queue);
    assert_eq!((all[0].as_str(), queue.at()), ("s4321", Some(0)));
    all.sort();
    all.dedup();
    assert_eq!(all.len(), MOST);
    queue.shuffle(false, 0);
    assert_eq!((ids(&queue)[4_321].as_str(), queue.at()), ("s4321", Some(4_321)));
}

#[test]
fn a_queue_written_down_comes_back_as_it_was() {
    use audio_probe::queue::kept;
    let mut queue = Queue::new();
    queue.play(&two_kinds(), 7).unwrap();
    queue.add(&json!([{"id": "auto1", "title": "auto 1", "auto": true}]), false).unwrap();
    queue.repeat("all").unwrap();
    queue.next();
    let text = queue.keep("https://music.example joey");
    let back = kept(&text, "https://music.example joey").unwrap();
    assert_eq!(back.told(Then::Stay), queue.told(Then::Stay));
    assert_eq!((back.at(), back.len(), back.is_shuffled()), (Some(8), 61, false));
    // The tempo, the genres and autoplay's mark come back with the songs.
    let told = back.told(Then::Stay);
    assert_eq!((told["songs"][0]["bpm"].clone(), told["songs"][60]["auto"].clone(), told["repeat"].clone()), (json!(122), json!(true), json!("all")));
    assert_eq!(back.standing(), queue.standing());
    // It goes on as the first would have: the next song lined up gets a number nobody has.
    let (mut one, mut other) = (queue.clone(), back);
    for queue in [&mut one, &mut other] {
        queue.add(&songs("z"), true).unwrap();
        queue.remove(0).unwrap();
        queue.next();
    }
    assert_eq!(one.told(Then::Stay), other.told(Then::Stay));
    assert_eq!(one.stamp(), other.stamp());
}

#[test]
fn a_shuffled_queue_comes_back_shuffled_and_still_knows_the_order_to_go_back_to() {
    use audio_probe::queue::kept;
    let mut queue = playing("abcdefghij", 3);
    queue.set_fit(60);
    queue.shuffle(true, 77);
    queue.next();
    let mut back = kept(&queue.keep("me"), "me").unwrap();
    assert_eq!((line(&back), back.is_shuffled()), (line(&queue), true));
    back.shuffle(false, 0);
    queue.shuffle(false, 0);
    assert_eq!(line(&back), line(&queue));
    assert_eq!(sorted(&order(&back)), "abcdefghij");
}

#[test]
fn what_was_written_for_someone_else_or_does_not_hold_together_is_not_read() {
    use audio_probe::queue::kept;
    let queue = playing("abc", 1);
    let text = queue.keep("me");
    assert!(kept(&text, "me").is_some());
    // Another person, or another server.
    assert!(kept(&text, "you").is_none());
    // Nothing lined up is nothing to bring back.
    assert!(kept(&Queue::new().keep("me"), "me").is_none());
    assert!(kept("", "me").is_none() && kept("not a queue", "me").is_none() && kept("[]", "me").is_none());
    let broken = |change: &dyn Fn(&mut Value)| {
        let mut held: Value = serde_json::from_str(&text).unwrap();
        change(&mut held);
        kept(&held.to_string(), "me")
    };
    assert!(broken(&|_| {}).is_some());
    assert!(broken(&|held| held["shape"] = json!(99)).is_none());
    assert!(broken(&|held| held["at"] = json!(3)).is_none(), "a current song past the end");
    assert!(broken(&|held| held["at"] = json!("first")).is_none());
    assert!(broken(&|held| held["repeat"] = json!("twice")).is_none());
    assert!(broken(&|held| held["serials"] = json!([0, 1])).is_none(), "a number short");
    assert!(broken(&|held| held["serials"] = json!([0, 1, 1])).is_none(), "a number twice");
    assert!(broken(&|held| held["serials"] = json!([0, 1, u64::MAX])).is_none(), "no room for the next song");
    assert!(broken(&|held| held["songs"][1] = json!({"title": "no id"})).is_none());
    assert!(broken(&|held| held["songs"] = json!("abc")).is_none());
    // Nothing current is fine: the queue ended and its current song was taken out.
    assert_eq!(broken(&|held| held["at"] = json!(null)).unwrap().at(), None);
    // An order to go back to that names other songs is let go, and the songs stay.
    let odd = broken(&|held| held["straight"] = json!([7, 8, 9])).unwrap();
    assert_eq!((line(&odd), odd.is_shuffled()), ("a[b]c".to_string(), false));
    // A song is checked as if a page had handed it over: what a song may not hold is not kept.
    let trimmed = broken(&|held| held["songs"][0]["password"] = json!("x")).unwrap();
    assert!(trimmed.told(Then::Stay)["songs"][0].get("password").is_none());
}

#[test]
fn the_standing_moves_with_every_change_that_is_worth_writing_down() {
    let mut queue = playing("abcd", 0);
    let mut seen = vec![queue.standing()];
    let mut moved = |queue: &Queue, what: &str| {
        assert!(!seen.contains(&queue.standing()), "{what}");
        seen.push(queue.standing());
    };
    queue.next();
    moved(&queue, "another song is current");
    queue.add(&songs("e"), false).unwrap();
    moved(&queue, "a song came in");
    queue.remove(0).unwrap();
    moved(&queue, "a song went out");
    // Back to how it stood is back to the same number: nothing to write.
    let with = queue.standing();
    queue.add(&songs("f"), false).unwrap();
    queue.remove(queue.len() - 1).unwrap();
    assert_eq!(queue.standing(), with);
    queue.repeat("one").unwrap();
    moved(&queue, "it repeats");
    queue.shuffle(true, 5);
    moved(&queue, "it is shuffled");
    // Asking leaves it where it was.
    let before = queue.standing();
    queue.told(Then::Stay);
    queue.follows();
    assert_eq!(queue.standing(), before);
}

mod on_disk {
    use super::*;
    use audio_probe::queue::SavedQueue;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!("atlas-queue-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&path).unwrap();
            Folder(path)
        }

        fn open(&self, who: &str) -> (SavedQueue, Mutex<Queue>) {
            let saved = SavedQueue::default();
            let queue = Mutex::new(Queue::new());
            saved.sign_in(&self.0, who.to_owned(), &queue);
            (saved, queue)
        }

        fn read(&self, who: &str) -> String {
            line(&self.open(who).1.into_inner().unwrap())
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn quit_saves_progress_between_ticks_and_another_occurrence_starts_fresh() {
        let folder = Folder::new();
        let (saved, queue) = folder.open("me");
        queue.lock().unwrap().play(&json!([{"id":"a","seconds":120},{"id":"a","seconds":120}]), 0).unwrap();
        saved.tick(&queue).unwrap();
        let serial = queue.lock().unwrap().told(Then::Stay)["serial"].as_u64().unwrap();
        queue.lock().unwrap().progress("a", serial, 8);
        saved.save(&queue).unwrap();
        let (saved, queue) = folder.open("me");
        let mut q = queue.lock().unwrap();
        assert_eq!(q.told(Then::Stay)["position"], 8);
        q.shuffle(true, 33);
        assert_eq!(q.told(Then::Stay)["position"], 8);
        q.next();
        q.progress("a", serial, 30);
        assert_eq!(q.told(Then::Stay)["position"], 0);
        q.clear();
        drop(q);
        saved.save(&queue).unwrap();
        assert!(folder.open("me").1.lock().unwrap().is_empty());
    }

    #[test]
    fn each_server_and_user_keeps_its_own_queue_even_when_their_standings_match() {
        let folder = Folder::new();
        let legacy = folder.0.join("queue.json");
        let original = playing("ab", 1).keep("server one");
        fs::write(&legacy, &original).unwrap();
        let (saved, queue) = folder.open("server two");
        assert!(queue.lock().unwrap().is_empty());
        saved.save(&queue).unwrap();
        assert!(!folder.0.join("queues").exists());
        queue.lock().unwrap().play(&songs("cd"), 1).unwrap();
        saved.save(&queue).unwrap();
        saved.sign_in(&folder.0, "other two".into(), &queue);
        assert!(queue.lock().unwrap().is_empty());
        queue.lock().unwrap().play(&songs("ef"), 1).unwrap();
        saved.save(&queue).unwrap();
        saved.sign_in(&folder.0, "server one".into(), &queue);
        assert_eq!(line(&queue.lock().unwrap()), "a[b]");
        queue.lock().unwrap().clear();
        saved.save(&queue).unwrap();
        assert_eq!(folder.read("server one"), "", "clear must override the old file");
        assert_eq!(folder.read("server two"), "c[d]");
        assert_eq!(folder.read("other two"), "e[f]");
        assert_eq!(fs::read_to_string(legacy).unwrap(), original);
    }

    #[test]
    fn damaged_original_is_untouched_on_sign_in_and_after_a_real_change() {
        let folder = Folder::new();
        let legacy = folder.0.join("queue.json");
        fs::write(&legacy, "{broken").unwrap();
        let (saved, queue) = folder.open("me");
        assert!(queue.lock().unwrap().is_empty());
        saved.save(&queue).unwrap();
        assert!(!folder.0.join("queues").exists());
        queue.lock().unwrap().play(&songs("a"), 0).unwrap();
        saved.save(&queue).unwrap();
        assert_eq!(folder.read("me"), "[a]");
        assert_eq!(fs::read_to_string(legacy).unwrap(), "{broken");
    }

    #[test]
    fn a_damaged_personal_file_is_preserved_and_never_revives_an_older_queue() {
        let folder = Folder::new();
        fs::write(folder.0.join("queue.json"), playing("ab", 0).keep("me")).unwrap();
        let dir = folder.0.join("queues");
        fs::create_dir(&dir).unwrap();
        let file = dir.join(format!("{}.json", audio_probe::kept::key("me")));
        fs::write(&file, [0xff, 0]).unwrap();
        fs::write(file.with_extension("json.damaged-1"), "earlier").unwrap();
        let (saved, queue) = folder.open("me");
        assert!(queue.lock().unwrap().is_empty());
        saved.save(&queue).unwrap();
        assert_eq!(fs::read(&file).unwrap(), [0xff, 0]);
        queue.lock().unwrap().play(&songs("c"), 0).unwrap();
        saved.save(&queue).unwrap();
        assert_eq!(folder.read("me"), "[c]");
        assert_eq!(fs::read_to_string(file.with_extension("json.damaged-1")).unwrap(), "earlier");
        assert_eq!(fs::read(file.with_extension("json.damaged-2")).unwrap(), [0xff, 0]);
    }

    #[test]
    fn a_reload_keeps_unsaved_changes_and_a_failed_write_is_retried() {
        let folder = Folder::new();
        let (saved, queue) = folder.open("me");
        queue.lock().unwrap().play(&songs("abc"), 1).unwrap();
        saved.sign_in(&folder.0, "me".into(), &queue);
        assert_eq!(line(&queue.lock().unwrap()), "a[b]c");
        let blocked = folder.0.join("queues");
        fs::write(&blocked, "in the way").unwrap();
        assert!(saved.save(&queue).is_err());
        fs::remove_file(blocked).unwrap();
        saved.save(&queue).unwrap();
        assert_eq!(folder.read("me"), "a[b]c");
    }
}

/// A queue of songs with their album, disc and track, the first one playing.
fn off_albums(songs: &[(&str, &str, u64, u64)]) -> Queue {
    let songs: Vec<Value> = songs.iter().map(|(id, album, disc, track)| json!({"id": id, "title": id, "artist": "somebody", "album_id": album, "disc": disc, "track": track, "bpm": 120})).collect();
    let mut queue = Queue::new();
    queue.play(&json!(songs), 0).unwrap();
    queue
}

#[test]
fn what_a_song_is_mixed_into_is_what_follows_it_unless_the_two_belong_together() {
    let mut queue = off_albums(&[("a", "one", 1, 4), ("b", "two", 1, 5), ("c", "two", 1, 6), ("d", "two", 1, 9), ("e", "three", 1, 12), ("f", "three", 2, 1), ("f", "three", 2, 1)]);
    let into = |queue: &Queue, now: &str| queue.mixes_into(now).map(|(id, _)| id);
    assert_eq!(into(&queue, "a"), None, "songs are not mixed until that is switched on");
    queue.set_mixed(true);
    queue.set_keys(BTreeMap::from([("a".to_string(), "Am 8A".to_string()), ("b".to_string(), "C 8B".to_string())]));
    let (next, (one, other)) = queue.mixes_into("a").unwrap();
    assert_eq!((next.as_str(), one.bpm, other.bpm, one.key, other.key), ("b", Some(120.0), Some(120.0), Key::read("Am"), Key::read("C")));
    assert_eq!(into(&queue, "b"), None, "only the current song has one that follows it");
    // The songs of the album one after the other: b, c, then d which stands further on, then the next disc.
    let mut all = Vec::new();
    for now in ["b", "c", "d", "e", "f"] {
        queue.ended();
        assert_eq!(queue.told(Then::Stay)["mix"] == "joined", queue.joined());
        all.push((now, into(&queue, now), queue.joined()));
    }
    let some = |id: &str| Some(id.to_string());
    assert_eq!(all, [("b", None, true), ("c", some("d"), false), ("d", some("e"), false), ("e", None, true), ("f", None, false)]);
    let says = |queue: &Queue| queue.told(Then::Stay)["mix"].clone();
    // Nothing follows, one song repeats, all of them do, and the sleep timer.
    queue.ended();
    assert_eq!((into(&queue, "f"), says(&queue)), (None, json!("none")));
    queue.repeat("all").unwrap();
    assert_eq!((into(&queue, "f"), says(&queue)), (some("a"), json!("next")));
    queue.sleep(Some(0), 0).unwrap();
    assert_eq!(into(&queue, "f"), None);
    queue.sleep(None, 0).unwrap();
    queue.repeat("one").unwrap();
    assert_eq!(into(&queue, "f"), None);
}

#[test]
fn while_songs_are_mixed_a_shuffle_has_more_of_them_in_a_row_that_can_be() {
    let names = ["C", "G", "D", "A", "E", "B", "F#", "C#", "G#", "D#", "A#", "F"];
    let songs: Vec<Value> = (0..400).map(|n| json!({"id": format!("s{n}"), "title": format!("{n}"), "artist": format!("artist {}", n % 90), "bpm": 80 + n * 37 % 90, "genres": [(["Rock", "Hip-Hop", "House"][n % 3])]})).collect();
    let keys: BTreeMap<String, String> = (0..400).map(|n| (format!("s{n}"), format!("{} 1A", names[n * 7 % 12]))).collect();
    let mixing = |mixed: bool| {
        let mut queue = Queue::new();
        queue.set_fit(70);
        queue.set_keys(keys.clone());
        queue.set_mixed(mixed);
        queue.play(&json!(songs), 0).unwrap();
        queue.shuffle(true, 99);
        assert_eq!(queue.songs().len(), 400);
        let known: Vec<Facts> = queue.songs().iter().map(|song| Facts { bpm: song["bpm"].as_f64(), genres: Vec::new(), key: Key::read(keys[song["id"].as_str().unwrap()].split(' ').next().unwrap()) }).collect();
        let genre = |song: &Value| song["genres"][0].clone();
        let alike = queue.songs().windows(2).filter(|two| genre(&two[0]) == genre(&two[1])).count();
        (known.windows(2).filter(|two| smart::mixes(&two[0], &two[1])).count(), alike)
    };
    let ((without, _), (with, alike)) = (mixing(false), mixing(true));
    assert!(with > 200 && with > without * 3, "{with} pairs that mix, {without} without");
    // And the genres hold together still: by chance it would be a third.
    assert!(alike > 200, "{alike} of the same genre in a row");
}

#[test]
fn the_longest_queue_is_shuffled_to_mix_in_no_time() {
    let songs: Value = (0..MOST).map(|n| json!({"id": format!("s{n}"), "title": format!("s{n}"), "artist": format!("artist {}", n % 400), "bpm": 60 + n % 120, "genres": [format!("genre {}", n % 9), "Other"]})).collect();
    let mut queue = Queue::new();
    queue.set_fit(70);
    queue.set_mixed(true);
    queue.set_keys((0..MOST).map(|n| (format!("s{n}"), ["Am 8A", "C 8B", "F#m 11A", "G 9B"][n % 4].to_string())).collect());
    queue.play(&songs, 0).unwrap();
    let began = std::time::Instant::now();
    queue.shuffle(true, 5);
    let took = began.elapsed();
    eprintln!("a shuffle of {MOST} to mix: {took:?}");
    // The engine asks the queue what comes next, and has two seconds of sound at a time.
    assert!(took < std::time::Duration::from_secs(2), "{took:?}");
}
