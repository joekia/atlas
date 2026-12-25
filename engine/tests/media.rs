//! What the app's pages ask for by address, against a pretend Navidrome on this machine: covers, and a song's
//! sound in the parts a player asks for.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use audio_probe::media::{self, Answer, Desk, FIRST, PART};
use audio_probe::subsonic::Server;
use common::*;
use md5::{Digest, Md5};

const USER: &str = "joey";
const PASSWORD: &str = "open-sesame-42";

fn sign_in(navidrome: &FakeNavidrome) -> Server {
    Server::new(&navidrome.base, USER, PASSWORD).unwrap()
}

/// A pretend Navidrome that holds one song and one cover, and sends a part of the song when asked for one.
fn with_a_song(song: Vec<u8>) -> FakeNavidrome {
    FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/stream" => Reply::file(call, "audio/flac", &song),
        "/rest/getCoverArt" => Reply::page(200, "image/jpeg", b"a picture"),
        _ => Reply::refused(70, "not found"),
    })
}

fn text(answer: &Answer) -> &str {
    std::str::from_utf8(&answer.body).unwrap()
}

/// Three and a bit parts' worth of bytes that are nowhere the same twice in a row.
fn a_song() -> Vec<u8> {
    noise(PART as usize * 3 + 12_345, 21)
}

#[test]
fn a_player_gets_the_part_it_asks_for_and_is_told_which_it_is() {
    let song = a_song();
    let navidrome = with_a_song(song.clone());
    let server = sign_in(&navidrome);
    let total = song.len();

    // "The first two bytes": how a player starts.
    let answer = media::answer(&server, "/song/song-1", Some("bytes=0-1"));
    assert_eq!((answer.status, answer.body.as_slice()), (206, &song[..2]));
    assert_eq!(answer.header("Content-Range"), Some(format!("bytes 0-1/{total}").as_str()));
    assert_eq!(answer.header("Content-Length"), Some("2"));
    assert_eq!(answer.header("Content-Type"), Some("audio/flac"));
    assert_eq!(answer.header("Accept-Ranges"), Some("bytes"));

    // A part from the middle.
    let answer = media::answer(&server, "/song/song-1", Some("bytes=1000-1999"));
    assert_eq!(answer.status, 206);
    assert!(answer.body == song[1000..2000]);
    assert_eq!(answer.header("Content-Range"), Some(format!("bytes 1000-1999/{total}").as_str()));

    // What Navidrome was asked: the raw file, and exactly that part.
    let calls = navidrome.calls();
    assert_eq!(calls.len(), 2);
    for (call, range) in calls.iter().zip(["bytes=0-1", "bytes=1000-1999"]) {
        assert_eq!((call.path.as_str(), call.param("id"), call.param("format")), ("/rest/stream", Some("song-1"), Some("raw")));
        assert_eq!(call.header("range"), Some(range));
    }
}

#[test]
fn no_answer_holds_more_than_one_megabyte_however_much_is_asked_for() {
    let song = a_song();
    let navidrome = with_a_song(song.clone());
    let server = sign_in(&navidrome);
    let total = song.len();
    // From the start of the song: a small answer, so that the song starts soon.
    for range in ["bytes=0-", format!("bytes=0-{}", total - 1).as_str(), "bytes=0-99999999999"] {
        let answer = media::answer(&server, "/song/song-1", Some(range));
        assert_eq!(answer.status, 206, "{range}");
        assert_eq!(answer.body.len() as u64, FIRST, "{range}");
        assert!(answer.body == song[..FIRST as usize], "{range}");
        assert_eq!(answer.header("Content-Range"), Some(format!("bytes 0-{}/{total}", FIRST - 1).as_str()), "{range}");
    }
    // Navidrome was asked for that much and no more.
    assert!(navidrome.calls().iter().all(|call| call.header("range") == Some(format!("bytes=0-{}", FIRST - 1).as_str())));
    // From anywhere else: a megabyte.
    for (from, range) in [(1, "bytes=1-".to_string()), (FIRST, format!("bytes={FIRST}-")), (PART, format!("bytes={PART}-{}", total - 1))] {
        let answer = media::answer(&server, "/song/song-1", Some(range.as_str()));
        assert_eq!((answer.status, answer.body.len() as u64), (206, PART), "{range}");
        assert!(answer.body == song[from as usize..(from + PART) as usize], "{range}");
        assert_eq!(navidrome.calls().pop().unwrap().header("range"), Some(format!("bytes={from}-{}", from + PART - 1).as_str()), "{range}");
    }
    // Less than a small answer holds is given as asked.
    let answer = media::answer(&server, "/song/song-1", Some("bytes=0-99"));
    assert_eq!((answer.status, answer.body.len()), (206, 100));
    // The end of the file: what is left, which is less.
    let answer = media::answer(&server, "/song/song-1", Some(format!("bytes={}-", PART * 3).as_str()));
    assert_eq!((answer.status, answer.body.len()), (206, 12_345));
    assert_eq!(answer.header("Content-Range"), Some(format!("bytes {}-{}/{total}", PART * 3, total - 1).as_str()));
}

/// The way a player takes a song: ask from where the last answer ended, until the file's length is reached.
#[test]
fn a_song_taken_part_by_part_is_the_file_byte_for_byte() {
    let song = a_song();
    let navidrome = with_a_song(song.clone());
    let server = sign_in(&navidrome);
    let (mut got, mut asked) = (Vec::new(), 0);
    while got.len() < song.len() {
        let answer = media::answer(&server, "/song/song-1", Some(format!("bytes={}-", got.len()).as_str()));
        assert_eq!(answer.status, 206);
        assert_eq!(answer.header("Content-Range"), Some(format!("bytes {}-{}/{}", got.len(), got.len() + answer.body.len() - 1, song.len()).as_str()));
        got.extend_from_slice(&answer.body);
        asked += 1;
        assert!(asked <= 4, "four answers hold this song");
    }
    assert_eq!(asked, 4);
    assert_eq!(Md5::digest(&got), Md5::digest(&song));
}

#[test]
fn the_last_bytes_of_a_song_can_be_asked_for() {
    let song = a_song();
    let navidrome = with_a_song(song.clone());
    let server = sign_in(&navidrome);
    let total = song.len();
    let answer = media::answer(&server, "/song/song-1", Some("bytes=-500"));
    assert_eq!(answer.status, 206);
    assert!(answer.body == song[total - 500..]);
    assert_eq!(answer.header("Content-Range"), Some(format!("bytes {}-{}/{total}", total - 500, total - 1).as_str()));
    // More than the file holds: from its start, and as much as an answer with the start holds.
    let answer = media::answer(&server, "/song/song-1", Some("bytes=-99999999999"));
    assert_eq!((answer.status, answer.body.len() as u64), (206, FIRST));
    assert_eq!(answer.header("Content-Range"), Some(format!("bytes 0-{}/{total}", FIRST - 1).as_str()));
}

#[test]
fn a_part_the_song_does_not_have_is_refused_as_such() {
    let song = noise(5_000, 4);
    let navidrome = with_a_song(song.clone());
    let server = sign_in(&navidrome);
    // Past the end: Navidrome is asked, and says so.
    let answer = media::answer(&server, "/song/song-1", Some("bytes=5000-"));
    assert_eq!((answer.status, text(&answer)), (416, "The song has no such part."));
    assert_eq!(answer.header("Content-Range"), Some("bytes */*"));
    assert_eq!(navidrome.calls().len(), 1);
    // Not a part at all: refused here, and Navidrome is not asked.
    for wrong in ["bytes=5-2", "items=0-1", "bytes=0-1,5-6", "bytes=abc", "nonsense"] {
        let answer = media::answer(&server, "/song/song-1", Some(wrong));
        assert_eq!(answer.status, 416, "{wrong}");
    }
    assert_eq!(navidrome.calls().len(), 1);
}

#[test]
fn a_caller_that_asks_for_no_part_gets_the_whole_song() {
    let song = noise(70_000, 5);
    let navidrome = with_a_song(song.clone());
    let answer = media::answer(&sign_in(&navidrome), "/song/song-1", None);
    assert_eq!(answer.status, 200);
    assert!(answer.body == song);
    assert_eq!(answer.header("Content-Length"), Some("70000"));
    assert_eq!(answer.header("Content-Range"), None);
    assert_eq!(navidrome.calls()[0].header("range"), None);
}

#[test]
fn a_whole_song_cut_off_on_the_way_is_not_handed_on_as_whole() {
    let song = noise(70_000, 5);
    let navidrome = FakeNavidrome::start(move |_| Reply::audio_cut_off("audio/flac", &song, 30_000));
    let answer = media::answer(&sign_in(&navidrome), "/song/song-1", None);
    assert_eq!((answer.status, text(&answer)), (502, "The connection to Navidrome dropped before the whole song arrived."));
}

#[test]
fn a_cover_comes_whole_and_at_the_size_asked_for() {
    let navidrome = with_a_song(Vec::new());
    let server = sign_in(&navidrome);
    let answer = media::answer(&server, "/cover/al-2Zn8mPq0_66f1a2b3", None);
    assert_eq!((answer.status, answer.body.as_slice()), (200, &b"a picture"[..]));
    assert_eq!(answer.header("Content-Type"), Some("image/jpeg"));
    assert_eq!(answer.header("Content-Length"), Some("9"));
    let answer = media::answer(&server, "/cover/al-2Zn8mPq0_66f1a2b3/300", Some("bytes=0-1"));
    assert_eq!((answer.status, answer.body.len()), (200, 9), "a cover is sent whole, whatever part is asked for");
    let calls = navidrome.calls();
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|call| call.path == "/rest/getCoverArt" && call.param("id") == Some("al-2Zn8mPq0_66f1a2b3")));
    assert_eq!((calls[0].param("size"), calls[1].param("size")), (None, Some("300")));
}

#[test]
fn an_address_that_names_nothing_is_refused_and_navidrome_is_not_asked() {
    let navidrome = with_a_song(noise(100, 1));
    let server = sign_in(&navidrome);
    for (path, status) in [
        ("/", 404),
        ("", 404),
        ("/album/abc", 404),
        ("/rest/ping", 404),
        ("/song", 400),
        ("/song/", 400),
        ("/cover/", 400),
        ("/song/abc/extra", 404),
        ("/cover/abc/300/more", 404),
        ("/cover/abc/300/v2026-12", 404),
        ("/cover/abc/300/v2026/v2026", 404),
        ("/song/abc/300/v2026", 404),
        ("/cover/abc/0", 400),
        ("/cover/abc/big", 400),
        ("/cover/abc/99999", 400),
        // A % that stands for nothing, and an id with a line break in it.
        ("/song/a%2", 400),
        ("/song/a%zzb", 400),
        ("/song/a%0Ab", 400),
        ("/cover/%FF/300", 400),
    ] {
        let answer = media::answer(&server, path, Some("bytes=0-1"));
        assert_eq!(answer.status, status, "{path}");
        assert!(text(&answer).ends_with('.'), "{path}: {}", text(&answer));
    }
    assert!(navidrome.calls().is_empty());
}

/// Navidrome's ids are not all letters and digits: a disc's cover has a colon in it. Whatever is in one, it
/// reaches Navidrome as the id and as nothing else.
#[test]
fn an_id_with_marks_in_it_reaches_navidrome_as_the_id_and_nothing_more() {
    let navidrome = with_a_song(noise(100, 1));
    let server = sign_in(&navidrome);
    for (path, id) in [
        ("/cover/dc-2Zn8mPq0%3A2_0/300", "dc-2Zn8mPq0:2_0"),
        ("/cover/dc-2Zn8mPq0:2_0", "dc-2Zn8mPq0:2_0"),
        ("/cover/pl-abc/300/v20261217T020608179Z", "pl-abc"),
        ("/cover/al-1/whole", "al-1"),
        ("/cover/pl-abc/whole/v20261217T020608179Z", "pl-abc"),
        ("/song/a%26u%3Dsomeone%26id%3Dother", "a&u=someone&id=other"),
        ("/song/a%2Fb%20c%3Fd%23e", "a/b c?d#e"),
        ("/song/%C3%A9t%C3%A9", "été"),
    ] {
        let answer = media::answer(&server, path, Some("bytes=0-1"));
        assert!(answer.status == 200 || answer.status == 206, "{path}: {}", answer.status);
        let call = navidrome.calls().pop().unwrap();
        assert_eq!(call.param("id"), Some(id), "{path}");
        assert_eq!(call.param("size"), path.contains("/300").then_some("300"), "{path}: whole is the picture as it is");
        assert_eq!(call.param("u"), Some(USER), "{path}: the call is still made as the user who signed in");
        assert_eq!(call.query.iter().filter(|(key, _)| key == "id" || key == "u").count(), 2, "{path}");
    }
}

/// What a record on screen says of an answer, since a page can't see why a picture did not load.
#[test]
fn an_answer_can_be_described_for_the_record() {
    let navidrome = with_a_song(noise(100, 1));
    let server = sign_in(&navidrome);
    assert_eq!(media::describe(&media::answer(&server, "/cover/al-1/300", None)), "200, image/jpeg, 9 bytes, not a kind of file this knows by its first bytes");
    assert_eq!(media::describe(&media::answer(&server, "/cover/al-1/0", None)), "400: That is not a size a cover can have.");
    assert_eq!(media::describe(&media::answer(&server, "/cover/%zz", None)), "400: That address does not name a cover or a song the way it should.");
}

#[test]
fn what_navidrome_refuses_is_said_in_a_sentence_with_a_status_to_match() {
    for (code, status, sentence) in [
        (70, 404, "Navidrome has nothing with that id."),
        (40, 401, "Navidrome refused the sign-in. Check ND_USER and ND_PASS."),
        (50, 502, "Navidrome said no: not allowed (code 50)."),
    ] {
        let navidrome = FakeNavidrome::start(move |_| Reply::refused(code, "not allowed"));
        let server = sign_in(&navidrome);
        for (path, range) in [("/song/song-1", Some("bytes=0-1")), ("/song/song-1", Some("bytes=-5")), ("/song/song-1", None), ("/cover/c-1", None)] {
            let answer = media::answer(&server, path, range);
            assert_eq!((answer.status, text(&answer)), (status, sentence), "{path} {range:?}");
            assert_eq!(answer.header("Content-Type"), Some("text/plain; charset=utf-8"));
        }
    }
}

#[test]
fn a_navidrome_that_is_not_there_or_breaks_is_a_failure_that_names_no_secret() {
    // Nothing listens at this address: the port was free a moment ago, and has been let go of.
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let server = Server::new(&format!("http://127.0.0.1:{port}"), USER, PASSWORD).unwrap();
    for (path, range) in [("/song/song-1", Some("bytes=0-1")), ("/song/song-1", None), ("/cover/c-1", None)] {
        let answer = media::answer(&server, path, range);
        assert_eq!(answer.status, 502, "{path}");
        assert!(text(&answer).starts_with("Couldn't reach Navidrome: "), "{}", text(&answer));
        assert!(!text(&answer).contains(PASSWORD) && !text(&answer).contains(&port.to_string()));
    }
    // A server that answers with an error page.
    let navidrome = FakeNavidrome::start(|_| Reply::page(500, "text/html", b"<h1>oops</h1>"));
    let server = sign_in(&navidrome);
    for (path, range) in [("/song/song-1", Some("bytes=0-1")), ("/song/song-1", None), ("/cover/c-1", None)] {
        let answer = media::answer(&server, path, range);
        assert_eq!((answer.status, text(&answer)), (502, "Navidrome's address answered with HTTP 500."), "{path}");
        for call in navidrome.calls() {
            for key in ["t", "s"] {
                assert!(!text(&answer).contains(call.param(key).unwrap()));
            }
        }
    }
}

/// Runs something that could wait for ever, and fails if it has not ended in twenty seconds. A gate that
/// has gone wrong makes its callers wait, and a test that waits for ever tells nobody anything.
fn in_good_time(what: &'static str, work: impl FnOnce() + Send + 'static) {
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        work();
        let _ = done.send(());
    });
    assert!(wait.recv_timeout(std::time::Duration::from_secs(20)).is_ok(), "{what}: still waiting after 20 seconds, or it stopped part way");
}

/// A page full of albums asks for all its covers at once. The gate lets a few through at a time.
#[test]
fn a_gate_lets_only_so_many_through_at_once_and_everyone_in_the_end() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    in_good_time("forty callers at a gate for three", || {
        let gate = media::Gate::new(3);
        let (inside, most, done) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for _ in 0..40 {
                scope.spawn(|| {
                    let _pass = gate.enter();
                    let now = inside.fetch_add(1, SeqCst) + 1;
                    most.fetch_max(now, SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    inside.fetch_sub(1, SeqCst);
                    done.fetch_add(1, SeqCst);
                });
            }
        });
        assert_eq!(done.load(SeqCst), 40);
        assert_eq!(most.load(SeqCst), 3, "three at a time: never more, and with 40 waiting, not fewer");
    });
    in_good_time("a turn that ends in a panic gives its place back", || {
        let gate = media::Gate::new(1);
        let _ = std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let _pass = gate.enter();
                    panic!("on purpose")
                })
                .join()
        });
        drop(gate.enter());
    });
    in_good_time("a gate for none is a gate for one", || drop(media::Gate::new(0).enter()));
}

/// The one asked for last is the one the person is looking at. It goes first.
#[test]
fn at_a_gate_the_one_who_came_last_goes_first() {
    in_good_time("three waiting at a gate for one", || {
        let gate = media::Gate::new(1);
        let order = std::sync::Mutex::new(Vec::new());
        let held = gate.enter();
        std::thread::scope(|scope| {
            for (name, waiting) in [("first", 1), ("second", 2), ("third", 3)] {
                let (gate, order) = (&gate, &order);
                scope.spawn(move || {
                    let _pass = gate.enter();
                    order.lock().unwrap().push(name);
                });
                // Each is in line before the next one comes.
                while gate.waiting() < waiting {
                    std::thread::yield_now();
                }
            }
            drop(held);
        });
        assert_eq!(*order.lock().unwrap(), ["third", "second", "first"]);
        assert_eq!(gate.waiting(), 0);
    });
}

/// A file that comes in many parts keeps no cover waiting for longer than one part. Of two such files, the one asked for
/// last goes first, with all of its parts.
#[test]
fn at_a_gate_a_long_file_is_behind_every_cover_and_before_the_long_ones_from_before_it() {
    in_good_time("covers and two long files at a gate for one", || {
        let gate = media::Gate::new(1);
        let order = std::sync::Mutex::new(Vec::new());
        let held = gate.enter();
        let (old, new) = (gate.long(), gate.long());
        std::thread::scope(|scope| {
            for (waiting, (name, file)) in [("cover 1", None), ("new", Some(&new)), ("old", Some(&old)), ("cover 2", None)].into_iter().enumerate() {
                let (gate, order) = (&gate, &order);
                scope.spawn(move || {
                    let _pass = file.map_or_else(|| gate.enter(), |file| gate.enter_for(file));
                    order.lock().unwrap().push(name);
                });
                while gate.waiting() <= waiting {
                    std::thread::yield_now();
                }
            }
            drop(held);
        });
        assert_eq!(*order.lock().unwrap(), ["cover 2", "cover 1", "new", "old"]);
    });
}

/// Every cover on its way takes a share of the line from the song. While a part of a song is being fetched,
/// covers go one at a time.
#[test]
fn while_sound_is_on_its_way_covers_go_one_at_a_time() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    in_good_time("covers at a gate for four, with and without sound", || {
        let gate = media::Gate::new(4);
        let most_with = |callers: usize| {
            let (inside, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
            std::thread::scope(|scope| {
                for _ in 0..callers {
                    scope.spawn(|| {
                        let _pass = gate.enter();
                        most.fetch_max(inside.fetch_add(1, SeqCst) + 1, SeqCst);
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        inside.fetch_sub(1, SeqCst);
                    });
                }
            });
            most.load(SeqCst)
        };
        let (one, two) = (gate.sound(), gate.sound());
        assert_eq!(most_with(12), 1, "two parts of songs are on their way");
        drop(one);
        assert_eq!(most_with(12), 1, "one still is");
        drop(two);
        assert_eq!(most_with(24), 4, "none is");
        // Sound itself never waits, however many covers are being fetched or waiting.
        let _covers: Vec<_> = (0..4).map(|_| gate.enter()).collect();
        drop(gate.sound());
    });
}

/// A pretend Navidrome whose covers differ by id, and which answers one id with "not found".
fn with_covers() -> FakeNavidrome {
    FakeNavidrome::start(|call| match (call.path.as_str(), call.param("id")) {
        ("/rest/getCoverArt", Some("gone")) => Reply::refused(70, "Artwork not found"),
        ("/rest/getCoverArt", Some(id)) => Reply::page(200, "image/jpeg", format!("cover {id:>4}").as_bytes()),
        ("/rest/stream", _) => Reply::file(call, "audio/flac", &noise(5_000, 3)),
        _ => Reply::refused(70, "not found"),
    })
}

#[test]
fn a_cover_is_fetched_once_and_then_handed_out_from_what_is_kept() {
    in_good_time("covers asked of a desk", || {
        let navidrome = with_covers();
        let server = sign_in(&navidrome);
        let desk = Desk::new(3);
        let first = desk.answer(&server, "/cover/al-1/400", None);
        assert_eq!((first.status, first.body.as_slice(), first.header("Content-Type")), (200, b"cover al-1".as_slice(), Some("image/jpeg")));
        for _ in 0..5 {
            assert_eq!(desk.answer(&server, "/cover/al-1/400", None), first);
        }
        assert_eq!(navidrome.calls().len(), 1, "Navidrome was asked once");
        // Another size, another cover, and the same cover with its id written another way, are each their own.
        for (path, calls) in [("/cover/al-1/200", 2), ("/cover/al-2/400", 3), ("/cover/al-1", 4), ("/cover/al%2D1/400", 5), ("/cover/al-1/200", 5)] {
            assert_eq!(desk.answer(&server, path, None).status, 200, "{path}");
            assert_eq!(navidrome.calls().len(), calls, "{path}");
        }
        // A failure is not kept: the next time, Navidrome is asked again.
        for calls in [6, 7] {
            assert_eq!(desk.answer(&server, "/cover/gone/400", None).status, 404);
            assert_eq!(navidrome.calls().len(), calls);
        }
        for calls in [7, 7] {
            assert_eq!(desk.answer(&server, "/cover/al-1/0", None).status, 400, "a wrong address is refused unasked, each time");
            assert_eq!(navidrome.calls().len(), calls);
        }
        // Someone else signed in is not handed what was kept for the first.
        let other = Server::new(&navidrome.base, "someone", "their-password").unwrap();
        assert_eq!(desk.answer(&other, "/cover/al-1/400", None).status, 200);
        let call = navidrome.calls().pop().unwrap();
        assert_eq!((navidrome.calls().len(), call.param("u")), (8, Some("someone")));
    });
}

#[test]
fn a_page_is_handed_the_bytes_of_the_cover_it_shows() {
    in_good_time("the bytes of covers", || {
        let navidrome = with_covers();
        let server = sign_in(&navidrome);
        let desk = Desk::new(3);
        let shown = desk.answer(&server, "/cover/al-1/400", None);
        assert_eq!(desk.cover_bytes(&server, "/cover/al-1/400").unwrap(), shown.body);
        assert_eq!(navidrome.calls().len(), 1, "the cover on show is not fetched again");
        // What can't be had is a sentence for the record, and a song's sound is not handed out this way.
        assert!(desk.cover_bytes(&server, "/cover/gone/400").unwrap_err().ends_with('.'));
        assert_eq!(desk.cover_bytes(&server, "/song/song-1").unwrap_err(), "That is not the address of a cover.");
        assert_eq!(navidrome.calls().len(), 2);
    });
}

#[test]
fn a_song_is_never_kept_and_is_answered_as_ever() {
    in_good_time("a song asked of a desk", || {
        let navidrome = with_covers();
        let server = sign_in(&navidrome);
        let desk = Desk::new(3);
        for calls in [1, 2] {
            let answer = desk.answer(&server, "/song/song-1", Some("bytes=100-199"));
            assert_eq!((answer.status, answer.header("Content-Range")), (206, Some("bytes 100-199/5000")));
            assert_eq!(answer, media::answer(&server, "/song/song-1", Some("bytes=100-199")));
            assert_eq!(navidrome.calls().len(), 2 * calls);
        }
        assert_eq!(desk.answer(&server, "/album/abc", None).status, 404);
        // Sound never waits for covers: with every turn at the gate taken, a song is still answered.
        let _taken: Vec<_> = (0..3).map(|_| desk.gate().enter()).collect();
        assert_eq!(desk.answer(&server, "/song/song-1", Some("bytes=0-9")).status, 206);
    });
}

#[test]
fn when_room_runs_out_the_cover_asked_for_longest_ago_goes() {
    in_good_time("covers asked of a desk with little room", || {
        let navidrome = with_covers();
        let server = sign_in(&navidrome);
        // Each cover here is 10 bytes. There is room for two.
        let desk = Desk::with_room(3, 25);
        let asked = |path: &str| {
            let before = navidrome.calls().len();
            assert_eq!(desk.answer(&server, path, None).status, 200, "{path}");
            navidrome.calls().len() - before
        };
        assert_eq!((asked("/cover/a/400"), asked("/cover/b/400")), (1, 1));
        assert_eq!(asked("/cover/a/400"), 0, "kept, and now the one asked for last");
        assert_eq!(asked("/cover/c/400"), 1, "b makes room for it");
        assert_eq!((asked("/cover/a/400"), asked("/cover/c/400")), (0, 0));
        assert_eq!(asked("/cover/b/400"), 1, "b was let go, and is fetched again");
        assert_eq!(asked("/cover/a/400"), 1, "which let a go");
        // A cover that is bigger than all the room there is, is handed on and not kept, and it costs the
        // ones that are kept nothing. (This one is 28 bytes.)
        assert_eq!((asked("/cover/a-cover-with-a-long-id/400"), asked("/cover/a-cover-with-a-long-id/400")), (1, 1));
        assert_eq!((asked("/cover/a/400"), asked("/cover/b/400")), (0, 0));
        let tiny = Desk::with_room(3, 5);
        for _ in 0..2 {
            let before = navidrome.calls().len();
            assert_eq!(tiny.answer(&server, "/cover/a/400", None).body, b"cover    a");
            assert_eq!(navidrome.calls().len(), before + 1);
        }
    });
}

/// Many pictures on a page can be the same cover, asked for at the same moment. It is fetched once.
#[test]
fn the_same_cover_asked_for_by_many_at_once_is_fetched_once() {
    in_good_time("twenty callers for one cover", || {
        let navidrome = with_covers();
        let server = sign_in(&navidrome);
        let desk = Desk::new(1);
        std::thread::scope(|scope| {
            for _ in 0..20 {
                scope.spawn(|| assert_eq!(desk.answer(&server, "/cover/al-1/400", None).body, b"cover al-1"));
            }
        });
        assert_eq!(navidrome.calls().len(), 1);
    });
}

/// When the way clears for several at once, all of them go, not only the one who came last.
#[test]
fn when_sound_has_arrived_everyone_there_is_room_for_goes_at_once() {
    in_good_time("six waiting at a gate for eight while sound is on its way", || {
        let gate = media::Gate::new(8);
        // Nobody leaves before all seven are in: so all seven must get in without anyone leaving.
        let all_in = std::sync::Barrier::new(7);
        let sound = gate.sound();
        std::thread::scope(|scope| {
            for waiting in 0..7 {
                let (gate, all_in) = (&gate, &all_in);
                scope.spawn(move || {
                    let _pass = gate.enter();
                    all_in.wait();
                });
                // The first one goes straight in. The six after it wait, each in line before the next comes.
                while gate.waiting() < waiting {
                    std::thread::yield_now();
                }
            }
            drop(sound);
        });
    });
}

/// The desk can write down each thing it asks of Navidrome, for finding out where time goes.
#[test]
fn a_desk_that_records_writes_a_line_for_each_thing_asked_of_navidrome() {
    in_good_time("a recording desk", || {
        let navidrome = with_covers();
        let server = sign_in(&navidrome);
        let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let into = lines.clone();
        let desk = Desk::new(3).recording(move |line| into.lock().unwrap().push(line));
        desk.answer(&server, "/song/song-1", Some("bytes=100-199"));
        desk.answer(&server, "/cover/al-1/400", None);
        desk.answer(&server, "/cover/al-1/400", None);
        desk.answer(&server, "/cover/gone/400", None);
        let lines = lines.lock().unwrap();
        assert_eq!(lines.len(), 3, "a cover handed out from what is kept gets no line: {lines:?}");
        for (line, middle) in lines.iter().zip(["/song/song-1 bytes=100-199: 206, bytes 100-199/5000, 0.", "/cover/al-1/400: 200, 10 bytes, 0.", "/cover/gone/400: 404 (Navidrome has nothing with that id.), 0."]) {
            assert!(line.contains(middle) && line.ends_with(" s."), "{line}");
            assert!(line.trim_start().starts_with("0."), "{line}");
            assert!(!line.contains(PASSWORD) && !line.contains("t=") && !line.contains("rest/"), "{line}");
        }
    });
}

/// A cover that moves, the way Atlas saves Apple Music's: it says that it moves, then frame after frame.
/// And its first picture as a file of its own.
fn a_moving_cover(rest: usize) -> (Vec<u8>, Vec<u8>) {
    let mut file = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x12\0\0\0\x37\x04\0\x37\x04\0ANIM\x06\0\0\0\0\0\0\0\0\0".to_vec();
    file.extend_from_slice(b"ANMF\x20\0\0\0\0\0\0\0\0\0\x37\x04\0\x37\x04\0\x28\0\0\0VP8 \x08\0\0\0picture!");
    for (frame, seed) in (0..rest / 50_000).zip(1..) {
        file.extend_from_slice(b"ANMF");
        file.extend_from_slice(&(16 + 8 + 50_000u32).to_le_bytes());
        file.extend_from_slice(b"\0\0\0\0\0\0\x37\x04\0\x37\x04\0\x28\0\0\0VP8 ");
        file.extend_from_slice(&50_000u32.to_le_bytes());
        file.extend_from_slice(&noise(50_000, seed + frame as u32));
    }
    let size = (file.len() - 8) as u32;
    file[4..8].copy_from_slice(&size.to_le_bytes());
    (file, b"RIFF\x14\0\0\0WEBPVP8 \x08\0\0\0picture!".to_vec())
}

#[test]
fn a_cover_that_moves_reaches_a_page_as_its_first_picture_and_the_rest_is_never_fetched() {
    in_good_time("moving covers", || {
        let (file, still) = a_moving_cover(3_000_000);
        assert!(file.len() > 3_000_000 && still.len() == 28);
        let whole = file.clone();
        let navidrome = FakeNavidrome::start(move |call| match call.param("id") {
            // All 3 MB of it, whatever size was asked for: what Navidrome does with a cover that moves.
            Some("moves") => Reply::page(200, "image/webp", &whole),
            // Says it is 60 MB long, sends the first 100,000 bytes and hangs up. Whoever reads on gets nothing.
            Some("endless") => Reply { announced_length: Some(60_000_000), ..Reply::page(200, "image/webp", &whole[..100_000]) },
            // A frame with no picture in it.
            Some("broken") => Reply::page(200, "image/webp", &[&whole[..44], b"ANMF\x10\0\0\0", &[0; 16], &whole[..5000]].concat()),
            // A cover that stands still, and is bigger than what arrives in one go.
            Some("big") => Reply::page(200, "image/jpeg", &[b"\xFF\xD8\xFF".as_slice(), &noise(300_000, 9)].concat()),
            _ => Reply::page(200, "image/jpeg", b"a still picture"),
        });
        let server = sign_in(&navidrome);
        let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let into = lines.clone();
        // Room for 100 bytes of covers: the 3 MB would not fit. The first picture does.
        let desk = Desk::with_room(3, 100).recording(move |line| into.lock().unwrap().push(line));

        let first = desk.answer(&server, "/cover/moves/400", None);
        assert_eq!((first.status, first.body.as_slice()), (200, still.as_slice()));
        assert_eq!((first.header("Content-Type"), first.header("Content-Length")), (Some("image/webp"), Some("28")));
        assert_eq!(first.header(media::FIRST_OF_MOVING), Some("yes"));
        assert_eq!(desk.answer(&server, "/cover/moves/400", None), first);
        assert_eq!(navidrome.calls().len(), 1, "the first picture was kept");
        assert_eq!(navidrome.calls()[0].param("size"), Some("400"));

        let endless = desk.answer(&server, "/cover/endless/400", None);
        assert_eq!((endless.status, endless.body.as_slice()), (200, still.as_slice()), "{}", text(&endless));

        let broken = desk.answer(&server, "/cover/broken/400", None);
        assert_eq!(
            (broken.status, text(&broken)),
            (502, "Navidrome's answer wasn't what was expected: the cover's first picture is of a kind this does not know.")
        );
        assert_eq!(broken.header(media::FIRST_OF_MOVING), None);

        // A cover that stands still comes as it is, and is not said to be anything else.
        let plain = desk.answer(&server, "/cover/al-1/400", None);
        assert_eq!((plain.status, plain.body.as_slice(), plain.header(media::FIRST_OF_MOVING)), (200, b"a still picture".as_slice(), None));

        let big = desk.answer(&server, "/cover/big/400", None);
        assert_eq!((big.status, big.body.len(), big.header(media::FIRST_OF_MOVING)), (200, 300_003, None));
        assert!(big.body[3..] == noise(300_000, 9), "all of it, as it was sent");

        // Without the desk, and by the client itself: the same.
        assert_eq!(media::answer(&server, "/cover/moves", None).body, still);
        let picture = server.cover("moves", Some(400)).unwrap();
        assert_eq!((picture.bytes, picture.first_of_moving), (still.clone(), true));
        assert!(!server.cover("al-1", None).unwrap().first_of_moving);

        let lines = lines.lock().unwrap();
        assert!(lines[0].contains("/cover/moves/400: 200, 28 bytes, the first picture of a cover that moves, 0."), "{}", lines[0]);
        assert!(lines[3].contains("/cover/al-1/400: 200, 15 bytes, 0."), "{}", lines[3]);
        assert!(lines[4].contains("/cover/big/400: 200, 300003 bytes, 0."), "{}", lines[4]);
    });
}
