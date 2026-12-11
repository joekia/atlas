//! The Navidrome client, against a pretend Navidrome on this machine.

mod common;

use std::net::TcpListener;

use audio_probe::decode::{Checksum, Decoder};
use audio_probe::source;
use audio_probe::subsonic::{Server, SubsonicError, token};
use common::*;
use md5::{Digest, Md5};

/// A user name with characters that must be escaped in an address.
const USER: &str = "joey & co/1";
const PASSWORD: &str = "open-sesame-42";

const SONG: &str = r#""song":{"id":"song-1","title":"Test Tone","artist":"The Fixtures","album":"Phase 0","suffix":"FLAC","contentType":"audio/flac","size":29728,"bitDepth":24,"samplingRate":96000,"channelCount":2,"duration":0}"#;

fn sign_in(navidrome: &FakeNavidrome) -> Server {
    Server::new(&navidrome.base, USER, PASSWORD).unwrap()
}

/// Nothing that could let someone sign in may show up in a message.
fn assert_leaks_nothing(message: &str, navidrome: &FakeNavidrome) {
    assert!(!message.contains(PASSWORD), "the password is in: {message}");
    for call in navidrome.calls() {
        for key in ["t", "s"] {
            let value = call.param(key).unwrap();
            assert!(!message.contains(value), "the {key} value of a call is in: {message}");
        }
    }
    assert!(!message.contains("/rest/"), "the address called is in: {message}");
}

#[test]
fn ping_signs_in_and_reads_what_the_server_is() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let info = sign_in(&navidrome).ping().unwrap();
    assert_eq!(info.kind.as_deref(), Some("navidrome"));
    assert_eq!(info.version.as_deref(), Some("0.65.0"));
    assert!(info.open_subsonic);
    assert_eq!(navidrome.calls()[0].path, "/rest/ping");
}

#[test]
fn every_call_is_signed_with_a_fresh_salt_and_never_carries_the_password() {
    let flac = fixture_bytes("tone-24-96.flac");
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getSong" => Reply::ok(SONG),
        "/rest/stream" => Reply::audio("audio/flac", flac.clone()),
        _ => Reply::ok(""),
    });
    let server = sign_in(&navidrome);
    server.ping().unwrap();
    server.ping().unwrap();
    server.song("song-1").unwrap();
    drop(server.stream("song-1").unwrap());

    let calls = navidrome.calls();
    assert_eq!(calls.len(), 4);
    let mut salts = Vec::new();
    for call in &calls {
        let salt = call.param("s").unwrap();
        assert_eq!(call.param("u"), Some(USER), "the user name must arrive unchanged");
        assert_eq!(call.param("t"), Some(token(PASSWORD, salt).as_str()), "the token must be md5(password + salt)");
        assert_eq!(call.param("v"), Some("1.16.1"));
        assert_eq!(call.param("c"), Some("audio-probe"));
        assert_eq!(call.param("f"), Some("json"));
        assert!(call.param("p").is_none(), "the password parameter must never be used");
        assert!(call.query.iter().all(|(_, value)| !value.contains(PASSWORD)));
        salts.push(salt.to_string());
    }
    salts.sort();
    salts.dedup();
    assert_eq!(salts.len(), calls.len(), "each call needs its own salt");
}

#[test]
fn a_wrong_sign_in_is_reported_without_leaking_anything() {
    let navidrome = FakeNavidrome::start(|_| Reply::refused(40, "Wrong username or password"));
    let err = sign_in(&navidrome).ping().unwrap_err();
    assert!(matches!(err, SubsonicError::Refused { code: 40, .. }));
    assert!(err.to_string().contains("NAVIDROME_PASSWORD"), "the message should say what to check: {err}");
    assert_leaks_nothing(&err.to_string(), &navidrome);
    assert_leaks_nothing(&format!("{err:?}"), &navidrome);
}

#[test]
fn a_song_is_looked_up_by_its_id() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(SONG));
    let song = sign_in(&navidrome).song("song-1").unwrap();
    assert_eq!(song.title, "Test Tone");
    assert_eq!(song.artist, "The Fixtures");
    assert_eq!(song.suffix.as_deref(), Some("flac"), "the extension is lower-cased");
    assert_eq!((song.size, song.bit_depth, song.sampling_rate, song.channel_count), (Some(29_728), Some(24), Some(96_000), Some(2)));
    let call = &navidrome.calls()[0];
    assert_eq!((call.path.as_str(), call.param("id")), ("/rest/getSong", Some("song-1")));
}

#[test]
fn a_song_that_is_not_there_is_refused() {
    let navidrome = FakeNavidrome::start(|_| Reply::refused(70, "Song not found"));
    let err = sign_in(&navidrome).song("nope").unwrap_err();
    assert_eq!(err, SubsonicError::Refused { code: 70, message: "Song not found".into() });
    assert!(err.to_string().contains("Song not found"));
}

/// The whole chain except the speaker: ask for the raw file, get its bytes untouched, decode them exactly.
#[test]
fn a_stream_asks_for_the_raw_file_and_decodes_exactly() {
    let flac = fixture_bytes("tone-24-96.flac");
    let sent = flac.clone();
    let navidrome = FakeNavidrome::start(move |_| Reply::audio("audio/flac", sent.clone()));
    let stream = sign_in(&navidrome).stream("song-1").unwrap();
    assert_eq!(stream.content_type.as_deref(), Some("audio/flac"));
    assert_eq!(stream.length, Some(flac.len() as u64));

    let call = &navidrome.calls()[0];
    assert_eq!(call.path, "/rest/stream");
    assert_eq!(call.param("id"), Some("song-1"));
    assert_eq!(call.param("format"), Some("raw"), "without format=raw Navidrome may transcode");

    let (source, tally) = source::counted(stream.reader);
    let mut decoder = Decoder::open(source, Some("flac")).unwrap();
    assert_eq!(decoder.format().readout(), "FLAC 24/96");
    let (mut samples, mut block) = (Vec::new(), Vec::new());
    while decoder.next_block(&mut block).unwrap() {
        samples.extend(block.iter().map(|sample| sample >> 8));
    }
    assert_eq!(decoder.finish().checksum, Checksum::Match);
    assert!(samples == signal(24, 2, 9_600), "the streamed samples differ from the source");

    let seen = tally.bytes();
    assert_eq!((seen.count, seen.complete), (flac.len() as u64, true));
    assert_eq!(seen.md5, source::hex(&Md5::digest(&flac)), "the stream's bytes must be the file's bytes");
}

#[test]
fn a_refused_stream_is_an_error_not_audio() {
    let navidrome = FakeNavidrome::start(|_| Reply::refused(70, "Song not found"));
    let err = sign_in(&navidrome).stream("nope").err().expect("a refusal is not a stream");
    assert_eq!(err, SubsonicError::Refused { code: 70, message: "Song not found".into() });
}

#[test]
fn an_http_error_is_reported_by_its_number() {
    let navidrome = FakeNavidrome::start(|_| Reply { status: 502, content_type: "text/html", body: b"Bad Gateway".to_vec() });
    let server = sign_in(&navidrome);
    assert_eq!(server.ping().unwrap_err(), SubsonicError::Http(502));
    assert_eq!(server.stream("song-1").err(), Some(SubsonicError::Http(502)));
    assert_leaks_nothing(&server.ping().unwrap_err().to_string(), &navidrome);
}

#[test]
fn an_answer_from_something_else_is_a_bad_answer() {
    let navidrome = FakeNavidrome::start(|_| Reply { status: 200, content_type: "text/html", body: b"<html>Sign in</html>".to_vec() });
    let err = sign_in(&navidrome).ping().unwrap_err();
    assert!(matches!(err, SubsonicError::BadAnswer(_)), "{err:?}");
    assert_leaks_nothing(&err.to_string(), &navidrome);
}

#[test]
fn a_server_that_is_not_there_is_unreachable() {
    // Take a free port, then let it go, so nothing is listening there.
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let server = Server::new(&format!("http://127.0.0.1:{port}"), USER, PASSWORD).unwrap();
    let err = server.ping().unwrap_err();
    assert!(matches!(err, SubsonicError::Unreachable(_)), "{err:?}");
    let message = err.to_string();
    assert!(!message.contains(PASSWORD) && !message.contains("/rest/") && !message.contains("t="), "{message}");
}
