//! What was listened to: how it comes from Atlas and is kept, what is counted, and how a sitting is played again.
//! Against a pretend Navidrome and Atlas.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use audio_probe::days::{Zone, day};
use audio_probe::history::{History, Question, SITTINGS};
use audio_probe::subsonic::Server;
use common::{Call, FakeNavidrome, Reply};
use serde_json::{Value, json};

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        Folder(std::env::temp_dir().join(format!("atlas-history-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst))))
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

/// Five hours behind Greenwich all year.
fn zone() -> Zone {
    Zone::new(vec![(0, -300)])
}

/// A time where the page is.
fn at(year: i64, month: i64, of_month: i64, hour: i64, minute: i64) -> i64 {
    zone().at(day(year, month - 1, of_month), hour * 60 + minute)
}

fn ask(typed: &str) -> Question {
    Question { typed: typed.to_string(), now: at(2026, 12, 10, 15, 0), zone: zone(), year: None }
}

/// Joji has two albums here and Björk one. Of what is not here there is one more song of Joji's, with a guest, on an
/// album that is here, and one of somebody else's.
fn list(listens: &[(i64, i64)]) -> Value {
    let mut before = 0;
    let gaps: Vec<i64> = listens.iter().map(|(time, _)| time - std::mem::replace(&mut before, *time)).collect();
    json!({
        "v": 1, "dt": gaps, "s": listens.iter().map(|(_, row)| row).collect::<Vec<_>>(),
        "songs": [["s-1", "Will He", "", 0, 0, 200, ""], ["s-2", "Pills", "Joji & Kit", 0, 0, 180, ""], ["s-3", "Slow Dancing", "", 1, 0, 209, ""], ["s-4", "Jóga", "", 2, 1, 300, ""], ["s-5", "草東", "", 3, 2, 0, "The Grass"]],
        "albums": [["al-1", "In Tongues", "Joji", 2017, 1, ""], ["al-2", "BALLADS 1", "Joji", 2018, 1, ""], ["al-3", "Homogenic", "Björk", 1997, 0, ""], ["al-4", "醜奴兒", "草東沒有派對", 2016, 9, "The Servile"]],
        "artists": [["mb-1", "Joji", ""], ["mb-2", "Björk", ""], ["mb-3", "草東沒有派對", "No Party For Cao Dong"]],
        "outside": [["Demons", "Joji feat. Somebody", "In Tongues"], ["Peach Scone", "Hobo Johnson", "Peach Scone"]],
        "families": [["Rock", "#ff0000"], ["R&B & Soul", "#00ff00"]], "own": [30, 10],
    })
}

struct Nas {
    is: FakeNavidrome,
    list: Arc<std::sync::Mutex<Value>>,
    up: Arc<AtomicBool>,
    looked: Arc<AtomicUsize>,
}

fn nas(listens: &[(i64, i64)]) -> Nas {
    let (list, up, looked) = (Arc::new(std::sync::Mutex::new(list(listens))), Arc::new(AtomicBool::new(true)), Arc::new(AtomicUsize::new(0)));
    let (theirs, is_up, looks) = (list.clone(), up.clone(), looked.clone());
    let is = FakeNavidrome::start(move |call: &Call| match call.path.as_str() {
        path if path.starts_with("/atlas/") && !is_up.load(Ordering::SeqCst) => Reply::page(502, "application/json", br#"{"error":"it is being built"}"#),
        "/atlas/api/listens" if call.param("by").is_none() => {
            looks.fetch_add(1, Ordering::SeqCst);
            Reply::json(r#"{"running":false,"synced":5}"#)
        }
        "/atlas/api/listens" => {
            let body = theirs.lock().unwrap().to_string();
            let mark = format!("\"past-{}\"", body.len());
            if call.header("if-none-match") == Some(mark.as_str()) {
                return Reply::page(304, "application/json", b"");
            }
            let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            packed.write_all(body.as_bytes()).unwrap();
            assert_eq!(call.header("accept-encoding"), Some("gzip"));
            let mut reply = Reply::page(200, "application/json", &packed.finish().unwrap());
            reply.more.push(("Content-Encoding", "gzip".to_string()));
            reply.more.push(("ETag", mark));
            reply
        }
        "/rest/getArtists" => Reply::ok(r#""artists":{"index":[{"name":"J","artist":[{"id":"ar-1","name":"Joji"}]},{"name":"B","artist":[{"id":"ar-2","name":"Bjork"}]}]}"#),
        _ => Reply::ok(""),
    });
    Nas { is, list, up, looked }
}

fn sign_in(nas: &Nas) -> Server {
    Server::new(&nas.is.base, "joey-test", "zebra-7").unwrap()
}

fn names(all: &Value, what: &str) -> Vec<String> {
    all.as_array().unwrap().iter().map(|one| format!("{} {}", one[what].as_str().unwrap(), one["times"])).collect()
}

/// Two sittings on Dec 9, 2026, one of them past midnight, and one each in 2024 and in 2018.
fn some() -> Vec<(i64, i64)> {
    vec![
        (at(2018, 8, 29, 20, 0), -2),
        (at(2018, 8, 29, 20, 4), 3),
        (at(2024, 7, 5, 23, 0), 0),
        (at(2024, 7, 5, 23, 4), -1),
        (at(2026, 12, 9, 9, 0), 0),
        (at(2026, 12, 9, 9, 4), 1),
        (at(2026, 12, 9, 23, 40), 0),
        (at(2026, 12, 9, 23, 58), 2),
        (at(2026, 12, 10, 0, 10), -2),
        (at(2026, 12, 10, 0, 15), 4),
    ]
}

#[test]
fn it_is_counted_with_what_is_not_in_the_library() {
    let (nas, folder) = (nas(&some()), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let all = history.page(&server, &ask("")).unwrap();
    assert_eq!((&all["listens"], &all["all"], &all["songs"], &all["artists"], &all["days"], &all["since"], &all["is_all"]), (&json!(10), &json!(10), &json!(7), &json!(4), &json!(4), &json!("August 2018"), &json!(true)));
    assert_eq!(all["seconds"], 220 * 3 + 300 + 200 * 3 + 180 + 209 + 220);
    // A guest makes no other artist, and an album is one whether the song on it is here or not.
    assert_eq!(names(&all["top"]["artists"], "name"), ["Joji 6", "Hobo Johnson 2", "草東沒有派對 1", "Björk 1"]);
    assert_eq!(names(&all["top"]["albums"], "title"), ["In Tongues 5", "Peach Scone 2", "醜奴兒 1", "BALLADS 1 1", "Homogenic 1"]);
    assert_eq!(names(&all["top"]["songs"], "title")[..2], ["Will He 3", "Peach Scone 2"]);
    let (joji, hobo) = (&all["top"]["artists"][0], &all["top"]["artists"][1]);
    assert_eq!((&joji["id"], &joji["cover"], &hobo["id"], &hobo["cover"]), (&json!("ar-1"), &json!("al-1"), &Value::Null, &Value::Null));
    assert_eq!((&all["top"]["artists"][3]["id"], &all["top"]["artists"][2]["id"]), (&Value::Null, &Value::Null), "a name is a page's when its letters are the same");
    let song = &all["top"]["songs"][1];
    assert_eq!((&song["id"], &song["album_id"], &song["artist"], &song["album"]), (&Value::Null, &Value::Null, &json!("Hobo Johnson"), &json!("Peach Scone")));
    // No beginning, nothing new, nothing before it.
    assert_eq!((&all["new"]["count"], &all["before"]), (&json!(0), &Value::Null));
    assert_eq!((all["hours"][23].as_u64(), all["hours"][0].as_u64(), all["week"][3].as_u64(), all["week"][4].as_u64()), (Some(4), Some(2), Some(6), Some(2)));
    let families: Vec<_> = all["families"].as_array().unwrap().iter().map(|one| (one["name"].as_str().unwrap(), one["listens"].as_u64().unwrap(), one["own"].as_f64().unwrap())).collect();
    assert_eq!(families, [("Rock", 1, 0.75), ("R&B & Soul", 6, 0.25)], "an album says the family, also for a song of it that is not here. One of no family counts for none");
}

#[test]
fn a_search_narrows_all_of_it() {
    let (nas, folder) = (nas(&some()), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let count = |typed: &str| history.page(&server, &ask(typed)).unwrap()["listens"].as_u64().unwrap();
    for (typed, many) in [("joji", 6), ("bjork joga", 1), ("no party", 1), ("grass", 1), ("servile", 1), ("kit", 1), ("2026", 6), ("yesterday", 4), ("last summer at night", 0), ("summer 2024 at night", 2), ("wednesday", 6), ("joji 2026 at night", 2), ("nobody", 0), ("in tongues", 5), ("\"in tongues\" in 2024", 2)] {
        assert_eq!(count(typed), many, "{typed}");
    }
    let year = history.page(&server, &ask("joji 2026")).unwrap();
    assert_eq!((&year["read"], &year["is_all"]), (&json!([{"label": "2026", "lead": 5, "from": 5, "to": 9, "kind": "date"}]), &json!(false)));
    // Nobody new in 2026 but one, and what was before it is only told of a whole stretch.
    let year = history.page(&server, &ask("2026")).unwrap();
    assert_eq!((&year["new"]["count"], &year["new"]["some"][0]["name"], &year["new"]["some"][0]["first"], &year["before"]), (&json!(1), &json!("草東沒有派對"), &json!("Dec 10"), &json!(0)));
    let since = history.page(&server, &ask("since 2019")).unwrap();
    assert!(names(&since["new"]["some"], "first").iter().any(|first| first.contains(", 2024")), "a day of another year says which: {}", since["new"]);
    assert_eq!(history.page(&server, &ask("dec 9 2026 to dec 10 2026")).unwrap()["before"], 0);
    assert_eq!(history.page(&server, &ask("dec 10 2026")).unwrap()["before"], 4, "the fifteen hours of today against as many before them");
    assert_eq!(history.page(&server, &ask("2018")).unwrap()["before"], Value::Null, "there is nothing from before that");
}

#[test]
fn a_year_is_drawn_day_by_day() {
    let (nas, folder) = (nas(&some()), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let calendar = |typed: &str, year| history.page(&server, &Question { year, ..ask(typed) }).unwrap()["calendar"].clone();
    let all = calendar("", None);
    assert_eq!((&all["year"], &all["years"], &all["first"], all["days"].as_array().unwrap().len(), &all["listens"], &all["on"], &all["today"]), (&json!(2026), &json!([2018, 2026]), &json!(4), 365, &json!(6), &json!(2), &json!(343)));
    assert_eq!((&all["days"][342], &all["days"][343], &all["from"], &all["to"], &all["shades"]), (&json!(4), &json!(2), &json!(0), &json!(365), &json!([2, 4, 4])));
    // The year of what is asked, all of it, with the days of the stretch apart.
    let july = calendar("joji july 2024", None);
    assert_eq!((&july["year"], &july["listens"], &july["from"], &july["to"], july["days"].as_array().unwrap().len()), (&json!(2024), &json!(2), &json!(182), &json!(213), 366));
    assert_eq!((&calendar("bjork", None)["year"], &calendar("since june 2024", None)["year"], &calendar("last night", None)["from"], &calendar("last night", None)["to"]), (&json!(2018), &json!(2026), &json!(342), &json!(344)));
    let other = calendar("joji july 2024", Some(2026));
    assert_eq!((&other["year"], &other["listens"], &other["from"], &other["to"]), (&json!(2026), &json!(4), &json!(0), &json!(0)), "in another year none of its days are in the stretch");
}

#[test]
fn sittings_are_told_newest_first_and_their_songs_as_they_were_heard() {
    let (nas, folder) = (nas(&some()), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let all = history.page(&server, &ask("")).unwrap()["sittings"].clone();
    assert_eq!(all["count"], 4);
    let told: Vec<_> = all["some"].as_array().unwrap().iter().map(|one| (one["day"].as_str().unwrap(), one["time"].as_str().unwrap(), one["listens"].as_u64().unwrap(), one["date"].as_str().unwrap())).collect();
    assert_eq!(told, [
        ("Yesterday", "11:40 PM – 12:18 AM", 4, "dec 9 2026"),
        ("Yesterday", "9 AM – 9:07 AM", 2, "dec 9 2026"),
        ("Friday, Jul 5, 2024", "11 PM – 11:07 PM", 2, "jul 5 2024"),
        ("Wednesday, Aug 29, 2018", "8 PM – 8:09 PM", 2, "aug 29 2018"),
    ]);
    let first = &all["some"][0];
    assert_eq!(first["name"], "Dec 9, 2026, 11:40 PM");
    assert_eq!(first["songs"].as_array().unwrap().iter().map(|song| (song["title"].as_str().unwrap(), song["time"].as_str().unwrap(), song["id"].is_string())).collect::<Vec<_>>(), [("Will He", "11:40 PM", true), ("Slow Dancing", "11:58 PM", true), ("Peach Scone", "12:10 AM", false), ("草東", "12:15 AM", true)]);
    // What was asked for is marked among the others.
    let found = history.page(&server, &ask("slow dancing")).unwrap()["sittings"].clone();
    assert_eq!((&found["count"], &found["some"][0]["listens"], &found["some"][0]["found"]), (&json!(1), &json!(4), &json!(1)));
    assert_eq!(found["some"][0]["songs"].as_array().unwrap().iter().map(|song| song["hit"].as_bool().unwrap()).collect::<Vec<_>>(), [false, true, false, false]);
}

#[test]
fn a_page_gets_so_many_sittings_and_asks_for_more() {
    let many: Vec<(i64, i64)> = (0..30).flat_map(|n| [(at(2026, 11, 1 + n, 10, 0), n % 5), (at(2026, 11, 1 + n, 10, 5), 0)]).collect();
    let (nas, folder) = (nas(&many), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let first = history.page(&server, &ask("")).unwrap()["sittings"].clone();
    assert_eq!((&first["count"], first["some"].as_array().unwrap().len()), (&json!(30), SITTINGS));
    let mut days: Vec<String> = first["some"].as_array().unwrap().iter().map(|one| one["date"].as_str().unwrap().to_string()).collect();
    for from in [SITTINGS, 2 * SITTINGS, 30] {
        days.extend(history.more(&server, &ask(""), from, None).unwrap()["some"].as_array().unwrap().iter().map(|one| one["date"].as_str().unwrap().to_string()));
    }
    assert_eq!((days.len(), days[0].as_str(), days[29].as_str()), (30, "nov 30 2026", "nov 1 2026"));
}

#[test]
fn more_goes_on_from_where_the_page_is_when_something_was_heard_meanwhile() {
    let mut many: Vec<(i64, i64)> = (0..20).map(|n| (at(2026, 11, 1 + n, 10, 0), n % 5)).collect();
    let (nas, folder) = (nas(&many), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let dates = |told: &Value| told["some"].as_array().unwrap().iter().map(|one| one["date"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let first = history.page(&server, &ask("")).unwrap()["sittings"].clone();
    let last = first["some"].as_array().unwrap().last().unwrap()["at"].as_i64();
    many.push((at(2026, 12, 10, 9, 0), 2));
    *nas.list.lock().unwrap() = list(&many);
    assert_eq!(history.look(&server).unwrap()["new"], json!(true));
    let (by_number, by_time) = (history.more(&server, &ask(""), SITTINGS, None).unwrap(), history.more(&server, &ask(""), 0, last).unwrap());
    assert_eq!(dates(&by_number)[0], *dates(&first).last().unwrap(), "by how many there are on show, the last one comes twice");
    assert_eq!((&by_time["count"], dates(&by_time)), (&json!(21), (1..=20 - SITTINGS).rev().map(|n| format!("nov {n} 2026")).collect()));
}

#[test]
fn a_sitting_is_played_again_with_the_songs_that_are_here() {
    let (nas, folder) = (nas(&some()), Folder::new());
    let (server, history) = (sign_in(&nas), folder.opened());
    let asked = std::sync::Mutex::new(Vec::new());
    let album = |id: &str| {
        asked.lock().unwrap().push(id.to_string());
        match id {
            "al-1" => Ok(json!({"name": "In Tongues", "cover": "c-1", "tracks": [{"id": "s-1", "title": "Will He", "cover": null}, {"id": "s-2", "title": "Pills", "cover": "c-own"}]})),
            "al-2" => Ok(json!({"name": "BALLADS 1", "cover": "c-2", "tracks": [{"id": "s-3", "title": "Slow Dancing"}]})),
            _ => Err("That album is gone.".to_string()),
        }
    };
    let late = history.sitting(&server, at(2026, 12, 9, 23, 40), &album).unwrap();
    assert_eq!(late, json!([{"id": "s-1", "title": "Will He", "cover": "c-1", "album": "In Tongues", "nth": 0}, {"id": "s-3", "title": "Slow Dancing", "cover": "c-2", "album": "BALLADS 1", "nth": 1}]));
    assert_eq!(asked.lock().unwrap().len(), 3, "each album is asked for once, and what is not here not at all");
    // Something played twice is played twice.
    let songs = history.songs(&server, &["s-2".into(), "s-1".into(), "nobody".into(), "s-2".into()], &album).unwrap();
    assert_eq!(songs.as_array().unwrap().iter().map(|song| (song["id"].as_str().unwrap(), song["nth"].as_u64().unwrap())).collect::<Vec<_>>(), [("s-2", 0), ("s-1", 1), ("s-2", 3)]);
    assert_eq!(history.songs(&server, &["s-5".into()], &album).unwrap_err(), "That album is gone.");
    assert!(history.sitting(&server, 5, &album).is_err());
}

#[test]
fn it_is_kept_and_only_asked_for_again_when_there_is_more() {
    let (nas, folder) = (nas(&some()[..8]), Folder::new());
    let server = sign_in(&nas);
    let history = folder.opened();
    let asked = || nas.is.calls().iter().filter(|call| call.path == "/atlas/api/listens" && call.param("by").is_some()).count();
    assert_eq!(history.page(&server, &ask("")).unwrap()["listens"], 8);
    assert_eq!(history.look(&server).unwrap(), json!({"new": false, "running": false, "why": null}));
    assert_eq!((asked(), nas.looked.load(Ordering::SeqCst)), (2, 1));
    // The next time the app is opened it is there at once.
    let history = folder.opened();
    assert_eq!((&history.page(&server, &ask("")).unwrap()["listens"], asked()), (&json!(8), 2));
    *nas.list.lock().unwrap() = list(&some());
    assert_eq!((&history.page(&server, &ask("")).unwrap()["listens"], &history.look(&server).unwrap()["new"], &history.page(&server, &ask("")).unwrap()["listens"]), (&json!(8), &json!(true), &json!(10)));
    // Atlas is away: what is here stays, and it says why there is nothing new.
    nas.up.store(false, Ordering::SeqCst);
    assert_eq!(history.look(&server).unwrap_err(), "Atlas says: it is being built");
    let history = folder.opened();
    assert_eq!(history.page(&server, &ask("")).unwrap()["listens"], 10);
    // Somebody else's is not shown.
    let other = nas_of_nothing();
    let theirs = sign_in(&other);
    assert_eq!(folder.opened().page(&theirs, &ask("")).unwrap()["listens"], 0);
}

fn nas_of_nothing() -> Nas {
    nas(&[])
}

#[test]
fn nothing_yet_and_nonsense_are_told_apart() {
    let (empty, folder) = (nas(&[]), Folder::new());
    let server = sign_in(&empty);
    let none = folder.opened().page(&server, &ask("")).unwrap();
    assert_eq!((&none["all"], &none["listens"], &none["since"], &none["sittings"]["count"], &none["calendar"]["listens"]), (&json!(0), &json!(0), &Value::Null, &json!(0), &json!(0)));
    // Places that are nowhere are left out.
    let odd = nas(&[(at(2026, 12, 1, 9, 0), 99), (at(2026, 12, 1, 9, 5), -99), (at(2026, 12, 1, 9, 9), 0)]);
    let (server, folder) = (sign_in(&odd), Folder::new());
    assert_eq!(folder.opened().page(&server, &ask("")).unwrap()["listens"], 1);
    *odd.list.lock().unwrap() = json!({"error": "no"});
    let folder = Folder::new();
    assert_eq!(folder.opened().page(&server, &ask("")).unwrap_err(), "Atlas sent something else than what was listened to.");
    *odd.list.lock().unwrap() = json!([1, 2]);
    let folder = Folder::new();
    assert!(folder.opened().page(&server, &ask("")).is_err());
}
