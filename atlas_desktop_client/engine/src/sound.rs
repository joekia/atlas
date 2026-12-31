//! What the app's pages are told about the sound output devices (Phase 2, step 1): which ones the system
//! has, and which one the engine would play to. No sound is made here.
//!
//! The devices themselves are listed by `output::list`, on the Mac and on Windows only. Everything that is
//! said about them is worded here, so that it is tested on the NAS against a made-up list. What a page is
//! told about a song that plays is in `deck.rs`.

use serde_json::{Value as Json, json};

use crate::account::sentence;
use crate::play::{self, Listed};

/// What each line for the page's record starts with.
const MARK: &str = "sound out";

/// What a page is told about the output devices: `{devices, plays_to, chosen, said, wrong, lines}`.
///
/// - `devices`: one for each, in the system's order: `{name, default, plays, rate, channels, rates, said}`.
///   `rate` is the rate it runs at now, in Hz. `rates` is what it offers, as a list for a person. Either is
///   nothing when it could not be read. `said` is all of that in one line. `chosen` is true for the
///   one that was chosen in the app.
/// - `plays_to`: the name of the device the engine would play to, or nothing. The rule is
///   `play::pick_chosen`'s: the device chosen in the app when it is connected, or else the system's default
///   output, which on a Mac is the one ticked in its Sound menu.
/// - `chosen`: the name that was chosen in the app, or nothing. It is told also when that device is not
///   connected.
/// - `said`: one or two sentences about that choice. `wrong` is true when there is nothing to play to.
/// - `lines`: the same, as lines for the record.
///
/// `listed` is what the system said, or why it could not be asked. `chosen` is the name of the device
/// chosen in the app, when one is.
pub fn devices(listed: Result<Vec<Listed>, String>, chosen: Option<&str>) -> Json {
    let listed = match listed {
        Ok(listed) => listed,
        Err(why) => return nothing(format!("The sound output devices could not be listed: {}", sentence(&why)), chosen),
    };
    if listed.is_empty() {
        return nothing("No sound output device was found.".to_string(), chosen);
    }
    let names: Vec<String> = listed.iter().map(|device| device.name.clone()).collect();
    let default = listed.iter().position(|device| device.is_default);
    let here = chosen.is_some_and(|chosen| names.iter().any(|name| name == chosen));
    let (plays, said, wrong) = match play::pick_chosen(&names, default, chosen) {
        Ok((at, None)) if here => (Some(at), format!("The engine would play to {}: it is the one chosen here. {}", names[at], rate_now(&listed[at])), false),
        // The chosen device is not connected. The line says so, and where the sound goes in its place.
        Ok((at, Some(note))) if chosen.is_some() => (Some(at), format!("{} {}", note.replace("Playing to", "The engine would play to"), rate_now(&listed[at])), false),
        Ok((at, _)) => (Some(at), format!("The engine plays to {}: it is the system's own sound output. {}", names[at], rate_now(&listed[at])), false),
        Err(_) => (None, "The system names no sound output of its own. Choose a device here.".to_string(), true),
    };
    let devices: Vec<Json> = listed.iter().enumerate().map(|(at, device)| one(device, plays == Some(at), chosen == Some(device.name.as_str()))).collect();
    let count = if devices.len() == 1 { "1 output device".to_string() } else { format!("{} output devices", devices.len()) };
    let mut lines = vec![format!("{MARK}: {count}")];
    lines.extend(devices.iter().map(|device| format!("{MARK}: {}", device["said"].as_str().unwrap_or_default())));
    lines.push(format!("{MARK}: {said}"));
    json!({"devices": devices, "plays_to": plays.map(|at| names[at].as_str()), "chosen": chosen, "said": said, "wrong": wrong, "lines": lines})
}

/// What a page is told when there is no device to tell of.
fn nothing(said: String, chosen: Option<&str>) -> Json {
    json!({"devices": [], "plays_to": null, "chosen": chosen, "said": said, "wrong": true, "lines": [format!("{MARK}: {said}")]})
}

/// The rate a device runs at now, as a sentence. Windows only says at which it mixes what all programs play. In exclusive mode
/// the device runs at the song's rate, and nobody else is told of that.
fn rate_now(device: &Listed) -> String {
    match &device.rate_now {
        Ok(_) if device.name.ends_with(" (AirPlay)") => "Play is heard there two seconds after the press.".to_string(),
        Ok(rate) if cfg!(target_os = "windows") => format!("Windows mixes at {rate} Hz."),
        Ok(rate) => format!("It runs at {rate} Hz now."),
        Err(why) => format!("The rate it runs at now could not be read: {}", sentence(why)),
    }
}

/// One device, as a page is told it.
fn one(device: &Listed, plays: bool, chosen: bool) -> Json {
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
        "chosen": chosen,
        "rate": device.rate_now.as_ref().ok(),
        "channels": channels,
        "rates": rates,
        "said": said,
    })
}

/// The device chosen in the app, as the text of the file it is kept in. `alone` is the switch for exclusive mode, on
/// Windows, and nothing on the Mac.
pub fn keep(chosen: Option<&str>, alone: Option<bool>) -> String {
    let mut kept = json!({"play_to": chosen});
    if let Some(alone) = alone {
        kept["alone"] = json!(alone);
    }
    kept.to_string()
}

/// Whether ATLAS is to have the device to itself on Windows, read from the same text. It is, unless that was switched off:
/// without it nothing is bit-perfect there.
pub fn kept_alone(text: &str) -> bool {
    serde_json::from_str::<Json>(text).ok().and_then(|kept| kept["alone"].as_bool()).unwrap_or(true)
}

/// The device chosen in the app, read from the text of the file it is kept in. None when none was chosen,
/// and when the text is not such a file: the usual rule then holds. A choice made before the app followed the
/// system's own output was kept as "device", and is let go: it was a way round the rule of that time.
pub fn kept(text: &str) -> Option<String> {
    let kept: Json = serde_json::from_str(text).ok()?;
    kept["play_to"].as_str().filter(|name| !name.is_empty()).map(str::to_string)
}

