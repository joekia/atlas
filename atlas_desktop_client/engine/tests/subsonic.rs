//! The Navidrome client, against a pretend Navidrome on this machine.

// The Navidrome client is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

mod common;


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
        // The headers too. And nothing may ask the server to squeeze the answer: a song must arrive byte for byte.
        let headers: Vec<String> = call.headers.iter().map(|line| line.to_lowercase()).collect();
        assert!(!headers.is_empty());
        assert!(call.headers.iter().all(|line| !line.contains(PASSWORD)), "the password went out in a header");
        assert!(headers.iter().any(|line| line.starts_with("user-agent: audio-probe/")), "{headers:?}");
        assert!(headers.iter().all(|line| !line.starts_with("accept-encoding")), "{headers:?}");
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
    assert!(err.to_string().contains("ND_PASS"), "the message should say what to check: {err}");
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
    assert_eq!(err.to_string(), "Navidrome has nothing with that id");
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
    let navidrome = FakeNavidrome::start(|_| Reply::page(502, "text/html", b"Bad Gateway"));
    let server = sign_in(&navidrome);
    assert_eq!(server.ping().unwrap_err(), SubsonicError::Http(502));
    assert_eq!(server.stream("song-1").err(), Some(SubsonicError::Http(502)));
    assert_leaks_nothing(&server.ping().unwrap_err().to_string(), &navidrome);
}

#[test]
fn an_answer_from_something_else_is_a_bad_answer() {
    let navidrome = FakeNavidrome::start(|_| Reply::page(200, "text/html", b"<html>Sign in</html>"));
    let err = sign_in(&navidrome).ping().unwrap_err();
    assert!(matches!(err, SubsonicError::BadAnswer(_)), "{err:?}");
    assert_leaks_nothing(&err.to_string(), &navidrome);
}

#[test]
fn a_server_that_is_not_there_is_unreachable() {
    // Port 1 can only be opened by root, so nothing is listening there.
    let server = Server::new("http://127.0.0.1:1", USER, PASSWORD).unwrap();
    let err = server.ping().unwrap_err();
    assert!(matches!(err, SubsonicError::Unreachable(_)), "{err:?}");
    let message = err.to_string();
    assert!(!message.contains(PASSWORD) && !message.contains("/rest/") && !message.contains("t="), "{message}");
}

#[test]
fn a_slash_on_the_end_of_the_address_changes_nothing() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    Server::new(&format!("{}/", navidrome.base), USER, PASSWORD).unwrap().ping().unwrap();
    assert_eq!(navidrome.calls()[0].path, "/rest/ping");
}

#[test]
fn an_answer_with_no_song_in_it_is_not_taken_for_one() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let err = sign_in(&navidrome).song("song-1").unwrap_err();
    assert!(matches!(err, SubsonicError::BadAnswer(_)), "{err:?}");
}

/// A redirect would hand the signed call to wherever it points. It is reported, never followed.
#[test]
fn a_redirect_is_never_followed() {
    for status in [301, 302, 303, 307, 308] {
        let elsewhere = FakeNavidrome::start(|_| Reply::ok(""));
        let to = elsewhere.base.clone();
        let navidrome =
            FakeNavidrome::start(move |call| Reply::redirect(status, format!("{to}{}?{}", call.path, call.raw_query)));
        let server = sign_in(&navidrome);
        assert_eq!(server.ping().unwrap_err(), SubsonicError::Http(status));
        assert_eq!(server.stream("song-1").err(), Some(SubsonicError::Http(status)));
        assert_eq!(navidrome.calls().len(), 2);
        assert!(elsewhere.calls().is_empty(), "a {status} redirect was followed, and the signed call went elsewhere");
    }
}

/// A stream is read in one of two ways: as the decoder asks, for checking, or ahead of it, for playing.
type Wrap = fn(Box<dyn std::io::Read + Send>) -> (Box<dyn symphonia::core::io::MediaSource>, source::Tally);
const BOTH_WAYS: [(&str, Wrap); 2] = [("as needed", source::counted), ("ahead", source::counted_ahead)];

/// A connection that drops part-way must never look like the end of the file.
#[test]
fn a_stream_that_drops_part_way_is_not_complete() {
    let flac = fixture_bytes("tone-24-96.flac");
    for (way, wrap) in BOTH_WAYS {
        for sent in [flac.len() / 2, flac.len() - 1, 5_000] {
            let body = flac.clone();
            let navidrome = FakeNavidrome::start(move |_| Reply::audio_cut_off("audio/flac", &body, sent));
            let stream = sign_in(&navidrome).stream("song-1").unwrap();
            assert_eq!(stream.length, Some(flac.len() as u64));
            let (source, tally) = wrap(stream.reader);
            if let Ok(mut decoder) = Decoder::open(source, Some("flac")) {
                let mut block = Vec::new();
                while let Ok(true) = decoder.next_block(&mut block) {}
                assert_ne!(decoder.finish().checksum, Checksum::Match, "read {way}");
            }
            let seen = tally.bytes();
            assert!(!seen.complete, "read {way}: {sent} of {} bytes arrived and the tally called that complete", flac.len());
            assert_eq!(seen.count, sent as u64, "read {way}");
        }
    }
}

/// `play` reads a stream ahead of the decoder. The same bytes and the same samples must come out of it.
#[test]
fn a_stream_read_ahead_decodes_exactly_and_counts_every_byte() {
    let flac = fixture_bytes("tone-24-96.flac");
    let sent = flac.clone();
    let navidrome = FakeNavidrome::start(move |_| Reply::audio("audio/flac", sent.clone()));
    let stream = sign_in(&navidrome).stream("song-1").unwrap();
    let (source, tally) = source::counted_ahead(stream.reader);
    let mut decoder = Decoder::open(source, Some("flac")).unwrap();
    let (mut samples, mut block) = (Vec::new(), Vec::new());
    while decoder.next_block(&mut block).unwrap() {
        samples.extend(block.iter().map(|sample| sample >> 8));
    }
    assert_eq!(decoder.finish().checksum, Checksum::Match);
    assert!(samples == signal(24, 2, 9_600), "the streamed samples differ from the source");
    let seen = tally.bytes();
    assert_eq!((seen.count, seen.complete, seen.read_failed), (flac.len() as u64, true, false));
    assert_eq!(seen.md5, source::hex(&Md5::digest(&flac)));
    assert!(tally.slowest_at_source().is_some());
}

#[test]
fn an_id_too_long_to_be_real_is_refused_before_any_call() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let server = sign_in(&navidrome);
    let long = "a".repeat(70_000);
    assert!(matches!(server.song(&long), Err(SubsonicError::Setup(_))));
    assert!(matches!(server.stream(&long).err(), Some(SubsonicError::Setup(_))));
    assert!(navidrome.calls().is_empty());
}

/// The salt and token are sent in the query and nowhere else, and the address asked for is the one given.
#[test]
fn the_call_goes_to_the_address_given_and_nothing_more() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    sign_in(&navidrome).ping().unwrap();
    let call = &navidrome.calls()[0];
    assert!(call.request_line.starts_with("GET /rest/ping?"), "{}", call.request_line);
    let keys: Vec<&str> = call.query.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys, ["u", "t", "s", "v", "c", "f"]);
    assert!(call.raw_query.contains("u=joey%20%26%20co%2F1"), "the user name must be escaped: {}", call.raw_query);
}

#[test]
fn a_song_says_where_its_cover_is_and_how_long_it_plays() {
    const FULL: &str = r#""song":{"id":"song-1","title":"Test Tone","artist":"The Fixtures","album":"Phase 0","coverArt":"mf-song-1_66f1","duration":187,"suffix":"flac"}"#;
    let navidrome = FakeNavidrome::start(|_| Reply::ok(FULL));
    let song = sign_in(&navidrome).song("song-1").unwrap();
    assert_eq!((song.album.as_deref(), song.cover_art.as_deref(), song.duration), (Some("Phase 0"), Some("mf-song-1_66f1"), Some(187)));
    // A song that says none of it.
    let navidrome = FakeNavidrome::start(|_| Reply::ok(r#""song":{"id":"song-1"}"#));
    let song = sign_in(&navidrome).song("song-1").unwrap();
    assert_eq!((song.album, song.cover_art, song.duration), (None, None, None));
}

#[test]
fn a_songs_kind_is_said_as_far_as_navidrome_says_it() {
    let said = |inside: &str| {
        let inside = format!(r#""song":{{"id":"song-1"{inside}}}"#);
        let navidrome = FakeNavidrome::start(move |_| Reply::ok(&inside));
        sign_in(&navidrome).song("song-1").unwrap().readout()
    };
    assert_eq!(said(r#","suffix":"flac","bitDepth":24,"samplingRate":48000"#), "FLAC 24/48");
    assert_eq!(said(r#","suffix":"FLAC","bitDepth":16,"samplingRate":44100"#), "FLAC 16/44.1");
    // An MP3 has no bit depth: Navidrome leaves it out, or says 0.
    assert_eq!(said(r#","suffix":"mp3","samplingRate":44100"#), "MP3 44.1");
    assert_eq!(said(r#","suffix":"mp3","bitDepth":0,"samplingRate":44100"#), "MP3 44.1");
    assert_eq!(said(r#","suffix":"flac""#), "FLAC");
    assert_eq!(said(r#","suffix":"flac","bitDepth":24"#), "FLAC 24 bit");
    assert_eq!(said(r#","samplingRate":96000"#), "96");
    assert_eq!(said(""), "");
}

#[test]
fn a_cover_is_fetched_whole_at_the_size_asked_for() {
    let navidrome = FakeNavidrome::start(|_| Reply::page(200, "image/png", b"\x89PNG and so on"));
    let server = sign_in(&navidrome);
    let picture = server.cover("al-1", None).unwrap();
    assert_eq!((picture.bytes.as_slice(), picture.content_type.as_deref()), (&b"\x89PNG and so on"[..], Some("image/png")));
    server.cover("al-1", Some(600)).unwrap();
    let calls = navidrome.calls();
    assert!(calls.iter().all(|call| call.path == "/rest/getCoverArt" && call.param("id") == Some("al-1")));
    assert_eq!((calls[0].param("size"), calls[1].param("size")), (None, Some("600")));
    assert!(calls.iter().all(|call| call.header("range").is_none()));

    // A refusal comes where the picture should be.
    let navidrome = FakeNavidrome::start(|_| Reply::refused(70, "Artwork not found"));
    assert_eq!(sign_in(&navidrome).cover("nope", None).unwrap_err().to_string(), "Navidrome has nothing with that id");
    // An answer that is fine and holds no picture.
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    assert_eq!(sign_in(&navidrome).cover("al-1", None).unwrap_err(), SubsonicError::BadAnswer("it sent no picture".into()));
}

#[test]
fn a_part_of_a_song_is_asked_for_by_its_first_and_last_byte() {
    let file = noise(5_000, 8);
    let sent = file.clone();
    let navidrome = FakeNavidrome::start(move |call| Reply::file(call, "audio/flac", &sent));
    let server = sign_in(&navidrome);
    let part = server.stream_part("song-1", 100, 299).unwrap();
    assert!(part.bytes == file[100..300]);
    assert_eq!((part.from, part.total, part.content_type.as_deref()), (100, Some(5_000), Some("audio/flac")));
    let call = &navidrome.calls()[0];
    assert_eq!((call.path.as_str(), call.param("id"), call.param("format")), ("/rest/stream", Some("song-1"), Some("raw")));
    assert_eq!(call.header("range"), Some("bytes=100-299"));

    // A part that runs past the end of the file: what there is.
    let part = server.stream_part("song-1", 4_900, 5_500).unwrap();
    assert!(part.bytes == file[4_900..]);
    // One byte.
    assert_eq!(server.stream_part("song-1", 7, 7).unwrap().bytes, [file[7]]);
    // A part that starts past the end.
    assert_eq!(server.stream_part("song-1", 5_000, 5_100).unwrap_err(), SubsonicError::Http(416));
    // Backwards, or more than may be asked for in one go: refused before any call.
    let before = navidrome.calls().len();
    assert!(matches!(server.stream_part("song-1", 9, 8), Err(SubsonicError::Setup(_))));
    assert!(matches!(server.stream_part("song-1", 0, audio_probe::subsonic::MAX_PART_BYTES), Err(SubsonicError::Setup(_))));
    assert!(server.stream_part("song-1", 0, audio_probe::subsonic::MAX_PART_BYTES - 1).is_ok());
    assert_eq!(navidrome.calls().len(), before + 1);
}

#[test]
fn a_server_that_sends_the_whole_song_where_a_part_was_asked_for() {
    let file = noise(5_000, 8);
    let sent = file.clone();
    let navidrome = FakeNavidrome::start(move |_| Reply::audio("audio/flac", sent.clone()));
    let server = sign_in(&navidrome);
    // From the start, the start of the whole song is the part.
    let part = server.stream_part("song-1", 0, 99).unwrap();
    assert!(part.bytes == file[..100]);
    assert_eq!((part.from, part.total), (0, Some(5_000)));
    let part = server.stream_part("song-1", 0, 9_999).unwrap();
    assert!(part.bytes == file);
    // From anywhere else, it is no use.
    assert_eq!(
        server.stream_part("song-1", 100, 299).unwrap_err().to_string(),
        "Navidrome's answer wasn't what was expected: it sent the whole song where a part of it was asked for"
    );
}

#[test]
fn a_part_that_is_not_the_one_asked_for_is_refused() {
    let file = noise(5_000, 8);
    for (said, why) in [
        (Some("bytes 0-199/5000"), "it sent another part of the song than the one asked for"),
        (Some("bytes 100-400/5000"), "it sent another part of the song than the one asked for"),
        (Some("bytes 299-100/5000"), "it sent part of the song without saying which part"),
        (Some("pages 100-299/5000"), "it sent part of the song without saying which part"),
        (Some("bytes 100-299"), "it sent part of the song without saying which part"),
        (None, "it sent part of the song without saying which part"),
    ] {
        let sent = file.clone();
        let navidrome = FakeNavidrome::start(move |_| {
            let mut reply = Reply::page(206, "audio/flac", &sent[100..300]);
            reply.content_range = said.map(str::to_string);
            reply
        });
        assert_eq!(sign_in(&navidrome).stream_part("song-1", 100, 299).unwrap_err(), SubsonicError::BadAnswer(why.into()), "{said:?}");
    }
    // A length that is not given is fine.
    let sent = file.clone();
    let navidrome = FakeNavidrome::start(move |_| {
        let mut reply = Reply::page(206, "audio/flac", &sent[100..300]);
        reply.content_range = Some("bytes 100-299/*".to_string());
        reply
    });
    assert_eq!(sign_in(&navidrome).stream_part("song-1", 100, 299).unwrap().total, None);
    // "Here is a part" to a call that asked for none is not an answer.
    let navidrome = FakeNavidrome::start(|_| Reply::page(206, "application/json", b"{}"));
    assert_eq!(sign_in(&navidrome).ping().unwrap_err(), SubsonicError::Http(206));
    assert_eq!(sign_in(&navidrome).stream("song-1").err(), Some(SubsonicError::Http(206)));
}

#[test]
fn a_part_cut_off_on_the_way_is_never_handed_on_short() {
    let file = noise(5_000, 8);
    let sent = file.clone();
    let navidrome = FakeNavidrome::start(move |_| {
        // Says it sends bytes 100 to 299, announces 200 bytes, sends 50 and hangs up.
        let mut reply = Reply::audio_cut_off("audio/flac", &sent[100..300], 50);
        (reply.status, reply.content_range) = (206, Some("bytes 100-299/5000".to_string()));
        reply
    });
    assert_eq!(
        sign_in(&navidrome).stream_part("song-1", 100, 299).unwrap_err(),
        SubsonicError::Unreachable("the connection dropped before the whole part arrived".into())
    );
    // Says it sends bytes 100 to 299, and sends 50 with their true count. Nothing drops, and it is still short.
    let sent = file.clone();
    let navidrome = FakeNavidrome::start(move |_| {
        let mut reply = Reply::page(206, "audio/flac", &sent[100..150]);
        reply.content_range = Some("bytes 100-299/5000".to_string());
        reply
    });
    assert_eq!(
        sign_in(&navidrome).stream_part("song-1", 100, 299).unwrap_err(),
        SubsonicError::Unreachable("the connection dropped before the whole part arrived".into())
    );
}

#[test]
fn the_app_signs_in_under_its_own_name() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let server = sign_in(&navidrome);
    assert_eq!((server.address(), server.user()), (navidrome.base.as_str(), USER));
    server.ping().unwrap();
    let server = server.named("Atlas");
    server.ping().unwrap();
    server.song("song-1").ok();
    let calls = navidrome.calls();
    assert_eq!((calls[0].param("c"), calls[1].param("c"), calls[2].param("c")), (Some("audio-probe"), Some("Atlas"), Some("Atlas")));
}
