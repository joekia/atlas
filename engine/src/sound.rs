//! What the app's pages are told about sound.
//!
//! Two things so far, and neither makes a sound:
//!
//! - **Which output devices the system has, and which one the engine would play to** (Phase 2, step 1).
//!   The devices themselves are listed by `output::list`, on the Mac and on Windows only.
//! - **What came of the engine reading a song from the store and decoding it** (step 2): `read_check`.
//!
//! The page shows the lines as they come and puts them in its record. Everything that is said is worded
//! here, so that it is tested on the NAS: against a made-up list of devices, and a pretend Navidrome.

use std::io::{self, Read};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::{Value as Json, json};

use crate::account::sentence;
use crate::decode::{Checksum, DecodeError, Decoder};
use crate::play::{self, Listed};
use crate::reader::{STOPPED, SongReader};
use crate::source;

/// What each line for the page's record starts with.
const MARK: &str = "sound out";

/// What a page is told about the output devices: `{devices, plays_to, said, wrong, lines}`.
///
/// - `devices`: one for each, in the system's order: `{name, default, plays, rate, channels, rates, said}`.
///   `rate` is the rate it runs at now, in Hz. `rates` is what it offers, as a list for a person. Either is
///   nothing when it could not be read. `said` is all of that in one line.
/// - `plays_to`: the name of the device the engine would play to, or nothing. The rule is `play::pick`'s:
///   the first device with "Scarlett" in its name, or else the system's default output.
/// - `said`: one or two sentences about that choice. `wrong` is true when there is nothing to play to.
/// - `lines`: the same, as lines for the record.
///
/// `listed` is what the system said, or why it could not be asked.
pub fn devices(listed: Result<Vec<Listed>, String>) -> Json {
    let listed = match listed {
        Ok(listed) => listed,
        Err(why) => return nothing(format!("The sound output devices could not be listed: {}", sentence(&why))),
    };
    if listed.is_empty() {
        return nothing("No sound output device was found.".to_string());
    }
    let names: Vec<String> = listed.iter().map(|device| device.name.clone()).collect();
    let default = listed.iter().position(|device| device.is_default);
    // No device is asked for by name yet: picking one in the app is a later step.
    let (plays, said, wrong) = match play::pick(&names, default, None) {
        // No note means the choice is the expected one: the device named "Scarlett".
        Ok((at, None)) => (Some(at), format!("The engine would play to {}: it has \"Scarlett\" in its name. {}", names[at], rate_now(&listed[at])), false),
        Ok((at, Some(_))) => (
            Some(at),
            format!("No device has \"Scarlett\" in its name. The engine would play to the system's default output, {}. {}", names[at], rate_now(&listed[at])),
            false,
        ),
        Err(_) => (None, "No device has \"Scarlett\" in its name, and the system names no default output. The engine has nothing to play to.".to_string(), true),
    };
    let devices: Vec<Json> = listed.iter().enumerate().map(|(at, device)| one(device, plays == Some(at))).collect();
    let count = if devices.len() == 1 { "1 output device".to_string() } else { format!("{} output devices", devices.len()) };
    let mut lines = vec![format!("{MARK}: {count}")];
    lines.extend(devices.iter().map(|device| format!("{MARK}: {}", device["said"].as_str().unwrap_or_default())));
    lines.push(format!("{MARK}: {said}"));
    json!({"devices": devices, "plays_to": plays.map(|at| names[at].as_str()), "said": said, "wrong": wrong, "lines": lines})
}

/// What a page is told when there is no device to tell of.
fn nothing(said: String) -> Json {
    json!({"devices": [], "plays_to": null, "said": said, "wrong": true, "lines": [format!("{MARK}: {said}")]})
}

/// The rate a device runs at now, as a sentence.
fn rate_now(device: &Listed) -> String {
    match &device.rate_now {
        Ok(rate) => format!("It runs at {rate} Hz now."),
        Err(why) => format!("The rate it runs at now could not be read: {}", sentence(why)),
    }
}

/// One device, as a page is told it.
fn one(device: &Listed, plays: bool) -> Json {
    let mut channels: Vec<u16> = device.offers.as_ref().map(|offers| offers.iter().map(|offer| offer.channels).collect()).unwrap_or_default();
    channels.sort_unstable();
    channels.dedup();
    let rates = device.offers.as_ref().ok().map(|offers| play::rates(offers)).filter(|rates| !rates.is_empty());
    let offers = match (&device.offers, &rates) {
        (Err(why), _) => format!("What it offers could not be read: {}", sentence(why)),
        (Ok(_), None) => "It offers nothing this build can send.".to_string(),
        (Ok(_), Some(rates)) => {
            let counts: Vec<String> = channels.iter().map(|count| count.to_string()).collect();
            format!("Channels: {}. Rates: {rates}.", counts.join(" or "))
        }
    };
    let said = format!(
        "{}{}. {} {offers}{}",
        device.name,
        if device.is_default { " (the system's default output)" } else { "" },
        rate_now(device),
        if plays { " The engine would play to this one." } else { "" }
    );
    json!({
        "name": device.name,
        "default": device.is_default,
        "plays": plays,
        "rate": device.rate_now.as_ref().ok(),
        "channels": channels,
        "rates": rates,
        "said": said,
    })
}

/// What each line about the engine's reading starts with.
const ENGINE: &str = "engine";

/// Reads a song from the store through the engine's reader and decodes all of it. Nothing is played. What
/// came of it is one line for the record: `{said, wrong}`. `wrong` is true when the song could not be read,
/// or did not decode cleanly. A song this build's decoder does not read, and a reading that was stopped,
/// are said and are not wrong.
///
/// The bytes pass through `source::counted`, as they do for `audio-probe verify`: what follows the last
/// block of a FLAC file is kept from the decoder, and the count of bytes is the file's.
pub fn read_check(reader: SongReader) -> Json {
    let began = Instant::now();
    let failure = Arc::new(Mutex::new(None));
    let (source, tally) = source::counted(Box::new(Noting { reader, failure: failure.clone() }));
    // Why the reading failed, when it did: the decoder only says that it could not read on.
    let unread = || failure.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    let told = |said: String, wrong: bool| json!({"said": format!("{ENGINE}: {said}"), "wrong": wrong});
    let not_read = |why: Option<String>| match why {
        Some(why) if why == STOPPED => told("the reading of the song was stopped before its end.".to_string(), false),
        Some(why) => told(format!("the song could not be read from the store: {}", sentence(&why)), true),
        None => told("the song could not be read from the store to its end.".to_string(), true),
    };

    let mut decoder = match Decoder::open(source, None) {
        Ok(decoder) => decoder,
        Err(_) if tally.bytes().read_failed => return not_read(unread()),
        Err(DecodeError::Unsupported(why)) => {
            return told(format!("the song is in the store, and this build's decoder does not read it: {} It stays with the web player.", sentence(&why)), false);
        }
        Err(why) => return told(format!("the song could not be opened: {}", sentence(&why.to_string())), true),
    };
    let format = decoder.format().clone();
    let mut block = Vec::new();
    loop {
        match decoder.next_block(&mut block) {
            Ok(true) => {}
            Ok(false) => break,
            Err(_) if tally.bytes().read_failed => return not_read(unread()),
            Err(why) => return told(format!("the song stopped decoding part way: {}", sentence(&why.to_string())), true),
        }
    }
    let found = decoder.finish();
    let bytes = tally.bytes();
    if !bytes.complete {
        return not_read(unread());
    }

    let mut faults = Vec::new();
    match found.damaged_blocks {
        0 => {}
        1 => faults.push("1 block of audio is damaged or missing".to_string()),
        blocks => faults.push(format!("{blocks} blocks of audio are damaged or missing")),
    }
    if found.checksum == Checksum::Mismatch {
        faults.push("the samples do not match the file's own checksum".to_string());
    }
    if let Some(said) = format.frames.filter(|said| *said != found.frames) {
        faults.push(format!("it holds {} frames and says it has {said}", found.frames));
    }
    let verdict = match (faults.is_empty(), found.checksum) {
        (false, _) => format!("NOT clean: {}.", faults.join(", ")),
        (true, Checksum::Absent) => "Nothing wrong found. The file carries no checksum, so nothing proves the decode.".to_string(),
        (true, _) => "Decode: exact.".to_string(),
    };
    let left_out = match bytes.skipped_at_end {
        0 => String::new(),
        1 => " 1 byte after the audio was kept from the decoder.".to_string(),
        count => format!(" {count} bytes after the audio were kept from the decoder."),
    };
    let channels = if format.channels == 1 { "1 channel".to_string() } else { format!("{} channels", format.channels) };
    let length = play::minutes(found.frames as f64 / f64::from(format.sample_rate));
    told(
        format!(
            "read the song from the store, {} bytes. {}, {channels}, {length}. {verdict}{left_out} It took {:.1} s, {:.1} s of it waiting for the song's bytes.",
            bytes.count,
            format.readout(),
            began.elapsed().as_secs_f64(),
            // The rest is the reading and the decoding themselves: how fast this build's decoder is.
            tally.read_times().1.as_secs_f64()
        ),
        !faults.is_empty(),
    )
}

/// A reader that keeps the words of its last failure, for whoever asks after the decoder has taken it.
struct Noting {
    reader: SongReader,
    failure: Arc<Mutex<Option<String>>>,
}

impl Read for Noting {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.reader.read(out).inspect_err(|why| *self.failure.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(why.to_string()))
    }
}
