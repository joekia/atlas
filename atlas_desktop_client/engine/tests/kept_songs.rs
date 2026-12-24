//! A song fetched ahead of the player and kept, against a pretend Navidrome whose line can drop.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio_probe::media::{self, Answer, Desk, FIRST, PART, Patience};
use audio_probe::subsonic::Server;
use common::*;

const USER: &str = "joey";
const PASSWORD: &str = "open-sesame-42";

/// The line to the pretend Navidrome. A part of a song that starts at or after `down_from` is answered
/// "502, down": 0 is a line that is down, `u64::MAX` one that is up. Each part takes `slow_ms` to come.
struct Line {
    down_from: AtomicU64,
    /// When set, the line comes back by itself after so many more parts that it was down for: up to where.
    back_after: Mutex<Option<(u64, u64)>>,
    slow_ms: AtomicU64,
    /// Once true, every song's file is seven bytes longer than it was: it was changed on the server.
    grown: AtomicBool,
    /// Once true, Navidrome has none of the songs any more.
    gone: AtomicBool,
}

impl Line {
    fn up() -> Arc<Line> {
        Arc::new(Line { down_from: AtomicU64::new(u64::MAX), back_after: Mutex::new(None), slow_ms: AtomicU64::new(0), grown: AtomicBool::new(false), gone: AtomicBool::new(false) })
    }

    fn down_from(&self, from: u64) {
        self.down_from.store(from, Ordering::SeqCst);
    }

    /// Down for every part, for so many tries. After them it is up as far as `up_to`, however long the tries took to come.
    fn down_for(&self, tries: u64, up_to: u64) {
        *self.back_after.lock().unwrap() = Some((tries, up_to));
        self.down_from(0);
    }

    /// Whether the part that starts here does not come. One more try the line was down for.
    fn drops(&self, from: u64) -> bool {
        let mut back = self.back_after.lock().unwrap();
        let drops = from >= self.down_from.load(Ordering::SeqCst);
        if let (true, Some((tries, up_to))) = (drops, *back) {
            *back = (tries > 1).then_some((tries - 1, up_to));
            if back.is_none() {
                self.down_from(up_to);
            }
        }
        drops
    }
}

/// A pretend Navidrome with these songs, each under its id. For the id "forbidden" something in front of
/// it answers 403.
fn navidrome(songs: Vec<(&'static str, Vec<u8>)>, line: &Arc<Line>) -> FakeNavidrome {
    let line = line.clone();
    FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/stream" => {
            thread::sleep(Duration::from_millis(line.slow_ms.load(Ordering::SeqCst)));
            if call.range().is_some_and(|(from, _)| line.drops(from)) {
                return Reply::page(502, "text/plain", b"down");
            }
            if call.param("id") == Some("forbidden") {
                return Reply::page(403, "text/plain", b"no");
            }
            match songs.iter().find(|(id, _)| call.param("id") == Some(id) && !line.gone.load(Ordering::SeqCst)) {
                Some((_, song)) if line.grown.load(Ordering::SeqCst) => Reply::file(call, "audio/flac", &grown(song)),
                Some((_, song)) => Reply::file(call, "audio/flac", song),
                None => Reply::refused(70, "not found"),
            }
        }
        "/rest/getCoverArt" => Reply::page(200, "image/jpeg", b"a picture"),
        _ => Reply::refused(70, "not found"),
    })
}

/// A song's file after it was changed on the server.
fn grown(song: &[u8]) -> Vec<u8> {
    [&[7u8; 7][..], song].concat()
}

fn sign_in(navidrome: &FakeNavidrome) -> Arc<Server> {
    Arc::new(Server::new(&navidrome.base, USER, PASSWORD).unwrap())
}

/// A desk that tries again quickly, and keeps a player waiting `wait_ms` at the most.
fn desk(wait_ms: u64) -> Desk {
    desk_with(wait_ms, 10, 40)
}

/// A desk that keeps a player waiting `wait_ms` at the most, and tries again after `first_ms`, then twice
/// as long each time up to `longest_ms`.
fn desk_with(wait_ms: u64, first_ms: u64, longest_ms: u64) -> Desk {
    Desk::new(3).patient(Patience { wait: Duration::from_millis(wait_ms), retry_first: Duration::from_millis(first_ms), retry_longest: Duration::from_millis(longest_ms) })
}

/// The record's lines about fetching ahead, once one of them says the whole song is here.
fn fetching(lines: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    until("the record to say the song is all here", || lines.lock().unwrap().iter().any(|line| line.contains("all of it is here")));
    lines.lock().unwrap().iter().filter(|line| line.contains(" ahead: ")).cloned().collect()
}

fn text(answer: &Answer) -> &str {
    std::str::from_utf8(&answer.body).unwrap()
}

/// Waits until something is so, and gives up after ten seconds.
fn until(what: &str, mut is_so: impl FnMut() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < Duration::from_secs(10), "waited ten seconds for: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

fn whole(desk: &Desk, server: &Server, id: &str) -> bool {
    desk.song_here(server, id).is_some_and(|(here, total)| here == total)
}

/// Which bytes of which song each call to Navidrome asked for, in the order they came.
fn parts_asked(navidrome: &FakeNavidrome, id: &str) -> Vec<(u64, u64)> {
    navidrome.calls().iter().filter(|call| call.path == "/rest/stream" && call.param("id") == Some(id)).map(|call| call.range().map(|(from, to)| (from, to.unwrap())).unwrap()).collect()
}

/// Takes a song the way a player does: from the start, each time from where the last answer ended.
fn played(desk: &Arc<Desk>, server: &Arc<Server>, path: &str) -> Vec<u8> {
    let mut got = Vec::new();
    loop {
        let answer = desk.answer_ahead(server, path, Some(&format!("bytes={}-", got.len())));
        if answer.status == 416 {
            return got;
        }
        assert_eq!(answer.status, 206, "{}", text(&answer));
        assert!(answer.body.len() as u64 <= if got.is_empty() { FIRST } else { PART });
        got.extend_from_slice(&answer.body);
    }
}

#[test]
fn a_song_is_fetched_whole_ahead_of_the_player_and_then_needs_no_line() {
    let song = noise(PART as usize * 3 + 12_345, 31);
    let total = song.len() as u64;
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = lines.clone();
    let desk = Arc::new(desk(5000).recording(move |line| into.lock().unwrap().push(line)));
    assert_eq!(desk.song_here(&server, "abc"), None);

    // The player's first question: the first two bytes. It is answered as it always was.
    let first = desk.answer_ahead(&server, "/song/abc", Some("bytes=0-1"));
    assert_eq!((first.status, &first.body[..]), (206, &song[..2]));
    assert_eq!(first.header("Content-Range"), Some(format!("bytes 0-1/{total}").as_str()));
    assert_eq!((first.header("Content-Type"), first.header("Content-Length"), first.header("Accept-Ranges")), (Some("audio/flac"), Some("2"), Some("bytes")));

    // Nobody asks for more, and the whole song comes all the same: its start as a small part, then a part
    // at a time, each byte once.
    until("the whole song to be here", || whole(&desk, &server, "abc"));
    assert_eq!(desk.song_here(&server, "abc"), Some((total, total)));
    let asked = parts_asked(&navidrome, "abc");
    assert_eq!(asked, [(0, FIRST - 1), (FIRST, FIRST + PART - 1), (FIRST + PART, FIRST + 2 * PART - 1), (FIRST + 2 * PART, total - 1)]);

    // The line drops. Every part of the song is still answered, byte for byte, and Navidrome is not asked.
    line.down_from(0);
    let before = navidrome.calls().len();
    assert_eq!(played(&desk, &server, "/song/abc"), song);
    let last = desk.answer_ahead(&server, "/song/abc", Some("bytes=-200"));
    assert_eq!((last.status, &last.body[..], last.header("Content-Range")), (206, &song[song.len() - 200..], Some(format!("bytes {}-{}/{total}", total - 200, total - 1).as_str())));
    let middle = desk.answer_ahead(&server, "/song/abc", Some("bytes=2000000-2000099"));
    assert_eq!((middle.status, &middle.body[..], middle.header("Content-Range")), (206, &song[2_000_000..2_000_100], Some(format!("bytes 2000000-2000099/{total}").as_str())));
    let one = desk.answer_ahead(&server, "/song/abc", Some(&format!("bytes={}-{}", total - 1, u64::MAX)));
    assert_eq!((one.status, &one.body[..]), (206, &song[song.len() - 1..]));
    for past in [total, total + 1, u64::MAX] {
        let none = desk.answer_ahead(&server, "/song/abc", Some(&format!("bytes={past}-")));
        assert_eq!((none.status, none.header("Content-Range")), (416, Some(format!("bytes */{total}").as_str())), "{past}");
    }
    assert_eq!(navidrome.calls().len(), before, "a song that is all here asks Navidrome nothing");

    // With the line up again, each answer is the one that asking Navidrome for the part gives.
    line.down_from(u64::MAX);
    for range in ["bytes=0-", "bytes=0-1", "bytes=5-9", "bytes=300000-", "bytes=-200", "bytes=3000000-99999999", "bytes=1048575-1048576"] {
        assert_eq!(desk.answer_ahead(&server, "/song/abc", Some(range)), media::answer(&server, "/song/abc", Some(range)), "{range}");
    }

    // The record: a line for each part fetched and one at the end. Parts handed out from what is kept leave
    // none. A part that was refused is said: the three asked for past the end, and the one `played` ends on.
    assert_eq!(lines.lock().unwrap().iter().filter(|line| line.contains(": 416 (The song has no such part.), after 0.0 s")).count(), 4);
    let lines = fetching(&lines);
    assert_eq!(lines.len(), 5, "{lines:#?}");
    assert!(lines[0].contains(&format!("  /song/abc ahead: bytes 0-262143/{total}, 0.0")) && lines[0].ends_with(" s. 8 % of it is here."), "{}", lines[0]);
    assert!(lines[3].contains(&format!("/song/abc ahead: bytes 2359296-{}/{total}, ", total - 1)) && lines[3].ends_with("100 % of it is here."), "{}", lines[3]);
    assert!(lines[4].ends_with(&format!("/song/abc ahead: all of it is here, {total} bytes")), "{}", lines[4]);
    for line in &lines {
        assert!(!line.contains(PASSWORD) && !line.contains(USER) && !line.contains("127.0.0.1"), "{line}");
    }

    // The same id under another sign-in is another song.
    let other = Server::new(&navidrome.base, "someone-else", PASSWORD).unwrap();
    assert_eq!(desk.song_here(&other, "abc"), None);
}

#[test]
fn a_line_that_drops_for_a_while_only_keeps_the_player_waiting() {
    let song = noise(PART as usize * 3 + 999, 32);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = lines.clone();
    let desk = Arc::new(desk_with(5000, 100, 400).recording(move |line| into.lock().unwrap().push(line)));

    // The line is down when the song is first asked for, and comes back after two tries, up as far as the third part and
    // still down after it. The player is kept waiting, and then gets the song's start.
    line.down_for(2, FIRST + PART);
    let began = Instant::now();
    let first = desk.answer_ahead(&server, "/song/abc", Some("bytes=0-"));
    assert!(began.elapsed() >= Duration::from_millis(300), "{:?}", began.elapsed());
    assert_eq!((first.status, &first.body[..]), (206, &song[..FIRST as usize]));

    // The fetching goes on by itself up to where the line is down, and stays there, trying.
    until("the first two parts to be here", || desk.song_here(&server, "abc").is_some_and(|(here, _)| here == FIRST + PART));
    let second = format!("bytes {}-{} did not come", FIRST + PART, FIRST + 2 * PART - 1);
    until("four tries at the third part", || lines.lock().unwrap().iter().filter(|line| line.contains(&second)).count() >= 4);
    assert_eq!(desk.song_here(&server, "abc"), Some((FIRST + PART, song.len() as u64)));
    // What is here is answered at once, with the line down.
    let began = Instant::now();
    let here = desk.answer_ahead(&server, "/song/abc", Some("bytes=1000000-1000099"));
    assert_eq!((here.status, &here.body[..]), (206, &song[1_000_000..1_000_100]));
    let rest = desk.answer_ahead(&server, "/song/abc", Some("bytes=262144-"));
    assert_eq!((rest.status, &rest.body[..]), (206, &song[FIRST as usize..(FIRST + PART) as usize]));
    assert!(began.elapsed() < Duration::from_millis(100), "{:?}", began.elapsed());

    // The player reaches the part that is not here. It waits, the line comes back, and the song goes on.
    let back = line.clone();
    let began = Instant::now();
    let mender = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        // Up for one part more.
        back.down_from(FIRST + 2 * PART);
    });
    let next = desk.answer_ahead(&server, "/song/abc", Some(&format!("bytes={}-", FIRST + PART)));
    assert!(began.elapsed() >= Duration::from_millis(150), "{:?}", began.elapsed());
    assert_eq!((next.status, &next.body[..]), (206, &song[(FIRST + PART) as usize..(FIRST + 2 * PART) as usize]));
    mender.join().unwrap();
    // The record says each try that failed, and how long until the next. After a part has come, the next
    // failure starts from the short wait again.
    let third = format!("bytes {}-{} did not come", FIRST + 2 * PART, song.len() - 1);
    until("a try at the part after it", || lines.lock().unwrap().iter().any(|line| line.contains(&third)));
    line.down_from(u64::MAX);
    until("the whole song to be here", || whole(&desk, &server, "abc"));
    assert_eq!(played(&desk, &server, "/song/abc"), song);

    let lines = fetching(&lines);
    let pauses_at = |part: &str| -> Vec<String> { lines.iter().filter(|line| line.contains(part)).map(|line| line.rsplit("Trying again in ").next().unwrap().to_string()).collect() };
    let first = lines.iter().find(|line| line.contains("did not come")).unwrap();
    assert!(first.ends_with("  /song/abc ahead: bytes 0-262143 did not come (Navidrome's address answered with HTTP 502). Trying again in 0.1 s."), "{first}");
    assert_eq!(pauses_at("bytes 0-262143 did not come"), ["0.1 s.", "0.2 s."], "down for two tries, the third came");
    let second = pauses_at(&second);
    assert_eq!(second[..4], ["0.1 s.", "0.2 s.", "0.4 s.", "0.4 s."], "twice as long each time, up to the longest");
    assert_eq!(pauses_at(&third)[0], "0.1 s.");
}

#[test]
fn a_line_that_stays_down_is_said_after_so_long_and_the_song_comes_when_it_is_back() {
    let song = noise(700_000, 33);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = lines.clone();
    let desk = Arc::new(desk_with(900, 100, 400).recording(move |line| into.lock().unwrap().push(line)));

    line.down_from(0);
    let began = Instant::now();
    let none = desk.answer_ahead(&server, "/song/abc", Some("bytes=0-"));
    let waited = began.elapsed();
    assert!(waited >= Duration::from_millis(900) && waited < Duration::from_millis(3000), "{waited:?}");
    assert_eq!(none.status, 504);
    assert_eq!(text(&none), "The next part of the song has not come: Navidrome's address answered with HTTP 502. It is fetched as soon as Navidrome can be reached. Press Play to go on.");
    assert!(lines.lock().unwrap().iter().any(|line| line.contains("/song/abc bytes=0-: 504 (The next part of the song has not come")), "the record says so too");

    // Meanwhile it was tried again and again, a little longer apart each time and never in a rush: at the
    // start, then 0.1, 0.3 and 0.7 s in. The next try is due 1.1 s in.
    let tries = navidrome.calls().len();
    assert!(tries == 4 || (tries == 5 && waited >= Duration::from_millis(1100)), "{tries} tries in {waited:?}");
    assert_eq!(desk.song_here(&server, "abc"), None, "not even its length is known yet");

    // Nobody asks again. The line comes back, and the song comes by itself.
    line.down_from(u64::MAX);
    until("the whole song to be here", || whole(&desk, &server, "abc"));
    let before = navidrome.calls().len();
    assert_eq!(played(&desk, &server, "/song/abc"), song);
    assert_eq!(navidrome.calls().len(), before);

    // A part that is slow to come, with nothing wrong, is said in other words.
    let line = Line::up();
    line.slow_ms.store(1300, Ordering::SeqCst);
    let slow = navidrome_for_one(&line, song.clone());
    let server = sign_in(&slow);
    let none = desk.answer_ahead(&server, "/song/abc", Some("bytes=0-"));
    assert_eq!((none.status, text(&none)), (504, "The next part of the song has not come: Navidrome is slow to hand it over. It is fetched as soon as Navidrome can be reached. Press Play to go on."));
    until("the slow song to be here", || whole(&desk, &server, "abc"));
}

fn navidrome_for_one(line: &Arc<Line>, song: Vec<u8>) -> FakeNavidrome {
    navidrome(vec![("abc", song)], line)
}

#[test]
fn a_jump_is_fetched_next_and_what_was_skipped_after_it() {
    let song = noise(PART as usize * 6 + 77, 34);
    let total = song.len() as u64;
    let line = Line::up();
    line.slow_ms.store(25, Ordering::SeqCst);
    let late = noise(PART as usize * 3, 37);
    let navidrome = navidrome(vec![("abc", song.clone()), ("late", late.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    let first = desk.answer_ahead(&server, "/song/abc", Some("bytes=0-1"));
    assert_eq!(first.status, 206);
    // The listener jumps to near the end, where nothing has arrived yet.
    let jump = 5_000_000u64;
    let there = desk.answer_ahead(&server, "/song/abc", Some(&format!("bytes={jump}-")));
    assert_eq!((there.status, &there.body[..]), (206, &song[jump as usize..(jump + PART) as usize]));
    assert!(desk.song_here(&server, "abc").unwrap().0 < total, "the jump was answered before the whole song was here");

    until("the whole song to be here", || whole(&desk, &server, "abc"));
    let asked = parts_asked(&navidrome, "abc");
    let at = asked.iter().position(|&(from, _)| from == jump).expect("a part that starts where the listener jumped to");
    assert!(at <= 3, "the part on its way is finished, and the jump comes next: {asked:?}");
    assert_eq!(asked[at + 1].0, jump + PART, "then what follows the jump");
    // After the end, back for what was skipped. No byte is fetched twice.
    let fetched: u64 = asked.iter().map(|&(from, to)| to.min(total - 1) - from + 1).sum();
    assert_eq!(fetched, total, "{asked:?}");
    assert_eq!(played(&desk, &server, "/song/abc"), song);

    // A song that is first asked for from its middle is fetched from there, and its start after.
    let there = desk.answer_ahead(&server, "/song/late", Some("bytes=2000000-"));
    assert!(there.status == 206 && there.body == late[2_000_000..2_000_000 + PART as usize]);
    until("the late song to be here", || whole(&desk, &server, "late"));
    let asked = parts_asked(&navidrome, "late");
    assert_eq!(asked[..3], [(2_000_000, 2_000_000 + PART - 1), (2_000_000 + PART, late.len() as u64 - 1), (0, FIRST - 1)], "{asked:?}");
    assert_eq!(played(&desk, &server, "/song/late"), late);
}

#[test]
fn covers_step_back_for_a_part_the_player_is_waiting_for_and_not_for_one_fetched_ahead() {
    let song = noise(PART as usize * 4, 38);
    let line = Line::up();
    line.slow_ms.store(250, Ordering::SeqCst);
    let navidrome = navidrome(vec![("abc", song)], &line);
    let server = sign_in(&navidrome);
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = lines.clone();
    let desk = Arc::new(desk(5000).recording(move |line| into.lock().unwrap().push(line)));

    // The player waits for the song's start, which takes a quarter of a second to come. A cover asked for
    // meanwhile is told that sound is on its way.
    let (player_desk, player_server) = (desk.clone(), server.clone());
    let player = thread::spawn(move || player_desk.answer_ahead(&player_server, "/song/abc", Some("bytes=0-")).status);
    thread::sleep(Duration::from_millis(80));
    assert_eq!(desk.answer_ahead(&server, "/cover/one", None).status, 200);
    assert_eq!(player.join().unwrap(), 206);
    // The next part is fetched with nobody waiting for it. A cover asked for meanwhile goes as if alone.
    thread::sleep(Duration::from_millis(80));
    assert_eq!(desk.answer_ahead(&server, "/cover/two", None).status, 200);

    let lines = lines.lock().unwrap().clone();
    let cover = |id: &str| lines.iter().find(|line| line.contains(&format!("/cover/{id}:"))).unwrap().clone();
    assert!(cover("one").ends_with("Meanwhile: 1 other part of a song."), "{}", cover("one"));
    assert!(!cover("two").contains("Meanwhile"), "{}", cover("two"));
}

#[test]
fn only_the_song_asked_for_last_is_fetched_ahead() {
    let (one, two) = (noise(PART as usize * 5, 35), noise(PART as usize * 2 + 5, 36));
    let line = Line::up();
    line.slow_ms.store(25, Ordering::SeqCst);
    let navidrome = navidrome(vec![("one", one.clone()), ("two", two.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    // The listener starts one song and skips to the next.
    assert_eq!(desk.answer_ahead(&server, "/song/one", Some("bytes=0-1")).status, 206);
    assert_eq!(desk.answer_ahead(&server, "/song/two", Some("bytes=0-1")).status, 206);
    until("the second song to be here", || whole(&desk, &server, "two"));
    // The first one stopped where it was: the part on its way came, and no more were asked for.
    let asked = parts_asked(&navidrome, "one");
    assert!(asked.len() <= 3, "{asked:?}");
    let here = desk.song_here(&server, "one").unwrap();
    assert!(here.0 < here.1, "{here:?}");
    thread::sleep(Duration::from_millis(120));
    assert_eq!(parts_asked(&navidrome, "one").len(), asked.len());
    assert_eq!(desk.song_here(&server, "one"), Some(here));

    // Back to the first: what is here is answered at once, and the rest is fetched from where it stopped.
    let line_was = navidrome.calls().len();
    let again = desk.answer_ahead(&server, "/song/one", Some("bytes=0-99"));
    assert_eq!((again.status, &again.body[..]), (206, &one[..100]));
    until("the first song to be here", || whole(&desk, &server, "one"));
    let fetched: u64 = parts_asked(&navidrome, "one").iter().map(|&(from, to)| to.min(one.len() as u64 - 1) - from + 1).sum();
    assert_eq!(fetched, one.len() as u64, "no byte of it was fetched twice");
    assert!(navidrome.calls().len() > line_was);
    assert_eq!(parts_asked(&navidrome, "two").len(), 3, "and nothing more of the second");
    assert_eq!(played(&desk, &server, "/song/one"), one);
    assert_eq!(played(&desk, &server, "/song/two"), two);
}

#[test]
fn kept_songs_make_room_for_the_newest_and_a_song_too_big_is_answered_a_part_at_a_time() {
    let mb = 1_000_000usize;
    let songs = vec![("a", noise(mb, 41)), ("b", noise(mb, 42)), ("c", noise(mb, 43)), ("big", noise(3 * mb, 44)), ("just", noise(2 * mb + mb / 2, 45))];
    let line = Line::up();
    let navidrome = navidrome(songs.clone(), &line);
    let server = sign_in(&navidrome);
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = lines.clone();
    // Room for two and a half of the small ones.
    let room = (2 * mb + mb / 2) as u64;
    let desk = Arc::new(desk(5000).keeping_songs(room).recording(move |line| into.lock().unwrap().push(line)));

    for id in ["a", "b"] {
        assert_eq!(desk.answer_ahead(&server, &format!("/song/{id}"), Some("bytes=0-1")).status, 206);
        until("a small song to be here", || whole(&desk, &server, id));
    }
    // The first is asked for again, so the second is now the one asked for longest ago.
    assert_eq!(desk.answer_ahead(&server, "/song/a", Some("bytes=5-6")).status, 206);
    assert_eq!(desk.answer_ahead(&server, "/song/c", Some("bytes=0-1")).status, 206);
    until("the third song to be here", || whole(&desk, &server, "c"));
    assert_eq!((desk.song_here(&server, "a"), desk.song_here(&server, "b"), desk.song_here(&server, "c")), (Some((1_000_000, 1_000_000)), None, Some((1_000_000, 1_000_000))));

    // A song bigger than all the room is not kept. Each part of it is asked of Navidrome, as before.
    let before = navidrome.calls().len();
    for (range, calls) in [("bytes=0-1", 2), ("bytes=0-", 1), ("bytes=2000000-", 1), ("bytes=-10", 2)] {
        let was = navidrome.calls().len();
        assert_eq!(desk.answer_ahead(&server, "/song/big", Some(range)), media::answer(&server, "/song/big", Some(range)), "{range}");
        // One call of each pair is `media::answer`'s own, made here to compare with.
        assert_eq!(navidrome.calls().len() - was, calls + if range == "bytes=-10" { 2 } else { 1 }, "{range}");
    }
    assert!(navidrome.calls().len() > before);
    assert_eq!(desk.song_here(&server, "big"), None);
    assert!(lines.lock().unwrap().iter().any(|line| line.ends_with("/song/big ahead: not kept, it is answered a part at a time")));
    // The songs that were kept are still here.
    assert!(whole(&desk, &server, "a") && whole(&desk, &server, "c"));

    // A song that fills the room to the byte is kept, and every other one goes.
    assert_eq!(desk.answer_ahead(&server, "/song/just", Some("bytes=0-1")).status, 206);
    until("the song that just fits to be here", || whole(&desk, &server, "just"));
    assert_eq!((desk.song_here(&server, "a"), desk.song_here(&server, "c"), desk.song_here(&server, "just")), (None, None, Some((room, room))));

    // With the line down: the kept one plays, the big one fails as it did before anything was kept, and
    // one that was put away waits for the line.
    line.down_from(0);
    assert_eq!(played(&desk, &server, "/song/just"), songs[4].1);
    let big = desk.answer_ahead(&server, "/song/big", Some("bytes=0-"));
    assert_eq!((big.status, text(&big)), (502, "Navidrome's address answered with HTTP 502."));

    // Two songs that fill the room to the byte between them are both kept.
    line.down_from(u64::MAX);
    let desk = Arc::new(desk_with(5000, 10, 40).keeping_songs(2 * mb as u64));
    for id in ["a", "b"] {
        assert_eq!(desk.answer_ahead(&server, &format!("/song/{id}"), Some("bytes=0-1")).status, 206);
        until("a small song to be here", || whole(&desk, &server, id));
    }
    assert!(whole(&desk, &server, "a") && whole(&desk, &server, "b"));
}

#[test]
fn a_file_that_changes_on_the_server_part_way_is_not_stitched_together() {
    let song = noise(PART as usize * 4, 50);
    let line = Line::up();
    line.slow_ms.store(25, Ordering::SeqCst);
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    assert_eq!(desk.answer_ahead(&server, "/song/abc", Some("bytes=0-1")).status, 206);
    // The file is changed while the song is part way here. The parts of two files are never put together:
    // the song fails, and says so.
    line.grown.store(true, Ordering::SeqCst);
    let end = desk.answer_ahead(&server, "/song/abc", Some("bytes=4000000-"));
    assert_eq!((end.status, text(&end)), (502, "The song's file on the server changed while it was being fetched. Play it again."));
    // Asked for again, it is fetched anew, and is the file as it is now.
    line.slow_ms.store(0, Ordering::SeqCst);
    assert_eq!(played(&desk, &server, "/song/abc"), grown(&song));
    assert_eq!(desk.song_here(&server, "abc"), Some((song.len() as u64 + 7, song.len() as u64 + 7)));
}

#[test]
fn a_song_navidrome_does_not_have_fails_at_once_and_is_tried_anew_when_asked_for_again() {
    let line = Line::up();
    let navidrome = navidrome(vec![("empty", Vec::new()), ("abc", noise(1000, 46))], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    for round in 1..=2 {
        let began = Instant::now();
        let none = desk.answer_ahead(&server, "/song/nothing", Some("bytes=0-"));
        assert_eq!(none, media::answer(&server, "/song/nothing", Some("bytes=0-")));
        assert_eq!((none.status, text(&none)), (404, "Navidrome has nothing with that id."));
        assert!(began.elapsed() < Duration::from_secs(2), "it does not wait for a song that is not there");
        // One call for the song, and one that `media::answer` made here to compare with.
        assert_eq!(parts_asked(&navidrome, "nothing").len(), 2 * round);
    }
    assert_eq!(desk.song_here(&server, "nothing"), None);

    // An answer that is not Navidrome's own, and not one that says it is down: it fails at once, too.
    let began = Instant::now();
    let forbidden = desk.answer_ahead(&server, "/song/forbidden", Some("bytes=0-"));
    assert_eq!(forbidden, media::answer(&server, "/song/forbidden", Some("bytes=0-")));
    assert_eq!((forbidden.status, text(&forbidden)), (502, "Navidrome's address answered with HTTP 403."));
    assert!(began.elapsed() < Duration::from_secs(2));

    // A file with nothing in it has no parts.
    let empty = desk.answer_ahead(&server, "/song/empty", Some("bytes=0-"));
    assert_eq!(empty.status, 416);

    // A part past the end of a song nobody has asked for before: refused, and the next question is answered.
    let past = desk.answer_ahead(&server, "/song/abc", Some("bytes=5000-"));
    assert_eq!(past.status, 416);
    let then = desk.answer_ahead(&server, "/song/abc", Some("bytes=0-"));
    assert_eq!((then.status, then.body.len()), (206, 1000));
}

#[test]
fn signing_out_puts_every_song_away_and_stops_the_fetching() {
    let (one, two) = (noise(300_000, 47), noise(PART as usize * 5, 48));
    let line = Line::up();
    let navidrome = navidrome(vec![("one", one.clone()), ("two", two)], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    assert_eq!(desk.answer_ahead(&server, "/song/one", Some("bytes=0-1")).status, 206);
    until("the first song to be here", || whole(&desk, &server, "one"));
    // The second is part way.
    line.slow_ms.store(25, Ordering::SeqCst);
    assert_eq!(desk.answer_ahead(&server, "/song/two", Some("bytes=0-1")).status, 206);
    desk.forget_songs();
    assert_eq!((desk.song_here(&server, "one"), desk.song_here(&server, "two")), (None, None));
    thread::sleep(Duration::from_millis(80));
    let asked = navidrome.calls().len();
    thread::sleep(Duration::from_millis(120));
    assert_eq!(navidrome.calls().len(), asked, "nothing more is fetched");
    assert_eq!(desk.song_here(&server, "two"), None, "and what was on its way is not kept");

    // Asked for again, a song is fetched from its start.
    line.slow_ms.store(0, Ordering::SeqCst);
    let before = parts_asked(&navidrome, "one").len();
    assert_eq!(played(&desk, &server, "/song/one"), one);
    until("the first song to be here again", || whole(&desk, &server, "one"));
    assert_eq!(parts_asked(&navidrome, "one")[before], (0, FIRST - 1));
}

#[test]
fn what_is_not_a_part_of_a_song_is_answered_as_it_always_was() {
    let song = noise(5000, 49);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    // A cover, a song asked for whole, and addresses that name nothing.
    for path in ["/cover/abc", "/cover/abc/300", "/song/abc", "/song/abc/more", "/song/", "/song", "/nothing/abc", "/song/a%00b", ""] {
        assert_eq!(desk.answer_ahead(&server, path, None), media::answer(&server, path, None), "{path}");
    }
    for path in ["/cover/abc", "/song/abc/more", "/song/", "/nothing/abc", "/song/a%00b"] {
        assert_eq!(desk.answer_ahead(&server, path, Some("bytes=0-1")), media::answer(&server, path, Some("bytes=0-1")), "{path}");
    }
    assert_eq!(desk.answer_ahead(&server, "/song/abc", None).body, song);
    // A Range that is not one is refused without asking Navidrome, and starts no fetching.
    let before = navidrome.calls().len();
    for range in ["", "bytes=5-2", "bytes=-0", "lines=0-1", "bytes=0-1,5-6", "bytes=a-b"] {
        let refused = desk.answer_ahead(&server, "/song/abc", Some(range));
        assert_eq!((refused.status, refused.header("Content-Range")), (416, Some("bytes */*")), "{range}");
    }
    thread::sleep(Duration::from_millis(50));
    assert_eq!(navidrome.calls().len(), before);
    assert_eq!(desk.song_here(&server, "abc"), None, "none of that started a song");
}

#[test]
fn the_song_that_plays_next_is_fetched_once_the_one_asked_for_is_all_here() {
    let (one, two, three) = (noise(PART as usize * 3, 51), noise(PART as usize * 2 + 9, 52), noise(700_000, 53));
    let line = Line::up();
    line.slow_ms.store(20, Ordering::SeqCst);
    let navidrome = navidrome(vec![("one", one.clone()), ("two", two.clone()), ("three", three.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    // Named before any song was asked for: nothing is fetched yet.
    desk.then(&server, Some("two"));
    thread::sleep(Duration::from_millis(80));
    assert_eq!(navidrome.calls().len(), 0);

    // The player asks for the first song. All of it comes, and then all of the one after it, unasked.
    assert_eq!(desk.answer_ahead(&server, "/song/one", Some("bytes=0-1")).status, 206);
    until("the next song to be here", || whole(&desk, &server, "two"));
    assert!(whole(&desk, &server, "one"));
    let order: Vec<String> = navidrome.calls().iter().map(|call| call.param("id").unwrap().to_string()).collect();
    let first_of_two = order.iter().position(|id| id == "two").unwrap();
    assert!(order[..first_of_two].iter().all(|id| id == "one") && order[first_of_two..].iter().all(|id| id == "two"), "{order:?}");
    assert_eq!(parts_asked(&navidrome, "two"), [(0, FIRST - 1), (FIRST, FIRST + PART - 1), (FIRST + PART, two.len() as u64 - 1)]);

    // The line drops. The song ends and the next one plays, with no line at all.
    line.down_from(0);
    let before = navidrome.calls().len();
    assert_eq!(played(&desk, &server, "/song/one"), one);
    assert_eq!(played(&desk, &server, "/song/two"), two);
    assert_eq!(navidrome.calls().len(), before);

    // The line is back. The second song is the one playing now, and the one after it is named: it is
    // fetched at once, since nothing of the second is left to fetch.
    line.down_from(u64::MAX);
    desk.then(&server, Some("three"));
    until("the third song to be here", || whole(&desk, &server, "three"));
    assert_eq!(parts_asked(&navidrome, "three"), [(0, FIRST - 1), (FIRST, three.len() as u64 - 1)]);
    // Naming it again, naming the song that is playing, and naming nothing fetch nothing.
    let before = navidrome.calls().len();
    desk.then(&server, Some("three"));
    desk.then(&server, Some("two"));
    desk.then(&server, None);
    // Nor does a name that is not an id: nothing is next then.
    desk.then(&server, Some("a\nb"));
    desk.then(&server, Some(""));
    assert_eq!(desk.answer_ahead(&server, "/song/two", Some("bytes=5-6")).status, 206);
    thread::sleep(Duration::from_millis(80));
    assert_eq!(navidrome.calls().len(), before);
    assert_eq!(played(&desk, &server, "/song/three"), three);
}

#[test]
fn only_one_song_is_the_next_and_it_waits_for_the_one_asked_for() {
    let (one, two, three) = (noise(PART as usize * 4, 54), noise(PART as usize * 4, 55), noise(PART as usize * 2, 56));
    let line = Line::up();
    line.slow_ms.store(20, Ordering::SeqCst);
    let navidrome = navidrome(vec![("one", one.clone()), ("two", two), ("three", three.clone())], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(5000));

    // While the song asked for is still coming, nothing of the next is fetched.
    assert_eq!(desk.answer_ahead(&server, "/song/one", Some("bytes=0-1")).status, 206);
    desk.then(&server, Some("two"));
    until("the first song to be here", || whole(&desk, &server, "one"));
    let order: Vec<String> = navidrome.calls().iter().map(|call| call.param("id").unwrap().to_string()).collect();
    assert!(order.iter().take(5).all(|id| id == "one"), "{order:?}");

    // The second is on its way when the queue changes and another song is next. The second stops where it
    // is, and the third comes whole.
    until("the second song to start coming", || desk.song_here(&server, "two").is_some());
    desk.then(&server, Some("three"));
    until("the third song to be here", || whole(&desk, &server, "three"));
    let here = desk.song_here(&server, "two").unwrap();
    assert!(here.0 < here.1, "{here:?}");
    let asked = parts_asked(&navidrome, "two").len();
    thread::sleep(Duration::from_millis(100));
    assert_eq!((parts_asked(&navidrome, "two").len(), desk.song_here(&server, "two")), (asked, Some(here)));

    // The listener skips to the third: it is here already, and the song named after it starts coming.
    desk.then(&server, Some("two"));
    let before = parts_asked(&navidrome, "three").len();
    assert_eq!(played(&desk, &server, "/song/three"), three);
    assert_eq!(parts_asked(&navidrome, "three").len(), before);
    until("the second song to be here", || whole(&desk, &server, "two"));
    let fetched: u64 = parts_asked(&navidrome, "two").iter().map(|&(from, to)| to - from + 1).sum();
    assert_eq!(fetched, PART * 4, "it went on from where it stopped");
    assert_eq!(played(&desk, &server, "/song/one"), one, "and the first is still kept");
}

#[test]
fn the_next_song_never_takes_the_room_of_the_one_that_is_playing() {
    let mb = 1_000_000usize;
    let songs = vec![("old", noise(mb, 61)), ("now", noise(2 * mb, 62)), ("small", noise(mb, 63)), ("large", noise(2 * mb, 64)), ("missing-not", noise(mb / 2, 65))];
    let line = Line::up();
    let navidrome = navidrome(songs.clone(), &line);
    let server = sign_in(&navidrome);
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = lines.clone();
    // Room for three of the small ones.
    let desk = Arc::new(desk(5000).keeping_songs(3 * mb as u64).recording(move |line| into.lock().unwrap().push(line)));

    assert_eq!(desk.answer_ahead(&server, "/song/old", Some("bytes=0-1")).status, 206);
    until("the old song to be here", || whole(&desk, &server, "old"));
    // The song playing now takes two thirds of the room. The next one is as big: there is no room for it
    // beside the one playing, so it is left for when it is asked for. The old song stays.
    desk.then(&server, Some("large"));
    assert_eq!(desk.answer_ahead(&server, "/song/now", Some("bytes=0-1")).status, 206);
    until("the record to say there is no room", || lines.lock().unwrap().iter().any(|line| line.ends_with("/song/large ahead: not fetched yet, there is no room for it beside the song asked for last")));
    assert_eq!(parts_asked(&navidrome, "large"), [(0, FIRST - 1)], "one part was asked for, to learn how big it is");
    assert_eq!((desk.song_here(&server, "large"), whole(&desk, &server, "now"), whole(&desk, &server, "old")), (None, true, true));

    // A smaller one fits beside the one playing: the old song makes room, the one playing never does.
    desk.then(&server, Some("small"));
    until("the small song to be here", || whole(&desk, &server, "small"));
    assert_eq!((desk.song_here(&server, "old"), whole(&desk, &server, "now")), (None, true));

    // A next song that Navidrome does not have fails quietly, and is not asked for over and over.
    desk.then(&server, Some("nothing"));
    until("the missing song to have been asked for", || !parts_asked(&navidrome, "nothing").is_empty());
    thread::sleep(Duration::from_millis(60));
    desk.then(&server, Some("nothing"));
    assert_eq!(desk.answer_ahead(&server, "/song/now", Some("bytes=7-8")).status, 206);
    thread::sleep(Duration::from_millis(60));
    assert_eq!(parts_asked(&navidrome, "nothing").len(), 1);
    // When the player asks for it, it is tried anew and says why.
    let none = desk.answer_ahead(&server, "/song/nothing", Some("bytes=0-"));
    assert_eq!((none.status, text(&none)), (404, "Navidrome has nothing with that id."));
    assert_eq!(parts_asked(&navidrome, "nothing").len(), 2);

    // The large one, asked for by the player now, is kept: the ones before it make room.
    assert_eq!(played(&desk, &server, "/song/large"), songs[3].1);
    until("the large song to be here", || whole(&desk, &server, "large"));
    assert_eq!(desk.song_here(&server, "now"), None);

    // Signing out forgets which song is next, too.
    desk.then(&server, Some("missing-not"));
    until("the last one to be here", || whole(&desk, &server, "missing-not"));
    desk.forget_songs();
    let before = navidrome.calls().len();
    assert_eq!(desk.answer_ahead(&server, "/song/old", Some("bytes=0-1")).status, 206);
    until("the old song to be here again", || whole(&desk, &server, "old"));
    thread::sleep(Duration::from_millis(60));
    assert_eq!(navidrome.calls().len() - before, 2, "the old song's two parts, and nothing of any other");
}

#[test]
fn the_app_can_say_whether_a_song_arrives_when_a_player_only_says_not_supported() {
    let flac = [&b"fLaC"[..], &noise(600_000, 81)].concat();
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", flac.clone()), ("big", [&b"fLaC"[..], &noise(900_000, 82)].concat()), ("noise", noise(5000, 83))], &line);
    let server = sign_in(&navidrome);
    let desk = Arc::new(desk(300).keeping_songs(700_000));

    // A song that arrives: its start is described. Asking starts the fetching, as a player's asking does.
    assert_eq!(desk.look_at_song(&server, "abc"), (true, "206, audio/flac, 4 bytes, the start of a FLAC file".to_string()));
    until("the song to be here", || whole(&desk, &server, "abc"));
    // Once it is here, a look asks Navidrome nothing, and works with the line down.
    line.down_from(0);
    let before = navidrome.calls().len();
    assert_eq!(desk.look_at_song(&server, "abc"), (true, "206, audio/flac, 4 bytes, the start of a FLAC file".to_string()));
    assert_eq!(navidrome.calls().len(), before);

    // A song that does not arrive: the sentence says why. With the line down, after the wait.
    let began = Instant::now();
    let (arrived, said) = desk.look_at_song(&server, "noise");
    assert!(began.elapsed() >= Duration::from_millis(300));
    assert_eq!((arrived, said.as_str()), (false, "The next part of the song has not come: Navidrome's address answered with HTTP 502. It is fetched as soon as Navidrome can be reached. Press Play to go on."));
    // The line comes back, and the song comes by itself: it is still the one asked for last. What arrives
    // is said as it is, FLAC or not.
    line.down_from(u64::MAX);
    until("the other song to be here", || whole(&desk, &server, "noise"));
    assert_eq!(desk.look_at_song(&server, "noise"), (true, "206, audio/flac, 4 bytes, not a kind of file this knows by its first bytes".to_string()));
    assert_eq!(desk.look_at_song(&server, "nothing"), (false, "Navidrome has nothing with that id.".to_string()));
    assert_eq!(desk.look_at_song(&server, "forbidden"), (false, "Navidrome's address answered with HTTP 403.".to_string()));
    // A song too big to keep is looked at by asking Navidrome for its start.
    assert_eq!(desk.look_at_song(&server, "big"), (true, "206, audio/flac, 4 bytes, the start of a FLAC file".to_string()));
    assert_eq!(desk.song_here(&server, "big"), None);
    assert_eq!(parts_asked(&navidrome, "big").last(), Some(&(0, 3)));

    // What is not an id is not asked for.
    let before = navidrome.calls().len();
    for id in ["", "a\nb", &"x".repeat(201)] {
        assert_eq!(desk.look_at_song(&server, id), (false, "That is not the id of a song.".to_string()), "{id:?}");
    }
    assert_eq!(navidrome.calls().len(), before);
}

// ---- Songs kept on disk

/// A folder of its own for one test, deleted when the test is done.
struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("atlas-desk-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }

    /// How many kept songs are in it, and how many files that are anything else.
    fn holds(&self) -> (usize, usize) {
        let names: Vec<String> = std::fs::read_dir(&self.0).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        let songs = names.iter().filter(|name| name.ends_with(".song")).count();
        (songs, names.len() - songs)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A desk that keeps songs in a folder, with a record. Making another on the same folder is the app being
/// closed and opened again.
fn desk_on(folder: &Folder, room: u64) -> (Arc<Desk>, Arc<Mutex<Vec<String>>>) {
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = lines.clone();
    (Arc::new(desk(5000).keeping_on_disk(&folder.0, room).recording(move |line| into.lock().unwrap().push(line))), lines)
}

fn said(lines: &Arc<Mutex<Vec<String>>>, what: &str) -> bool {
    lines.lock().unwrap().iter().any(|line| line.contains(what))
}

#[test]
fn a_song_that_is_all_here_goes_to_disk_and_plays_after_the_app_is_opened_again() {
    let song = noise(PART as usize * 2 + 4321, 101);
    let total = song.len() as u64;
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let folder = Folder::new();
    let (desk, lines) = desk_on(&folder, 50_000_000);
    assert!(!desk.song_on_disk(&server, "abc"));

    assert_eq!(desk.answer_ahead(&server, "/song/abc", Some("bytes=0-1")).status, 206);
    until("the song to be on disk", || desk.song_on_disk(&server, "abc"));
    assert_eq!(folder.holds(), (1, 0), "one file, and nothing left from the writing");
    assert_eq!(desk.song_here(&server, "abc"), Some((total, total)));
    until("the record to say so", || said(&lines, "/song/abc kept on disk. 1 song there, 2.1 MB"));

    // It is answered from the disk now, exactly as it was from memory, and Navidrome is asked nothing: it
    // was fetched a moment ago, so it is what Navidrome has.
    let before = navidrome.calls().len();
    for range in ["bytes=0-", "bytes=0-1", "bytes=300000-", "bytes=-200", "bytes=5-9", "bytes=2000000-99999999"] {
        assert_eq!(desk.answer_ahead(&server, "/song/abc", Some(range)), media::answer(&server, "/song/abc", Some(range)), "{range}");
    }
    let compared = navidrome.calls().len() - before;
    assert_eq!(played(&desk, &server, "/song/abc"), song);
    let past = desk.answer_ahead(&server, "/song/abc", Some(&format!("bytes={total}-")));
    assert_eq!((past.status, past.header("Content-Range")), (416, Some(format!("bytes */{total}").as_str())));
    thread::sleep(Duration::from_millis(60));
    assert_eq!(navidrome.calls().len() - before, compared, "only the calls made here to compare with");
    assert!(!said(&lines, "from disk"));

    // The app is closed and opened again, with no line. The song plays.
    line.down_from(0);
    let (desk, lines) = desk_on(&folder, 50_000_000);
    assert!(desk.song_on_disk(&server, "abc"));
    assert_eq!(desk.song_here(&server, "abc"), Some((total, total)));
    let before = navidrome.calls().len();
    assert_eq!(played(&desk, &server, "/song/abc"), song);
    assert!(desk.look_at_song(&server, "abc").0);
    until("the record to say where it came from", || said(&lines, &format!("/song/abc from disk, {total} bytes")));
    // Navidrome was asked once how long the file is now, could not be reached, and the kept song stays.
    thread::sleep(Duration::from_millis(80));
    assert_eq!(parts_asked(&navidrome, "abc")[before..], [(0, 0)]);
    assert!(desk.song_on_disk(&server, "abc"));

    // Opened once more with the line up: asked once, the length is the same, the song stays.
    line.down_from(u64::MAX);
    let (desk, lines) = desk_on(&folder, 50_000_000);
    let before = navidrome.calls().len();
    assert_eq!(played(&desk, &server, "/song/abc"), song);
    thread::sleep(Duration::from_millis(80));
    assert_eq!(parts_asked(&navidrome, "abc")[before..], [(0, 0)]);
    assert!(desk.song_on_disk(&server, "abc") && !said(&lines, "deleted"));
    for line in lines.lock().unwrap().iter() {
        assert!(!line.contains(PASSWORD) && !line.contains(USER) && !line.contains("127.0.0.1"), "{line}");
    }
}

#[test]
fn a_kept_song_that_navidrome_no_longer_has_as_it_was_is_deleted() {
    let song = noise(400_000, 102);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone()), ("def", noise(300_000, 103))], &line);
    let server = sign_in(&navidrome);
    let folder = Folder::new();
    let (desk, _) = desk_on(&folder, 50_000_000);
    for id in ["abc", "def"] {
        assert_eq!(desk.answer_ahead(&server, &format!("/song/{id}"), Some("bytes=0-1")).status, 206);
        until("the song to be on disk", || desk.song_on_disk(&server, id));
    }

    // The file is changed on the server while the app is closed. Opened again, the kept song is answered
    // once, found to be of another length, and deleted. Asked for again, it is fetched as it is now.
    line.grown.store(true, Ordering::SeqCst);
    let (desk, lines) = desk_on(&folder, 50_000_000);
    let first = desk.answer_ahead(&server, "/song/abc", Some("bytes=0-99"));
    assert_eq!((first.status, &first.body[..]), (206, &song[..100]));
    until("the kept song to be deleted", || !desk.song_on_disk(&server, "abc"));
    until("the record to say why", || said(&lines, "/song/abc on disk: the file on the server is another one now. The kept one is deleted"));
    assert_eq!(folder.holds(), (1, 0));
    assert_eq!(played(&desk, &server, "/song/abc"), grown(&song));
    until("the new one to be on disk", || desk.song_on_disk(&server, "abc"));
    assert_eq!(desk.song_here(&server, "abc"), Some((song.len() as u64 + 7, song.len() as u64 + 7)));

    // Navidrome no longer has the other song at all.
    line.gone.store(true, Ordering::SeqCst);
    let (desk, lines) = desk_on(&folder, 50_000_000);
    assert_eq!(desk.answer_ahead(&server, "/song/def", Some("bytes=0-1")).status, 206);
    until("the kept song to be deleted", || !desk.song_on_disk(&server, "def"));
    until("the record to say why", || said(&lines, "/song/def on disk: Navidrome no longer has the song. The kept one is deleted"));
}

#[test]
fn the_disk_has_room_of_its_own_and_the_next_song_knows_what_is_on_it() {
    let mb = 1_000_000usize;
    let songs = vec![("a", noise(mb, 111)), ("b", noise(mb, 112)), ("c", noise(mb / 2, 113)), ("big", noise(2 * mb, 114))];
    let line = Line::up();
    let navidrome = navidrome(songs.clone(), &line);
    let server = sign_in(&navidrome);
    let folder = Folder::new();
    // Room on disk for one of the first two and the third, with their first lines.
    let (desk, lines) = desk_on(&folder, 1_600_000);

    assert_eq!(desk.answer_ahead(&server, "/song/a", Some("bytes=0-1")).status, 206);
    until("the first song to be on disk", || desk.song_on_disk(&server, "a"));
    assert_eq!(desk.answer_ahead(&server, "/song/b", Some("bytes=0-1")).status, 206);
    until("the second song to be on disk", || desk.song_on_disk(&server, "b"));
    assert!(!desk.song_on_disk(&server, "a"), "the one asked for longest ago made room");
    assert_eq!((folder.holds(), desk.song_here(&server, "a")), ((1, 0), None));

    // A song bigger than all the room on disk stays in memory, and plays from there.
    assert_eq!(desk.answer_ahead(&server, "/song/big", Some("bytes=0-1")).status, 206);
    until("the record to say it is too big", || said(&lines, "/song/big is too big for the room on disk. It stays in memory"));
    assert_eq!((desk.song_on_disk(&server, "big"), desk.song_here(&server, "big"), desk.song_on_disk(&server, "b")), (false, Some((2_000_000, 2_000_000)), true));
    line.down_from(0);
    assert_eq!(played(&desk, &server, "/song/big"), songs[3].1);
    line.down_from(u64::MAX);

    // The app is opened again. The song asked for is on disk, so nothing of it is left to fetch, and the
    // song named as next is fetched at once and kept.
    let (desk, _) = desk_on(&folder, 1_600_000);
    desk.then(&server, Some("c"));
    assert_eq!(desk.answer_ahead(&server, "/song/b", Some("bytes=0-1")).status, 206);
    until("the next song to be on disk", || desk.song_on_disk(&server, "c"));
    assert!(desk.song_on_disk(&server, "b"), "both fit");
    // A next song that is on disk already is not fetched.
    thread::sleep(Duration::from_millis(60));
    let before = navidrome.calls().len();
    assert_eq!(desk.answer_ahead(&server, "/song/c", Some("bytes=0-1")).status, 206);
    desk.then(&server, Some("b"));
    thread::sleep(Duration::from_millis(60));
    assert_eq!(navidrome.calls().len(), before);
}

#[test]
fn signing_out_deletes_the_songs_on_disk() {
    let line = Line::up();
    let navidrome = navidrome(vec![("a", noise(300_000, 121)), ("b", noise(PART as usize * 3, 122))], &line);
    let server = sign_in(&navidrome);
    let folder = Folder::new();
    let (desk, _) = desk_on(&folder, 50_000_000);
    assert_eq!(desk.answer_ahead(&server, "/song/a", Some("bytes=0-1")).status, 206);
    until("the song to be on disk", || desk.song_on_disk(&server, "a"));
    std::fs::write(folder.0.join("notes.txt"), b"mine").unwrap();
    // Another is on its way when the person signs out. It is not kept after all.
    line.slow_ms.store(25, Ordering::SeqCst);
    assert_eq!(desk.answer_ahead(&server, "/song/b", Some("bytes=0-1")).status, 206);
    desk.forget_songs();
    assert_eq!((desk.song_on_disk(&server, "a"), desk.song_here(&server, "a"), desk.song_here(&server, "b")), (false, None, None));
    thread::sleep(Duration::from_millis(200));
    assert_eq!(folder.holds(), (0, 1), "only what the app did not write is left");
    // Opened again: nothing is there.
    let (desk, _) = desk_on(&folder, 50_000_000);
    assert!(!desk.song_on_disk(&server, "a") && !desk.song_on_disk(&server, "b"));
}

#[test]
fn a_song_that_is_being_written_when_the_person_signs_out_is_not_kept() {
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", noise(400_000, 125))], &line);
    let server = sign_in(&navidrome);
    let folder = Folder::new();
    // The record's line "all of it is here" comes just before the song is written to disk. The person signs
    // out at that very moment, but not before the player has its first part: a song that is put away while a player waits
    // for it is another matter.
    let slot: Arc<Mutex<Option<Arc<Desk>>>> = Arc::new(Mutex::new(None));
    let (held, done, answered) = (slot.clone(), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (did, has_it) = (done.clone(), answered.clone());
    let desk = Arc::new(desk(5000).keeping_on_disk(&folder.0, 50_000_000).recording(move |line| {
        if line.contains("all of it is here") {
            until("the player to have its first part", || has_it.load(Ordering::SeqCst));
            held.lock().unwrap().as_ref().unwrap().forget_songs();
            did.store(true, Ordering::SeqCst);
        }
    }));
    *slot.lock().unwrap() = Some(desk.clone());

    assert_eq!(desk.answer_ahead(&server, "/song/abc", Some("bytes=0-1")).status, 206);
    answered.store(true, Ordering::SeqCst);
    until("the sign-out to have happened", || done.load(Ordering::SeqCst));
    // Whoever fetches a song holds the desk until the song is written, or thrown away again. Once the desk is the test's
    // alone, nothing more comes to the folder, however long the disk took.
    *slot.lock().unwrap() = None;
    until("the fetching to be over", || Arc::strong_count(&desk) == 1);
    assert_eq!((folder.holds(), desk.song_on_disk(&server, "abc"), desk.song_here(&server, "abc")), ((0, 0), false, None));
}

#[test]
fn a_kept_file_that_was_damaged_is_deleted_and_the_song_is_fetched() {
    let song = noise(600_000, 131);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let folder = Folder::new();
    let (desk, lines) = desk_on(&folder, 50_000_000);
    assert_eq!(desk.answer_ahead(&server, "/song/abc", Some("bytes=0-1")).status, 206);
    until("the song to be on disk", || desk.song_on_disk(&server, "abc"));

    // The file is cut short behind the app's back.
    let path = std::fs::read_dir(&folder.0).unwrap().flatten().next().unwrap().path();
    let whole = std::fs::read(&path).unwrap();
    std::fs::write(&path, &whole[..whole.len() - 50_000]).unwrap();
    // A part that is still there reads. One that is not is fetched, and is right.
    let start = desk.answer_ahead(&server, "/song/abc", Some("bytes=0-99"));
    assert_eq!((start.status, &start.body[..]), (206, &song[..100]));
    let end = desk.answer_ahead(&server, "/song/abc", Some("bytes=580000-"));
    assert_eq!((end.status, &end.body[..]), (206, &song[580_000..]));
    assert!(said(&lines, "/song/abc on disk could not be read"));
    // It is kept again, whole.
    until("the song to be on disk again", || desk.song_on_disk(&server, "abc"));
    line.down_from(0);
    assert_eq!(played(&desk, &server, "/song/abc"), song);
}

#[test]
fn a_folder_that_cant_be_used_keeps_songs_in_memory_as_before() {
    let song = noise(500_000, 141);
    let line = Line::up();
    let navidrome = navidrome(vec![("abc", song.clone())], &line);
    let server = sign_in(&navidrome);
    let folder = Folder::new();
    std::fs::create_dir_all(&folder.0).unwrap();
    let blocked = Folder(folder.0.join("in-the-way"));
    std::fs::write(&blocked.0, b"a file").unwrap();
    let (desk, lines) = desk_on(&blocked, 50_000_000);

    assert_eq!(desk.answer_ahead(&server, "/song/abc", Some("bytes=0-1")).status, 206);
    until("the record to say it could not be kept", || said(&lines, "/song/abc could not be kept on disk ("));
    assert!(lines.lock().unwrap().iter().any(|line| line.ends_with("It stays in memory")));
    assert_eq!((desk.song_on_disk(&server, "abc"), desk.song_here(&server, "abc")), (false, Some((500_000, 500_000))));
    line.down_from(0);
    assert_eq!(played(&desk, &server, "/song/abc"), song);
    assert_eq!(std::fs::read(&blocked.0).unwrap(), b"a file");
    std::mem::forget(blocked);
}

#[test]
fn library_snapshots_survive_a_restart_are_private_and_refresh_on_reconnection() {
    use audio_probe::offline::Snapshots;
    use serde_json::json;
    let nav = FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getCoverArt" => Reply::page(200, "image/jpeg", b"a picture"),
        _ => Reply::page(503, "text/plain", b"down"),
    });
    let server = sign_in(&nav);
    let other = Server::new(&nav.base, "other", PASSWORD).unwrap();
    let folder = Folder::new();
    let open = || {
        let pages = Snapshots::default();
        pages.open(&folder.0, 1);
        pages
    };
    open().page(&server, "songs/title/0", || Ok(json!([1]))).unwrap();
    let pages = open();
    assert!(pages.page(&server, "songs/title/0", || Err("refused".into())).is_err());
    let address = nav.base.clone();
    assert!(server.ping().is_err());
    assert!(other.ping().is_err());
    assert_eq!(pages.page(&server, "songs/title/0", || panic!()).unwrap(), json!([1]));
    assert!(pages.page(&server, "songs/title/100", || panic!()).is_err());
    assert!(pages.page(&other, "songs/title/0", || panic!()).is_err());
    let back = Server::new(&address, USER, PASSWORD).unwrap();
    pages.page(&back, "songs/title/0", || Ok(json!([2]))).unwrap();
    assert_eq!(pages.page(&server, "songs/title/0", || panic!()).unwrap(), json!([2]));
}

#[test]
fn offline_cover_is_scoped_to_the_account_and_revision() {
    let nav = FakeNavidrome::start(|call| match call.path.as_str() {
        "/rest/getCoverArt" => Reply::page(200, "image/jpeg", b"a picture"),
        _ => Reply::page(503, "text/plain", b"down"),
    });
    let server = sign_in(&nav);
    let other = Server::new(&nav.base, "other", PASSWORD).unwrap();
    let folder = Folder::new();
    let first = Desk::new(1);
    first.keep_covers(&folder.0);
    let path = "/cover/abc/400/v1";
    assert_eq!(first.answer(&server, path, None).status, 200);
    assert!(server.ping().is_err());
    assert!(other.ping().is_err());
    let second = Desk::new(1);
    second.keep_covers(&folder.0);
    let picture = second.answer(&server, path, None);
    assert_eq!(picture.header("Content-Type"), Some("image/jpeg"));
    assert_eq!(picture.body, b"a picture");
    assert_eq!(second.answer(&other, path, None).status, 404);
    assert_eq!(second.answer(&server, "/cover/abc/400/v2", None).status, 404);
}

/// New pages came in while the app runs. What was on show is back at once, from the disk, and the ask after
/// that goes to Navidrome again.
#[test]
fn a_page_loaded_again_gets_the_saved_library_first_and_then_the_real_one() {
    use audio_probe::offline::Snapshots;
    use serde_json::json;
    use std::time::Duration;
    let nav = FakeNavidrome::start(|_| Reply::ok(""));
    let server = sign_in(&nav);
    let folder = Folder::new();
    let pages = Snapshots::default();
    pages.open(&folder.0, 1);
    let ask = |page: &str, now: i32| pages.page(&server, page, || Ok(json!(now))).unwrap();
    assert_eq!(ask("albums", 1), json!(1));
    pages.saved_first(Duration::from_secs(60));
    assert!(pages.in_a_hurry());
    assert_eq!([ask("albums", 2), ask("albums", 2)], [json!(1), json!(2)]);
    assert_eq!(ask("artists", 3), json!(3), "nothing was saved of this one");
    pages.saved_first(Duration::ZERO);
    assert_eq!((pages.in_a_hurry(), ask("albums", 4)), (false, json!(4)));
}
