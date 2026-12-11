//! audio-probe: the Phase 0 test tool.
//!
//!   audio-probe verify <file or Navidrome song id>...   decode each one and prove the decode is exact
//!   audio-probe ping                                    check the Navidrome address and sign-in
//!
//! Listing devices and playing come next, on the Mac.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use audio_probe::decode::{self, Checksum, Decoder};
use audio_probe::source::{self, Tally};
use audio_probe::subsonic::Server;
use symphonia::core::io::MediaSource;

const USAGE: &str = "\
audio-probe verify <file or Navidrome song id>...
    Decodes each one and checks the samples against the checksum FLAC keeps of itself.
    Also prints a count and an md5 of the bytes read. A file on disk and the same song from
    Navidrome should give the same two numbers: that is Navidrome sending the file untouched.

audio-probe ping
    Checks the Navidrome address and sign-in.

Navidrome is reached with three settings from the environment:
    ND_URL (https://...), ND_USER, ND_PASS";

/// Where the bytes being checked came from. It changes what a failure most likely means.
#[derive(Clone, Copy)]
enum Origin {
    File,
    /// A song streamed from Navidrome, with the file size Navidrome lists for it.
    Navidrome { listed_size: Option<u64> },
}

fn main() -> ExitCode {
    // args_os, not args: a file name need not be valid Unicode, and args stops the program on one that isn't.
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match args.first().and_then(|command| command.to_str()) {
        Some("verify") if args.len() > 1 && !args[1..].iter().any(|item| looks_like_an_option(item)) => verify(&args[1..]),
        Some("ping") if args.len() == 1 => ping(),
        _ => {
            let _ = writeln!(std::io::stderr(), "{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn ping() -> ExitCode {
    let answer = Server::from_env().and_then(|server| server.ping());
    match answer {
        Ok(info) => {
            let kind = info.kind.unwrap_or_else(|| "a Subsonic server".into());
            let version = info.version.map(|version| format!(" {version}")).unwrap_or_default();
            say(&format!("Signed in to {kind}{version}."));
            ExitCode::SUCCESS
        }
        Err(err) => {
            say(&format!("Problem: {}", sentence(&err.to_string())));
            ExitCode::FAILURE
        }
    }
}

fn verify(items: &[OsString]) -> ExitCode {
    let mut server: Option<Server> = None;
    let mut all_good = true;
    for item in items {
        say(&item.to_string_lossy());
        let good = if looks_like_a_file(item) {
            verify_file(Path::new(item))
        } else {
            match item.to_str() {
                Some(id) => verify_song(id, &mut server),
                None => problem("there is no file by that name here"),
            }
        };
        all_good &= good;
    }
    if all_good { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// A name is taken as a file when it exists, or when it is shaped like a path. Anything else is a song id.
fn looks_like_a_file(item: &OsStr) -> bool {
    Path::new(item).exists() || item.to_string_lossy().contains(['/', '\\', '.'])
}

/// "--help" and the like. There are no options, so one of these is a mistake, not a song id.
fn looks_like_an_option(item: &OsStr) -> bool {
    item.to_string_lossy().starts_with('-') && !Path::new(item).exists()
}

fn verify_file(path: &Path) -> bool {
    match source::open_file(path) {
        Ok((source, tally, extension)) => check(source, &tally, extension.as_deref(), Origin::File),
        Err(err) => problem(&format!("couldn't open it: {err}")),
    }
}

fn verify_song(id: &str, server: &mut Option<Server>) -> bool {
    say("  There is no file by that name here, so it is taken as a Navidrome song id.");
    if server.is_none() {
        match Server::from_env() {
            Ok(made) => *server = Some(made),
            Err(err) => return problem(&err.to_string()),
        }
    }
    let Some(server) = server.as_ref() else { return false };
    let song = match server.song(id) {
        Ok(song) => song,
        Err(err) => return problem(&err.to_string()),
    };
    say(&format!("  Navidrome: \"{}\" by {}", song.title, song.artist));
    let stream = match server.stream(id) {
        Ok(stream) => stream,
        Err(err) => return problem(&err.to_string()),
    };
    let (source, tally) = source::counted(stream.reader);
    check(source, &tally, song.suffix.as_deref(), Origin::Navidrome { listed_size: song.size })
}

/// "1 byte", "3,071 bytes". With `kind`: "1 zero byte", "3,071 zero bytes".
fn bytes_of(count: u64, kind: &str) -> String {
    if count == 1 { format!("1 {kind}byte") } else { format!("{} {kind}bytes", grouped(count)) }
}

/// What to say when the bytes stopped coming before the end.
fn broke_off(from: &Origin) -> &'static str {
    match from {
        Origin::Navidrome { .. } => "the connection dropped before the whole song arrived. Try again",
        Origin::File => "the file could not be read to its end",
    }
}

/// Decodes one source to its end and prints what was found. True when nothing was wrong.
fn check(source: Box<dyn MediaSource>, tally: &Tally, extension: Option<&str>, from: Origin) -> bool {
    let mut decoder = match Decoder::open(source, extension) {
        Ok(decoder) => decoder,
        Err(_) if tally.bytes().read_failed => return problem(broke_off(&from)),
        Err(err) => return problem(&err.to_string()),
    };
    let format = decoder.format().clone();
    let channels = if format.channels == 1 { "1 channel".to_string() } else { format!("{} channels", format.channels) };
    say(&format!("  {}, {channels}", format.readout()));

    let mut block = Vec::new();
    loop {
        match decoder.next_block(&mut block) {
            Ok(true) => {}
            Ok(false) => break,
            Err(_) if tally.bytes().read_failed => return problem(broke_off(&from)),
            Err(err) => return problem(&err.to_string()),
        }
    }
    let found = decoder.finish();
    let bytes = tally.bytes();
    let seconds = found.frames as f64 / f64::from(format.sample_rate);
    say(&format!("  Length: {} frames ({seconds:.2} s)", grouped(found.frames)));

    // If the bytes didn't all arrive, that is the whole story. Missing frames and a failed checksum only follow
    // from it, and blaming the file for them would be wrong.
    if !bytes.complete {
        return problem(broke_off(&from));
    }

    // Bytes between the start of the audio and the end of the file that are in no block of audio. The decoder
    // skips those and reports nothing. What follows the last block has a note of its own, further down; the
    // rest are inside the file.
    let outside = bytes.outside_blocks(found.block_bytes);
    let mut inside = outside.map(|count| count.saturating_sub(found.after_audio)).filter(|count| *count > 0);
    // For a FLAC file that count can always be made, unless something that is not a tag sits in front of it.
    let mut uncounted = format.kind == "FLAC" && outside.is_none();
    // True when the file's own checksum shows every sample is there and right.
    let proven = found.checksum == Checksum::Match && found.damaged_blocks == 0;

    let mut good = true;
    if found.damaged_blocks > 0 {
        let places = if found.damaged_blocks == 1 { "1 place".to_string() } else { format!("{} places", grouped(found.damaged_blocks)) };
        good = problem(&format!("audio is missing or damaged in {places}"));
    }
    let (mut ends_early, mut miscounted) = (false, false);
    if found.frames == 0 && format.frames.is_none_or(|said| said == 0) {
        good = problem("no audio came out of it");
    } else if let Some(said) = format.frames.filter(|said| *said != found.frames) {
        let only = if found.frames < said { "only " } else { "" };
        good = problem(&format!("the file says it holds {} frames, but {only}{} came out", grouped(said), grouped(found.frames)));
        miscounted = proven;
        ends_early = found.frames < said && found.damaged_blocks == 0 && !proven;
    }
    match found.checksum {
        Checksum::Mismatch => good = problem("the samples don't match the checksum in the file's header"),
        Checksum::Match if good => say("  Decode: exact. The samples match the checksum in the file's header."),
        Checksum::Absent if good => {
            if let Some(count) = inside.take() {
                good = problem(&format!(
                    "{} inside the file could not be read as audio, and the file carries no checksum to prove the audio around {} is whole",
                    bytes_of(count, ""),
                    if count == 1 { "it" } else { "them" },
                ));
            } else if std::mem::take(&mut uncounted) {
                good = problem(
                    "something that is not a tag sits in front of this file's audio, so its bytes could not be accounted for, \
                     and the file carries no checksum to prove the audio is whole",
                );
            } else if format.frames.is_some() {
                say("  Decode: nothing wrong found, but it can't be proven exact. This file carries no checksum of its samples.");
            } else {
                say("  Decode: nothing wrong found, but it can't be proven exact or whole. This file carries no checksum of");
                say("  its samples and doesn't say how long it is.");
            }
        }
        Checksum::Match | Checksum::Absent => {}
    }
    match inside {
        // The checksum shows the audio is all there, so these bytes are something else.
        Some(1) if proven => say("  Note: 1 byte inside the file is not audio. It was skipped."),
        Some(count) if proven => say(&format!("  Note: {} inside the file are not audio. They were skipped.", bytes_of(count, ""))),
        // Without that, they may be audio that is damaged past reading.
        Some(count) => say(&format!("  Note: {} inside the file could not be read as audio.", bytes_of(count, ""))),
        None => {}
    }
    if uncounted {
        say("  Note: something that is not a tag sits in front of this file's audio, so its bytes could not be accounted for.");
    }
    match found.unmeasured_blocks {
        0 => {}
        1 => say("  Note: 1 block of audio could not be measured, so the count of bytes that are not audio does not cover it."),
        count => say(&format!(
            "  Note: {} blocks of audio could not be measured, so the count of bytes that are not audio does not cover them.",
            grouped(count)
        )),
    }
    if ends_early {
        say("  Note: the end of the file is damaged, or something that isn't audio is stuck on it and was taken for audio.");
    }
    if miscounted {
        say("  Note: the samples match the file's checksum, so the audio is whole. It is the count in the header that is wrong.");
    }
    // What follows the last block: cut off before the decoder saw it, or handed to it and ignored.
    let after = bytes.skipped_at_end + found.after_audio;
    let kind = if bytes.zeros_at_end >= after { "zero " } else { "" };
    match after {
        0 => {}
        1 => say(&format!("  Note: 1 {kind}byte follows the audio and is not part of it. It was skipped.")),
        count => say(&format!("  Note: {} follow the audio and are not part of it. They were skipped.", bytes_of(count, kind))),
    }
    if let Some(bits) = format.bits.filter(|bits| !decode::exact_in_f32(*bits)) {
        say(&format!("  Note: {bits}-bit samples won't reach the device untouched. The engine carries 24 bits."));
    }

    say(&format!("  Bytes: {}, md5 {}", grouped(bytes.count), bytes.md5));
    match from {
        Origin::Navidrome { listed_size: Some(size) } if size == bytes.count => {
            say("  The size matches what Navidrome lists for the file.");
        }
        Origin::Navidrome { listed_size: Some(size) } => {
            good = problem(&format!(
                "Navidrome lists this file as {} bytes but {} arrived. Either it was changed on the way, or \
                 Navidrome's listing is out of date (rescan, then try again)",
                grouped(size),
                grouped(bytes.count)
            ));
        }
        _ => {}
    }
    good
}

/// Prints one line. If nobody is reading any more (the output went to something that has closed), stops quietly.
fn say(line: &str) {
    if writeln!(std::io::stdout(), "{line}").is_err() {
        std::process::exit(1);
    }
}

/// Prints one problem line. Always false, so a caller can write `return problem(...)`.
fn problem(what: &str) -> bool {
    say(&format!("  Problem: {}", sentence(what)));
    false
}

/// Ends a message with a full stop, unless it already ends a sentence.
fn sentence(text: &str) -> String {
    if text.ends_with(['.', '?', '!']) { text.to_string() } else { format!("{text}.") }
}

/// A count with thousands separators: 1234567 is "1,234,567".
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_get_thousands_separators() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(9_600), "9,600");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }

    #[test]
    fn paths_and_song_ids_are_told_apart() {
        for file in ["album/song.flac", "song.flac", "C:\\Music\\song"] {
            assert!(looks_like_a_file(OsStr::new(file)), "{file}");
        }
        for id in ["2Zn8mPq0ZkXvJ1yT4bQe7R", "f3a9c1d27b0e4f6a8c5d9e1b2a3c4d5e"] {
            assert!(!looks_like_a_file(OsStr::new(id)), "{id}");
        }
    }

    #[test]
    fn something_starting_with_a_dash_is_a_mistake_not_a_song_id() {
        assert!(looks_like_an_option(OsStr::new("--help")));
        assert!(looks_like_an_option(OsStr::new("-v")));
        assert!(!looks_like_an_option(OsStr::new("2Zn8mPq0ZkXvJ1yT4bQe7R")));
    }

    #[test]
    fn a_message_ends_exactly_one_sentence() {
        assert_eq!(sentence("couldn't open it"), "couldn't open it.");
        assert_eq!(sentence("Is Tailscale on?"), "Is Tailscale on?");
        assert_eq!(sentence("Done."), "Done.");
    }
}
