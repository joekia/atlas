//! What the app's pages are told about the output devices, from made-up lists of them.

// It needs the JSON library, which is left out of one build: see the `navidrome` feature in Cargo.toml.
#![cfg(feature = "navidrome")]

use audio_probe::play::{Listed, Offer, Wire};
use audio_probe::sound;
use serde_json::{Value, json};

/// A device that offers these rates, each with two channels of floats, as a Mac lists them.
fn device(name: &str, is_default: bool, now: u32, rates: &[u32]) -> Listed {
    let offers = rates.iter().map(|rate| Offer { channels: 2, min_rate: *rate, max_rate: *rate, wire: Wire::F32 }).collect();
    Listed { name: name.to_string(), is_default, rate_now: Ok(now), offers: Ok(offers) }
}

fn speakers(is_default: bool) -> Listed {
    device("MacBook Pro Speakers", is_default, 48_000, &[44_100, 48_000, 88_200, 96_000])
}

fn scarlett() -> Listed {
    device("Scarlett Solo USB", false, 44_100, &[44_100, 48_000, 88_200, 96_000, 176_400, 192_000])
}

fn lines(told: &Value) -> Vec<&str> {
    told["lines"].as_array().unwrap().iter().map(|line| line.as_str().unwrap()).collect()
}

#[test]
fn a_scarlett_is_what_the_engine_would_play_to_though_another_device_is_the_default() {
    let told = sound::devices(Ok(vec![speakers(true), scarlett()]), None);
    assert_eq!(told["plays_to"], "Scarlett Solo USB");
    assert_eq!(told["wrong"], false);
    assert_eq!(told["said"], "The engine would play to Scarlett Solo USB: it has \"Scarlett\" in its name. It runs at 44100 Hz now.");
    assert_eq!(
        told["devices"],
        json!([
            {
                "name": "MacBook Pro Speakers",
                "default": true,
                "plays": false,
                "chosen": false,
                "rate": 48_000,
                "channels": [2],
                "rates": "44100, 48000, 88200, 96000 Hz",
                "said": "MacBook Pro Speakers (the system's default output). It runs at 48000 Hz now. Channels: 2. Rates: 44100, 48000, 88200, 96000 Hz.",
            },
            {
                "name": "Scarlett Solo USB",
                "default": false,
                "plays": true,
                "chosen": false,
                "rate": 44_100,
                "channels": [2],
                "rates": "44100, 48000, 88200, 96000, 176400, 192000 Hz",
                "said": "Scarlett Solo USB. It runs at 44100 Hz now. Channels: 2. Rates: 44100, 48000, 88200, 96000, 176400, 192000 Hz. The engine would play to this one.",
            },
        ])
    );
}

#[test]
fn the_record_gets_a_count_a_line_for_each_device_and_the_choice() {
    let told = sound::devices(Ok(vec![speakers(true), scarlett()]), None);
    assert_eq!(
        lines(&told),
        [
            "sound out: 2 output devices",
            "sound out: MacBook Pro Speakers (the system's default output). It runs at 48000 Hz now. Channels: 2. Rates: 44100, 48000, 88200, 96000 Hz.",
            "sound out: Scarlett Solo USB. It runs at 44100 Hz now. Channels: 2. Rates: 44100, 48000, 88200, 96000, 176400, 192000 Hz. The engine would play to this one.",
            "sound out: The engine would play to Scarlett Solo USB: it has \"Scarlett\" in its name. It runs at 44100 Hz now.",
        ]
    );
}

#[test]
fn without_a_scarlett_it_is_the_systems_default_output_and_that_is_said() {
    let airpods = device("Joey’s AirPods Max", true, 48_000, &[24_000, 48_000]);
    // The other device runs at another rate, so that the rate said is seen to be the chosen one's.
    let other = device("MacBook Pro Speakers", false, 44_100, &[44_100, 48_000]);
    let told = sound::devices(Ok(vec![other, airpods]), None);
    assert_eq!(told["plays_to"], "Joey’s AirPods Max");
    assert_eq!(told["wrong"], false);
    assert_eq!(
        told["said"],
        "No device has \"Scarlett\" in its name. The engine would play to the system's default output, Joey’s AirPods Max. It runs at 48000 Hz now."
    );
    assert_eq!((&told["devices"][0]["plays"], &told["devices"][1]["plays"]), (&json!(false), &json!(true)));
    assert_eq!(told["devices"][1]["said"], "Joey’s AirPods Max (the system's default output). It runs at 48000 Hz now. Channels: 2. Rates: 24000, 48000 Hz. The engine would play to this one.");
    assert_eq!(lines(&told)[0], "sound out: 2 output devices");
}

#[test]
fn one_device_is_counted_as_one() {
    let told = sound::devices(Ok(vec![speakers(true)]), None);
    assert_eq!(lines(&told)[0], "sound out: 1 output device");
    assert_eq!(lines(&told).len(), 3);
}

#[test]
fn no_scarlett_and_no_default_is_nothing_to_play_to() {
    let told = sound::devices(Ok(vec![speakers(false), device("HDMI", false, 48_000, &[48_000])]), None);
    assert_eq!(told["plays_to"], Value::Null);
    assert_eq!(told["wrong"], true);
    assert_eq!(told["said"], "No device has \"Scarlett\" in its name, and the system names no default output. The engine has nothing to play to.");
    // The devices are still shown, and none is marked.
    assert_eq!(told["devices"].as_array().unwrap().len(), 2);
    assert!(told["devices"].as_array().unwrap().iter().all(|device| device["plays"] == false));
    assert_eq!(lines(&told).len(), 4);
    assert_eq!(*lines(&told).last().unwrap(), "sound out: No device has \"Scarlett\" in its name, and the system names no default output. The engine has nothing to play to.");
}

#[test]
fn no_device_at_all_is_said() {
    let told = sound::devices(Ok(Vec::new()), None);
    assert_eq!(told, json!({"devices": [], "plays_to": null, "chosen": null, "said": "No sound output device was found.", "wrong": true, "lines": ["sound out: No sound output device was found."]}));
}

#[test]
fn a_list_that_could_not_be_had_says_why_in_a_sentence() {
    let told = sound::devices(Err("the sound system did not answer".to_string()), None);
    let said = "The sound output devices could not be listed: The sound system did not answer.";
    assert_eq!(told, json!({"devices": [], "plays_to": null, "chosen": null, "said": said, "wrong": true, "lines": [format!("sound out: {said}")]}));
}

#[test]
fn what_could_not_be_read_of_a_device_is_said_and_left_empty() {
    let mut odd = scarlett();
    odd.rate_now = Err("the device is busy".to_string());
    odd.offers = Err("it went away".to_string());
    let told = sound::devices(Ok(vec![odd]), None);
    let device = &told["devices"][0];
    assert_eq!((&device["rate"], &device["rates"], &device["channels"]), (&Value::Null, &Value::Null, &json!([])));
    assert_eq!(
        device["said"],
        "Scarlett Solo USB. The rate it runs at now could not be read: The device is busy. What it offers could not be read: It went away. The engine would play to this one."
    );
    // The choice still stands, and says what is not known about it.
    assert_eq!(told["said"], "The engine would play to Scarlett Solo USB: it has \"Scarlett\" in its name. The rate it runs at now could not be read: The device is busy.");
    assert_eq!(told["wrong"], false);
}

#[test]
fn a_device_that_offers_nothing_this_build_sends_says_so() {
    let mut mute = speakers(true);
    mute.offers = Ok(Vec::new());
    let told = sound::devices(Ok(vec![mute]), None);
    assert_eq!(told["devices"][0]["rates"], Value::Null);
    assert_eq!(told["devices"][0]["said"], "MacBook Pro Speakers (the system's default output). It runs at 48000 Hz now. It offers nothing this build can send. The engine would play to this one.");
}

#[test]
fn channels_and_rates_are_listed_once_each_in_order() {
    let offer = |channels, rate, wire| Offer { channels, min_rate: rate, max_rate: rate, wire };
    let many = Listed {
        name: "Interface".to_string(),
        is_default: true,
        rate_now: Ok(96_000),
        // As a device with several kinds of number lists them: each rate more than once, in no order.
        offers: Ok(vec![offer(4, 96_000, Wire::I32), offer(2, 44_100, Wire::F32), offer(2, 96_000, Wire::F32), offer(4, 44_100, Wire::I32)]),
    };
    let told = sound::devices(Ok(vec![many]), None);
    assert_eq!(told["devices"][0]["channels"], json!([2, 4]));
    assert_eq!(told["devices"][0]["rates"], "44100, 96000 Hz");
    assert_eq!(told["devices"][0]["said"], "Interface (the system's default output). It runs at 96000 Hz now. Channels: 2 or 4. Rates: 44100, 96000 Hz. The engine would play to this one.");
}

#[test]
fn the_first_scarlett_wins_when_there_are_two() {
    let second = device("Scarlett 2i2 USB", true, 48_000, &[48_000]);
    let told = sound::devices(Ok(vec![speakers(false), scarlett(), second]), None);
    assert_eq!(told["plays_to"], "Scarlett Solo USB");
    let plays: Vec<bool> = told["devices"].as_array().unwrap().iter().map(|device| device["plays"].as_bool().unwrap()).collect();
    assert_eq!(plays, [false, true, false]);
}

// ---- A device chosen in the app

#[test]
fn a_device_chosen_in_the_app_is_played_to_though_a_scarlett_is_there() {
    let told = sound::devices(Ok(vec![speakers(true), scarlett()]), Some("MacBook Pro Speakers"));
    assert_eq!((&told["plays_to"], &told["chosen"], &told["wrong"]), (&json!("MacBook Pro Speakers"), &json!("MacBook Pro Speakers"), &json!(false)));
    assert_eq!(told["said"], "The engine would play to MacBook Pro Speakers: it is the one chosen here. It runs at 48000 Hz now.");
    let marks: Vec<(bool, bool)> = told["devices"].as_array().unwrap().iter().map(|device| (device["plays"] == true, device["chosen"] == true)).collect();
    assert_eq!(marks, [(true, true), (false, false)]);
    assert_eq!(lines(&told).last().unwrap(), &"sound out: The engine would play to MacBook Pro Speakers: it is the one chosen here. It runs at 48000 Hz now.");
    // The Scarlett chosen by name is said as chosen too, not as found by its name.
    let told = sound::devices(Ok(vec![speakers(true), scarlett()]), Some("Scarlett Solo USB"));
    assert_eq!(told["said"], "The engine would play to Scarlett Solo USB: it is the one chosen here. It runs at 44100 Hz now.");
}

#[test]
fn a_chosen_device_that_is_not_connected_is_said_and_the_usual_one_is_played_to() {
    let told = sound::devices(Ok(vec![speakers(true), scarlett()]), Some("AirPods Pro"));
    assert_eq!((&told["plays_to"], &told["chosen"], &told["wrong"]), (&json!("Scarlett Solo USB"), &json!("AirPods Pro"), &json!(false)));
    assert_eq!(told["said"], "The device chosen in the app, AirPods Pro, is not connected. The engine would play to Scarlett Solo USB. It runs at 44100 Hz now.");
    assert!(told["devices"].as_array().unwrap().iter().all(|device| device["chosen"] == false));
    // Part of a name is not the name.
    let told = sound::devices(Ok(vec![speakers(true), scarlett()]), Some("Speakers"));
    assert_eq!(told["plays_to"], "Scarlett Solo USB");
    // With nothing to fall back to, there is nothing to play to.
    let told = sound::devices(Ok(vec![speakers(false)]), Some("AirPods Pro"));
    assert_eq!((&told["plays_to"], &told["chosen"], &told["wrong"]), (&json!(null), &json!("AirPods Pro"), &json!(true)));
    // The choice is still told when the devices can't be listed.
    assert_eq!(sound::devices(Ok(Vec::new()), Some("AirPods Pro"))["chosen"], "AirPods Pro");
    assert_eq!(sound::devices(Err("no".to_string()), Some("AirPods Pro"))["chosen"], "AirPods Pro");
}

#[test]
fn the_chosen_device_is_kept_as_text_and_read_back() {
    assert_eq!(sound::kept(&sound::keep(Some("Scarlett Solo USB"))), Some("Scarlett Solo USB".to_string()));
    assert_eq!(sound::kept(&sound::keep(Some("Jo\u{eb}'s \"AirPods\""))), Some("Jo\u{eb}'s \"AirPods\"".to_string()));
    assert_eq!(sound::kept(&sound::keep(None)), None);
    // What is not such a file means nothing was chosen.
    for text in ["", "not json", "[]", "{}", r#"{"device": 7}"#, r#"{"device": ""}"#] {
        assert_eq!(sound::kept(text), None, "{text}");
    }
}

