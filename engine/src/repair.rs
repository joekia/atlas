//! Repairing one song: a single file from Soulseek in place of one that breaks off or skips.
//!
//! Atlas searches and gets the file, Library Doctor plays it through, compares it with the one that is here and swaps them
//! (`/atlas/api/repair`, and Doctor's `repair_put`, `repair_undo` and `repair_away`). Every step is a press: a search and a
//! download reach other people. Here is what the page says of each step, with its keys, for the song's row on the Fixes tab
//! (`fixes`).
//!
//! The new file can be heard before it goes in. It is a guest among the songs: it has an id of its own that says where it is
//! to be had, plays through the engine like any other, counts nowhere, and is not kept.

use serde_json::{Value, json};

use crate::atlas::{self, Who};
use crate::browse::{Json, counted};
use crate::fixes::{key, main_key};
use crate::inbox::{in_a_line, number, size, text, time};
use crate::subsonic::Server;

const PATH: &str = "/api/repair";
const GUEST: &str = "repair-";

/// Every repair there is, null when this Atlas knows of no repairs, and nothing when it does not answer.
pub(crate) fn all(server: &Server) -> Option<Json> {
    match Who::Atlas.asked(server, PATH, crate::fixes::PATIENCE) {
        Ok((200, answer)) => Some(answer["repairs"].as_array().cloned().into()),
        Ok((404, _)) => Some(Json::Null),
        _ => None,
    }
}

/// Asks Atlas for the next step: "search", "get" or "stop".
pub(crate) fn tell(server: &Server, action: &str, what: &Json) -> Result<(), String> {
    let mut body = json!({"action": action, "song": what["song"]});
    if action == "get" {
        body["copy"] = what["copy"].clone();
    }
    atlas::tell(server, PATH, &body).map(|_| ())
}

/// True for the ones that go on by themselves: the page looks at them often.
pub(crate) fn is_at_it(repair: &Value) -> bool {
    matches!(text(&repair["state"]), "searching" | "getting" | "checking")
}

// ---- The new file, as a song

/// The song a new file is to take the place of, made into the new file itself.
pub(crate) fn as_guest(mut song: Json, new: &Value) -> Json {
    song["id"] = format!("{GUEST}{}-{}", number(&new["song"]), number(&new["size"])).into();
    song["title"] = format!("{} (the new file)", text(&song["title"])).into();
    song["seconds"] = new["seconds"].clone();
    song["readout"] = new["quality"].clone();
    song["loved"] = false.into();
    song.as_object_mut().map(|song| song.remove("facts"));
    song
}

/// Where the file of a guest is to be had, on the server that is signed in to. None for a song of the library.
pub(crate) fn place_of(id: &str) -> Option<String> {
    let (song, _) = id.strip_prefix(GUEST)?.split_once('-')?;
    (!song.is_empty() && song.bytes().all(|byte| byte.is_ascii_digit())).then(|| format!("/atlas{PATH}/{song}/new"))
}

pub(crate) fn is_a_guest(id: &str) -> bool {
    place_of(id).is_some()
}

/// True for a guest that is the new file of this song.
pub fn is_the_new_one_of(id: &str, song: u64) -> bool {
    id.strip_prefix(GUEST).and_then(|rest| rest.split_once('-')).is_some_and(|(of, _)| of == song.to_string())
}

// ---- In words

/// What can be done about a song and how far it is: `{state, words, note, far, copies, hear, keys}`. `song` is its row on the
/// page, with `id`, `of`, `from` and what says where it is on its album (`at`). `first` says that a repair is the likely cure.
pub(crate) fn told(song: &Json, at: &Json, repair: Option<&Value>, first: bool) -> Json {
    let id = &song["id"];
    let act = |act: &str| json!({"act": act, "song": id, "at": at});
    let mut told = json!({"state": "none", "words": "", "note": "", "far": null, "copies": [], "hear": [], "keys": []});
    let Some(repair) = repair else {
        let words = "Repair this song";
        told["keys"] = json!([if first { main_key(words, act("repair-search")) } else { key(words, act("repair-search")) }]);
        return told;
    };
    let state = text(&repair["state"]);
    told["state"] = state.into();
    let copies: Vec<&Value> = repair["copies"].as_array().into_iter().flatten().collect();
    let stop = || json!([key("Stop", act("repair-stop"))]);
    let again = || json!([key("Search again", act("repair-search")), key("Leave it", act("repair-stop"))]);
    match state {
        "searching" => {
            told["words"] = match copies.len() as u64 {
                0 => "Looking for it on Soulseek.".to_string(),
                count => format!("Looking for it on Soulseek. {} so far.", counted(count, "whole copy", "whole copies")),
            }
            .into();
            told["keys"] = stop();
        }
        "found" | "failed" => {
            told["words"] = if state == "failed" { text(&repair["why"]).to_string() } else { what_was_found(repair, copies.len() as u64) }.into();
            told["keys"] = again();
        }
        "getting" => {
            let (got, all) = (number(&repair["got"]), number(&repair["size"]));
            told["words"] = match number(&repair["place"]) {
                0 if got == 0 => "Asked for. Waiting for the other side.".to_string(),
                0 => format!("On its way, {}%.", (got * 100).checked_div(all).unwrap_or(0).min(99)),
                place => format!("Asked for. It is {} in line there.", nth(place)),
            }
            .into();
            told["note"] = in_a_line([Some(text(&repair["copy"]["folder"]).to_string()), Some(text(&repair["copy"]["quality"]).to_string()), Some(size(all))]).into();
            told["far"] = if all > 0 { (got as f64 / all as f64).min(1.0) } else { 0.0 }.into();
            told["keys"] = stop();
        }
        "checking" => told["words"] = "It is here. Doctor plays it through and compares it with yours.".into(),
        "here" => {
            let goes = goes_in(repair);
            told["words"] = what_it_is(repair).into();
            told["note"] = how_they_differ(repair).into();
            told["hear"] = to_hear(song, repair);
            let away = key("Throw it away", act("repair-away"));
            told["keys"] = if goes { json!([main_key("Put it in", act("repair-put")), away]) } else { json!([away]) };
        }
        "in" => {
            told["words"] = "The new file is in its place. The old one is in the trash.".into();
            told["keys"] = json!([key("Undo", act("repair-undo"))]);
        }
        _ => {}
    }
    if matches!(state, "searching" | "found" | "failed") {
        told["copies"] = copies.iter().map(|copy| a_copy(copy, id, at)).collect();
    }
    told
}

/// One that is on nobody's row any more, because what was wrong is off the list: a row of its own, or nothing.
pub(crate) fn left_over(repair: &Value) -> Option<Json> {
    let act = |act: &str| json!({"act": act, "song": repair["song"]});
    let (words, keys) = match text(&repair["state"]) {
        "getting" => ("The new file is on its way", vec![key("Stop", act("repair-stop"))]),
        "checking" => ("Doctor plays the new file through", vec![]),
        "here" if goes_in(repair) => ("The new file is here", vec![main_key("Put it in", act("repair-put")), key("Throw it away", act("repair-away"))]),
        "here" => ("The new file is here, and it is no better", vec![key("Throw it away", act("repair-away"))]),
        _ => return None,
    };
    let words = in_a_line([Some(text(&repair["artist"]).to_string()), Some(words.to_string())]);
    Some(json!({"key": format!("r{}", number(&repair["song"])), "title": repair["title"], "words": words, "lines": [], "keys": keys}))
}

fn goes_in(repair: &Value) -> bool {
    repair["whole"] == true && repair["same"] != false
}

/// How long the whole song is and the like, in seconds.
fn seconds(of: &Value) -> u64 {
    of.as_f64().unwrap_or(0.0).round().max(0.0) as u64
}

/// "3 copies are whole. 12 others end too early as well."
fn what_was_found(repair: &Value, whole: u64) -> String {
    let (early, other, unsaid) = (number(&repair["early"]), number(&repair["other"]), number(&repair["unsaid"]));
    let first = match whole {
        0 => "Nobody has a whole copy of it right now.".to_string(),
        1 => "1 copy is whole.".to_string(),
        count => format!("{count} copies are whole."),
    };
    let more = |count: u64, one: &str, many: &str| match (count, whole) {
        (0, _) => None,
        (count, 0) => Some(format!("{count} {}.", if count == 1 { one } else { many })),
        (count, _) => Some(format!("{count} {} {}.", if count == 1 { "other" } else { "others" }, if count == 1 { one } else { many })),
    };
    let more = [more(early, "ends too early as well", "end too early as well"), more(other, "is another kind of file", "are another kind of file"), more(unsaid, "does not say how long it is", "do not say how long they are")];
    [Some(first)].into_iter().chain(more).flatten().collect::<Vec<_>>().join(" ")
}

fn a_copy(copy: &Value, id: &Json, at: &Json) -> Json {
    let turn = match (copy["free"] == true, number(&copy["queue"])) {
        (true, _) => "free now".to_string(),
        (false, waiting) => format!("{} in line", nth(waiting + 1)),
    };
    let words = in_a_line([Some(text(&copy["quality"]).to_string()), Some(size(number(&copy["size"]))), Some(turn)]);
    json!({"id": copy["copy"], "time": time(seconds(&copy["length"])), "title": copy["folder"], "words": words, "keys": [key("Get it", json!({"act": "repair-get", "song": id, "copy": copy["copy"], "at": at}))]})
}

/// What Doctor makes of the new file.
fn what_it_is(repair: &Value) -> String {
    let why = text(&repair["why"]);
    match (repair["whole"] == true, repair["same"].as_bool()) {
        (true, Some(true)) => "It is here. It is the same song, and it plays to the end.".to_string(),
        (true, None) => "It is here, and it plays to the end. Doctor can't tell whether it is the same recording: hear it first.".to_string(),
        _ if why.is_empty() => "It is here, but it is no better than yours.".to_string(),
        _ => format!("It is here, but it can't go in. {why}"),
    }
}

/// "Yours is FLAC 24/96, the new one is FLAC 16/44.1." Nothing when they are alike.
fn how_they_differ(repair: &Value) -> String {
    match (text(&repair["yours"]["quality"]), text(&repair["new"]["quality"])) {
        ("", _) | (_, "") => String::new(),
        (yours, new) if yours == new => String::new(),
        (yours, new) => format!("Yours is {yours}, the new one is {new}."),
    }
}

/// Both files, each on a line as long as the song should be, to be heard from the same moment.
fn to_hear(song: &Json, repair: &Value) -> Json {
    let of = repair["of"].as_f64().or(song["of"].as_f64()).unwrap_or(0.0);
    let from = song["from"].as_f64().unwrap_or(0.0);
    let one = |name: &str, file: &Value, is_new: bool| {
        let plays = file["plays"].as_f64()?;
        let new = is_new.then(|| json!({"song": repair["song"], "size": file["size"], "quality": file["quality"], "seconds": seconds(&file["plays"])}));
        // A second of difference is none: then the line is full.
        let far = if of <= 0.0 || plays > of - 1.5 { 1.0 } else { (plays / of).clamp(0.0, 1.0) };
        Some(json!({"name": name, "time": time(seconds(&file["plays"])), "far": far, "from": from, "new": new}))
    };
    [one("Yours", &repair["yours"], false), one("New", &repair["new"], true)].into_iter().flatten().collect()
}

/// "4th".
fn nth(n: u64) -> String {
    let end = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_says_where_its_file_is_and_a_song_of_the_library_is_none() {
        let song = json!({"id": "s-1", "title": "Hash Pipe", "loved": true, "cover": "c"});
        let guest = as_guest(song, &json!({"song": 21, "size": 24_117_248u64, "quality": "FLAC 16/44.1", "seconds": 187}));
        assert_eq!((text(&guest["id"]), text(&guest["title"]), &guest["cover"], &guest["loved"]), ("repair-21-24117248", "Hash Pipe (the new file)", &json!("c"), &json!(false)));
        assert_eq!(place_of("repair-21-24117248").as_deref(), Some("/atlas/api/repair/21/new"));
        for id in ["s-1", "repair-", "repair-21", "repair--5", "repair-2/1-5", "repair-..-5"] {
            assert_eq!(place_of(id), None, "{id}");
        }
        assert!(is_the_new_one_of("repair-21-24117248", 21) && !is_the_new_one_of("repair-21-24117248", 2) && !is_the_new_one_of("s-1", 21));
    }

    #[test]
    fn places_in_line_are_said_as_people_say_them() {
        assert_eq!([1, 2, 3, 4, 11, 12, 13, 21, 22, 103, 112].map(nth), ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "103rd", "112th"]);
    }

    #[test]
    fn what_was_found_is_said_with_what_was_left_out() {
        let of = |early: u64, other: u64, unsaid: u64| json!({"early": early, "other": other, "unsaid": unsaid});
        assert_eq!(what_was_found(&of(12, 0, 0), 3), "3 copies are whole. 12 others end too early as well.");
        assert_eq!(what_was_found(&of(0, 0, 1), 1), "1 copy is whole. 1 other does not say how long it is.");
        assert_eq!(what_was_found(&of(1, 4, 0), 0), "Nobody has a whole copy of it right now. 1 ends too early as well. 4 are another kind of file.");
    }
}
