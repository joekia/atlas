//! What a song's words mean: English under each line that is in another language.
//!
//! Navidrome hands it over for a song that has a set of lyrics of the kind `translation` in English, with the same lines at
//! the same moments. That comes first. For the other songs Atlas has it from a translator that runs on the NAS
//! (`POST /api/english`), made ahead: a song it has none for yet is shown without. Nobody else is asked.
//!
//! A line gets `english`. The whole says `english_by`: "theirs" is a person's or Apple's, "machine" is the NAS's own.

use std::time::Duration;

use serde_json::{Value, json};

use crate::atlas::Who;
use crate::browse::Json;
use crate::lyrics;
use crate::sounds::Theirs;
use crate::subsonic::Server;

/// How long the words wait for what they mean. Atlas only looks it up.
const PATIENCE: Duration = Duration::from_secs(3);

/// The finest set that is a translation into English.
pub(crate) fn theirs(sets: &[Value]) -> Theirs {
    let is_english = |set: &&Value| set["kind"] == "translation" && set["lang"].as_str().is_some_and(|lang| lang.to_lowercase().split('-').next().is_some_and(|first| first == "en" || first == "eng"));
    Theirs::from(sets.iter().filter(is_english).max_by_key(|set| lyrics::rank(set)))
}

pub(crate) fn put(row: &mut Json, english: &str) {
    let (english, letters) = (english.trim(), |text: &str| text.to_lowercase().chars().filter(|letter| letter.is_alphanumeric()).collect::<String>());
    // A line that is in English already says the same twice.
    if !english.is_empty() && letters(english) != letters(row["text"].as_str().unwrap_or_default()) {
        row["english"] = english.into();
    }
}

/// Whether a line has it.
pub(crate) fn is_there(read: &Json) -> bool {
    read["lines"].as_array().into_iter().flatten().any(|line| line.get("english").is_some())
}

/// Atlas's English for the lines, for a song that has none from Navidrome: its answer, or why it could not be asked. None
/// when there is nothing to ask for, or when it has none.
pub(crate) fn ask(server: &Server, id: &str, read: &Json) -> Option<Result<Json, String>> {
    let lines: Vec<&str> = read["lines"].as_array()?.iter().map(|line| line["text"].as_str().unwrap_or_default()).collect();
    if lines.is_empty() || is_there(read) {
        return None;
    }
    match Who::Atlas.sent(server, "/api/english", &json!({"id": id, "lines": lines}), PATIENCE) {
        Ok((200, answer)) => ["made", "waiting"].iter().any(|state| answer["state"] == *state).then_some(Ok(answer)),
        // An Atlas from before it had a translator.
        Ok((404 | 405, _)) => None,
        Ok((status, answer)) => Some(Err(Who::Atlas.refused(status, &answer))),
        Err(why) => Some(Err(why)),
    }
}

/// Puts what Atlas said under the lines. When it could not be asked, `no_english` says why. When it is still to be made,
/// `english_waits` is true.
pub(crate) fn add(read: &mut Json, told: Option<Result<Json, String>>) {
    let answer = match told {
        None => return,
        Some(Err(why)) => return read["no_english"] = why.into(),
        Some(Ok(answer)) if answer["state"] == "waiting" => return read["english_waits"] = true.into(),
        Some(Ok(answer)) => answer,
    };
    let (Some(rows), Some(english)) = (read["lines"].as_array_mut(), answer["lines"].as_array()) else { return };
    if rows.len() != english.len() {
        return;
    }
    rows.iter_mut().zip(english).for_each(|(row, one)| put(row, one.as_str().unwrap_or_default()));
    if is_there(read) {
        read["english_by"] = "machine".into();
    }
}
