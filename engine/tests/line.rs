//! How the line to Navidrome stands, as the calls made show it: up, down, and for how long.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::browse::{self, LINE_OLD_DOWN, LINE_OLD_UP};
use audio_probe::offline::Snapshots;
use audio_probe::subsonic::{CHECK_WITHIN, Server, SongOrder, SubsonicError};
use common::*;
use serde_json::json;

const NEVER: Duration = Duration::from_secs(3600);
const ALWAYS: Duration = Duration::ZERO;

/// A pretend Navidrome whose answers a test can change: 0 answers as Navidrome does, 40 refuses the sign-in, any other number
/// is the HTTP status every call gets. Each call takes `slow_ms` to answer.
struct Mood {
    status: AtomicU64,
    slow_ms: AtomicU64,
}

fn navidrome() -> (FakeNavidrome, Arc<Mood>) {
    let mood = Arc::new(Mood { status: AtomicU64::new(0), slow_ms: AtomicU64::new(0) });
    let held = mood.clone();
    let song = noise(5000, 71);
    let navidrome = FakeNavidrome::start(move |call| {
        thread::sleep(Duration::from_millis(held.slow_ms.load(Ordering::SeqCst)));
        match (held.status.load(Ordering::SeqCst), call.path.as_str()) {
            (0, "/rest/ping") => Reply::ok(r#""type":"navidrome","serverVersion":"0.65.0""#),
            (0, "/rest/getArtists") => Reply::ok(r#""artists":{"index":[]}"#),
            (0, "/rest/stream") if call.param("id") == Some("cut") => Reply::audio_cut_off("audio/flac", &song, 1000),
            (0, "/rest/stream") => Reply::file(call, "audio/flac", &song),
            (0, _) => Reply::refused(70, "not found"),
            (40, _) => Reply::refused(40, "Wrong username or password"),
            (status, _) => Reply::page(status as u16, "text/plain", b"no"),
        }
    });
    (navidrome, mood)
}

fn sign_in(navidrome: &FakeNavidrome) -> Server {
    Server::new(&navidrome.base, "joey", "open-sesame-42").unwrap()
}

/// The paths of the calls made since `before`.
fn asked_since(navidrome: &FakeNavidrome, before: usize) -> Vec<String> {
    navidrome.calls()[before..].iter().map(|call| call.path.clone()).collect()
}

#[test]
fn before_any_call_the_line_counts_as_up_and_the_first_check_asks() {
    let (navidrome, _mood) = navidrome();
    let server = sign_in(&navidrome);
    let line = server.line();
    assert_eq!((line.up, line.why), (true, None));
    assert_eq!(navidrome.calls().len(), 0, "looking at what is known asks nothing");
    // Nothing is known yet, so however old the news may be, a check asks.
    let line = server.check_line(NEVER, NEVER);
    assert_eq!((line.up, line.why), (true, None));
    assert_eq!(asked_since(&navidrome, 0), ["/rest/ping"]);
    // Now something is known, and it is not old: no call.
    server.check_line(NEVER, NEVER);
    assert_eq!(navidrome.calls().len(), 1);
}

#[test]
fn every_call_says_how_the_line_stands_and_a_check_asks_only_when_that_is_old_news() {
    let (navidrome, mood) = navidrome();
    let server = sign_in(&navidrome);
    server.artists().unwrap();
    // A call was just answered: the line is up, and a check has nothing to ask.
    let before = navidrome.calls().len();
    assert!(server.check_line(Duration::from_secs(60), ALWAYS).up, "how old the news may be while down does not count while up");
    assert_eq!(navidrome.calls().len(), before);
    // Old news is checked, with one small call.
    assert!(server.check_line(ALWAYS, NEVER).up);
    assert_eq!(asked_since(&navidrome, before), ["/rest/ping"]);
    thread::sleep(Duration::from_millis(60));
    assert!(server.check_line(Duration::from_millis(50), NEVER).up);
    assert_eq!(navidrome.calls().len(), before + 2, "news of 60 thousandths of a second is older than 50");
    assert!(server.line().lasted >= Duration::from_millis(60), "up since before the first call");

    // What stands in front of Navidrome says it is down. The call that met it says so of the line.
    mood.status.store(502, Ordering::SeqCst);
    assert!(server.artists().is_err());
    let line = server.line();
    assert_eq!((line.up, line.why.as_deref()), (false, Some("Navidrome's address answered with HTTP 502")));
    assert!(line.lasted < Duration::from_millis(60), "{:?}: counted from when it went down", line.lasted);
    // While down, the other age counts.
    let before = navidrome.calls().len();
    assert!(!server.check_line(ALWAYS, NEVER).up);
    assert_eq!(navidrome.calls().len(), before);
    thread::sleep(Duration::from_millis(80));
    mood.status.store(503, Ordering::SeqCst);
    let line = server.check_line(NEVER, ALWAYS);
    assert_eq!((line.up, line.why.as_deref()), (false, Some("Navidrome's address answered with HTTP 503")), "the reason is the last one met");
    assert_eq!(asked_since(&navidrome, before), ["/rest/ping"]);
    assert!(line.lasted >= Duration::from_millis(80), "{:?}: still counted from when it first went down", line.lasted);

    // It answers again: up, with no reason, counted from now.
    mood.status.store(0, Ordering::SeqCst);
    let line = server.check_line(NEVER, ALWAYS);
    assert_eq!((line.up, line.why), (true, None));
    assert!(line.lasted < Duration::from_millis(60), "{:?}", line.lasted);

    // An answer that says no is still an answer: a refusal, "not found", "not allowed".
    assert!(server.song("nothing").is_err());
    assert!(server.line().up);
    for status in [403, 404, 416, 499] {
        mood.status.store(status, Ordering::SeqCst);
        assert!(server.artists().is_err());
        assert!(server.line().up, "{status}");
    }
    for status in [500, 599] {
        mood.status.store(status, Ordering::SeqCst);
        assert!(server.artists().is_err());
        assert!(!server.line().up, "{status}");
        mood.status.store(0, Ordering::SeqCst);
        server.artists().unwrap();
        assert!(server.line().up);
    }
}

#[test]
fn a_sign_in_that_navidrome_takes_no_more_is_noticed() {
    let (navidrome, mood) = navidrome();
    let server = sign_in(&navidrome);
    server.artists().unwrap();
    assert_eq!(server.line().refused, None);
    // The password was changed somewhere else. The line is up all the while.
    mood.status.store(40, Ordering::SeqCst);
    assert!(server.artists().is_err());
    thread::sleep(Duration::from_millis(60));
    let line = server.check_line(ALWAYS, ALWAYS);
    assert!(line.up && line.refused.is_some_and(|lasted| lasted >= Duration::from_millis(60)), "{line:?}: counted from the first refusal");
    // It can be for a moment only, after too many wrong tries.
    assert_eq!(browse::line(&server), json!({"up": true, "why": null, "seconds": 0}));
    mood.status.store(0, Ordering::SeqCst);
    assert_eq!(server.check_line(ALWAYS, ALWAYS).refused, None);
    // Another refusal says nothing of the sign-in.
    assert!(server.song("nothing").is_err());
    assert_eq!(server.line().refused, None);
}

#[test]
fn a_server_that_is_not_there_and_a_song_cut_off_on_the_way_both_show_the_line_is_down() {
    // Nothing listens at this address.
    let nowhere = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    let server = Server::new(&nowhere, "joey", "open-sesame-42").unwrap();
    let began = Instant::now();
    let line = server.check_line(NEVER, NEVER);
    assert!(!line.up);
    assert!(line.why.as_deref().unwrap().starts_with("couldn't reach Navidrome: "), "{:?}", line.why);
    assert!(began.elapsed() < CHECK_WITHIN, "{:?}", began.elapsed());

    // Navidrome answers, and the connection drops before the whole part has come.
    let (navidrome, _mood) = navidrome();
    let server = sign_in(&navidrome);
    assert!(server.stream_part("abc", 0, 99).is_ok());
    assert!(server.line().up);
    assert!(server.stream_part("cut", 0, 4999).is_err());
    let line = server.line();
    assert_eq!((line.up, line.why.as_deref()), (false, Some("couldn't reach Navidrome: the connection dropped before the whole part arrived")));
    assert!(server.stream_part("abc", 0, 99).is_ok());
    assert!(server.line().up);
}

/// The line goes away when half of a page is here. That is a line that is down, and no answer that makes no sense: the page is
/// shown as it was kept.
#[test]
fn an_answer_that_stops_half_way_is_a_line_that_is_down() {
    let whole = br#"{"subsonic-response":{"status":"ok","version":"1.16.1","artists":{"index":[{"name":"A","artist":[{"id":"ar-1","name":"Ann","albumCount":1}]}]}}}"#;
    let rows = br#"[{"id":"s-1","title":"One","duration":60},{"id":"s-2","title":"Two","duration":60}]"#;
    let drops = Arc::new(AtomicBool::new(false));
    let now = drops.clone();
    let navidrome = FakeNavidrome::start(move |call| {
        let body: &[u8] = match call.path.as_str() {
            "/rest/getArtists" => whole,
            "/auth/login" => br#"{"token":"t"}"#,
            "/api/song" => rows,
            _ => b"\xff\xfe no text at all",
        };
        if now.load(Ordering::SeqCst) && call.path != "/auth/login" { Reply::audio_cut_off("application/json", body, 50) } else { Reply::page(200, "application/json", body) }
    });
    let (server, pages) = (sign_in(&navidrome), Snapshots::default());
    let folder = std::env::temp_dir().join(format!("atlas-line-{}", std::process::id()));
    pages.open(&folder, 1);
    let artists = || pages.page(&server, "artists", || browse::artists(&server));
    let kept = artists().unwrap();
    assert_eq!(kept[0]["artists"][0]["name"], "Ann", "{kept}");
    drops.store(true, Ordering::SeqCst);
    assert_eq!(artists().unwrap(), kept);
    assert_eq!((server.line().up, server.line().why.as_deref()), (false, Some("couldn't reach Navidrome: the connection dropped before all of the answer arrived")));
    // The same for Navidrome's own API.
    drops.store(false, Ordering::SeqCst);
    assert_eq!(server.songs(SongOrder::ByTitle, 2, 0).unwrap().songs.len(), 2);
    assert!(server.line().up);
    drops.store(true, Ordering::SeqCst);
    assert!(matches!(server.songs(SongOrder::ByTitle, 2, 0), Err(SubsonicError::Unreachable(_))));
    assert!(!server.line().up);
    // An answer that came whole and makes no sense says nothing against the line.
    drops.store(false, Ordering::SeqCst);
    assert!(matches!(server.ping(), Err(SubsonicError::BadAnswer(_))));
    assert!(server.line().up);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn one_check_is_made_at_a_time_and_a_check_gives_up_soon() {
    let (navidrome, mood) = navidrome();
    let server = Arc::new(sign_in(&navidrome));
    mood.slow_ms.store(300, Ordering::SeqCst);
    // Three ask at once while the first check is on its way. One call is made, and the other two are told
    // what is known without waiting for it.
    let first = {
        let server = server.clone();
        thread::spawn(move || server.check_line(ALWAYS, ALWAYS).up)
    };
    thread::sleep(Duration::from_millis(100));
    let began = Instant::now();
    assert!(server.check_line(ALWAYS, ALWAYS).up);
    assert!(server.check_line(ALWAYS, ALWAYS).up);
    assert!(began.elapsed() < Duration::from_millis(100), "{:?}", began.elapsed());
    assert!(first.join().unwrap());
    assert_eq!(navidrome.calls().len(), 1);
    // Once it is done, the next one that asks checks again.
    mood.slow_ms.store(0, Ordering::SeqCst);
    server.check_line(ALWAYS, ALWAYS);
    assert_eq!(navidrome.calls().len(), 2);

    // A Navidrome that takes longer than a check may: the check gives up, and the line counts as down.
    mood.slow_ms.store(CHECK_WITHIN.as_millis() as u64 + 1500, Ordering::SeqCst);
    let began = Instant::now();
    let line = server.check_line(ALWAYS, ALWAYS);
    let took = began.elapsed();
    assert_eq!((line.up, line.why.as_deref()), (false, Some("couldn't reach Navidrome: it took too long to answer")));
    assert!(took >= CHECK_WITHIN && took < CHECK_WITHIN + Duration::from_millis(1200), "{took:?}");
}

#[test]
fn a_page_is_told_how_the_line_stands_in_a_sentence() {
    let (navidrome, mood) = navidrome();
    let server = sign_in(&navidrome);
    assert_eq!(browse::line(&server), json!({"up": true, "why": null, "seconds": 0}));
    assert_eq!(navidrome.calls().len(), 1, "the first time, Navidrome is asked");
    assert_eq!(browse::line(&server), json!({"up": true, "why": null, "seconds": 0}));
    assert_eq!(navidrome.calls().len(), 1, "and not again while the news is fresh");
    assert!(LINE_OLD_DOWN < LINE_OLD_UP, "a line that is down is checked more often, so its coming back shows soon");

    mood.status.store(502, Ordering::SeqCst);
    assert_eq!(browse::line_checked(&server, ALWAYS, NEVER), json!({"up": false, "why": "Navidrome's address answered with HTTP 502.", "seconds": 0}));
    thread::sleep(Duration::from_millis(1100));
    assert_eq!(browse::line_checked(&server, NEVER, NEVER), json!({"up": false, "why": "Navidrome's address answered with HTTP 502.", "seconds": 1}));
    mood.status.store(0, Ordering::SeqCst);
    assert_eq!(browse::line_checked(&server, NEVER, ALWAYS), json!({"up": true, "why": null, "seconds": 0}));
}

/// Folders, playlists and songs all need a sign-in to Navidrome's own API. Who asks while one is on its way waits for that one,
/// also when it is turned down: one after the other, each would wait as long again.
#[test]
fn whoever_comes_while_somebody_signs_in_has_the_same_answer() {
    let busy = Arc::new(AtomicBool::new(true));
    let is_busy = busy.clone();
    let navidrome = FakeNavidrome::start_with_open_lines(move |call| match call.path.as_str() {
        "/auth/login" => {
            thread::sleep(Duration::from_millis(400));
            if is_busy.load(Ordering::SeqCst) { Reply::page(503, "text/plain", b"busy") } else { Reply::json(r#"{"token":"t"}"#) }
        }
        _ => Reply::json("[]"),
    });
    let server = Arc::new(sign_in(&navidrome));
    let five = || {
        let asks: Vec<_> = (0..5).map(|_| server.clone()).map(|server| thread::spawn(move || server.songs(SongOrder::ByTitle, 2, 0))).collect();
        asks.into_iter().map(|ask| ask.join().unwrap()).collect::<Vec<_>>()
    };
    let logins = || navidrome.calls().iter().filter(|call| call.path == "/auth/login").count();
    assert!(five().iter().all(|said| *said == Err(SubsonicError::Http(503))));
    assert_eq!(logins(), 1);
    // Whoever asks after that tries again.
    busy.store(false, Ordering::SeqCst);
    assert!(five().iter().all(Result::is_ok));
    assert_eq!(logins(), 2);
}
