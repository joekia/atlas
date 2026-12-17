//! audio-probe: the Phase 0 test tool.
//!
//!   audio-probe verify <file or Navidrome song id>...   decode each one and prove the decode is exact
//!   audio-probe ping                                    check the Navidrome address and sign-in
//!   audio-probe devices                                 list the sound output devices
//!   audio-probe play <file or Navidrome song id>...     play each one at its own rate
//!
//! The last two need a sound device, so they do their work only in a build for the Mac or for Windows.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use audio_probe::decode::{self, Checksum, Decoder};
use audio_probe::source::{self, Tally};
#[cfg(feature = "navidrome")]
use audio_probe::subsonic::Server;
use symphonia::core::io::MediaSource;

const USAGE: &str = "\
audio-probe verify <file or Navidrome song id>...
    Decodes each one and checks the samples against the checksum FLAC keeps of itself.
    Also prints a count and an md5 of the bytes read. A file on disk and the same song from
    Navidrome should give the same two numbers: that is Navidrome sending the file untouched.

audio-probe ping
    Checks the Navidrome address and sign-in.

audio-probe devices
    Lists the sound output devices: the rate each one is running at now, and the rates it offers.

audio-probe play [--device <part of its name>] <file or Navidrome song id>...
    Plays each one in turn. The device is set to each file's own rate first, and the samples go to
    it as they are: no resampling, no change of volume. One line is printed for each:
        FLAC 24/96 -> Scarlett Solo 96000 Hz, bit-perfect
    \"bit-perfect\" means every sample was handed over unchanged and the device said it was running
    at the file's rate. Songs at the same rate follow each other with no gap.
    Without --device it plays to the device with \"Scarlett\" in its name, or else to the system's
    default output.

Navidrome is reached with three settings from the environment:
    ND_URL (https://...), ND_USER, ND_PASS";

/// Where the bytes being checked came from. It changes what a failure most likely means.
#[derive(Clone, Copy)]
#[cfg_attr(not(feature = "navidrome"), allow(dead_code))]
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
        Some("devices") if args.len() == 1 => devices(),
        Some("play") => match what_to_play(&args[1..]) {
            Ok((device, items)) => play(device, items),
            Err(why) => {
                if !why.is_empty() {
                    let _ = writeln!(std::io::stderr(), "{why}\n");
                }
                usage()
            }
        },
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    let _ = writeln!(std::io::stderr(), "{USAGE}");
    ExitCode::from(2)
}

/// Splits what follows `play` into the device asked for, if any, and the things to play.
/// An error is what is wrong with the request, to say before the usage. It is empty when nothing followed
/// `play` at all: the usage says enough.
fn what_to_play(args: &[OsString]) -> Result<(Option<&str>, &[OsString]), String> {
    let (device, items) = match args.first().and_then(|first| first.to_str()) {
        Some("--device") => match args.get(1).and_then(|name| name.to_str()) {
            Some(name) if !name.is_empty() => (Some(name), &args[2..]),
            _ => return Err("`--device` needs part of a device's name after it.".to_string()),
        },
        _ => (None, args),
    };
    if let Some(odd) = items.iter().find(|item| looks_like_an_option(item)) {
        return Err(format!("`play` does not know `{}`. `--device` goes right after `play`, and there is no other option.", odd.to_string_lossy()));
    }
    match (items.is_empty(), device) {
        (false, _) => Ok((device, items)),
        (true, Some(name)) => Err(format!("There is nothing to play. \"{name}\" was taken as the device's name: the name comes first, then the songs.")),
        (true, None) => Err(String::new()),
    }
}

/// Navidrome, signed in to the first time a song id is met.
#[derive(Default)]
struct Navidrome {
    #[cfg(feature = "navidrome")]
    server: Option<Server>,
}

/// One thing to check or play, opened.
struct Opened {
    source: Box<dyn MediaSource>,
    tally: Tally,
    /// "flac", "wav": a hint for telling kinds of file apart.
    extension: Option<String>,
    origin: Origin,
}

/// Opens a file, or a song from Navidrome when there is no file by that name. Says what it found out on the
/// way, through `say`. An error is what to tell the user.
///
/// `ahead` is for playing: the bytes are then read ahead of the decoder, so that a share or a stream that
/// stalls for a while does not stop the music. For checking, they are read as they are needed.
fn open_item(item: &OsStr, navidrome: &mut Navidrome, ahead: bool, say: &mut dyn FnMut(&str)) -> Result<Opened, String> {
    if looks_like_a_file(item) {
        let open = if ahead { source::open_file_ahead } else { source::open_file };
        let (source, tally, extension) = open(Path::new(item)).map_err(|err| format!("couldn't open it: {err}"))?;
        return Ok(Opened { source, tally, extension, origin: Origin::File });
    }
    match item.to_str() {
        Some(id) => open_song(id, navidrome, ahead, say),
        None => Err("there is no file by that name here".to_string()),
    }
}

/// Opens one thing for `play`, with its bytes read ahead. What there is to say of it is not printed but
/// kept, its name first: `play` opens a song before its turn, and says this when the turn comes.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
fn opening(item: &OsStr, navidrome: &std::sync::Mutex<Navidrome>) -> audio_probe::play::Opening {
    let mut lines = vec![item.to_string_lossy().into_owned()];
    // One song is opened at a time, so nothing waits long for this.
    let mut navidrome = navidrome.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let opened = open_item(item, &mut navidrome, true, &mut |line| lines.push(line.to_string()));
    let song = opened.map(|opened| audio_probe::play::Song {
        source: opened.source,
        tally: opened.tally,
        extension: opened.extension,
        if_cut_off: broke_off(&opened.origin),
    });
    audio_probe::play::Opening { lines, song }
}

#[cfg(feature = "navidrome")]
fn open_song(id: &str, navidrome: &mut Navidrome, ahead: bool, say: &mut dyn FnMut(&str)) -> Result<Opened, String> {
    say("  There is no file by that name here, so it is taken as a Navidrome song id.");
    if navidrome.server.is_none() {
        navidrome.server = Some(Server::from_env().map_err(|err| err.to_string())?);
    }
    let Some(server) = navidrome.server.as_ref() else { return Err("Navidrome is not set up".to_string()) };
    let song = server.song(id).map_err(|err| err.to_string())?;
    say(&format!("  Navidrome: \"{}\" by {}", song.title, song.artist));
    let stream = server.stream(id).map_err(|err| err.to_string())?;
    let (source, tally) = if ahead { source::counted_ahead(stream.reader) } else { source::counted(stream.reader) };
    Ok(Opened { source, tally, extension: song.suffix, origin: Origin::Navidrome { listed_size: song.size } })
}

/// A build without the Navidrome client: only made to type-check the Mac and Windows code on the NAS.
#[cfg(not(feature = "navidrome"))]
fn open_song(_id: &str, _navidrome: &mut Navidrome, _ahead: bool, _say: &mut dyn FnMut(&str)) -> Result<Opened, String> {
    Err("there is no file by that name here, and this build was made without the Navidrome client".to_string())
}

/// What `devices` and `play` say in a build that has no sound output: any build but the Mac's and Windows'.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const NO_SOUND_HERE: &str = "Problem: this build has no sound output. `devices` and `play` work on the Mac.";

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn devices() -> ExitCode {
    say(NO_SOUND_HERE);
    ExitCode::FAILURE
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn play(_device: Option<&str>, _items: &[OsString]) -> ExitCode {
    say(NO_SOUND_HERE);
    ExitCode::FAILURE
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn devices() -> ExitCode {
    use audio_probe::{output, play};
    let listed = match output::list() {
        Ok(listed) => listed,
        Err(why) => {
            say(&format!("Problem: the sound devices could not be listed: {}", sentence(&why)));
            return ExitCode::FAILURE;
        }
    };
    if listed.is_empty() {
        say("No sound output devices were found.");
    }
    for device in listed {
        say(&format!("{}{}", device.name, if device.is_default { "  (the system's default output)" } else { "" }));
        match device.rate_now {
            Ok(rate) => say(&format!("  Now running at {rate} Hz.")),
            Err(why) => say(&format!("  The rate it is running at could not be read: {}", sentence(&why))),
        }
        match device.offers {
            Ok(offers) if offers.is_empty() => say("  It offers nothing this build can send."),
            Ok(offers) => {
                let mut channels: Vec<u16> = offers.iter().map(|offer| offer.channels).collect();
                channels.sort_unstable();
                channels.dedup();
                let channels: Vec<String> = channels.iter().map(|count| count.to_string()).collect();
                say(&format!("  Channels: {}. Rates: {}.", channels.join(" or "), play::rates(&offers)));
            }
            Err(why) => say(&format!("  What it offers could not be read: {}", sentence(&why))),
        }
    }
    ExitCode::SUCCESS
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn play(device: Option<&str>, items: &[OsString]) -> ExitCode {
    use audio_probe::output;
    use audio_probe::play::Player;
    let (mut device, note) = match output::open(device) {
        Ok(found) => found,
        Err(why) => {
            say(&format!("Problem: {}", sentence(&why)));
            return ExitCode::FAILURE;
        }
    };
    if let Some(note) = note {
        say(&note);
    }
    let navidrome = std::sync::Mutex::new(Navidrome::default());
    // A real device: the player also says how long it kept the device waiting at worst.
    let mut player = Player::new(&mut device).timed();
    let mut all_good = player.play_all(items.len(), &|place| opening(&items[place], &navidrome), &mut |line| say(line));
    all_good &= player.finish(&mut |line| say(line));
    if all_good { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(feature = "navidrome")]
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

#[cfg(not(feature = "navidrome"))]
fn ping() -> ExitCode {
    say("Problem: this build was made without the Navidrome client.");
    ExitCode::FAILURE
}

fn verify(items: &[OsString]) -> ExitCode {
    let mut navidrome = Navidrome::default();
    let mut all_good = true;
    for item in items {
        say(&item.to_string_lossy());
        all_good &= match open_item(item, &mut navidrome, false, &mut |line| say(line)) {
            Ok(opened) => check(opened.source, &opened.tally, opened.extension.as_deref(), opened.origin),
            Err(why) => problem(&why),
        };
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

/// The pretend Navidrome that the tests in `tests/` use.
#[cfg(all(test, feature = "navidrome"))]
#[path = "../tests/common/mod.rs"]
mod common;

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
    fn a_thing_opened_for_play_keeps_what_there_is_to_say_of_it() {
        let navidrome = std::sync::Mutex::new(Navidrome::default());
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tone-16-44.flac");
        let found = opening(OsStr::new(file), &navidrome);
        assert_eq!(found.lines, [file]);
        let song = found.song.ok().expect("the file is there");
        assert_eq!(song.extension.as_deref(), Some("flac"));
        assert_eq!(song.if_cut_off, "the file could not be read to its end");
        assert!(song.tally.slowest_at_source().is_some(), "a song for `play` is read ahead");

        let missing = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/no-such-file.flac");
        let found = opening(OsStr::new(missing), &navidrome);
        assert_eq!(found.lines, [missing]);
        let why = found.song.err().expect("there is no such file");
        assert!(why.starts_with("couldn't open it: "), "{why}");

        // `play` opens the next song from another thread while this one plays.
        fn shared<T: Sync>(_: &T) {}
        shared(&navidrome);
        shared(&|place: usize| opening(&[OsString::from(file)][place], &navidrome));
    }

    #[cfg(feature = "navidrome")]
    #[test]
    fn a_song_from_navidrome_opened_for_play_is_read_ahead_and_one_for_verify_is_not() {
        use crate::common::{FakeNavidrome, Reply, fixture_bytes};
        const SONG: &str = r#""song":{"id":"song-1","title":"Test Tone","artist":"The Fixtures","suffix":"FLAC","size":29728}"#;
        let flac = fixture_bytes("tone-24-96.flac");
        let pretend = FakeNavidrome::start(move |call| if call.path == "/rest/getSong" { Reply::ok(SONG) } else { Reply::audio("audio/flac", flac.clone()) });
        let signed_in = || Navidrome { server: Some(Server::new(&pretend.base, "joey", "open-sesame-42").unwrap()) };

        let found = opening(OsStr::new("song-1"), &std::sync::Mutex::new(signed_in()));
        assert_eq!(
            found.lines,
            ["song-1", "  There is no file by that name here, so it is taken as a Navidrome song id.", "  Navidrome: \"Test Tone\" by The Fixtures"]
        );
        let song = found.song.ok().expect("the song is there");
        assert_eq!(song.extension.as_deref(), Some("flac"));
        assert_eq!(song.if_cut_off, "the connection dropped before the whole song arrived. Try again");
        assert!(song.tally.slowest_at_source().is_some(), "a song for `play` is read ahead");

        let mut lines = Vec::new();
        let opened = open_item(OsStr::new("song-1"), &mut signed_in(), false, &mut |line| lines.push(line.to_string())).ok().expect("the song is there");
        assert_eq!(lines.len(), 2);
        assert!(opened.tally.slowest_at_source().is_none(), "a song for `verify` is read as it is needed");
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
    fn what_follows_play_is_a_device_perhaps_and_then_things_to_play() {
        let args = |list: &[&str]| list.iter().map(OsString::from).collect::<Vec<_>>();
        let (one, two) = (args(&["a.flac"]), args(&["a.flac", "2Zn8mPq0ZkXvJ1yT4bQe7R"]));
        assert_eq!(what_to_play(&one), Ok((None, &one[..])));
        assert_eq!(what_to_play(&two), Ok((None, &two[..])));
        let named = args(&["--device", "Scarlett Solo", "a.flac", "b.flac"]);
        assert_eq!(what_to_play(&named), Ok((Some("Scarlett Solo"), &named[2..])));
        // Nothing to play, a device with no name, or an option that does not exist: all mistakes, each with
        // a line that says which.
        let no_name = "`--device` needs part of a device's name after it.";
        let not_known = |what: &str| format!("`play` does not know `{what}`. `--device` goes right after `play`, and there is no other option.");
        for (wrong, why) in [
            (&[][..], String::new()),
            (&["--device"], no_name.to_string()),
            (&["--device", "", "a.flac"], no_name.to_string()),
            // The name left out: the song is taken for it.
            (&["--device", "a.flac"], "There is nothing to play. \"a.flac\" was taken as the device's name: the name comes first, then the songs.".to_string()),
            (&["--hog", "a.flac"], not_known("--hog")),
            (&["a.flac", "--device", "x"], not_known("--device")),
            (&["--device=Scarlett", "a.flac"], not_known("--device=Scarlett")),
        ] {
            assert_eq!(what_to_play(&args(wrong)), Err(why), "{wrong:?}");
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
