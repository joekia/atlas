//! The audio-probe command itself: what it prints and how it exits.

mod common;

use std::path::PathBuf;
use std::process::{Command, Output};

use common::*;
use md5::{Digest, Md5};

const PASSWORD: &str = "open-sesame-42";

/// The command, with no Navidrome settings unless a test adds them.
fn probe() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_audio-probe"));
    command.env_remove("NAVIDROME_URL").env_remove("NAVIDROME_USER").env_remove("NAVIDROME_PASSWORD");
    command
}

fn probe_with(navidrome: &FakeNavidrome) -> Command {
    let mut command = probe();
    command.env("NAVIDROME_URL", &navidrome.base).env("NAVIDROME_USER", "joey").env("NAVIDROME_PASSWORD", PASSWORD);
    command
}

/// Everything a run printed, and its exit code.
fn run(command: &mut Command) -> (String, i32) {
    let Output { status, stdout, stderr } = command.output().expect("couldn't start audio-probe");
    let text = String::from_utf8_lossy(&stdout).into_owned() + &String::from_utf8_lossy(&stderr);
    (text, status.code().expect("audio-probe was killed"))
}

/// A file made for one test, in cargo's scratch folder.
fn scratch(name: &str, bytes: &[u8]) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn md5_of(bytes: &[u8]) -> String {
    audio_probe::source::hex(&Md5::digest(bytes))
}

/// A count the way audio-probe prints it: 29728 is "29,728". Only for counts under a million.
fn grouped(n: usize) -> String {
    if n < 1_000 { n.to_string() } else { format!("{},{:03}", n / 1_000, n % 1_000) }
}

fn song_json(size: usize) -> String {
    format!(r#""song":{{"id":"song-1","title":"Test Tone","artist":"The Fixtures","suffix":"flac","size":{size}}}"#)
}

#[test]
fn verify_passes_the_test_files_and_says_what_they_are() {
    let (text, code) = run(probe().arg("verify").args(TONES.map(|tone| fixture(tone.0))));
    assert_eq!(code, 0, "{text}");
    for line in [
        "  FLAC 16/44.1, 2 channels",
        "  Length: 4,410 frames (0.10 s)",
        "  FLAC 24/96, 2 channels",
        "  Length: 9,600 frames (0.10 s)",
        "  FLAC 24/48, 1 channel\n",
        "  Length: 4,800 frames (0.10 s)",
    ] {
        assert!(text.contains(line), "missing {line:?} in:\n{text}");
    }
    assert_eq!(text.matches("Decode: exact.").count(), 3, "{text}");
    assert!(!text.contains("Problem"), "{text}");
    for (name, ..) in TONES {
        let bytes = fixture_bytes(name);
        let line = format!("  Bytes: {}, md5 {}", grouped(bytes.len()), md5_of(&bytes));
        assert!(text.contains(&line), "missing {line:?} in:\n{text}");
    }
}

#[test]
fn verify_fails_a_file_whose_samples_are_not_what_was_encoded() {
    let mut bytes = fixture_bytes("tone-16-44.flac");
    bytes[FLAC_MD5_AT] ^= 0x01;
    let (text, code) = run(probe().arg("verify").arg(scratch("wrong-checksum.flac", &bytes)));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Problem: the samples don't match the checksum"), "{text}");
    assert!(!text.contains("Decode: exact"), "{text}");
}

#[test]
fn verify_fails_a_file_cut_short() {
    let bytes = fixture_bytes("tone-24-96.flac");
    let (text, code) = run(probe().arg("verify").arg(scratch("cut-short.flac", &bytes[..bytes.len() / 2])));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Problem:"), "{text}");
    assert!(!text.contains("Decode: exact"), "{text}");
}

#[test]
fn one_bad_file_fails_the_run_but_the_others_are_still_checked() {
    let good = fixture("tone-16-44.flac");
    let (text, code) = run(probe().arg("verify").arg("no/such/file.flac").arg(&good));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Problem: couldn't open it"), "{text}");
    assert_eq!(text.matches("Decode: exact.").count(), 1, "{text}");
}

#[test]
fn verify_says_a_wav_proves_nothing_and_does_not_fail_it() {
    let path = scratch("tone.wav", &wav(&signal(16, 2, 2_000), 16, 44_100, 2));
    let (text, code) = run(probe().arg("verify").arg(path));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  WAV 16/44.1, 2 channels"), "{text}");
    assert!(text.contains("Decode: can't be proven."), "{text}");
}

#[test]
fn verify_refuses_something_that_is_not_audio() {
    let path = scratch("notes.flac", &b"Not music at all. ".repeat(2_000));
    let (text, code) = run(probe().arg("verify").arg(path));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Problem: can't decode this"), "{text}");
}

#[test]
fn anything_else_prints_how_to_use_it() {
    for args in [vec![], vec!["verify"], vec!["play"], vec!["ping", "extra"]] {
        let (text, code) = run(probe().args(&args));
        assert_eq!(code, 2, "{args:?}: {text}");
        assert!(text.contains("audio-probe verify <file or Navidrome song id>"), "{text}");
    }
}

#[test]
fn a_song_from_navidrome_gives_the_same_numbers_as_its_file() {
    let flac = fixture_bytes("tone-24-96.flac");
    let (sent, size) = (flac.clone(), flac.len());
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getSong" => Reply::ok(&song_json(size)),
        _ => Reply::audio("audio/flac", sent.clone()),
    });
    let (text, code) = run(probe_with(&navidrome).arg("verify").arg("song-1").arg(fixture("tone-24-96.flac")));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  Navidrome: \"Test Tone\" by The Fixtures"), "{text}");
    assert!(text.contains("  Navidrome sent the whole file: the size matches what it lists."), "{text}");
    assert_eq!(text.matches("Decode: exact.").count(), 2, "{text}");
    let bytes_line = format!("  Bytes: 29,728, md5 {}", md5_of(&flac));
    assert_eq!(text.matches(&bytes_line).count(), 2, "the song and the file should print the same line:\n{text}");
    assert!(!text.contains(PASSWORD), "{text}");
}

#[test]
fn a_song_that_arrives_at_another_size_is_a_problem() {
    let flac = fixture_bytes("tone-24-96.flac");
    let listed = flac.len() + 4_000;
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getSong" => Reply::ok(&song_json(listed)),
        _ => Reply::audio("audio/flac", flac.clone()),
    });
    let (text, code) = run(probe_with(&navidrome).arg("verify").arg("song-1"));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Problem: Navidrome lists this file as 33,728 bytes but sent 29,728"), "{text}");
}

#[test]
fn a_song_id_without_settings_says_what_to_set() {
    let (text, code) = run(probe().arg("verify").arg("song-1"));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Not set: NAVIDROME_URL, NAVIDROME_USER, NAVIDROME_PASSWORD"), "{text}");
}

#[test]
fn ping_says_what_it_signed_in_to() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let (text, code) = run(probe_with(&navidrome).arg("ping"));
    assert_eq!((text.as_str(), code), ("Signed in to navidrome 0.65.0.\n", 0));
}

#[test]
fn a_refused_sign_in_fails_and_never_prints_the_password() {
    let navidrome = FakeNavidrome::start(|_| Reply::refused(40, "Wrong username or password"));
    for args in [vec!["ping"], vec!["verify", "song-1"]] {
        let (text, code) = run(probe_with(&navidrome).args(&args));
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("Problem: Navidrome refused the sign-in."), "{text}");
        assert!(!text.contains(PASSWORD), "{text}");
        for call in navidrome.calls() {
            assert!(!text.contains(call.param("t").unwrap()) && !text.contains(call.param("s").unwrap()), "{text}");
        }
    }
}

#[test]
fn plain_http_to_another_machine_is_refused_before_any_call() {
    let mut command = probe();
    command.env("NAVIDROME_URL", "http://music.example.ts.net").env("NAVIDROME_USER", "joey").env("NAVIDROME_PASSWORD", PASSWORD);
    let (text, code) = run(command.arg("ping"));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("must start with https://"), "{text}");
    assert!(!text.contains(PASSWORD), "{text}");
}
