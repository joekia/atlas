//! Talk a vibe: a playlist out of a few words, "British, like Lovejoy and Panchiko. Sad, slow."
//!
//! Atlas reads the words and picks the songs (`atlas_vibe.py` on the server says how), on the NAS and nowhere else. It
//! names them by Navidrome's ids. Here they are made whole, and what Atlas understood is put into sentences.

use std::time::Duration;

use serde_json::{Value, json};

use crate::atlas::Who;
use crate::browse::{Json, a_song, in_words};
use crate::subsonic::{Server, SubsonicError};

const PATH: &str = "/api/vibe";
/// The first question after a while has Atlas load what understands words, which takes it a second or two.
const PATIENCE: Duration = Duration::from_secs(60);
/// How many songs are asked for at once.
const AT_ONCE: usize = 6;

/// Whether Atlas can be asked: `{ready, why}`. Atlas gets itself ready when it is asked this.
pub fn ready(server: &Server) -> Result<Json, String> {
    let (status, answer) = Who::Atlas.asked(server, PATH, Duration::from_secs(20))?;
    match status {
        200 => Ok(json!({"ready": answer["ready"] == true, "why": answer["why"].as_str().unwrap_or_default()})),
        _ => Err(refused(status, &answer)),
    }
}

/// The songs that fit `words`: `{parts, said, songs, left}`.
///
/// `parts` is what was understood, each with an `id`, a `label` such as "Like Panchiko" or "Not slow", and `off` when
/// its id is in `off`: it was left out. `said` are sentences about what could not be done. `songs` are whole, each with
/// `fits`, the labels it goes with best. `seen` are ids of songs that are not wanted again, `left` is how many more fit.
pub fn songs(server: &Server, words: &str, off: &[String], seen: &[String]) -> Result<Json, String> {
    let (status, answer) = Who::Atlas.sent(server, PATH, &json!({"words": words, "off": off, "seen": seen}), PATIENCE)?;
    if status != 200 {
        return Err(refused(status, &answer));
    }
    let all = |what: &str| answer[what].as_array().cloned().unwrap_or_default();
    let parts = all("parts");
    let labels: Vec<String> = parts.iter().map(label).collect();
    let mut songs = Vec::new();
    for some in all("songs").chunks(AT_ONCE) {
        let came: Vec<_> = std::thread::scope(|scope| {
            let asked: Vec<_> = some.iter().map(|one| scope.spawn(|| server.song(one["id"].as_str().unwrap_or_default()))).collect();
            asked.into_iter().map(|one| one.join().unwrap_or_else(|_| Err(SubsonicError::BadAnswer("asking for it broke off".into())))).collect()
        });
        for (song, one) in came.into_iter().zip(some) {
            match song {
                Ok(song) => {
                    let mut song = a_song(&song);
                    song["fits"] = one["fits"].as_array().into_iter().flatten().filter_map(|at| labels.get(at.as_u64()? as usize)).cloned().collect();
                    songs.push(song);
                }
                // It is gone from the library since Atlas last looked.
                Err(SubsonicError::Refused { code: 70, .. }) => {}
                Err(why) => return Err(in_words(why)),
            }
        }
    }
    let told: Vec<Json> = parts.iter().zip(&labels).map(|(part, label)| json!({"id": part["id"], "label": label, "off": part["off"] == true})).collect();
    Ok(json!({"parts": told, "said": sentences(&parts, &all("missing"), songs.is_empty()), "songs": songs, "left": answer["left"].as_u64().unwrap_or(0)}))
}

fn refused(status: u16, answer: &Value) -> String {
    match status {
        404 => "Your Atlas can't do this yet. It needs its next update.".to_string(),
        _ => Who::Atlas.refused(status, answer),
    }
}

fn name(part: &Value) -> &str {
    part["label"].as_str().unwrap_or_default()
}

/// What a part is called on its key: "Britain", "Like Panchiko", "Not slow", "Sounds like \"the ocean\"".
fn label(part: &Value) -> String {
    let (name, not) = (name(part), part["not"] == true);
    match (part["kind"].as_str().unwrap_or_default(), not) {
        ("like", false) => format!("Like {name}"),
        ("like", true) => format!("Not like {name}"),
        ("by", false) => format!("By {name}"),
        ("by", true) => format!("Not by {name}"),
        ("land", false) => format!("From {name}"),
        ("land", true) => format!("Not from {name}"),
        ("words", false) => format!("\u{201c}{name}\u{201d}"),
        ("words", true) => format!("Not \u{201c}{name}\u{201d}"),
        ("mood" | "length" | "voice", true) => format!("Not {}", small(name)),
        (_, true) => format!("Not {name}"),
        ("genre", false) => large(name),
        _ => name.to_string(),
    }
}

fn small(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map(|first| first.to_lowercase().chain(letters).collect()).unwrap_or_default()
}

fn large(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// "A", "A and B", "A, B and C".
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [some @ .., last] => format!("{} and {last}", some.join(", ")),
    }
}

/// What is said above the songs: who is not in the library, where nobody is from, which genre was a guess, and why there
/// is nothing when there is nothing.
fn sentences(parts: &[Value], missing: &[Value], empty: bool) -> Vec<String> {
    let mut said = Vec::new();
    let missing: Vec<String> = missing.iter().filter_map(|name| Some(name.as_str()?.to_string())).collect();
    if !missing.is_empty() {
        let (verb, them) = if missing.len() == 1 { ("isn't", "it sounds") } else { ("aren't", "they sound") };
        said.push(format!("{} {verb} in your library, so there is no telling what {them} like.", large(&listed(&missing))));
    }
    let named = |mark: &str, kinds: &[&str]| -> Vec<String> {
        parts.iter().filter(|part| part[mark] == true && part["off"] != true && kinds.contains(&part["kind"].as_str().unwrap_or_default())).map(|part| name(part).to_string()).collect()
    };
    let nobody = named("none", &["land"]);
    if !nobody.is_empty() {
        said.push(format!("Nobody in your library is known to be from {}.", listed(&nobody)));
    }
    let nothing = named("none", &["years", "length", "heard", "voice", "by"]);
    if !nothing.is_empty() {
        said.push(format!("No song goes with {}.", listed(&nothing.iter().map(|name| format!("\u{201c}{name}\u{201d}")).collect::<Vec<_>>())));
    }
    let guessed = named("guess", &["genre"]);
    if !guessed.is_empty() && !empty {
        said.push(format!("None of your songs is tagged {}. These come closest by their sound.", listed(&guessed)));
    }
    if empty && said.is_empty() {
        said.push(if parts.is_empty() {
            "There is nothing to go by in that. Name a mood, a band, a place, a decade or what you are doing.".to_string()
        } else if parts.iter().all(|part| part["off"] == true) {
            "All of it is left out. Press a part to count it again.".to_string()
        } else {
            "No song goes with all of that. Take something out.".to_string()
        });
    }
    said
}
