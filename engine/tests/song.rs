//! One song in what was listened to: its count and its weeks against History's own page, what comes right after it, and
//! what is said when there is little or nothing to say. Against a pretend Navidrome and Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use audio_probe::days::{Zone, date, day, weekday};
use audio_probe::history::{History, Question, Song};
use audio_probe::listens::Listens;
use audio_probe::subsonic::Server;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        Folder(std::env::temp_dir().join(format!("atlas-song-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))))
    }

    fn opened(&self) -> History {
        let history = History::default();
        history.open(self.0.clone());
        history
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// New York, whose clocks change in March and in November.
fn zone() -> Zone {
    let sunday = |year, month, nth: i64| {
        let first = day(year, month, 1);
        first + (7 - weekday(first)) % 7 + (nth - 1) * 7
    };
    Zone::new((2017..2028).flat_map(|year| [(sunday(year, 2, 2) * 86_400 + 7 * 3600, -240), (sunday(year, 10, 1) * 86_400 + 6 * 3600, -300)]).collect())
}

/// A time where the page is.
fn at(year: i64, month: i64, of_month: i64, hour: i64, minute: i64) -> i64 {
    zone().at(day(year, month - 1, of_month), hour * 60 + minute)
}

fn now() -> i64 {
    at(2026, 12, 23, 15, 0)
}

/// So many songs of 200 seconds, eight on an album and four albums to an artist, and as many again that are not in the
/// library when `outside` says so. Their titles are found by a search for no other: "Song 0007 here", "Song 0007 there".
fn list(listens: &[(i64, i64)], songs: usize, outside: usize) -> Value {
    let mut before = 0;
    json!({
        "v": 1, "dt": listens.iter().map(|(time, _)| time - std::mem::replace(&mut before, *time)).collect::<Vec<_>>(), "s": listens.iter().map(|(_, row)| row).collect::<Vec<_>>(),
        "songs": (0..songs).map(|n| json!([format!("s-{n}"), format!("Song {n:04} here"), "", n / 8, n / 32, 200, ""])).collect::<Vec<_>>(),
        "albums": (0..songs.div_ceil(8)).map(|n| json!([format!("al-{n}"), format!("Album {n}"), format!("Artist {}", n / 4), 2000, 0, ""])).collect::<Vec<_>>(),
        "artists": (0..songs.div_ceil(32)).map(|n| json!([format!("mb-{n}"), format!("Artist {n}"), ""])).collect::<Vec<_>>(),
        "outside": (0..outside).map(|n| json!([format!("Song {n:04} there"), format!("Stranger {}", n % 40), format!("Elsewhere {}", n % 90)])).collect::<Vec<_>>(),
        "families": [["Rock", "#ff0000"]], "own": [songs],
    })
}

struct Nas {
    is: FakeNavidrome,
    up: Arc<AtomicBool>,
}

fn nas(list: Value) -> Nas {
    let (body, up) = (list.to_string(), Arc::new(AtomicBool::new(true)));
    let is_up = up.clone();
    let is = FakeNavidrome::start(move |call: &Call| match call.path.as_str() {
        _ if !is_up.load(Ordering::SeqCst) => Reply::page(502, "text/plain", b"away"),
        "/atlas/api/listens" if call.param("by").is_some() => {
            let mut reply = Reply::page(200, "application/json", body.as_bytes());
            reply.more.push(("ETag", "\"past-1\"".to_string()));
            reply
        }
        _ => Reply::ok(""),
    });
    Nas { is, up }
}

fn sign_in(nas: &Nas) -> Server {
    Server::new(&nas.is.base, "joey-test", "zebra-7").unwrap()
}

/// The `n`th song of the library, as the queue has it.
fn here(n: i64) -> Song {
    Song { id: format!("s-{n}"), title: format!("Song {n:04} here"), artist: format!("Artist {}", n / 32), album: format!("Album {}", n / 8) }
}

/// What is said about a song of a small list, asked for once.
fn told(listens: &[(i64, i64)], song: &Song) -> Value {
    let (nas, folder) = (nas(list(listens, 40, 40)), Folder::new());
    folder.opened().song(&sign_in(&nas), song, now(), &zone(), None).unwrap()
}

/// Numbers that look like chance and are the same every time.
struct Chance(u64);

impl Chance {
    fn below(&mut self, many: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % many
    }
}

/// Eight years of sittings, day and night: mostly runs of an album, some of it on shuffle, some songs a few times over,
/// and one song in five not in the library.
fn years(many: usize, songs: u64, outside: u64) -> Vec<(i64, i64)> {
    let (mut chance, mut all) = (Chance(7), Vec::with_capacity(many));
    let (from, to) = (at(2018, 8, 29, 20, 0), at(2026, 12, 22, 23, 0));
    let step = (to - from) / (many as i64 / 9 + 1);
    let mut time = from;
    while all.len() < many {
        let long = 1 + chance.below(23);
        let mut song = (chance.below(songs) * chance.below(songs) / songs) as i64;
        let shuffled = chance.below(3) == 0;
        let mut when = time + chance.below(step as u64 / 2) as i64;
        for _ in 0..long.min((many - all.len()) as u64) {
            all.push((when, if chance.below(5) == 0 { -1 - chance.below(outside) as i64 } else { song }));
            when += 200 + chance.below(40) as i64;
            song = if shuffled { chance.below(songs) as i64 } else if chance.below(9) == 0 { song } else { (song + 1) % songs as i64 };
        }
        time = (time + step).max(when + 60);
    }
    assert!(all.last().unwrap().0 < now(), "none of it is still to come");
    all
}

#[test]
fn it_says_what_history_says_of_every_song() {
    let (nas, folder) = (nas(list(&years(5000, 60, 30), 60, 30)), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let ask = |typed: &str, year| Question { typed: typed.to_string(), now: now(), zone: zone(), year };
    let songs = (0..60).map(here).chain((0..30).map(|n| Song { id: String::new(), title: format!("Song {n:04} there"), artist: format!("Stranger {}", n % 40), album: String::new() }));
    let (mut weeks_seen, mut bars_seen) = (0, 0);
    for song in songs {
        let mine = history.song(&server, &song, now(), &zone(), None).unwrap();
        let typed = format!("\"{}\"", song.title);
        let page = history.page(&server, &ask(&typed, None)).unwrap();
        assert!(mine["times"].as_u64().unwrap() > 5, "{song:?} was heard");
        assert_eq!((&mine["times"], &mine["times"], &page["songs"]), (&page["listens"], &page["top"]["songs"][0]["times"], &json!(1)), "{song:?}");
        // The days of it out of History's own calendars, year by year.
        let mut days: Vec<(i64, u64)> = Vec::new();
        for year in 2018..=2026 {
            let calendar = history.page(&server, &ask(&typed, Some(year))).unwrap()["calendar"]["days"].clone();
            days.extend(calendar.as_array().unwrap().iter().enumerate().map(|(nth, many)| (day(year, 0, 1) + nth as i64, many.as_u64().unwrap())).filter(|(_, many)| *many > 0));
        }
        let (first, today) = (days[0].0, zone().of(now()).0);
        let (year, month, of_month) = date(first);
        assert_eq!(mine["first"], format!("{} {of_month}, {year}", ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][month as usize]));
        let mut weeks: HashMap<i64, u64> = HashMap::new();
        for (one, many) in &days {
            *weeks.entry(one - weekday(*one)).or_default() += many;
        }
        let (most, sunday) = weeks.iter().map(|(sunday, many)| (*many, *sunday)).max().unwrap();
        if most > 1 {
            assert_eq!(mine["week"]["times"], most, "{song:?}");
            assert!(mine["week"]["told"].as_str().unwrap().contains(&format!(" {}", date(sunday).2)) && mine["week"]["told"].as_str().unwrap().contains(&date(sunday).0.to_string()), "{} {:?}", mine["week"], date(sunday));
            weeks_seen += 1;
        }
        // Eight years are in quarters, and each bar has its own three months in it.
        let bars = mine["bars"].as_array().unwrap();
        let quarter = |one: i64| date(one).0 * 4 + date(one).1 / 3;
        if quarter(today) - quarter(first) >= 18 {
            assert_eq!(bars.len() as i64, quarter(today) - quarter(first) + 1);
            for (nth, bar) in bars.iter().enumerate() {
                let many: u64 = days.iter().filter(|(one, _)| quarter(*one) == quarter(first) + nth as i64).map(|(_, many)| many).sum();
                assert_eq!(bar["times"], many, "{song:?} {bar}");
            }
            bars_seen += 1;
        }
        assert_eq!(bars.iter().map(|bar| bar["times"].as_u64().unwrap()).sum::<u64>(), mine["times"].as_u64().unwrap());
    }
    assert!(weeks_seen > 60 && bars_seen > 60, "{weeks_seen} weeks, {bars_seen} charts");
}

#[test]
fn what_comes_next_is_what_historys_sittings_have_next() {
    let (nas, folder) = (nas(list(&years(4000, 60, 30), 60, 30)), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let ask = Question { typed: String::new(), now: now(), zone: zone(), year: None };
    let (mut after, mut from): (HashMap<String, HashMap<String, u64>>, usize) = Default::default();
    loop {
        let some = history.more(&server, &ask, from, None).unwrap()["some"].as_array().unwrap().clone();
        if some.is_empty() {
            break;
        }
        from += some.len();
        for sitting in some {
            let titles: Vec<&str> = sitting["songs"].as_array().unwrap().iter().map(|song| song["title"].as_str().unwrap()).collect();
            for two in titles.windows(2).filter(|two| two[0] != two[1]) {
                *after.entry(two[0].to_string()).or_default().entry(two[1].to_string()).or_default() += 1;
            }
        }
    }
    let mut seen = 0;
    for n in 0..60 {
        let song = here(n);
        let its = after.remove(&song.title).unwrap_or_default();
        let all: u64 = its.values().sum();
        let mut often: Vec<u64> = its.iter().filter(|(title, times)| title.ends_with("here") && **times >= 3 && **times * 10 >= all).map(|(_, times)| *times).collect();
        often.sort_unstable_by(|one, other| other.cmp(one));
        often.truncate(3);
        let next = history.song(&server, &song, now(), &zone(), None).unwrap()["next"].as_array().unwrap().clone();
        assert_eq!(next.iter().map(|one| one["times"].as_u64().unwrap()).collect::<Vec<_>>(), often, "{song:?}");
        for one in &next {
            assert_eq!(one["times"].as_u64(), its.get(one["title"].as_str().unwrap()).copied(), "{song:?}");
        }
        seen += next.len();
    }
    assert!(seen > 40, "{seen} were often next");
}

/// A song and then others, on as many evenings.
fn evenings(all: &[&[i64]]) -> Vec<(i64, i64)> {
    all.iter().enumerate().flat_map(|(evening, songs)| songs.iter().enumerate().map(move |(nth, song)| (at(2026, 1 + evening as i64 / 28, 1 + evening as i64 % 28, 20, 4 * nth as i64), *song))).collect()
}

fn next(all: &[&[i64]]) -> Vec<(String, u64)> {
    told(&evenings(all), &here(0))["next"].as_array().unwrap().iter().map(|one| (one["title"].as_str().unwrap().to_string(), one["times"].as_u64().unwrap())).collect()
}

#[test]
fn what_comes_next_is_only_told_when_it_means_something() {
    let (one, two) = (("Song 0001 here".to_string(), 3), ("Song 0002 here".to_string(), 4));
    assert_eq!(next(&[&[0, 1], &[0, 1]]), [], "twice is chance");
    assert_eq!(next(&[&[0, 1], &[0, 1], &[0, 1]]), std::slice::from_ref(&one));
    assert_eq!(next(&[&[0, 1], &[0, 2], &[0, 1], &[0, 2], &[0, 2], &[0, 1], &[0, 2]]), [two, one.clone()], "most first");
    // Three of 31 are not one in ten.
    let mut many: Vec<Vec<i64>> = (0..27).map(|n| vec![0, 5 + n % 14]).collect();
    many.extend([vec![0, 1], vec![0, 1], vec![0, 1]]);
    let is = |many: &[Vec<i64>]| next(&many.iter().map(Vec::as_slice).collect::<Vec<_>>()).contains(&one);
    assert!(is(&many), "three of thirty are");
    many.push(vec![0, 30]);
    assert!(!is(&many));
    // Played over and over it is the song itself, and the one after it counts once.
    assert_eq!(next(&[&[0, 0, 0, 0, 1], &[0, 1], &[0, 0, 1]]), std::slice::from_ref(&one));
    // What comes before it is not what comes after it, and the last of an evening has nothing after it.
    assert_eq!(next(&[&[1, 0], &[1, 0], &[1, 0], &[1, 0]]), []);
    // What is not in the library can't be played: it stands there only when nothing else does.
    assert_eq!(next(&[&[0, -1], &[0, -1], &[0, -1], &[0, -1], &[0, 1], &[0, 1], &[0, 1]]), std::slice::from_ref(&one));
    let away = told(&evenings(&[&[0, -1], &[0, -1], &[0, -1], &[0, 1]]), &here(0))["next"].clone();
    assert_eq!(away, json!([{"id": null, "title": "Song 0000 there", "artist": "Stranger 0", "album": "Elsewhere 0", "album_id": null, "times": 3}]));
    // Never more than three.
    let row: Vec<Vec<i64>> = (0..15).map(|n| vec![0, 1 + n % 5]).collect();
    assert_eq!(next(&row.iter().map(Vec::as_slice).collect::<Vec<_>>()).len(), 3);
}

#[test]
fn another_sitting_begins_where_history_says() {
    // Half an hour of silence after the song's own 200 seconds, to the second.
    let gap = |long: i64| (0..3).flat_map(|n| [(at(2026, 3, 1 + n, 20, 0), 0), (at(2026, 3, 1 + n, 20, 0) + 200 + long, 1)]).collect::<Vec<_>>();
    assert_eq!((told(&gap(1800), &here(0))["next"].as_array().unwrap().len(), told(&gap(1801), &here(0))["next"].as_array().unwrap().len()), (1, 0));
}

#[test]
fn another_copy_of_the_song_is_the_song() {
    let mut all = list(&evenings(&[&[0, 1], &[0, 1], &[0, 1], &[0, 2], &[0, 2], &[0, 2]]), 40, 0);
    all["songs"][1][1] = json!("SONG 0000 (Here)");
    let (nas, folder) = (nas(all), Folder::new());
    let next = folder.opened().song(&sign_in(&nas), &here(0), now(), &zone(), None).unwrap()["next"].clone();
    assert_eq!((next.as_array().unwrap().len(), &next[0]["title"]), (1, &json!("Song 0002 here")));
}

#[test]
fn weeks_go_over_new_year_and_over_a_change_of_clocks() {
    // A Sunday to a Saturday, with New Year in between, and one more long before.
    let new_year = [(at(2018, 10, 1, 9, 0), 0), (at(2019, 12, 29, 0, 0), 0), (at(2019, 12, 31, 23, 59), 0), (at(2020, 1, 1, 0, 1), 0), (at(2020, 1, 4, 23, 59), 0), (at(2020, 1, 5, 0, 0), 0)];
    assert_eq!(told(&new_year, &here(0))["week"], json!({"times": 4, "told": "Dec 29, 2019 – Jan 4, 2020"}));
    // The week the clocks go forward has 167 hours, the one they go back 169. An hour off would lose the ends.
    let spring = [(at(2025, 1, 1, 9, 0), 0), (at(2026, 3, 8, 0, 0), 0), (at(2026, 3, 14, 23, 59), 0), (at(2026, 3, 15, 0, 0), 0)];
    assert_eq!(told(&spring, &here(0))["week"], json!({"times": 2, "told": "Mar 8 – 14, 2026"}));
    let fall = [(at(2025, 1, 1, 9, 0), 0), (at(2026, 10, 31, 23, 59), 0), (at(2026, 11, 1, 0, 0), 0), (at(2026, 11, 7, 23, 59), 0), (at(2026, 11, 8, 0, 0), 0)];
    assert_eq!(told(&fall, &here(0))["week"], json!({"times": 2, "told": "Nov 1 – 7, 2026"}));
    // Of two weeks with as many it is the later one.
    let even = [(at(2026, 3, 9, 9, 0), 0), (at(2026, 3, 10, 9, 0), 0), (at(2026, 5, 4, 9, 0), 0), (at(2026, 5, 5, 9, 0), 0)];
    assert_eq!(told(&even, &here(0))["week"]["told"], "May 3 – 9, 2026");
}

#[test]
fn the_bars_go_from_the_first_time_until_now() {
    let bars = |listens: &[(i64, i64)]| told(listens, &here(0))["bars"].as_array().unwrap().iter().map(|bar| (bar["told"].as_str().unwrap().to_string(), bar["times"].as_u64().unwrap())).collect::<Vec<_>>();
    let few = bars(&[(at(2026, 12, 20, 9, 0), 0), (at(2026, 12, 20, 10, 0), 0), (at(2026, 12, 22, 9, 0), 0)]);
    assert_eq!(few, [("Sunday, Dec 20".to_string(), 2), ("Monday, Dec 21".to_string(), 0), ("Yesterday".to_string(), 1), ("Today".to_string(), 0)]);
    let ends = |from: (i64, i64, i64)| {
        let all = bars(&[(at(from.0, from.1, from.2, 9, 0), 0), (at(2026, 12, 22, 9, 0), 0)]);
        assert_eq!((all[0].1, all.last().unwrap().1, all.iter().map(|bar| bar.1).sum::<u64>()), (1, 1, 2));
        (all.len(), all[0].0.clone(), all.last().unwrap().0.clone())
    };
    assert_eq!(ends((2026, 6, 10)), (29, "Jun 7 – 13, 2026".into(), "Dec 20 – 26, 2026".into()));
    assert_eq!(ends((2023, 3, 9)), (46, "March 2023".into(), "December 2026".into()));
    assert_eq!(ends((2019, 3, 9)), (32, "Jan – Mar 2019".into(), "Oct – Dec 2026".into()));
    assert_eq!(ends((2010, 3, 9)), (17, "2010".into(), "2026".into()));
}

#[test]
fn little_or_nothing_is_said_when_that_is_all_there_is() {
    let once = told(&[(at(2019, 3, 9, 21, 0), 0), (at(2019, 3, 9, 21, 4), 1)], &here(0));
    assert_eq!((&once["times"], &once["first"], &once["week"], &once["bars"], &once["next"], &once["lately"], &once["until"]), (&json!(1), &json!("Mar 9, 2019"), &Value::Null, &json!([]), &json!([]), &Value::Null, &json!("Mar 9, 2019")));
    // On one day only, and in one week only: the week would say it twice.
    let day = told(&[(at(2026, 12, 23, 9, 0), 0), (at(2026, 12, 23, 10, 0), 0)], &here(0));
    assert_eq!((&day["times"], &day["first"], &day["week"], &day["bars"]), (&json!(2), &json!("Today"), &Value::Null, &json!([])));
    let week = told(&[(at(2026, 12, 21, 9, 0), 0), (at(2026, 12, 22, 10, 0), 0)], &here(0));
    assert_eq!((&week["first"], &week["week"], week["bars"].as_array().unwrap().len()), (&json!("Dec 21, 2026"), &Value::Null, 3));
    // Never, or an id that nobody knows, or none at all.
    for song in [here(39), Song { id: "gone".into(), ..Song::default() }, Song::default(), Song { title: "Song 0000 here".into(), ..Song::default() }] {
        let never = told(&[(at(2019, 3, 9, 21, 0), 0)], &song);
        assert_eq!((&never["times"], &never["first"], &never["week"], &never["bars"], &never["next"]), (&json!(0), &Value::Null, &Value::Null, &json!([]), &json!([])), "{song:?}");
    }
    let empty = told(&[], &here(0));
    assert_eq!((&empty["times"], &empty["until"]), (&json!(0), &Value::Null));
}

#[test]
fn a_song_without_an_id_is_known_by_its_names() {
    let listens = [(at(2024, 3, 9, 21, 0), 0), (at(2025, 3, 9, 21, 0), 0), (at(2025, 3, 9, 22, 0), 0), (at(2026, 3, 9, 21, 0), 1), (at(2026, 4, 9, 21, 0), -1), (at(2026, 4, 9, 22, 0), -1)];
    let mut all = list(&listens, 40, 1);
    // Atlas could not find these two in Navidrome. They are the same song on two albums.
    for (row, album) in [(0, 0), (1, 1)] {
        all["songs"][row] = json!(["", "Undertow", "Artist 0 feat. Kit", album, 0, 200, ""]);
    }
    let (nas, folder) = (nas(all), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let times = |id: &str, title: &str, artist: &str, album: &str| history.song(&server, &Song { id: id.into(), title: title.into(), artist: artist.into(), album: album.into() }, now(), &zone(), None).unwrap()["times"].clone();
    assert_eq!(times("s-new", "Undertow", "Artist 0", "Album 1"), 1, "the one on its album");
    assert_eq!(times("s-new", "undertow", "Artist 0 feat. Kit", "Another"), 3, "or the one heard most");
    assert_eq!(times("s-new", "Undertow", "Artist 1", "Album 1"), 0, "somebody else's is another song");
    assert_eq!(times("s-new", "Song 0000 there", "Stranger 0", ""), 2, "one that came into the library later");
    assert_eq!(times("s-2", "Undertow", "Artist 0", "Album 1"), 0, "an id that is known says which it is");
}

/// Atlas gives every listen of a song that is in the library twice to one of the two, and the other is not in its list.
#[test]
fn a_song_whose_id_is_not_in_the_list_is_known_by_its_names() {
    let evenings: Vec<Vec<i64>> = (0..40).map(|n| if n < 38 { vec![0, 1] } else { vec![2] }).collect();
    let mut all = list(&self::evenings(&evenings.iter().map(Vec::as_slice).collect::<Vec<_>>()), 40, 0);
    all["songs"][0] = json!(["s-0", "Undertow", "", 0, 0, 200, ""]);
    all["songs"][2] = json!(["s-2", "Undertow", "", 1, 0, 200, ""]);
    all["songs"][3] = json!(["s-3", "Low Tide (2011 Remaster)", "Artist 0 & Kit", 0, 0, 200, ""]);
    all["s"][0] = json!(3);
    let (nas, folder) = (nas(all), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let ask = |id: &str, title: &str, artist: &str, album: &str| history.song(&server, &Song { id: id.into(), title: title.into(), artist: artist.into(), album: album.into() }, now(), &zone(), None).unwrap();
    let times = |id: &str, title: &str, artist: &str, album: &str| ask(id, title, artist, album)["times"].clone();
    assert_eq!((times("s-0", "Undertow", "Artist 0", "Album 0"), times("s-2", "Undertow", "Artist 0", "Album 1")), (json!(37), json!(2)), "an id in the list says which it is");
    let new_file = ask("s-new", "Undertow", "Artist 0", "Album 0");
    assert_eq!((&new_file["times"], &new_file["next"][0]["times"], new_file["first"].is_string()), (&json!(37), &json!(37), true), "Navidrome gave the file another id");
    assert_eq!(times("s-new", "Undertow", "Artist 0", "Album 1"), 2, "the one on its album");
    assert_eq!(times("s-new", "Undertow", "Artist 0 feat. Kit", "Best of"), 37, "the copy on the best-of");
    // What Atlas takes for one song is one song here: it leaves such words out of a title.
    for title in ["Undertow (2011 Remaster)", "Undertow - Remastered 2011", "Undertow [Deluxe Edition]", "Undertow (feat. Kit)"] {
        assert_eq!(times("s-new", title, "Artist 0", "Best of"), 37, "{title}");
    }
    assert_eq!(times("s-new", "Low Tide", "Artist 0 & Kit", "Best of"), 1, "and the other way round, by the credit as it is written");
    for title in ["Undertow (Reprise)", "Undertow - Part Two", "Undertow Remastered", "(Remastered)"] {
        assert_eq!(times("s-new", title, "Artist 0", "Album 0"), 0, "{title} is another song");
    }
    assert_eq!(times("s-new", "Undertow", "Artist 1", "Album 0"), 0, "and so is somebody else's");
}

#[test]
fn two_copies_of_what_comes_next_are_one_song() {
    let next = |all: &[&[i64]]| {
        let mut all = list(&evenings(all), 40, 1);
        all["songs"][1] = json!(["s-1", "Half Light", "", 0, 0, 200, ""]);
        all["songs"][2] = json!(["s-2", "Half Light (Remastered)", "", 1, 0, 200, ""]);
        all["outside"][0] = json!(["Half Light", "Artist 0", ""]);
        let (nas, folder) = (nas(all), Folder::new());
        let next = folder.opened().song(&sign_in(&nas), &here(0), now(), &zone(), None).unwrap()["next"].clone();
        next.as_array().unwrap().iter().map(|one| (one["id"].as_str().unwrap_or_default().to_string(), one["times"].as_u64().unwrap())).collect::<Vec<_>>()
    };
    assert_eq!(next(&[&[0, 1], &[0, 2], &[0, 1], &[0, 2], &[0, 1], &[0, 2], &[0, 1]]), [("s-1".to_string(), 7)], "it stands there once, as the copy that came most");
    assert_eq!(next(&[&[0, 1], &[0, 2], &[0, 1], &[0, 2]]).iter().map(|one| one.1).collect::<Vec<_>>(), [4], "twice and twice is four times");
    assert_eq!(next(&[&[0, -1], &[0, -1], &[0, 2]]), [("s-2".to_string(), 3)], "and as the one that can be played");
}

#[test]
fn the_bar_with_the_best_week_in_it_says_so() {
    let best = |listens: &[(i64, i64)]| told(listens, &here(0))["bars"].as_array().unwrap().iter().filter(|bar| bar["best"] == true).map(|bar| bar["told"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // More of it in the summer, but the best week was in March.
    let mut years = vec![(at(2019, 3, 9, 9, 0), 0), (at(2020, 3, 9, 9, 0), 0), (at(2020, 3, 10, 9, 0), 0), (at(2020, 3, 11, 9, 0), 0)];
    years.extend((0..10).map(|n| (at(2021, 7, 1, 9, 0) + n * 8 * 86_400, 0)));
    assert_eq!(best(&years), ["Jan – Mar 2020"]);
    // A week that is in two of them is in both, and where bars are days it is all the days of it that had any.
    assert_eq!(best(&[(at(2018, 3, 9, 9, 0), 0), (at(2020, 3, 30, 9, 0), 0), (at(2020, 4, 1, 9, 0), 0)]), ["Jan – Mar 2020", "Apr – Jun 2020"]);
    assert_eq!(best(&[(at(2026, 12, 9, 9, 0), 0), (at(2026, 12, 14, 9, 0), 0), (at(2026, 12, 16, 9, 0), 0)]), ["Monday, Dec 14", "Wednesday, Dec 16"]);
    // With no such week there is none.
    assert!(best(&[(at(2026, 12, 21, 9, 0), 0), (at(2026, 12, 22, 10, 0), 0)]).is_empty());
}

#[test]
fn a_play_that_has_not_come_round_yet_is_known_here() {
    let (nas, folder) = (nas(list(&[(at(2026, 12, 20, 9, 0), 1)], 40, 0)), Folder::new());
    let (server, history, listens) = (sign_in(&nas), folder.opened(), Listens::new());
    let lately = |song: i64| history.song(&server, &here(song), now(), &zone(), listens.before(&here(song).id)).unwrap()["lately"].clone();
    let play = |song: i64, time: i64, seconds: f64| {
        let (number, _) = listens.started(&server, &here(song).id, time as u64 * 1000);
        listens.heard(&server, number, seconds, 200.0).unwrap()
    };
    assert!(play(0, now() - 900, 150.0));
    assert_eq!(lately(0), Value::Null, "the play that is going on is the first time");
    assert!(!play(2, now() - 700, 20.0));
    assert_eq!((lately(0), lately(2)), (json!("Today"), Value::Null), "one that was left early is no listen");
    assert!(play(0, now() - 300, 150.0));
    assert_eq!(lately(0), "Today", "the second time is not the first");
    assert!(play(1, now() - 100, 150.0));
    assert!(!play(3, now(), 1.0));
    assert_eq!(lately(1), Value::Null, "Atlas knows this one");
    // One that Navidrome could not be told of was heard all the same.
    nas.up.store(false, Ordering::SeqCst);
    let (number, _) = listens.started(&server, "s-4", now() as u64 * 1000);
    assert!(listens.heard(&server, number, 150.0, 200.0).is_err() && listens.before("s-4").is_none());
    let _ = listens.started(&server, "s-5", now() as u64 * 1000);
    assert_eq!(listens.before("s-4"), Some(now()));
    listens.forget();
    assert_eq!(listens.before("s-0"), None, "somebody else signs in");
}

#[test]
fn it_is_there_without_a_connection_once_it_was_kept() {
    let (nas, folder) = (nas(list(&[(at(2026, 12, 20, 9, 0), 0)], 40, 0)), Folder::new());
    let server = sign_in(&nas);
    let ask = |history: &History| history.song(&server, &here(0), now(), &zone(), None);
    nas.up.store(false, Ordering::SeqCst);
    while server.line().up {
        let _ = server.ping();
    }
    assert_eq!(ask(&folder.opened()).unwrap_err(), "What was listened to is not kept on this computer yet. Open this once while connected.");
    nas.up.store(true, Ordering::SeqCst);
    while !server.line().up {
        let _ = server.ping();
    }
    assert_eq!(ask(&folder.opened()).unwrap()["times"], 1);
    nas.up.store(false, Ordering::SeqCst);
    while server.line().up {
        let _ = server.ping();
    }
    let kept = ask(&folder.opened()).unwrap();
    assert_eq!((&kept["times"], &kept["until"]), (&json!(1), &json!("Dec 20, 2026")));
}

/// As many as there are in life. `cargo test --release --test song -- fast --nocapture` says how long it takes in the app.
#[test]
fn it_is_fast_with_180000_listens() {
    let (nas, folder) = (nas(list(&years(180_000, 4700, 14_000), 4700, 14_000)), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let began = Instant::now();
    history.song(&server, &here(0), now(), &zone(), None).unwrap();
    let first = began.elapsed();
    let took = |song: &Song| {
        let began = Instant::now();
        let said = history.song(&server, song, now(), &zone(), None).unwrap();
        (began.elapsed(), said["times"].as_u64().unwrap())
    };
    let (longest, most) = (0..200).map(|n| took(&here(n * 23))).fold((Duration::ZERO, 0), |all, one| (all.0.max(one.0), all.1.max(one.1)));
    let (nobody, _) = took(&Song { id: "new".into(), title: "A new song".into(), artist: "Somebody new".into(), album: "New".into() });
    println!("180,000 listens: {first:?} to get and read them, then {longest:?} at most for a song (up to {most} times), {nobody:?} for one that is not there");
    // A test build, on a NAS that may be busy: ten times this would still be before anybody looks up.
    assert!(longest < Duration::from_millis(400) && nobody < Duration::from_millis(900), "{longest:?}, {nobody:?}");
}
