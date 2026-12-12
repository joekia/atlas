//! What the app's pages are told about sound.
//!
//! So far one thing (Phase 2, step 1): which output devices the system has, and which one the engine would
//! play to. No sound is made. The page shows the lines as they come and puts them in its record.
//!
//! The devices themselves are listed by `output::list`, on the Mac and on Windows only. Everything that is
//! said about them is worded here, so that it is tested on the NAS against a made-up list.

use serde_json::{Value as Json, json};

use crate::account::sentence;
use crate::play::{self, Listed};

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
