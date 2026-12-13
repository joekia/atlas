//! The queue: what is lined up, what is current, and what the player is told to do after each change.

// The queue needs the JSON library, which is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

use audio_probe::queue::{AGAIN_AFTER, MOST, Queue, Then};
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

/// A queue of these songs, with the one at `at` playing.
fn playing(names: &str, at: usize) -> Queue {
    let mut queue = Queue::new();
    assert_eq!(queue.play(&songs(names), at), Ok(Then::Play));
    queue
}

#[test]
fn a_new_queue_is_empty_and_nothing_is_current() {
    let queue = Queue::new();
    assert_eq!(queue.told(Then::Stay), json!({"songs": [], "at": null, "repeat": "off", "shuffle": false, "then": "stay"}));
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
    // Signing out forgets it: the page's word again.
    queue.forget_loved();
    queue.play(&page, 0).unwrap();
    assert_eq!(loved(&queue), [false, true, true]);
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
    assert_eq!((queue.remove(0), queue.told(Then::Stop)), (Ok(Then::Stop), json!({"songs": [], "at": null, "repeat": "all", "shuffle": false, "then": "stop"})));
    // The first one: the second takes its place and plays.
    let mut queue = playing("abc", 0);
    assert_eq!((queue.remove(0), line(&queue)), (Ok(Then::Play), "[b]c".to_string()));
}

#[test]
fn clearing_empties_the_queue_and_stops_the_sound() {
    let mut queue = playing("abc", 1);
    queue.repeat("one").unwrap();
    assert_eq!(queue.clear(), Then::Stop);
    assert_eq!(queue.told(Then::Stop), json!({"songs": [], "at": null, "repeat": "one", "shuffle": false, "then": "stop"}), "how it repeats is kept");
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
