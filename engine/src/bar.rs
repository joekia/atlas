//! What the player bar says: the words and the signs on it, for every version of ATLAS alike.
//!
//! Only words and signs' names are here. How a sign is drawn, and where it all stands, is each version's own.

use serde_json::{Value as Json, json};

use crate::decode::khz;

/// Said when a song starts in the other player for the first time since the engine played one.
pub const BY_OTHER: &str = "The web player plays this one. Why is in Settings, under Log.";
/// Said when the sound device went away under the engine's song.
pub const DEVICE_LOST: &str = "The sound device went away or was changed. The web player plays the song on.";
/// Said when the speaker in another room that the song goes to can't be had, or went away.
pub fn speaker_gone(name: &str) -> String {
    format!("{name} doesn't answer. Press Play to try again, or choose another output.")
}

/// Said when the engine's song breaks off.
pub const BROKE_OFF: &str = "The engine stopped playing this song. Why is in Settings, under Log.";
/// Said of a song that is neither on this computer nor to be fetched.
pub const NEEDS_LINE: &str = "This song needs a connection. Choose a song marked ↓.";

/// A place in a song, as 3:07.
pub fn clock(seconds: f64) -> String {
    if !seconds.is_finite() {
        return "unknown".to_string();
    }
    let whole = seconds.max(0.0) as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// How loud, in words. The engine's volume goes by the cube of the dial (`play::decibels`), the other player's straight.
pub fn loudness(percent: u32, other: bool) -> String {
    match percent {
        0 => "Muted".to_string(),
        percent => format!("{:.1} dB", if other { 20.0 } else { 60.0 } * (f64::from(percent.min(100)) / 100.0).log10()),
    }
}

/// Who has the song, for the line with the sound's way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// The engine, which has said what it does with it.
    Engine { exact: bool, mixing: bool, corrected: bool },
    /// The other player.
    Other,
    /// Nobody yet, or the engine, which has not said yet.
    Nobody,
}

/// The sound's way: `{format, mode, tone, more}`. `readout` is what the engine says it does ("FLAC 24/96 → Scarlett Solo 96
/// kHz"), and `file` what Navidrome says the file is. `tone` is "exact", "lab" while two songs are mixed or the sound is
/// corrected for headphones, or "".
pub fn signal(by: By, readout: &str, file: Option<&str>) -> Json {
    let (mode, tone, more) = match by {
        By::Engine { mixing: true, .. } => ("Mixing", "lab", readout),
        By::Engine { exact: true, .. } => ("Bit-perfect", "exact", readout),
        By::Engine { corrected: true, .. } => ("Corrected", "lab", readout),
        By::Engine { .. } => ("Not bit-perfect", "", readout),
        By::Other => ("Web player", "", "Playing through the web player."),
        By::Nobody => ("Source", "", "Output details appear when playback starts."),
    };
    let format = match by {
        By::Engine { .. } => readout.split(" → ").next().filter(|format| !format.is_empty()),
        _ => file.filter(|file| !file.is_empty()),
    };
    json!({"format": format.unwrap_or("Audio"), "mode": mode, "tone": tone, "more": more})
}

/// The same, before the engine has said anything, for a song that comes made small (`Desk::comes_small`): what will play, and
/// not what the file in the library is.
pub fn signal_small(file: Option<&str>) -> Json {
    let file = file.filter(|file| !file.is_empty()).map_or("The file in the library".to_string(), |file| format!("The {file} file"));
    json!({"format": "Opus 320", "mode": "Not bit-perfect", "tone": "", "more": format!("Navidrome sends this song as Opus at 320 kbit/s. {file} is not loaded.")})
}

/// How the bar's keys stand.
pub struct Keys<'a> {
    /// Whether a song is current, and how many are lined up.
    pub song: bool,
    pub songs: usize,
    pub going: bool,
    pub loved: bool,
    /// False while Navidrome can't be reached, and while it is being told of the last press.
    pub can_love: bool,
    pub shuffle: bool,
    /// "off", "all" or "one".
    pub repeat: &'a str,
}

/// The keys, each with its sign, what it is in words, and whether it can be pressed. Those that stay on have `on`.
pub fn keys(stand: &Keys) -> Json {
    let key = |sign: &str, words: &str, can: bool| json!({"sign": sign, "words": words, "can": can});
    let stays = |sign: &str, words: &str, on: bool| json!({"sign": sign, "words": words, "can": true, "on": on});
    json!({
        "play": if stand.going { key("pause", "Pause", stand.songs > 0) } else { key("play", "Play", stand.songs > 0) },
        "previous": key("previous", "Previous", stand.song),
        "next": key("next", "Next", stand.songs > 0),
        "love": if stand.loved { key("loved", "Loved. Press to take it back", stand.song && stand.can_love) } else { key("love", "Love", stand.song && stand.can_love) },
        "shuffle": stays("shuffle", if stand.shuffle { "Shuffle is on" } else { "Shuffle is off" }, stand.shuffle),
        "repeat": match stand.repeat {
            "one" => stays("repeatOne", "Repeat is on for this one song", true),
            "all" => stays("repeat", "Repeat is on for the whole queue", true),
            _ => stays("repeat", "Repeat is off", false),
        },
    })
}

/// What a press on Repeat makes of it: off, all, one, and off again.
pub fn repeat_after(repeat: &str) -> &'static str {
    match repeat {
        "off" => "all",
        "all" => "one",
        _ => "off",
    }
}

/// How the current song goes over into the next one: `{words, tempo, on}`, or null when there is nothing to say.
///
/// `queue` is the queue's own word (`Queue::mix_word`), `other` whether the other player has the song, `mix` what the
/// engine has worked out for it (`Deck::told`), and `next` the id of the song that comes next.
pub fn mixes(queue: Option<&str>, other: bool, mix: &Json, next: Option<&str>) -> Json {
    let said = |words: &str, tempo: String, on: bool| json!({"words": words, "tempo": tempo, "on": on});
    let Some(queue) = queue else { return Json::Null };
    let tempo = || {
        let (from, to) = (mix["from"].as_f64().unwrap_or_default().round(), mix["to"].as_f64().unwrap_or_default().round());
        match mix["kind"].as_str() {
            Some("beat") if from == to => format!("{to} BPM"),
            Some("beat") => format!("{from} → {to} BPM"),
            _ => String::new(),
        }
    };
    if mix["on"] == true {
        return said("Mixing", tempo(), true);
    }
    match queue {
        "none" => return Json::Null,
        "joined" => return said("Next on the album: no mix", String::new(), false),
        _ if other => return said("The web player does not mix songs", String::new(), false),
        _ => {}
    }
    if mix.is_null() || mix["next"].as_str() != next {
        return said("Goes into the next near its end", String::new(), false);
    }
    let words = match mix["kind"].as_str() {
        Some("beat") => "Mixes in on the beat",
        Some("flow") => "Comes in as this rings out",
        Some("breath") => "Starts right after this one",
        Some("late") => "No time left for a mix",
        _ => "No mix suits the next one",
    };
    // It could have its own rate, and gives it up for the mix.
    match mix["rate"].as_u64() {
        Some(rate) => said(&format!("{words}, at {} kHz to its end: not bit-perfect", khz(rate as u32)), tempo(), false),
        None => said(words, tempo(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_in_a_song_reads_as_minutes_and_seconds() {
        assert_eq!([0.0, 7.9, 60.0, 187.2, 3605.0, -3.0, f64::NAN].map(clock), ["0:00", "0:07", "1:00", "3:07", "60:05", "0:00", "unknown"]);
    }

    #[test]
    fn how_loud_is_said_in_decibels_by_the_player_that_has_the_song() {
        assert_eq!([0, 50, 100].map(|percent| loudness(percent, false)), ["Muted", "-18.1 dB", "0.0 dB"]);
        assert_eq!([0, 50, 100, 300].map(|percent| loudness(percent, true)), ["Muted", "-6.0 dB", "0.0 dB", "0.0 dB"]);
    }

    #[test]
    fn the_sounds_way_says_who_plays_it_and_whether_it_is_untouched() {
        let readout = "FLAC 24/96 → Scarlett Solo 96 kHz";
        let way = |by| signal(by, readout, Some("FLAC 24/96.0"));
        assert_eq!(way(By::Engine { exact: true, mixing: false, corrected: false }), json!({"format": "FLAC 24/96", "mode": "Bit-perfect", "tone": "exact", "more": readout}));
        assert_eq!(way(By::Engine { exact: false, mixing: false, corrected: false })["mode"], "Not bit-perfect");
        let corrected = way(By::Engine { exact: false, mixing: false, corrected: true });
        assert_eq!((&corrected["mode"], &corrected["tone"]), (&json!("Corrected"), &json!("lab")));
        assert_eq!((way(By::Engine { exact: false, mixing: true, corrected: false })["mode"].clone(), way(By::Engine { exact: false, mixing: true, corrected: false })["tone"].clone()), (json!("Mixing"), json!("lab")));
        assert_eq!(way(By::Other), json!({"format": "FLAC 24/96.0", "mode": "Web player", "tone": "", "more": "Playing through the web player."}));
        assert_eq!(signal(By::Nobody, "", None), json!({"format": "Audio", "mode": "Source", "tone": "", "more": "Output details appear when playback starts."}));
        let small = signal_small(Some("FLAC 24/96"));
        assert_eq!((&small["format"], &small["mode"]), (&json!("Opus 320"), &json!("Not bit-perfect")));
        assert_eq!(small["more"], "Navidrome sends this song as Opus at 320 kbit/s. The FLAC 24/96 file is not loaded.");
        assert_eq!(signal_small(None)["more"], "Navidrome sends this song as Opus at 320 kbit/s. The file in the library is not loaded.");
    }

    #[test]
    fn the_keys_say_what_they_do_and_whether_they_can_be_pressed() {
        let nothing = Keys { song: false, songs: 0, going: false, loved: false, can_love: true, shuffle: false, repeat: "off" };
        let bar = keys(&nothing);
        assert!(["play", "previous", "next", "love"].iter().all(|key| bar[key]["can"] == false));
        assert_eq!(bar["repeat"], json!({"sign": "repeat", "words": "Repeat is off", "can": true, "on": false}));
        let bar = keys(&Keys { song: true, songs: 3, going: true, loved: true, shuffle: true, repeat: "one", ..nothing });
        assert_eq!(bar["play"], json!({"sign": "pause", "words": "Pause", "can": true}));
        assert_eq!(bar["love"], json!({"sign": "loved", "words": "Loved. Press to take it back", "can": true}));
        assert_eq!((bar["shuffle"]["words"].clone(), bar["repeat"]["sign"].clone(), bar["repeat"]["on"].clone()), (json!("Shuffle is on"), json!("repeatOne"), json!(true)));
        // Songs that are lined up with none of them current can be started.
        let bar = keys(&Keys { song: false, songs: 3, going: false, loved: false, can_love: true, shuffle: false, repeat: "all" });
        assert_eq!((bar["play"]["can"].clone(), bar["next"]["can"].clone(), bar["previous"]["can"].clone(), bar["love"]["can"].clone()), (json!(true), json!(true), json!(false), json!(false)));
        assert_eq!(["off", "all", "one"].map(repeat_after), ["all", "one", "off"]);
    }

    #[test]
    fn how_a_song_goes_over_into_the_next_is_said_in_one_line() {
        let line = |queue, other, mix: &Json| {
            let says = mixes(queue, other, mix, Some("s-2"));
            says["words"].as_str().map(|words| [words, says["tempo"].as_str().unwrap()].join(" ").trim().to_string())
        };
        let mix = |kind: &str| json!({"next": "s-2", "kind": kind, "from": 123.6, "to": 126.2, "on": false});
        assert_eq!((line(None, false, &mix("beat")), line(Some("none"), false, &Json::Null)), (None, None));
        assert_eq!(line(Some("joined"), false, &Json::Null).unwrap(), "Next on the album: no mix");
        assert_eq!(line(Some("next"), true, &Json::Null).unwrap(), "The web player does not mix songs");
        assert_eq!(line(Some("next"), false, &Json::Null).unwrap(), "Goes into the next near its end");
        assert_eq!(line(Some("next"), false, &mix("beat")).unwrap(), "Mixes in on the beat 124 → 126 BPM");
        assert_eq!(["flow", "breath", "late", "none"].map(|kind| line(Some("next"), false, &mix(kind)).unwrap()),
            ["Comes in as this rings out", "Starts right after this one", "No time left for a mix", "No mix suits the next one"]);
        // A song at another rate comes in at this one's, and stays there.
        let other = json!({"next": "s-2", "kind": "flow", "at": 180.0, "on": false, "rate": 44_100});
        assert_eq!(line(Some("next"), false, &other).unwrap(), "Comes in as this rings out, at 44.1 kHz to its end: not bit-perfect");
        // While it is heard it is said whatever the queue says by then, and the same tempo is said once.
        let on = json!({"next": "s-2", "kind": "beat", "from": 125.9, "to": 126.2, "on": true});
        assert_eq!((line(Some("none"), false, &on).unwrap(), mixes(Some("next"), false, &on, None)["on"].clone()), ("Mixing 126 BPM".to_string(), json!(true)));
        // Worked out for a song that is not the next any more.
        assert_eq!(mixes(Some("next"), false, &mix("flow"), Some("s-9"))["words"], "Goes into the next near its end");
    }
}
