//! Music videos: which songs have one, whose they are, and a video that plays while it comes. Against a pretend Atlas
//! and Navidrome.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audio_probe::media::{Desk, Patience};
use audio_probe::subsonic::Server;
use audio_probe::videos::{self, Videos};
use common::{Call, FakeNavidrome, Reply, noise};
use serde_json::{Value, json};

const DARE: &str = "f00e88998387bcc79db6.mp4";
const OTHER: &str = "3f04978374d0a24776ce.mp4";
const PIECE: usize = 256 * 1024;

struct Folder(std::path::PathBuf);

impl Folder {
    fn new() -> Folder {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("atlas-videos-test-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&path);
        Folder(path)
    }

    /// The videos in it, whole or not.
    fn holds(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.contains(".mp4")).collect();
        names.sort();
        names
    }

    /// The app, opened anew on this folder.
    fn opened(&self) -> Arc<Videos> {
        self.with_room(u64::MAX)
    }

    fn with_room(&self, room: u64) -> Arc<Videos> {
        let videos = Videos::default();
        videos.with(self.0.clone(), room, Patience { wait: Duration::from_secs(5), retry_first: Duration::from_millis(40), retry_longest: Duration::from_millis(80) });
        Arc::new(videos)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn film(of: usize) -> Vec<u8> {
    [&[0, 0, 0, 24][..], b"ftyp", &noise(of - 8, 7)].concat()
}

fn sign_in(atlas: &FakeNavidrome) -> Arc<Server> {
    Arc::new(Server::new(&atlas.base, "joey-test", "zebra-7").unwrap())
}

fn file(name: &str) -> Value {
    json!({"name": name, "called": "Gorillaz - Dare.mp4", "seconds": 289.2, "width": 1920, "height": 1080, "at": [[0.0, 31.0]]})
}

fn until(what: &str, is: impl Fn() -> bool) {
    let since = Instant::now();
    while !is() {
        assert!(since.elapsed() < Duration::from_secs(10), "waited too long for: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// What the pretend Atlas has: its mark, which songs have which file, and whether it is down.
struct Has {
    mark: &'static str,
    songs: Vec<(&'static str, &'static str)>,
    down: bool,
    /// Whether Atlas has compared the videos with their songs.
    compared: bool,
}

/// Songs s1 to s9. s1 and s2 are the same one on two albums, s3 has a guest.
fn library(has: &Arc<Mutex<Has>>) -> FakeNavidrome {
    let has = has.clone();
    FakeNavidrome::start(move |call: &Call| {
        let mut has = has.lock().unwrap();
        if has.down {
            return Reply::page(502, "text/html", b"Bad Gateway");
        }
        if call.path.starts_with("/rest/getSong") {
            let id = call.param("id").unwrap();
            let (by, album, year) = match id {
                "s1" => (vec!["gorillaz"], "Demon Days", 2005),
                "s2" => (vec!["gorillaz"], "The Singles", 2011),
                "s3" => (vec!["gorillaz", "doom"], "Demon Days", 2005),
                "s9" => return Reply::refused(70, "data not found"),
                _ => (vec!["blur"], "Blur", 1997),
            };
            let artists: Vec<Value> = by.iter().map(|id| json!({"id": id, "name": id})).collect();
            let song = json!({"id": id, "title": format!("Song {id}"), "artist": by[0], "artistId": by[0], "artists": artists, "album": album, "albumId": album, "year": year, "track": 1, "duration": 200});
            return Reply::ok(&format!(r#""song":{song}"#));
        }
        if let Some(id) = call.path.strip_prefix("/atlas/api/video/") {
            let name = has.songs.iter().find(|(song, _)| *song == id).map(|(_, name)| {
                let mut file = file(name);
                if !has.compared {
                    file["at"] = Value::Null;
                }
                file
            });
            return Reply::json(&json!({"file": name, "tube": null}).to_string());
        }
        match call.path.as_str() {
            "/atlas/api/videos" => {
                let songs: serde_json::Map<String, Value> = has.songs.iter().map(|(id, _)| (id.to_string(), json!("file"))).collect();
                Reply::json(&json!({"mark": has.mark, "songs": songs, "left": []}).to_string())
            }
            "/atlas/api/video" => {
                let told: Value = serde_json::from_slice(&call.body).unwrap();
                assert_eq!((&told["song"], &told["which"], &told["name"]), (&json!("s1"), &json!("file"), &json!(DARE)));
                if told["action"] == "wrong" {
                    has.songs.retain(|(_, name)| *name != DARE);
                    has.mark = "m-wrong";
                    return Reply::json(r#"{"file":null,"tube":null}"#);
                }
                has.songs.push(("s1", DARE));
                has.mark = "m-right";
                Reply::json(&json!({"file": file(DARE), "tube": null}).to_string())
            }
            _ => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
        }
    })
}

fn has(songs: Vec<(&'static str, &'static str)>) -> Arc<Mutex<Has>> {
    Arc::new(Mutex::new(Has { mark: "m1", songs, down: false, compared: true }))
}

fn asked(server: &FakeNavidrome, start: &str) -> usize {
    server.calls().iter().filter(|call| call.path.starts_with(start)).count()
}

#[test]
fn which_songs_have_a_video_is_asked_once_and_kept() {
    let has = has(vec![("s1", DARE), ("s3", OTHER)]);
    let (fake, folder) = (library(&has), Folder::new());
    let (server, videos) = (sign_in(&fake), folder.opened());
    assert_eq!(videos.songs(&server).unwrap(), json!(["s1", "s3"]));
    assert_eq!(videos.of(&server, "s1").unwrap(), file(DARE));
    assert_eq!(videos.of(&server, "s1").unwrap(), file(DARE));
    assert_eq!(videos.of(&server, "s2").unwrap(), Value::Null);
    let beside = |seconds, back| videos.beside(&server, "s1", seconds, back).unwrap();
    assert_eq!((beside(60.0, false), beside(91.0, true), beside(280.0, false)), (json!(91.0), json!(60.0), Value::Null));
    assert_eq!((asked(&fake, "/atlas/api/videos"), asked(&fake, "/atlas/api/video/")), (1, 1));
    let calls = format!("{:?}", fake.calls());
    assert!(!calls.contains("joey-test") && !calls.contains("zebra-7"), "Atlas is sent no sign-in");
    // Opened again without Atlas: all of it is still known. Somebody else's library is another one.
    has.lock().unwrap().down = true;
    let videos = folder.opened();
    assert_eq!((videos.songs(&server).unwrap(), videos.of(&server, "s1").unwrap()), (json!(["s1", "s3"]), file(DARE)));
    assert!(videos.songs(&Server::new("http://127.0.0.1:9", "a", "b").unwrap()).is_err());
    // Atlas is back and has another video for the song.
    *has.lock().unwrap() = Has { mark: "m2", songs: vec![("s1", OTHER)], down: false, compared: true };
    assert_eq!((videos.songs(&server).unwrap(), videos.of(&server, "s1").unwrap()), (json!(["s1"]), file(OTHER)));
}

#[test]
fn a_song_and_its_video_find_each_others_place() {
    use audio_probe::videos::{song_at, video_at};
    // A beginning of its own, 31 seconds long.
    let at = json!([[0.0, 31.0]]);
    assert_eq!((video_at(&at, 0.0), video_at(&at, 60.0)), (Some(31.0), Some(91.0)));
    assert_eq!((song_at(&at, 91.0), song_at(&at, 12.0)), (Some(60.0), Some(0.0)));
    // A scene of 25 seconds in the middle: the song waits where it goes on.
    let at = json!([[0.0, 0.0], [60.0, 85.0]]);
    assert_eq!((video_at(&at, 59.0), video_at(&at, 61.0), song_at(&at, 70.0), song_at(&at, 86.0)), (Some(59.0), Some(86.0), Some(60.0), Some(61.0)));
    // A verse that the video leaves out.
    let at = json!([[0.0, 0.0], [72.0, 48.0]]);
    assert_eq!((video_at(&at, 60.0), song_at(&at, 47.0), song_at(&at, 49.0)), (Some(48.0), Some(47.0), Some(73.0)));
    // The video begins later in the song. And one that was not found has no place.
    assert_eq!((video_at(&json!([[8.0, 0.0]]), 3.0), song_at(&json!([[8.0, 0.0]]), 0.0)), (Some(0.0), Some(8.0)));
    assert_eq!((video_at(&json!([]), 3.0), video_at(&Value::Null, 3.0), song_at(&json!([["a"]]), 3.0)), (None, None, None));
}

#[test]
fn a_video_that_was_not_compared_yet_is_asked_about_again() {
    let has = has(vec![("s1", DARE)]);
    has.lock().unwrap().compared = false;
    let fake = library(&has);
    let (folder, server) = (Folder::new(), sign_in(&fake));
    let videos = folder.opened();
    assert_eq!(videos.beside(&server, "s1", 60.0, false).unwrap(), Value::Null);
    // Atlas away: the video is known all the same.
    has.lock().unwrap().down = true;
    assert_eq!(videos.of(&server, "s1").unwrap()["name"], DARE);
    // Atlas has compared them. That is no other list: its mark stays. From then on it is not asked any more.
    (has.lock().unwrap().down, has.lock().unwrap().compared) = (false, true);
    assert_eq!(videos.beside(&server, "s1", 60.0, false).unwrap(), json!(91.0));
    let so_far = asked(&fake, "/atlas/api/video/");
    assert_eq!((videos.beside(&server, "s1", 91.0, true).unwrap(), asked(&fake, "/atlas/api/video/")), (json!(60.0), so_far));
}

#[test]
fn an_atlas_without_videos_has_none() {
    let old = FakeNavidrome::start(|_: &Call| Reply::page(404, "application/json", br#"{"error":"not found"}"#));
    assert_eq!(Folder::new().opened().songs(&sign_in(&old)).unwrap(), json!([]));
}

#[test]
fn an_artist_has_the_videos_of_their_songs_each_once_and_as_a_guest() {
    let has = has(vec![("s1", DARE), ("s2", DARE), ("s3", OTHER), ("s5", "aaaaaaaaaaaaaaaaaaaa.mp4"), ("s9", "bbbbbbbbbbbbbbbbbbbb.mp4")]);
    let (fake, folder) = (library(&has), Folder::new());
    let (server, videos) = (sign_in(&fake), folder.opened());
    let theirs = |artist: &str| -> Vec<(String, String)> {
        videos.of_artist(&server, artist).unwrap().as_array().unwrap().iter().map(|one| (one["song"]["id"].as_str().unwrap().to_string(), one["video"]["name"].as_str().unwrap().to_string())).collect()
    };
    let named = |id: &str, name: &str| (id.to_string(), name.to_string());
    assert_eq!(theirs("gorillaz"), [named("s2", DARE), named("s3", OTHER)], "the newest first, and one video once");
    assert_eq!(theirs("doom"), [named("s3", OTHER)]);
    assert_eq!(theirs("nobody"), []);
    // Only who has them is asked again, not the whole list.
    let before = asked(&fake, "/rest/getSong");
    theirs("doom");
    assert!(asked(&fake, "/rest/getSong") - before <= 2, "the one of theirs, and the one that is gone");
}

#[test]
fn a_wrong_video_goes_and_comes_back() {
    let has = has(vec![("s1", DARE), ("s2", DARE), ("s3", OTHER)]);
    let (fake, folder) = (library(&has), Folder::new());
    let (server, videos) = (sign_in(&fake), folder.opened());
    assert_eq!(videos.of(&server, "s2").unwrap(), file(DARE));
    assert_eq!(videos.wrong(&server, "s1", DARE, true).unwrap(), Value::Null);
    assert_eq!(videos.songs(&server).unwrap(), json!(["s3"]), "its other copy lost it too");
    assert_eq!(videos.of(&server, "s2").unwrap(), Value::Null);
    assert_eq!(videos.wrong(&server, "s1", DARE, false).unwrap(), file(DARE));
    assert_eq!(videos.of(&server, "s1").unwrap(), file(DARE));
}

/// An Atlas with one video. `slow` is asked before each answer with the place that is asked for.
fn cinema(bytes: Vec<u8>, slow: impl Fn(&Call, &[u8]) -> Reply + Send + 'static) -> FakeNavidrome {
    FakeNavidrome::start(move |call: &Call| match call.path.as_str() {
        path if path == format!("/atlas/videos/{DARE}") || path == format!("/atlas/videos/{OTHER}") => slow(call, &bytes),
        path if path == format!("/atlas/videos/{}", DARE.replace("mp4", "jpg")) => Reply::page(200, "image/jpeg", b"a still"),
        _ => Reply::page(404, "application/json", br#"{"error":"not found"}"#),
    })
}

fn whole(call: &Call, bytes: &[u8]) -> Reply {
    Reply::file(call, "video/mp4", bytes)
}

fn ranges(server: &FakeNavidrome) -> Vec<String> {
    server.calls().iter().filter(|call| call.path.ends_with(".mp4")).map(|call| call.header("range").unwrap_or("none").to_string()).collect()
}

#[test]
fn a_video_comes_once_on_one_line_and_is_kept() {
    let bytes = film(5 * PIECE + 77);
    let (fake, folder) = (cinema(bytes.clone(), whole), Folder::new());
    let (server, desk, videos) = (sign_in(&fake), Arc::new(Desk::new(3)), folder.opened());
    let path = format!("/video/{DARE}");
    assert!(videos::is_video(&path));
    let first = videos.answer(&server, &desk, &path, Some("bytes=0-1"));
    assert_eq!((first.status, first.header("Content-Range"), first.header("Content-Type"), &first.body[..]), (206, Some(&*format!("bytes 0-1/{}", bytes.len())), Some("video/mp4"), &bytes[..2]));
    // Read on as a player does: from where the last part ended.
    let mut read = Vec::new();
    while read.len() < bytes.len() {
        let part = videos.answer(&server, &desk, &path, Some(&format!("bytes={}-", read.len())));
        assert_eq!(part.status, 206);
        read.extend(part.body);
    }
    assert!(read == bytes, "all of it, and in its order");
    until("it is kept", || folder.holds() == [DARE]);
    assert_eq!(ranges(&fake), ["bytes=0-"], "one connection for all of it");
    // Opened again it needs nobody.
    let videos = folder.opened();
    let end = videos.answer(&server, &desk, &path, Some("bytes=-7"));
    assert_eq!((end.status, end.body == bytes[bytes.len() - 7..], ranges(&fake).len()), (206, true, 1));
    let past = videos.answer(&server, &desk, &path, Some("bytes=99999999-"));
    assert_eq!((past.status, past.header("Content-Range")), (416, Some(&*format!("bytes */{}", bytes.len()))));
}

#[test]
fn a_jump_goes_on_reading_there_and_the_rest_comes_later() {
    let bytes = film(20 * PIECE);
    // The line breaks after two pieces, each time it reads from the start.
    let fake = cinema(bytes.clone(), |call, bytes| {
        let mut reply = whole(call, bytes);
        if call.header("range") == Some("bytes=0-") {
            reply.announced_length = Some(reply.body.len());
            reply.body.truncate(2 * PIECE + 5);
        }
        reply
    });
    let folder = Folder::new();
    let (server, desk) = (sign_in(&fake), Arc::new(Desk::new(3)));
    let videos = Arc::new(Videos::default());
    // It would wait very long before it tries again by itself.
    videos.with(folder.0.clone(), u64::MAX, Patience { wait: Duration::from_secs(5), retry_first: Duration::from_millis(400), retry_longest: Duration::from_millis(400) });
    let path = format!("/video/{DARE}");
    assert_eq!(videos.answer(&server, &desk, &path, Some("bytes=0-1")).status, 206);
    let far = 15 * PIECE + 100;
    let there = videos.answer(&server, &desk, &path, Some(&format!("bytes={far}-{}", far + 999)));
    assert_eq!((there.status, there.body == bytes[far..far + 1000]), (206, true));
    assert!(ranges(&fake).contains(&format!("bytes={}-", 15 * PIECE)), "{:?}", ranges(&fake));
    until("all of it", || folder.holds() == [DARE]);
    assert!(std::fs::read(folder.0.join(DARE)).unwrap() == bytes, "nothing is missing and nothing is twice");
}

#[test]
fn a_line_that_drops_is_waited_for_and_a_video_that_is_gone_is_said() {
    let bytes = film(6 * PIECE);
    let tries = Arc::new(AtomicU64::new(0));
    let count = tries.clone();
    let fake = cinema(bytes.clone(), move |call, bytes| match count.fetch_add(1, Ordering::SeqCst) {
        0 => {
            let mut reply = whole(call, bytes);
            reply.announced_length = Some(reply.body.len());
            reply.body.truncate(PIECE + 9);
            reply
        }
        1 | 2 => Reply::page(502, "text/html", b"Bad Gateway"),
        _ => whole(call, bytes),
    });
    let folder = Folder::new();
    let (server, desk, videos) = (sign_in(&fake), Arc::new(Desk::new(3)), folder.opened());
    let path = format!("/video/{DARE}");
    let late = videos.answer(&server, &desk, &path, Some(&format!("bytes={}-", 3 * PIECE)));
    assert_eq!((late.status, late.body[..100] == bytes[3 * PIECE..3 * PIECE + 100]), (206, true), "the player only waited");
    assert_eq!(videos.trouble(), None);
    until("all of it", || folder.holds() == [DARE]);

    let gone = FakeNavidrome::start(|_: &Call| Reply::page(404, "application/json", br#"{"error":"not found"}"#));
    let (server, videos) = (sign_in(&gone), Folder::new().opened());
    let answer = videos.answer(&server, &desk, &path, Some("bytes=0-1"));
    assert_eq!((answer.status, videos.trouble().unwrap()), (502, "Atlas doesn't have this video any more.".to_string()));
    // Something that is no video is not kept.
    let page = cinema(b"<html>sign in first</html>".to_vec(), whole);
    let folder = Folder::new();
    let videos = folder.opened();
    assert_eq!(videos.answer(&sign_in(&page), &desk, &path, None).status, 502);
    assert_eq!(videos.trouble().unwrap(), "Atlas sent something else than a video.");
}

#[test]
fn closing_it_stops_the_line_and_opening_it_goes_on() {
    let bytes = film(30 * PIECE);
    // Six pieces at a time, so that it never comes at once.
    let fake = cinema(bytes.clone(), |call, bytes| {
        std::thread::sleep(Duration::from_millis(30));
        let mut reply = whole(call, bytes);
        reply.announced_length = Some(reply.body.len());
        reply.body.truncate(6 * PIECE);
        if reply.body.len() == reply.announced_length.unwrap() {
            reply.announced_length = None;
        }
        reply
    });
    let folder = Folder::new();
    let (server, desk, videos) = (sign_in(&fake), Arc::new(Desk::new(3)), folder.opened());
    let path = format!("/video/{DARE}");
    videos.answer(&server, &desk, &path, Some("bytes=0-1"));
    videos.over();
    std::thread::sleep(Duration::from_millis(200));
    let so_far = ranges(&fake).len();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(ranges(&fake).len(), so_far, "nothing more is asked for");
    assert_eq!(folder.holds(), [format!("{DARE}.1.part")], "what came of it stays");
    videos.answer(&server, &desk, &path, Some("bytes=0-1"));
    until("all of it", || folder.holds() == [DARE]);
    assert_eq!(ranges(&fake).iter().filter(|range| *range == "bytes=0-").count(), 1, "the start is not fetched again");
    assert!(std::fs::read(folder.0.join(DARE)).unwrap() == bytes);
}

#[test]
fn another_one_takes_its_place_and_the_oldest_makes_room() {
    let bytes = film(4 * PIECE);
    let (fake, folder) = (cinema(bytes.clone(), whole), Folder::new());
    let (server, desk) = (sign_in(&fake), Arc::new(Desk::new(3)));
    let videos = folder.with_room(6 * PIECE as u64);
    let end = format!("bytes={}-", 3 * PIECE);
    assert_eq!(videos.answer(&server, &desk, &format!("/video/{DARE}"), Some(&end)).status, 206);
    until("the first", || folder.holds() == [DARE]);
    assert_eq!(videos.answer(&server, &desk, &format!("/video/{OTHER}"), Some(&end)).status, 206);
    until("the second alone", || folder.holds() == [OTHER]);
    // The one that went comes again.
    assert_eq!(videos.answer(&server, &desk, &format!("/video/{DARE}"), Some("bytes=0-1")).status, 206);
    until("the first again", || folder.holds() == [DARE]);
}

#[test]
fn a_still_is_fetched_once_and_no_other_name_is_answered() {
    let (fake, folder) = (cinema(film(900), whole), Folder::new());
    let (server, desk, videos) = (sign_in(&fake), Arc::new(Desk::new(3)), folder.opened());
    let still = format!("/video/{}", DARE.replace("mp4", "jpg"));
    for _ in 0..2 {
        let answer = videos.answer(&server, &desk, &still, None);
        assert_eq!((answer.status, answer.header("Content-Type"), &answer.body[..]), (200, Some("image/jpeg"), &b"a still"[..]));
    }
    assert_eq!(fake.calls().len(), 1);
    assert_eq!(videos.answer(&server, &desk, &format!("/video/{}", OTHER.replace("mp4", "jpg")), None).status, 404, "Atlas has none");
    let before = fake.calls().len();
    for path in ["/video/", "/video/../videos.json", "/video/f00e.mp4", "/video/F00E88998387BCC79DB6.mp4", "/video/stills/f00e88998387bcc79db6.jpg", "/video/f00e88998387bcc79db6.mkv"] {
        assert_eq!(videos.answer(&server, &desk, path, Some("bytes=0-1")).status, 404, "{path}");
    }
    assert_eq!(fake.calls().len(), before, "nothing was asked for");
}

/// Atlas hangs. Each song asks whether it has a video: they wait for one asking, and go by what was known before.
#[test]
fn while_atlas_hangs_it_is_asked_once_and_what_was_kept_counts() {
    let folder = Folder::new();
    {
        let fake = library(&has(vec![("s1", DARE)]));
        folder.opened().songs(&sign_in(&fake)).unwrap();
    }
    let kept = std::fs::read_to_string(folder.0.join("videos.json")).unwrap();
    let hangs = FakeNavidrome::start_with_open_lines(|_: &Call| {
        std::thread::sleep(Duration::from_millis(400));
        Reply::page(504, "text/html", b"Gateway Timeout")
    });
    let (server, before) = (sign_in(&hangs), serde_json::from_str::<Value>(&kept).unwrap()["from"].as_str().unwrap().to_string());
    std::fs::write(folder.0.join("videos.json"), kept.replace(&before, &hangs.base)).unwrap();
    let videos = folder.opened();
    let began = Instant::now();
    std::thread::scope(|all| {
        let asks: Vec<_> = (0..4).map(|_| all.spawn(|| videos.songs(&server))).collect();
        assert!(asks.into_iter().all(|ask| ask.join().unwrap() == Ok(json!(["s1"]))));
    });
    // The next song does not wait again right away.
    assert_eq!(videos.songs(&server).unwrap(), json!(["s1"]));
    assert!(began.elapsed() < Duration::from_millis(900), "{:?}", began.elapsed());
    assert_eq!(asked(&hangs, "/atlas/api/videos"), 1);
}
