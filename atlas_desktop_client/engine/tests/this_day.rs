//! Today's date in other years: each day against History's own page for that date, the clocks, leap days and midnight, what
//! can't be played, and the day played again. Against a pretend Navidrome and Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio_probe::days::{Zone, date, day, weekday};
use audio_probe::history::{History, Question};
use audio_probe::subsonic::Server;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        Folder(std::env::temp_dir().join(format!("atlas-day-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))))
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

/// What is said of these listens at such a time.
fn told_in(listens: &[(i64, i64)], now: i64, zone: &Zone) -> Value {
    let (nas, folder) = (nas(list(listens, 100, 40)), Folder::new());
    folder.opened().this_day(&sign_in(&nas), now, zone).unwrap()
}

fn told(listens: &[(i64, i64)], now: i64) -> Value {
    told_in(listens, now, &zone())
}

/// Each year with how many listens it has.
fn years_of(told: &Value) -> Vec<(i64, u64)> {
    told["years"].as_array().unwrap().iter().map(|one| (one["year"].as_i64().unwrap(), one["listens"].as_u64().unwrap())).collect()
}

/// An album as Navidrome has it: the pretend library's songs of it.
fn album(id: &str) -> Result<Value, String> {
    let nth: i64 = id[3..].parse().unwrap();
    Ok(json!({"name": format!("Album {nth}"), "cover": format!("c-{nth}"), "tracks": (nth * 8..nth * 8 + 8).map(|n| json!({"id": format!("s-{n}"), "title": format!("Song {n:04} here")})).collect::<Vec<_>>()}))
}

fn titles(songs: &Value) -> Vec<String> {
    songs.as_array().unwrap().iter().map(|song| song["title"].as_str().unwrap().to_string()).collect()
}

/// Numbers that look like chance and are the same every time.
struct Chance(u64);

impl Chance {
    fn below(&mut self, many: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % many
    }
}

/// Nine years of sittings, day and night: mostly runs of an album, some of it on shuffle, some songs a few times over,
/// and one song in five not in the library.
fn years(many: usize, songs: u64, outside: u64) -> Vec<(i64, i64)> {
    let (mut chance, mut all) = (Chance(7), Vec::with_capacity(many));
    let (from, to) = (at(2018, 8, 29, 20, 0), at(2027, 12, 30, 23, 0));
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
    all
}

/// Asks for a date of a year, and holds every other year against what History says when that date is typed there. How many
/// days had something is handed back.
fn as_history_has_it(history: &History, server: &Server, now: i64, zone: &Zone, from: i64) -> usize {
    let mine = history.this_day(server, now, zone).unwrap();
    let (this_year, month, of_month) = date(zone.of(now).0);
    assert_eq!(mine["today"], format!("{this_year}-{:02}-{of_month:02}", month + 1));
    let mut rows = mine["years"].as_array().unwrap().iter().peekable();
    for year in (from..this_year).rev() {
        let one = day(year, month, of_month);
        if date(one) != (year, month, of_month) {
            continue;
        }
        let page = |typed: String| history.page(server, &Question { typed, now, zone: zone.clone(), year: None }).unwrap();
        let theirs = page(format!("{} {of_month} {year}", ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"][month as usize]));
        let Some(row) = rows.next_if(|row| row["year"] == year) else {
            assert_eq!(theirs["listens"], 0, "{:?} is left out", date(one));
            continue;
        };
        assert_eq!((&row["listens"], &row["day"]), (&theirs["listens"], &json!(one)), "{:?}", date(one));
        assert_eq!(page(row["date"].as_str().unwrap().to_string())["listens"], row["listens"], "a press on the year finds the same day");
        // Who it was mostly, and its covers, are the first ones on that page.
        let first = |all: &Value, what: &str, many: usize| all.as_array().unwrap().iter().filter(|one| one[what].is_string()).take(many).map(|one| one[what].clone()).collect::<Vec<_>>();
        let who = row["who"].as_array().unwrap();
        assert_eq!((who, row["others"].as_u64().unwrap()), (&first(&theirs["top"]["artists"], "name", who.len()), theirs["artists"].as_u64().unwrap() - who.len() as u64));
        assert_eq!(row["mostly"], who.len() == 1 && theirs["artists"] != 1);
        // One name alone is only told when that artist had more than all the others together.
        let most = theirs["top"]["artists"][0]["times"].as_u64().unwrap();
        assert_eq!(who.len() == 1, most * 2 > theirs["listens"].as_u64().unwrap(), "{:?}", date(one));
        assert_eq!(row["covers"].as_array().unwrap(), &first(&theirs["top"]["albums"], "id", 4));
        // Played, it is what History has under that date, in the order of time, without what is not here.
        let mut sittings = theirs["sittings"]["some"].as_array().unwrap().clone();
        assert_eq!(theirs["sittings"]["count"], sittings.len(), "all of them are on the page");
        sittings.reverse();
        let heard: Vec<String> = sittings.iter().flat_map(|one| one["songs"].as_array().unwrap()).filter(|song| song["hit"] == true && song["id"].is_string()).map(|song| song["title"].as_str().unwrap().to_string()).collect();
        assert_eq!(titles(&history.day_again(server, one, zone, false, false, &album).unwrap()), heard, "{:?}", date(one));
        assert_eq!(row["here"], heard.len());
    }
    assert!(rows.next().is_none(), "nothing else is told, and not this year");
    mine["years"].as_array().unwrap().len()
}

#[test]
fn it_says_what_history_says_of_the_same_dates() {
    let (nas, folder) = (nas(list(&years(20_000, 60, 30), 60, 30)), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let dates = (0..366).step_by(6).map(|nth| at(2028, 1, 1, (nth * 7) % 24, 30) + nth * 86_400);
    let seen: usize = dates.map(|now| as_history_has_it(&history, &server, now, &zone(), 2018)).sum();
    assert!(seen > 250, "{seen} days had something");
}

#[test]
fn a_day_is_the_day_it_was_on_the_clock_of_that_date() {
    // The clocks changed on Nov 1, 2020 and 2026, and on Mar 8, 2020 and 2026. In other years that was another day.
    let hours = |year: i64, month: i64, of_month: i64| (0..75).map(|n| (at(year, month, of_month - 1, 0, 0) + n * 3600 + 60, n % 90)).collect::<Vec<_>>();
    let fall: Vec<_> = [hours(2019, 11, 1), hours(2020, 11, 1), hours(2021, 11, 1)].concat();
    assert_eq!(years_of(&told(&fall, at(2026, 11, 1, 12, 0))), [(2021, 24), (2020, 25), (2019, 24)]);
    let spring: Vec<_> = [hours(2019, 3, 8), hours(2020, 3, 8), hours(2021, 3, 8)].concat();
    assert_eq!(years_of(&told(&spring, at(2026, 3, 8, 12, 0))), [(2021, 24), (2020, 23), (2019, 24)]);
    // Listens in July are told by July's clock, also in December: the last minute and the first.
    let summer = [(at(2025, 7, 4, 23, 59), 0), (at(2025, 7, 5, 0, 0), 1), (at(2025, 7, 5, 23, 59), 2), (at(2025, 7, 6, 0, 0), 3)];
    assert_eq!(years_of(&told(&summer, at(2026, 7, 5, 0, 0))), [(2025, 2)]);
    let winter = [(at(2025, 1, 4, 23, 59), 0), (at(2025, 1, 5, 0, 0), 1), (at(2025, 1, 5, 23, 59), 2), (at(2025, 1, 6, 0, 0), 3)];
    assert_eq!(years_of(&told(&winter, at(2026, 1, 5, 23, 59))), [(2025, 2)]);
}

#[test]
fn where_the_clocks_change_at_midnight_it_is_still_historys_day() {
    // On Oct 20, 2024 a day begins at 1:00, for there is no midnight. On Feb 18, 2024 the hour before midnight comes twice.
    let (forth, back) = (day(2024, 9, 20) * 86_400 + 3 * 3600, day(2024, 1, 18) * 86_400 + 2 * 3600);
    let zone = Zone::new(vec![(0, -120), (back, -180), (forth, -120)]);
    let listens: Vec<(i64, i64)> = [back, forth].iter().flat_map(|time| (-300..300).map(move |n| (time + n * 600 + 30, (n + 300) % 90))).collect();
    let (nas, folder) = (nas(list(&listens, 90, 0)), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let mut all = 0;
    for (month, days) in [(1, 15..21), (9, 17..23)] {
        for of_month in days {
            let now = zone.at(day(2026, month, of_month), 700);
            all += years_of(&history.this_day(&server, now, &zone).unwrap()).iter().map(|one| one.1).sum::<u64>();
            // Its sittings are longer than a page of History, so only the counts are held against each other.
            let theirs = history.page(&server, &Question { typed: format!("{}/{of_month}/2024", month + 1), now, zone: zone.clone(), year: None }).unwrap();
            assert_eq!(years_of(&history.this_day(&server, now, &zone).unwrap()).first().map_or(0, |one| one.1), theirs["listens"].as_u64().unwrap(), "{}/{of_month}", month + 1);
        }
    }
    assert_eq!(all, 1200, "each listen is on one day");
}

#[test]
fn east_of_greenwich_too_a_day_without_a_midnight_is_the_date_on_the_clock() {
    // Amman: on Mar 27, 2015 the clocks went from midnight to 1:00. A listen every half hour, each on the date the clock had.
    let forth = day(2015, 2, 26) * 86_400 + 22 * 3600;
    let zone = Zone::new(vec![(0, 120), (forth, 180)]);
    let listens: Vec<(i64, i64)> = (-200..200).map(|n| (forth + n * 1800 + 60, (n + 200) % 90)).collect();
    let (nas, folder) = (nas(list(&listens, 90, 0)), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    for of_month in 25..=29 {
        let one = day(2015, 2, of_month);
        let on_the_clock = listens.iter().filter(|(time, _)| zone.of(*time).0 == one).count() as u64;
        assert_eq!(on_the_clock, if of_month == 27 { 46 } else { 48 }, "that day has 23 hours");
        let now = zone.at(day(2026, 2, of_month), 700);
        assert_eq!(years_of(&history.this_day(&server, now, &zone).unwrap()), [(2015, on_the_clock)], "Mar {of_month}");
        let theirs = history.page(&server, &Question { typed: format!("3/{of_month}/2015"), now, zone: zone.clone(), year: None }).unwrap();
        assert_eq!(theirs["listens"], on_the_clock, "History has the same for Mar {of_month}");
    }
}

#[test]
fn february_29_is_only_in_the_years_that_had_one() {
    let around: Vec<(i64, i64)> = (2019..=2028).flat_map(|year| {
        let days = if year % 4 == 0 { vec![(2, 28), (2, 29), (3, 1)] } else { vec![(2, 28), (3, 1)] };
        days.into_iter().enumerate().map(move |(nth, (month, of_month))| (at(year, month, of_month, 20, 0), nth as i64))
    }).collect();
    assert_eq!(years_of(&told(&around, at(2028, 2, 29, 21, 0))), [(2024, 1), (2020, 1)]);
    let every: Vec<_> = (2019..2028).rev().map(|year| (year, 1)).collect();
    assert_eq!(years_of(&told(&around, at(2028, 2, 28, 21, 0))), every, "nothing of the 29th is on the 28th");
    assert_eq!(years_of(&told(&around, at(2028, 3, 1, 21, 0))), every, "nor on March 1");
    assert_eq!(years_of(&told(&around, at(2027, 2, 28, 21, 0))), every[1..]);
    assert_eq!(told(&around, at(2027, 2, 28, 23, 59))["today"], "2027-02-28");
    assert_eq!(told(&around, at(2027, 3, 1, 0, 0))["today"], "2027-03-01");
}

#[test]
fn just_after_midnight_it_is_the_new_day() {
    let listens = [(at(2024, 12, 31, 23, 0), 0), (at(2025, 1, 1, 1, 0), 1), (at(2025, 12, 31, 23, 0), 2), (at(2026, 1, 1, 0, 30), 3), (at(2026, 12, 31, 23, 0), 4), (at(2027, 1, 1, 0, 1), 5)];
    let before = told(&listens, at(2026, 12, 31, 23, 59));
    assert_eq!((&before["today"], years_of(&before)), (&json!("2026-12-31"), vec![(2025, 1), (2024, 1)]), "this year is not in it");
    let after = told(&listens, at(2027, 1, 1, 0, 2));
    assert_eq!((&after["today"], years_of(&after)), (&json!("2027-01-01"), vec![(2026, 1), (2025, 1)]));
}

#[test]
fn a_date_with_nothing_has_no_years() {
    let now = at(2026, 12, 23, 15, 0);
    assert_eq!(told(&[], now), json!({"today": "2026-12-23", "years": [], "dots": [], "behind": true}));
    let around = [(at(2025, 12, 22, 23, 59), 0), (at(2025, 12, 24, 0, 0), 0), (at(2026, 12, 23, 9, 0), 0)];
    assert_eq!(told(&around, now), json!({"today": "2026-12-23", "years": [], "dots": [{"year": 2025, "cover": null, "heard": false}], "behind": false}));
}

#[test]
fn its_cover_has_a_dot_for_every_year_since_the_first_listen() {
    // Heard from 2020 on. On this date there is something in three of the years, and in one of those nothing of it is in the library.
    let listens = [(at(2020, 3, 1, 9, 0), 0), (at(2021, 12, 23, 9, 0), 9), (at(2021, 12, 23, 9, 4), 0), (at(2021, 12, 23, 9, 8), 10), (at(2023, 12, 23, 9, 0), -1), (at(2025, 12, 23, 9, 0), 72), (at(2026, 12, 23, 9, 0), 40)];
    let dot = |year: i64, cover: Option<&str>, heard: bool| json!({"year": year, "cover": cover, "heard": heard});
    assert_eq!(told(&listens, at(2026, 12, 23, 15, 0))["dots"], json!([dot(2020, None, false), dot(2021, Some("al-1"), true), dot(2022, None, false), dot(2023, None, true), dot(2024, None, false), dot(2025, Some("al-9"), true)]));
}

#[test]
fn it_says_when_atlas_may_know_more_of_last_years_day() {
    let behind = |last: i64| told(&[(at(2020, 12, 23, 9, 0), 0), (last, 0)], at(2026, 12, 23, 15, 0))["behind"].clone();
    assert_eq!((behind(at(2025, 12, 23, 23, 59)), behind(at(2025, 12, 24, 0, 0)), behind(at(2026, 12, 20, 9, 0))), (json!(true), json!(false), json!(false)));
}

/// So many listens on Dec 23, 2022, four minutes apart from noon on, and what is said of them.
fn a_day(songs: &[i64]) -> Value {
    let told = told(&songs.iter().enumerate().map(|(nth, song)| (at(2022, 12, 23, 12, 0) + nth as i64 * 240, *song)).collect::<Vec<_>>(), at(2026, 12, 23, 15, 0));
    assert_eq!(told["years"].as_array().unwrap().len(), 1);
    told["years"][0].clone()
}

#[test]
fn it_is_told_who_it_was_mostly() {
    let who = |songs: &[i64]| {
        let one = a_day(songs);
        (one["who"].as_array().unwrap().iter().map(|name| name.as_str().unwrap().to_string()).collect::<Vec<_>>().join(", "), one["mostly"].as_bool().unwrap(), one["others"].as_u64().unwrap())
    };
    // Songs 0 to 31 are Artist 0's, the next 32 are Artist 1's, and so on.
    assert_eq!(who(&[0]), ("Artist 0".into(), false, 0));
    assert_eq!(who(&[0, 9, 0]), ("Artist 0".into(), false, 0), "all of it is not mostly");
    assert_eq!(who(&[0, 1, 2, 32, 64]), ("Artist 0".into(), true, 2));
    assert_eq!(who(&[0, 1, 32, 64]), ("Artist 0, Artist 2, Artist 1".into(), false, 0), "half of it is not mostly, and of two with as many the last goes first");
    assert_eq!(who(&[0, 32]), ("Artist 1, Artist 0".into(), false, 0), "where two are level, both are named");
    assert_eq!(who(&[0, 32, 1, 33]), ("Artist 1, Artist 0".into(), false, 0));
    assert_eq!(who(&[0, 1, 32, 64, 96]), ("Artist 0, Artist 3, Artist 2".into(), false, 1));
    // Not in the library, and nobody's name.
    assert_eq!(who(&[-1, -1, 0]), ("Stranger 0".into(), true, 1));
}

#[test]
fn what_is_not_in_the_library_counts_and_is_not_played() {
    let one = a_day(&[0, -1, 0, 40, -2, 72, 8, 8, 8, 16]);
    assert_eq!(one, json!({"day": day(2022, 11, 23), "year": 2022, "date": "dec 23 2022", "name": "Dec 23, 2022", "listens": 10, "here": 8, "songs": 5, "missing": 2, "who": ["Artist 0"], "mostly": true, "others": 4, "covers": ["al-1", "al-0", "al-2", "al-9"]}));
    let none = a_day(&[-1, -2]);
    assert_eq!((&none["listens"], &none["here"], &none["songs"], &none["missing"], &none["covers"]), (&json!(2), &json!(0), &json!(0), &json!(2), &json!([])));
    assert_eq!(a_day(&[-1, 0, -1, -1])["missing"], 1, "different songs, however often");
    // Atlas knows these two, but Navidrome's id of the one is not known, and nobody knows the album of the other.
    let mut all = list(&[(at(2022, 12, 23, 12, 0), 0), (at(2022, 12, 23, 12, 4), 1), (at(2022, 12, 23, 12, 8), 2)], 40, 1);
    (all["songs"][0][0], all["songs"][1][3]) = (json!(""), Value::Null);
    let (nas, folder) = (nas(all), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let year = &history.this_day(&server, at(2026, 12, 23, 9, 0), &zone()).unwrap()["years"][0];
    assert_eq!((&year["here"], &year["missing"]), (&json!(1), &json!(1)), "the one without an album is in the library, so nothing is missing there");
    assert_eq!(titles(&history.day_again(&server, day(2022, 11, 23), &zone(), false, false, &album).unwrap()), ["Song 0002 here"]);
    assert_eq!(titles(&history.day_again(&server, day(2022, 11, 23), &zone(), false, true, &album).unwrap()), ["Song 0000 here", "Song 0002 here"]);
}

#[test]
fn what_is_not_in_the_library_is_told_when_it_is_asked_for() {
    // Each heard again later on. The two in the middle follow each other.
    let heard: Vec<(i64, i64)> = [-1, 0, -2, -3, 40, -1, 0].into_iter().enumerate().map(|(nth, song)| (at(2022, 12, 23, 12, 0) + nth as i64 * 240, song)).collect();
    let alone = [(at(2021, 12, 23, 9, 0), -3), (at(2021, 12, 23, 9, 4), -2), (at(2021, 12, 23, 9, 8), -3)];
    let mut all = list(&[&alone[..], &heard].concat(), 100, 3);
    all["outside"][2][2] = json!("");
    let (nas, folder) = (nas(all), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let ask = |year: i64, once: bool, missing: bool| history.day_again(&server, day(year, 11, 23), &zone(), once, missing, &album).unwrap();
    let places = |songs: &Value| songs.as_array().unwrap().iter().map(|song| (song["id"].as_str().unwrap_or("-").to_string(), song["nth"].as_u64().unwrap())).collect::<Vec<_>>();
    let told = |all: &[(&str, u64)]| all.iter().map(|(id, nth)| (id.to_string(), *nth)).collect::<Vec<_>>();
    let missing = |n: usize, album: &str, nth: u64| json!({"id": null, "title": format!("Song {n:04} there"), "artist": format!("Stranger {n}"), "album": album, "nth": nth});
    // Not asked for, nothing says that there are any.
    assert_eq!(places(&ask(2022, false, false)), told(&[("s-0", 1), ("s-40", 4), ("s-0", 6)]));
    assert_eq!(places(&ask(2022, true, false)), told(&[("s-0", 1), ("s-40", 4)]));
    // In the order they were heard, as often as they were, or each once.
    let often = ask(2022, false, true);
    assert_eq!(places(&often), told(&[("-", 0), ("s-0", 1), ("-", 2), ("-", 3), ("s-40", 4), ("-", 5), ("s-0", 6)]));
    assert_eq!((&often[0], &often[2], &often[3], &often[5]), (&missing(0, "Elsewhere 0", 0), &missing(1, "Elsewhere 1", 2), &missing(2, "", 3), &missing(0, "Elsewhere 0", 5)), "no more of them than their names");
    let once = ask(2022, true, true);
    assert_eq!(places(&once), told(&[("-", 0), ("s-0", 1), ("-", 2), ("-", 3), ("s-40", 4)]));
    // The others are as they are without them.
    let ours = |songs: &Value| songs.as_array().unwrap().iter().filter(|song| !song["id"].is_null()).cloned().collect::<Vec<_>>();
    assert_eq!((json!(ours(&often)), json!(ours(&once))), (ask(2022, false, false), ask(2022, true, false)));
    // As many as the year says.
    let years = history.this_day(&server, at(2026, 12, 23, 15, 0), &zone()).unwrap()["years"].clone();
    assert_eq!((&years[0]["songs"], &years[0]["missing"], &years[1]["songs"], &years[1]["missing"]), (&json!(2), &json!(3), &json!(0), &json!(2)));
    // A day with none of it in the library: no album is asked for, so it can't go wrong either.
    let away = |_: &str| Err("No line.".to_string());
    let only = |once: bool, missing: bool| history.day_again(&server, day(2021, 11, 23), &zone(), once, missing, &away).unwrap();
    assert_eq!(only(true, false), json!([]));
    assert_eq!(only(true, true), json!([missing(2, "", 0), missing(1, "Elsewhere 1", 1)]));
    assert_eq!(only(false, true), json!([missing(2, "", 0), missing(1, "Elsewhere 1", 1), missing(2, "", 2)]));
    // Where the albums can't be had, it is said as ever: the missing ones are not passed off as the day.
    assert_eq!(history.day_again(&server, day(2022, 11, 23), &zone(), true, true, &away).unwrap_err(), "No line.");
}

#[test]
fn a_day_is_played_as_it_was_heard() {
    // Two evenings that ran over midnight. What began before it is the day before's.
    let heard = [(at(2022, 12, 22, 23, 50), 7), (at(2022, 12, 22, 23, 59), 9), (at(2022, 12, 23, 0, 3), 1), (at(2022, 12, 23, 9, 0), 40), (at(2022, 12, 23, 9, 4), -1), (at(2022, 12, 23, 9, 8), 1), (at(2022, 12, 23, 9, 12), 1), (at(2022, 12, 23, 23, 58), 80), (at(2022, 12, 24, 0, 2), 3)];
    let (nas, folder) = (nas(list(&heard, 100, 1)), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let asked = Mutex::new(Vec::new());
    let count = |id: &str| {
        asked.lock().unwrap().push(id.to_string());
        album(id)
    };
    let songs = history.day_again(&server, day(2022, 11, 23), &zone(), false, false, &count).unwrap();
    assert_eq!(songs.as_array().unwrap().iter().map(|song| (song["id"].as_str().unwrap(), song["nth"].as_u64().unwrap())).collect::<Vec<_>>(), [("s-1", 0), ("s-40", 1), ("s-1", 3), ("s-1", 4), ("s-80", 5)], "what was heard three times comes three times");
    assert_eq!((&songs[0]["cover"], &songs[0]["album"]), (&json!("c-0"), &json!("Album 0")));
    let once = history.day_again(&server, day(2022, 11, 23), &zone(), true, false, &album).unwrap();
    assert_eq!(once.as_array().unwrap().iter().map(|song| (song["id"].as_str().unwrap(), song["nth"].as_u64().unwrap())).collect::<Vec<_>>(), [("s-1", 0), ("s-40", 1), ("s-80", 5)], "or each once, where it was heard first");
    assert_eq!(history.this_day(&server, at(2026, 12, 23, 15, 0), &zone()).unwrap()["years"][0]["songs"], 3, "as many as the year says");
    let mut asked = asked.into_inner().unwrap();
    asked.sort();
    assert_eq!(asked, ["al-0", "al-10", "al-5"], "each album is asked for once");
    assert_eq!(history.day_again(&server, day(2021, 11, 23), &zone(), false, false, &album).unwrap(), json!([]), "a day with nothing on it");
    // An album that went since is no reason to play nothing, and with nothing at all it is said why.
    let gone = |id: &str| if id == "al-0" { album(id) } else { Err("That album is gone.".to_string()) };
    assert_eq!(titles(&history.day_again(&server, day(2022, 11, 23), &zone(), false, false, &gone).unwrap()), ["Song 0001 here"; 3]);
    assert_eq!(history.day_again(&server, day(2022, 11, 23), &zone(), false, false, &|_| Err("No line.".to_string())).unwrap_err(), "No line.");
}

#[test]
fn a_long_day_asks_for_a_few_albums_at_a_time() {
    let heard: Vec<(i64, i64)> = (0..182).map(|n| (at(2022, 12, 23, 1, 0) + n * 240, (n * 8) % 184)).collect();
    let (nas, folder) = (nas(list(&heard, 184, 0)), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let (now, most) = (AtomicU64::new(0), AtomicU64::new(0));
    let slow = |id: &str| {
        most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(5));
        now.fetch_sub(1, Ordering::SeqCst);
        album(id)
    };
    assert_eq!(history.day_again(&server, day(2022, 11, 23), &zone(), false, false, &slow).unwrap().as_array().unwrap().len(), 182);
    assert!(most.into_inner() <= 4);
}

#[test]
fn it_is_there_without_a_connection_once_it_was_kept() {
    let (nas, folder) = (nas(list(&[(at(2025, 12, 23, 9, 0), 0)], 40, 0)), Folder::new());
    let server = sign_in(&nas);
    let line = |up: bool| {
        nas.up.store(up, Ordering::SeqCst);
        while server.line().up != up {
            let _ = server.ping();
        }
    };
    let ask = |history: &History| history.this_day(&server, at(2026, 12, 23, 9, 0), &zone());
    line(false);
    assert_eq!(ask(&folder.opened()).unwrap_err(), "What was listened to is not kept on this computer yet. Open this once while connected.");
    line(true);
    assert_eq!(years_of(&ask(&folder.opened()).unwrap()), [(2025, 1)]);
    line(false);
    assert_eq!(years_of(&ask(&folder.opened()).unwrap()), [(2025, 1)]);
}

/// The card asks beside whatever else is opened. When Atlas is slow and then fails, History does not ask it all over
/// again.
#[test]
fn whoever_waited_for_a_question_that_failed_has_its_answer() {
    let asked = Arc::new(AtomicU64::new(0));
    let count = asked.clone();
    let is = FakeNavidrome::start(move |call: &Call| {
        if call.path != "/atlas/api/listens" {
            return Reply::ok("");
        }
        count.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(600));
        Reply::page(500, "text/plain", b"no")
    });
    let (server, folder) = (Server::new(&is.base, "joey-test", "zebra-7").unwrap(), Folder::new());
    let history = folder.opened();
    let day = || history.this_day(&server, at(2026, 12, 23, 9, 0), &zone()).unwrap_err();
    let page = || history.page(&server, &Question { typed: String::new(), now: at(2026, 12, 23, 9, 0), zone: zone(), year: None }).unwrap_err();
    let (card, theirs) = std::thread::scope(|beside| {
        let card = beside.spawn(day);
        while asked.load(Ordering::SeqCst) == 0 {
            std::thread::sleep(Duration::from_millis(2));
        }
        (page(), card.join().unwrap())
    });
    assert_eq!((card, asked.load(Ordering::SeqCst)), (theirs, 1), "Atlas was asked once for both");
    page();
    assert_eq!(asked.load(Ordering::SeqCst), 2, "whoever asks later asks anew");
}

/// As many as there are in life. `cargo test --release --test this_day -- fast --nocapture` says how long it takes in the
/// app.
#[test]
fn it_is_fast_with_180000_listens() {
    let (nas, folder) = (nas(list(&years(180_000, 4700, 14_000), 4700, 14_000)), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let began = Instant::now();
    history.this_day(&server, at(2027, 12, 23, 9, 0), &zone()).unwrap();
    let first = began.elapsed();
    let (mut longest, mut most) = (Duration::ZERO, 0);
    for nth in 0..365 {
        let began = Instant::now();
        let said = history.this_day(&server, at(2027, 1, 1, 9, 0) + nth * 86_400, &zone()).unwrap();
        longest = longest.max(began.elapsed());
        most = most.max(years_of(&said).iter().map(|one| one.1).sum::<u64>());
    }
    println!("180,000 listens: {first:?} to get and read them, then {longest:?} at most for a day (up to {most} listens in its years)");
    // A test build, on a NAS that may be busy.
    assert!(longest < Duration::from_millis(200), "{longest:?}");
}
