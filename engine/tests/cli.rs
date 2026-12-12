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
    for name in ["ND_URL", "ND_USER", "ND_PASS", "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
        command.env_remove(name);
    }
    command
}

fn probe_with(navidrome: &FakeNavidrome) -> Command {
    let mut command = probe();
    command.env("ND_URL", &navidrome.base).env("ND_USER", "joey").env("ND_PASS", PASSWORD);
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

#[cfg(feature = "navidrome")]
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

/// The header's own count of frames is held to, one too many or one too few. When the checksum matches all the
/// same, the audio is whole and only the count is wrong: say so, and don't call the end of the file damaged.
#[test]
fn a_frame_count_that_is_off_by_one_is_a_problem() {
    for (said, came_out) in [(4_411u32, "but only 4,410 came out"), (4_409, "but 4,410 came out")] {
        let mut bytes = fixture_bytes("tone-16-44.flac");
        bytes[22..26].copy_from_slice(&said.to_be_bytes());
        let (text, code) = run(probe().arg("verify").arg(scratch(&format!("says-{said}.flac"), &bytes)));
        assert_eq!(code, 1, "{text}");
        let wanted = format!("  Problem: the file says it holds {} frames, {came_out}.", grouped(said as usize));
        assert!(text.contains(&wanted), "{text}");
        assert!(text.contains("  Note: the samples match the file's checksum, so the audio is whole. It is the count in the header that is wrong."), "{text}");
        assert!(!text.contains("Decode:") && !text.contains("the end of the file is damaged"), "{text}");

        // With no checksum there is nothing to show the audio is whole, and the note is not printed.
        bytes[FLAC_MD5_AT..FLAC_MD5_AT + 16].fill(0);
        let (text, code) = run(probe().arg("verify").arg(scratch(&format!("says-{said}-unproven.flac"), &bytes)));
        assert_eq!(code, 1, "{text}");
        assert!(text.contains(&wanted) && !text.contains("the audio is whole") && !text.contains("Decode:"), "{text}");
        // Fewer frames than the file says may be a damaged end. More frames than it says is not that.
        assert_eq!(text.contains("  Note: the end of the file is damaged, or something"), said > 4_410, "{text}");
    }
}

/// A matching checksum shows the samples are right. It is not taken as proof that the file is in order when a
/// block is out of place: bytes that could not be read are then not waved through as "not audio".
#[test]
fn a_matching_checksum_does_not_excuse_a_block_out_of_place() {
    let clean = fixture_bytes("tone-16-44.flac");
    let last = last_flac_block_start(&clean);
    // The second block is numbered 2 where 1 belongs, and three zero bytes sit in front of it.
    let jump = [&clean[..last], &[0u8; 3][..], &renumbered(&clean, 1)[last..]].concat();
    let (text, code) = run(probe().arg("verify").arg(scratch("numbers-jump.flac", &jump)));
    assert_eq!(code, 1, "{text}");
    let lines: Vec<&str> = text.lines().skip(1).collect();
    assert_eq!(
        lines[..4],
        [
            "  FLAC 16/44.1, 2 channels",
            "  Length: 4,410 frames (0.10 s)",
            "  Problem: audio is missing or damaged in 1 place.",
            "  Note: 3 bytes inside the file could not be read as audio.",
        ],
        "{text}"
    );
    assert!(!text.contains("Decode:") && !text.contains("are not audio"), "{text}");
}

/// A last block that is damaged is dropped, and the file ends early. The count of frames shows it.
#[test]
fn a_file_that_ends_early_is_said_to() {
    let mut bytes = fixture_bytes("tone-16-44.flac");
    let at = last_flac_block_start(&bytes) + 200;
    bytes[at] ^= 0x01;
    let (text, code) = run(probe().arg("verify").arg(scratch("bad-last-block.flac", &bytes)));
    assert_eq!(code, 1, "{text}");
    for line in [
        "  Problem: the file says it holds 4,410 frames, but only 4,096 came out.\n",
        "  Problem: the samples don't match the checksum in the file's header.\n",
        "  Note: 753 bytes inside the file could not be read as audio.\n",
        "  Note: the end of the file is damaged, or something that isn't audio is stuck on it and was taken for audio.\n",
    ] {
        assert!(text.contains(line), "missing {line:?} in:\n{text}");
    }
    assert!(!text.contains("Decode:") && !text.contains("missing or damaged") && !text.contains("the audio is whole"), "{text}");
}

/// With no count of frames and no checksum, a file cut off at the end of a block looks whole. Say that it
/// can't be told. And a file with no audio left at all is a problem.
#[test]
fn a_file_that_says_neither_its_length_nor_a_checksum_is_not_called_whole() {
    let bytes = without_count_or_checksum(&fixture_bytes("tone-24-96.flac"));
    let (text, code) = run(probe().arg("verify").arg(scratch("says-nothing.flac", &bytes)));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  Decode: nothing wrong found, but it can't be proven exact or whole."), "{text}");
    assert!(text.contains("doesn't say how long it is."), "{text}");

    // Cut in the middle of a block: the bytes of that block are left over, and that shows.
    let (text, code) = run(probe().arg("verify").arg(scratch("says-nothing-cut.flac", &bytes[..bytes.len() - 100])));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("inside the file could not be read as audio, and the file carries no checksum"), "{text}");
    assert!(!text.contains("Decode:") && !text.contains("Note:"), "{text}");

    // Cut before its first block ends: nothing comes out at all.
    let (text, code) = run(probe().arg("verify").arg(scratch("says-nothing-empty.flac", &bytes[..9_000])));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("  Length: 0 frames"), "{text}");
    assert!(text.contains("  Problem: no audio came out of it."), "{text}");
    assert!(!text.contains("Decode:"), "{text}");
}

#[test]
fn a_flac_of_32_bits_is_refused_in_plain_words() {
    let (text, code) = run(probe().arg("verify").arg(fixture(TONE_32.0)));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("  Problem: can't decode this: it is 32-bit FLAC. This build reads FLAC of up to 24 bits."), "{text}");
}

/// A file named without a dot or a slash is still a file when it is there.
#[test]
fn a_bare_name_that_is_a_file_here_is_read_as_a_file() {
    let path = scratch("plainname", &fixture_bytes("tone-16-44.flac"));
    let (text, code) = run(probe().current_dir(path.parent().unwrap()).arg("verify").arg("plainname"));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  Decode: exact."), "{text}");
    assert!(!text.contains("Navidrome"), "{text}");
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
    assert!(text.contains("Decode: nothing wrong found, but it can't be proven exact."), "{text}");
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

#[cfg(feature = "navidrome")]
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
    assert!(text.contains("song-1\n  There is no file by that name here, so it is taken as a Navidrome song id.\n"), "{text}");
    assert!(text.contains("  The size matches what Navidrome lists for the file."), "{text}");
    assert_eq!(text.matches("Decode: exact.").count(), 2, "{text}");
    let bytes_line = format!("  Bytes: {}, md5 {}", grouped(flac.len()), md5_of(&flac));
    assert_eq!(text.matches(&bytes_line).count(), 2, "the song and the file should print the same line:\n{text}");
    assert!(!text.contains(PASSWORD), "{text}");
}

#[cfg(feature = "navidrome")]
#[test]
fn a_song_that_arrives_at_another_size_is_a_problem() {
    let flac = fixture_bytes("tone-24-96.flac");
    let listed = flac.len() + 4_000;
    let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
        "/rest/getSong" => Reply::ok(&song_json(listed)),
        _ => Reply::audio("audio/flac", flac.clone()),
    });
    assert!(listed < 1_000_000);
    let (text, code) = run(probe_with(&navidrome).arg("verify").arg("song-1"));
    assert_eq!(code, 1, "{text}");
    let line = format!("Problem: Navidrome lists this file as {} bytes but {} arrived.", grouped(listed), grouped(listed - 4_000));
    assert!(text.contains(&line), "{text}");
}

#[cfg(feature = "navidrome")]
#[test]
fn a_song_id_without_settings_says_what_to_set() {
    let (text, code) = run(probe().arg("verify").arg("song-1"));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Not set: ND_URL, ND_USER, ND_PASS."), "{text}");
}

#[cfg(feature = "navidrome")]
#[test]
fn ping_says_what_it_signed_in_to() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let (text, code) = run(probe_with(&navidrome).arg("ping"));
    assert_eq!((text.as_str(), code), ("Signed in to navidrome 0.65.0.\n", 0));
}

#[cfg(feature = "navidrome")]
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

#[cfg(feature = "navidrome")]
#[test]
fn plain_http_to_another_machine_is_refused_before_any_call() {
    let mut command = probe();
    command.env("ND_URL", "http://music.example.ts.net").env("ND_USER", "joey").env("ND_PASS", PASSWORD);
    let (text, code) = run(command.arg("ping"));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("must start with https://"), "{text}");
    assert!(!text.contains(PASSWORD), "{text}");
}

#[test]
fn a_block_lost_in_the_middle_is_a_problem_even_with_nothing_in_the_header_to_say_so() {
    let mut bytes = without_count_or_checksum(&fixture_bytes("tone-24-96.flac"));
    let at = flac_audio_start(&bytes) + 300;
    bytes[at] ^= 0x10;
    let (text, code) = run(probe().arg("verify").arg(scratch("hole.flac", &bytes)));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Problem: audio is missing or damaged in 1 place."), "{text}");
    assert!(!text.contains("Decode:"), "{text}");
}

#[test]
fn a_tag_on_the_end_of_a_file_is_skipped_and_said() {
    let mut bytes = fixture_bytes("tone-24-96.flac");
    bytes.extend(id3v1_tag());
    let (text, code) = run(probe().arg("verify").arg(scratch("tagged.flac", &bytes)));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  Decode: exact."), "{text}");
    assert!(text.contains("  Note: 128 bytes follow the audio and are not part of it. They were skipped."), "{text}");
    assert!(text.contains(&format!("  Bytes: {}, md5 {}", grouped(bytes.len()), md5_of(&bytes))), "{text}");
}

/// A damaged copy of the last block sits before the good one. The decoder skips it and all the audio comes out.
fn with_a_damaged_copy_of_the_last_block(clean: &[u8]) -> (Vec<u8>, usize) {
    let last = last_flac_block_start(clean);
    let mut damaged_copy = clean[last..].to_vec();
    let middle = damaged_copy.len() / 2;
    damaged_copy[middle] ^= 0x10;
    let mut file = clean[..last].to_vec();
    file.extend(&damaged_copy);
    file.extend(&clean[last..]);
    (file, damaged_copy.len())
}

#[test]
fn bytes_skipped_inside_a_file_are_said_and_the_checksum_still_proves_the_audio() {
    let (file, skipped) = with_a_damaged_copy_of_the_last_block(&fixture_bytes("tone-24-96.flac"));
    let (text, code) = run(probe().arg("verify").arg(scratch("stutter.flac", &file)));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  Decode: exact."), "{text}");
    assert!(text.contains(&format!("  Note: {} bytes inside the file are not audio. They were skipped.", grouped(skipped))), "{text}");
}

/// With no checksum in the header, nothing proves the audio around the skipped bytes. That is a problem.
#[test]
fn bytes_skipped_inside_a_file_with_no_checksum_are_a_problem() {
    let (file, skipped) = with_a_damaged_copy_of_the_last_block(&without_count_or_checksum(&fixture_bytes("tone-24-96.flac")));
    let (text, code) = run(probe().arg("verify").arg(scratch("stutter-unproven.flac", &file)));
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains(&format!(
            "  Problem: {} bytes inside the file could not be read as audio, and the file carries no checksum to prove \
             the audio around them is whole.",
            grouped(skipped)
        )),
        "{text}"
    );
    assert!(!text.contains("Decode:") && !text.contains("Note:"), "{text}");
}

/// The plain test file: six blocks of 500 frames and a last one of 200. With where each block starts.
fn seven_blocks() -> (Vec<u8>, Vec<usize>) {
    plain_flac(&signal(16, 2, 3_200), 2, 500)
}

/// One byte, and it and is: the lines must read right for one as for many.
#[test]
fn one_byte_is_not_called_bytes() {
    let (file, starts) = seven_blocks();
    // A zero byte between two blocks rides along on the first of them. The audio is whole.
    let inside = [&file[..starts[3]], &[0u8][..], &file[starts[3]..]].concat();
    let (text, code) = run(probe().arg("verify").arg(scratch("one-inside.flac", &inside)));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  Decode: exact."), "{text}");
    assert!(text.contains("  Note: 1 byte inside the file is not audio. It was skipped.\n"), "{text}");

    // The same in a file with no checksum is a problem.
    let (text, code) = run(probe().arg("verify").arg(scratch("one-inside-unproven.flac", &without_count_or_checksum(&inside))));
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("  Problem: 1 byte inside the file could not be read as audio, and the file carries no checksum to prove the audio around it is whole.\n"),
        "{text}"
    );

    for (name, byte, line) in [
        ("one-after.flac", 0x5a, "  Note: 1 byte follows the audio and is not part of it. It was skipped.\n"),
        ("one-zero-after.flac", 0x00, "  Note: 1 zero byte follows the audio and is not part of it. It was skipped.\n"),
    ] {
        let after = [&file[..], &[byte][..]].concat();
        let (text, code) = run(probe().arg("verify").arg(scratch(name, &after)));
        assert_eq!(code, 0, "{text}");
        assert!(text.contains("  Decode: exact.") && text.contains(line), "{text}");
        assert_eq!(text.matches("Note:").count(), 1, "{text}");
    }
}

/// Two blocks lost, in two places. And the bytes of both are said to be unreadable, not "not audio".
#[test]
fn holes_are_counted_and_their_bytes_are_not_called_something_else() {
    let (mut file, starts) = seven_blocks();
    file[starts[1] + 100] ^= 0x01;
    file[starts[4] + 100] ^= 0x01;
    let lost = (starts[2] - starts[1]) + (starts[5] - starts[4]);
    let (text, code) = run(probe().arg("verify").arg(scratch("two-holes.flac", &file)));
    assert_eq!(code, 1, "{text}");
    for line in [
        "  Length: 2,200 frames".to_string(),
        "  Problem: audio is missing or damaged in 2 places.\n".to_string(),
        "  Problem: the file says it holds 3,200 frames, but only 2,200 came out.\n".to_string(),
        format!("  Note: {} bytes inside the file could not be read as audio.\n", grouped(lost)),
    ] {
        assert!(text.contains(&line), "missing {line:?} in:\n{text}");
    }
    assert!(!text.contains("are not audio") && !text.contains("the end of the file is damaged"), "{text}");
}

/// A block that passes its own check and still can't be read. It is a hole in the music, and its length can't
/// be worked out, so the count of stray bytes says it does not cover that block.
#[test]
fn a_block_that_cannot_be_measured_is_said() {
    let (mut file, starts) = seven_blocks();
    for block in [2, 5] {
        file[starts[block] + 8] = 0x04; // samples stored in a way that does not exist
        recheck_flac_block(&mut file[starts[block]..starts[block + 1]]);
        let (text, code) = run(probe().arg("verify").arg(scratch(&format!("unmeasured-{block}.flac"), &file)));
        assert_eq!(code, 1, "{text}");
        let (place, note) = match block {
            2 => ("1 place", "  Note: 1 block of audio could not be measured, so the count of bytes that are not audio does not cover it.\n"),
            _ => ("2 places", "  Note: 2 blocks of audio could not be measured, so the count of bytes that are not audio does not cover them.\n"),
        };
        assert!(text.contains(&format!("  Problem: audio is missing or damaged in {place}.\n")) && text.contains(note), "{text}");
    }
}

/// A tag in front, and leftover bytes behind. Neither costs anything, and only the bytes behind get a note.
#[test]
fn a_tag_in_front_and_leftover_bytes_behind_do_no_harm() {
    let file = [&id3v2_tag(2_048)[..], &fixture_bytes("tone-24-96.flac")[..], &noise(300, 4)[..]].concat();
    let (text, code) = run(probe().arg("verify").arg(scratch("tag-in-front.flac", &file)));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  Length: 9,600 frames") && text.contains("  Decode: exact."), "{text}");
    assert!(text.contains("  Note: 300 bytes follow the audio and are not part of it. They were skipped.\n"), "{text}");
    assert_eq!(text.matches("Note:").count(), 1, "{text}");
}

/// Something in front of the file that is not a tag. Symphonia searches past it and decodes the file, but the
/// file's bytes can't be accounted for. With a checksum that is a note. Without one, nothing vouches for the
/// file, and "nothing wrong found" would be saying more than was checked.
#[test]
fn something_in_front_that_is_not_a_tag_is_said() {
    let clean = fixture_bytes("tone-24-96.flac");
    let said = "something that is not a tag sits in front of this file's audio, so its bytes could not be accounted for";
    let file = [&b" ".repeat(64)[..], &clean[..]].concat();
    let (text, code) = run(probe().arg("verify").arg(scratch("spaces-in-front.flac", &file)));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  Decode: exact.") && text.contains(&format!("  Note: {said}.\n")), "{text}");

    let file = [&b" ".repeat(64)[..], &without_count_or_checksum(&clean)[..]].concat();
    let (text, code) = run(probe().arg("verify").arg(scratch("spaces-in-front-unproven.flac", &file)));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains(&format!("  Problem: {said}, and the file carries no checksum to prove the audio is whole.\n")), "{text}");
    assert!(!text.contains("Decode:") && !text.contains("Note:"), "{text}");
}

/// A WAV that says it holds no audio, the way a program leaves it when it is stopped before it can go back and
/// fill in the length. Nothing comes out, and that is a problem whatever the header says.
#[test]
fn a_file_that_gives_no_audio_is_a_problem_whatever_it_says() {
    let mut file = wav(&signal(16, 2, 2_000), 16, 44_100, 2);
    file[40..44].fill(0);
    let (text, code) = run(probe().arg("verify").arg(scratch("says-empty.wav", &file)));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("  Length: 0 frames") && text.contains("  Problem: no audio came out of it.\n"), "{text}");
    assert!(!text.contains("Decode:"), "{text}");
}

/// The engine hands a device 32-bit floats, and those carry 24 bits exactly. Deeper samples lose their lowest bits.
#[test]
fn samples_deeper_than_24_bits_get_a_note() {
    let samples: Vec<i32> = signal(24, 2, 1_000).iter().map(|sample| sample * 256 + 77).collect();
    let (text, code) = run(probe().arg("verify").arg(scratch("deep.wav", &wav(&samples, 32, 48_000, 2))));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  WAV 32/48, 2 channels"), "{text}");
    assert!(text.contains("  Note: 32-bit samples won't reach the device untouched. The engine carries 24 bits.\n"), "{text}");
    let (text, _) = run(probe().arg("verify").arg(scratch("not-deep.wav", &wav(&signal(24, 2, 1_000), 24, 48_000, 2))));
    assert!(!text.contains("Note:"), "{text}");
}

/// A file that can't be read to its end is not a damaged file, and not a dropped connection either.
#[cfg(target_os = "linux")]
#[test]
fn a_file_that_cannot_be_read_is_called_that() {
    // Linux has a file that opens and then refuses to be read.
    let (text, code) = run(probe().arg("verify").arg("/proc/self/mem"));
    assert_eq!(code, 1, "{text}");
    assert_eq!(text, "/proc/self/mem\n  Problem: the file could not be read to its end.\n");
}

/// Cargo.toml builds Symphonia's crates without the checks that turn a wrapped sum into a crash. A crate left
/// off that list would bring the crashes back for the files it reads, and only in a debug build.
#[test]
fn every_symphonia_crate_is_built_without_overflow_crashes() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let lock = std::fs::read_to_string(folder.join("Cargo.lock")).unwrap();
    let manifest = std::fs::read_to_string(folder.join("Cargo.toml")).unwrap();
    let crates: Vec<&str> = lock.lines().filter_map(|line| line.strip_prefix("name = \"symphonia")?.strip_suffix('"')).collect();
    assert!(crates.len() >= 7, "{crates:?}");
    for suffix in crates {
        let block = format!("[profile.dev.package.symphonia{suffix}]\noverflow-checks = false\ndebug-assertions = false\n");
        assert!(manifest.contains(&block), "Cargo.toml has no such block:\n{block}");
    }
}

/// A WAV whose header was damaged into claiming 32,770 channels. Symphonia multiplies that out, the sum wraps,
/// and a debug build with its checks on would stop the whole run there.
#[test]
fn a_wav_with_an_absurd_header_is_a_problem_not_a_crash() {
    let mut file = wav(&signal(16, 2, 500), 16, 44_100, 2);
    file[22..24].copy_from_slice(&32_770u16.to_le_bytes());
    let (text, code) = run(probe().arg("verify").arg(scratch("absurd.wav", &file)).arg(fixture("tone-16-44.flac")));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("absurd.wav\n  Problem:"), "{text}");
    assert_eq!(text.matches("Decode: exact.").count(), 1, "the good file after it must still be checked:\n{text}");
}

#[test]
fn zero_bytes_after_the_audio_are_said_and_do_no_harm() {
    let mut file = fixture_bytes("tone-16-44.flac");
    file.resize(file.len() + 3_277, 0);
    let (text, code) = run(probe().arg("verify").arg(scratch("padded.flac", &file)));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  Decode: exact."), "{text}");
    assert!(text.contains("  Note: 3,277 zero bytes follow the audio and are not part of it. They were skipped.\n"), "{text}");
    // More of them than the source holds back, so the decoder is handed them: the same note.
    file.resize(file.len() + 500_000, 0);
    let (text, code) = run(probe().arg("verify").arg(scratch("much-padded.flac", &file)));
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("  Decode: exact."), "{text}");
    assert!(text.contains("  Note: 503,277 zero bytes follow the audio and are not part of it. They were skipped.\n"), "{text}");
    assert_eq!(text.matches("Note:").count(), 1, "{text}");
    // A clean file gets no such note, and neither does a WAV that ends in silence.
    let (text, _) = run(probe().arg("verify").arg(fixture("tone-16-44.flac")));
    assert!(!text.contains("Note:"), "{text}");
    let silence = wav(&vec![0; 2_000], 16, 44_100, 2);
    let (text, code) = run(probe().arg("verify").arg(scratch("silence.wav", &silence)));
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("zero bytes"), "{text}");
}

/// When the connection drops, say that. Don't blame the file, and don't print numbers for half a song.
#[cfg(feature = "navidrome")]
#[test]
fn a_dropped_connection_is_called_what_it_is() {
    let flac = fixture_bytes("tone-24-96.flac");
    let size = flac.len();
    // Dropped before any audio, inside the header, half way, and two bytes from the end.
    for sent in [0, 20, size / 2, size - 2] {
        let flac = flac.clone();
        let navidrome = FakeNavidrome::start(move |call| match call.path.as_str() {
            "/rest/getSong" => Reply::ok(&song_json(size)),
            _ => Reply::audio_cut_off("audio/flac", &flac, sent),
        });
        let (text, code) = run(probe_with(&navidrome).arg("verify").arg("song-1"));
        assert_eq!(code, 1, "{sent} bytes sent:\n{text}");
        assert!(
            text.contains("Problem: the connection dropped before the whole song arrived. Try again."),
            "{sent} bytes sent:\n{text}"
        );
        for wrong in ["Bytes:", "checksum", "changed on the way", "Decode:", "can't decode", "not FLAC"] {
            assert!(!text.contains(wrong), "{wrong:?} should not be printed for a dropped connection ({sent} sent):\n{text}");
        }
    }
}

/// A proxy named in the environment must not get the signed call.
#[cfg(feature = "navidrome")]
#[test]
fn a_proxy_in_the_environment_is_not_used() {
    let proxy = FakeNavidrome::start(|_| Reply::ok(""));
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    let mut command = probe_with(&navidrome);
    for name in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
        command.env(name, &proxy.base);
    }
    let (text, code) = run(command.arg("ping"));
    assert_eq!((text.as_str(), code), ("Signed in to navidrome 0.65.0.\n", 0));
    assert_eq!(navidrome.calls().len(), 1);
    assert!(proxy.calls().is_empty(), "the call went through the proxy");
}

#[cfg(feature = "navidrome")]
#[test]
fn a_name_that_is_not_a_file_is_said_to_be_taken_as_a_song_id() {
    let navidrome = FakeNavidrome::start(|_| Reply::refused(70, "data not found"));
    let (text, code) = run(probe_with(&navidrome).arg("verify").arg("track01"));
    assert_eq!(code, 1, "{text}");
    assert_eq!(
        text,
        "track01\n  There is no file by that name here, so it is taken as a Navidrome song id.\n  Problem: Navidrome has nothing with that id.\n"
    );
}

#[test]
fn something_that_looks_like_an_option_is_not_sent_to_navidrome() {
    let navidrome = FakeNavidrome::start(|_| Reply::ok(""));
    for args in [vec!["verify", "--help"], vec!["verify", "song-1", "-v"]] {
        let (text, code) = run(probe_with(&navidrome).args(&args));
        assert_eq!(code, 2, "{args:?}: {text}");
    }
    assert!(navidrome.calls().is_empty());
}

#[cfg(feature = "navidrome")]
#[test]
fn no_line_ends_with_two_marks() {
    let navidrome = FakeNavidrome::start(|_| Reply::page(200, "text/html", b"<html>Sign in</html>"));
    for args in [vec!["ping"], vec!["verify", "song-1"]] {
        let (text, code) = run(probe_with(&navidrome).args(&args));
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("Is the address right?\n"), "{text}");
        assert!(!text.contains("?.") && !text.contains(".."), "{text}");
    }
}

/// A file name need not be valid Unicode. One such name must not stop the others from being checked.
#[cfg(unix)]
#[test]
fn a_file_name_that_is_not_unicode_does_not_stop_the_run() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let odd = OsString::from_vec(b"no-such-caf\xe9.flac".to_vec());
    let (text, code) = run(probe().arg("verify").arg(&odd).arg(fixture("tone-16-44.flac")));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Problem: couldn't open it"), "{text}");
    assert_eq!(text.matches("Decode: exact.").count(), 1, "the good file after it must still be checked:\n{text}");
}

/// A stream of nothing but the letters of a web page must be refused in plain words.
#[test]
fn what_is_not_audio_is_refused_in_plain_words() {
    let path = scratch("empty.flac", b"");
    let (text, code) = run(probe().arg("verify").arg(path));
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("Problem: can't decode this: it is not FLAC or WAV, the only kinds this build reads. Or the file is empty."), "{text}");
}

/// The NAS has no sound device, and its build has no code for one. The two commands that need one say so in
/// plain words. What they do on the Mac is tested through `tests/play.rs`, against a pretend device.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[test]
fn a_build_with_no_sound_output_says_so() {
    for command in [vec!["devices"], vec!["play", "song.flac"], vec!["play", "--device", "Scarlett", "song.flac"]] {
        let (text, code) = run(probe().args(&command));
        assert_eq!(text, "Problem: this build has no sound output. `devices` and `play` work on the Mac.\n", "{command:?}");
        assert_eq!(code, 1, "{command:?}");
    }
}

#[test]
fn play_and_devices_asked_for_wrongly_get_the_usage() {
    for command in [vec!["play"], vec!["play", "--device"], vec!["play", "--device", "Scarlett"], vec!["play", "--hog", "a.flac"], vec!["devices", "now"]] {
        let (text, code) = run(probe().args(&command));
        assert_eq!(code, 2, "{command:?}: {text}");
        assert!(text.contains("audio-probe play [--device <part of its name>] <file or Navidrome song id>..."), "{command:?}: {text}");
        assert!(text.contains("audio-probe devices\n"), "{command:?}: {text}");
    }
    // What was wrong with a `play` is said first, in a line of its own.
    let (text, _) = run(probe().args(["play", "--device", "Scarlett"]));
    assert!(text.starts_with("There is nothing to play. \"Scarlett\" was taken as the device's name: the name comes first, then the songs.\n\n"), "{text}");
    let (text, _) = run(probe().args(["play", "--hog", "a.flac"]));
    assert!(text.starts_with("`play` does not know `--hog`."), "{text}");
    let (text, _) = run(probe().arg("play"));
    assert!(text.starts_with("audio-probe verify"), "nothing but the usage: {text}");
}

/// One build leaves the Navidrome client out: the one the NAS type-checks for the Mac and for Windows. It says
/// so in plain words, and still does everything that needs no Navidrome.
#[cfg(not(feature = "navidrome"))]
#[test]
fn a_build_without_the_navidrome_client_says_so() {
    let (text, code) = run(probe().arg("ping"));
    assert_eq!((text.as_str(), code), ("Problem: this build was made without the Navidrome client.\n", 1));
    let (text, code) = run(probe().arg("verify").arg("song-1").arg(fixture("tone-24-96.flac")));
    assert_eq!(code, 1, "{text}");
    assert!(text.starts_with("song-1\n  Problem: there is no file by that name here, and this build was made without the Navidrome client.\n"), "{text}");
    assert!(text.contains("  Decode: exact. The samples match the checksum in the file's header."), "the file after it is still checked: {text}");
}
