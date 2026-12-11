//! audio-probe: the Phase 0 test tool.
//!
//!   audio-probe verify <file or Navidrome song id>...   decode each one and prove the decode is exact
//!   audio-probe ping                                    check the Navidrome address and sign-in
//!
//! Listing devices and playing come next, on the Mac.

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
    NAVIDROME_URL (https://...), NAVIDROME_USER, NAVIDROME_PASSWORD";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("verify") if args.len() > 1 => verify(&args[1..]),
        Some("ping") if args.len() == 1 => ping(),
        _ => {
            eprintln!("{USAGE}");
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
            println!("Signed in to {kind}{version}.");
            ExitCode::SUCCESS
        }
        Err(err) => {
            println!("Problem: {err}.");
            ExitCode::FAILURE
        }
    }
}

fn verify(items: &[String]) -> ExitCode {
    let mut server: Option<Server> = None;
    let mut all_good = true;
    for item in items {
        println!("{item}");
        let good = if looks_like_a_file(item) {
            verify_file(Path::new(item))
        } else {
            verify_song(item, &mut server)
        };
        all_good &= good;
    }
    if all_good { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// A name is taken as a file when it exists, or when it is shaped like a path. Anything else is a song id.
fn looks_like_a_file(item: &str) -> bool {
    Path::new(item).exists() || item.contains(['/', '\\', '.'])
}

fn verify_file(path: &Path) -> bool {
    match source::open_file(path) {
        Ok((source, tally, extension)) => check(source, &tally, extension.as_deref(), None),
        Err(err) => problem(&format!("couldn't open it: {err}")),
    }
}

fn verify_song(id: &str, server: &mut Option<Server>) -> bool {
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
    println!("  Navidrome: \"{}\" by {}", song.title, song.artist);
    let stream = match server.stream(id) {
        Ok(stream) => stream,
        Err(err) => return problem(&err.to_string()),
    };
    let (source, tally) = source::counted(stream.reader);
    check(source, &tally, song.suffix.as_deref(), song.size)
}

/// Decodes one source to its end and prints what was found. True when nothing was wrong.
/// `listed_size` is the file size Navidrome gives for a song; a stream of any other length was changed on the way.
fn check(source: Box<dyn MediaSource>, tally: &Tally, extension: Option<&str>, listed_size: Option<u64>) -> bool {
    let mut decoder = match Decoder::open(source, extension) {
        Ok(decoder) => decoder,
        Err(err) => return problem(&err.to_string()),
    };
    let format = decoder.format().clone();
    let channels = if format.channels == 1 { "1 channel".to_string() } else { format!("{} channels", format.channels) };
    println!("  {}, {channels}", format.readout());

    let mut block = Vec::new();
    loop {
        match decoder.next_block(&mut block) {
            Ok(true) => {}
            Ok(false) => break,
            Err(err) => return problem(&err.to_string()),
        }
    }
    let found = decoder.finish();
    let bytes = tally.bytes();
    let seconds = found.frames as f64 / format.sample_rate as f64;
    println!("  Length: {} frames ({seconds:.2} s)", grouped(found.frames));

    let mut good = true;
    if found.damaged_blocks > 0 {
        good = problem(&format!("{} damaged blocks were skipped", grouped(found.damaged_blocks)));
    }
    match format.frames {
        Some(said) if said != found.frames => {
            good = problem(&format!("the file says it holds {} frames, but {} came out", grouped(said), grouped(found.frames)));
        }
        _ if found.cut_short => good = problem("the file stops in the middle of the audio"),
        _ => {}
    }
    match found.checksum {
        Checksum::Mismatch => {
            good = problem("the samples don't match the checksum in the file's header. The file is damaged");
        }
        Checksum::Match if good => println!("  Decode: exact. The samples match the checksum in the file's header."),
        Checksum::Match => {}
        Checksum::Absent => println!("  Decode: can't be proven. This file carries no checksum of its samples."),
    }
    if let Some(bits) = format.bits.filter(|bits| !decode::exact_in_f32(*bits)) {
        println!("  Note: {bits}-bit samples won't reach the device untouched. The engine carries 24 bits.");
    }

    if bytes.complete {
        println!("  Bytes: {}, md5 {}", grouped(bytes.count), bytes.md5);
    } else {
        good = problem("the source could not be read to its end");
    }
    match listed_size {
        Some(size) if bytes.complete && size == bytes.count => {
            println!("  Navidrome sent the whole file: the size matches what it lists.");
        }
        Some(size) if bytes.complete => {
            good = problem(&format!(
                "Navidrome lists this file as {} bytes but sent {}. It was changed on the way",
                grouped(size),
                grouped(bytes.count)
            ));
        }
        _ => {}
    }
    good
}

/// Prints one problem line. Always false, so a caller can write `return problem(...)`.
fn problem(what: &str) -> bool {
    println!("  Problem: {what}.");
    false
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
        assert!(looks_like_a_file("album/song.flac"));
        assert!(looks_like_a_file("song.flac"));
        assert!(looks_like_a_file("C:\\Music\\song"));
        assert!(!looks_like_a_file("2Zn8mPq0ZkXvJ1yT4bQe7R"));
        assert!(!looks_like_a_file("f3a9c1d27b0e4f6a8c5d9e1b2a3c4d5e"));
    }
}
