//! How a song's words sound, in our letters: a second row under each line that is written in another script.
//!
//! Navidrome hands it over for some songs, as a set of lyrics of its own (`pronunciation`), with the same lines at the same
//! moments as the words. Those come first. For the other songs Atlas reads the lines out of dictionaries of its own
//! (`POST /api/readings`). Nobody else is asked.
//!
//! A line gets `sound`, and when its words have times also `sounds`: the pieces of it as `words` has them, each with the
//! moment in which the letters it stands for are sung. A line in our letters gets none.

use std::time::Duration;

use serde_json::{Value, json};

use crate::atlas::Who;
use crate::browse::Json;
use crate::lyrics::{self, Line, Piece};
use crate::subsonic::Server;

/// How long the words wait for how they sound.
const PATIENCE: Duration = Duration::from_secs(4);
/// Two lines are the same one when they start this close to each other, in milliseconds.
const SAME_MOMENT: i64 = 50;

/// Whether a letter is of a script that can be read out: kana, Chinese signs, Hangul, Cyrillic, Greek.
fn is_foreign(letter: char) -> bool {
    matches!(letter, '\u{370}'..='\u{52f}' | '\u{2e80}'..='\u{2fdf}' | '\u{3005}'..='\u{3007}' | '\u{3041}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
}

pub(crate) fn in_another_script(text: &str) -> bool {
    text.chars().any(is_foreign)
}

/// What Navidrome has beside the words of a song, line by line: how they sound, or what they mean (`english.rs`).
#[derive(Default)]
pub(crate) struct Theirs {
    timed: Vec<Line>,
    plain: Vec<String>,
}

impl Theirs {
    pub(crate) fn of(sets: &[Value]) -> Theirs {
        let text = |set: &Value| -> Vec<String> { lyrics::texts(set) };
        // Japanese also comes as kana over kanji: that is no help to somebody who reads neither.
        let ours = |set: &&Value| text(set).iter().any(|line| !in_another_script(line)) && text(set).iter().filter(|line| in_another_script(line)).count() * 10 <= text(set).len();
        Theirs::from(sets.iter().filter(|set| set["kind"] == "pronunciation").filter(ours).max_by_key(|set| lyrics::rank(set)))
    }

    pub(crate) fn from(set: Option<&Value>) -> Theirs {
        let Some(set) = set else { return Theirs::default() };
        match lyrics::rank(set) {
            rank @ (2 | 3) => Theirs { timed: lyrics::timed(set, rank == 3), plain: Vec::new() },
            _ => Theirs { timed: Vec::new(), plain: lyrics::texts(set) },
        }
    }

    /// The line that goes with one that starts at `at`, as the source counts.
    pub(crate) fn beside(&self, at: i64) -> Option<&Line> {
        // Two lines can start together: the lead's comes first in both.
        self.timed.iter().filter(|line| (line.at - at).abs() <= SAME_MOMENT && !line.text.is_empty()).min_by_key(|line| (line.at - at).abs())
    }

    /// The lines without times, when there are as many as these: they belong together by their place.
    pub(crate) fn by_place(&self, many: usize) -> &[String] {
        if self.plain.len() == many { &self.plain } else { &[] }
    }

    /// Puts how it sounds under a line that starts at `at`. `shift` is what its row was moved by.
    pub(crate) fn under(&self, row: &mut Json, at: i64, shift: i64) {
        if let Some(line) = self.beside(at) {
            put(row, &line.text, &apart(&line.words), shift);
        }
    }

    /// The same for lines without times.
    pub(crate) fn under_all(&self, rows: &mut [Json]) {
        let sounds = self.by_place(rows.len());
        rows.iter_mut().zip(sounds).for_each(|(row, sound)| put(row, sound, &[], 0));
    }
}

fn put(row: &mut Json, sound: &str, pieces: &[Piece], shift: i64) {
    let text = row["text"].as_str().unwrap_or_default();
    if !in_another_script(text) || sound.is_empty() || sound == text {
        return;
    }
    row["sound"] = sound.into();
    // A line that lights up as a whole has a sound that does.
    if row["words"].is_array() && !pieces.is_empty() {
        row["sounds"] = lyrics::told_pieces(pieces, shift);
    }
}

/// Several words in one piece, each with its part of the time, by how long it is.
fn apart(pieces: &[Piece]) -> Vec<Piece> {
    let mut out = Vec::new();
    for piece in pieces {
        let words: Vec<&str> = piece.text.split_whitespace().collect();
        let all: i64 = words.iter().map(|word| word.chars().count() as i64).sum();
        let mut over = 0;
        for (nth, word) in words.iter().enumerate() {
            let moment = |letters: i64| piece.at + (piece.end - piece.at) * letters / all.max(1);
            let begins = over;
            over += word.chars().count() as i64;
            out.push(Piece { at: moment(begins), end: moment(over), text: word.to_string(), space: piece.space || nth + 1 < words.len() });
        }
    }
    out
}

/// Asks Atlas how the lines sound that are in another script and have no sound yet. When it can't be asked the words are
/// shown without, and `no_sound` says why.
pub(crate) fn ask(server: &Server, read: &mut Json) {
    let lines: Vec<&str> = read["lines"].as_array().into_iter().flatten().map(|line| line["text"].as_str().unwrap_or_default()).collect();
    if !read["lines"].as_array().into_iter().flatten().any(is_silent) {
        return;
    }
    let why = match Who::Atlas.sent(server, "/api/readings", &json!({"lines": lines}), PATIENCE) {
        Ok((200, answer)) => return add(read, &answer),
        Ok((status, answer)) => Who::Atlas.refused(status, &answer),
        Err(why) => why,
    };
    read["no_sound"] = why.into();
}

/// A line that could have a sound and has none.
fn is_silent(line: &Json) -> bool {
    line.get("sound").is_none() && in_another_script(line["text"].as_str().unwrap_or_default())
}

/// Puts Atlas's readings under the lines: for each `[[from, to, "sound"], ...]` or null, `from` and `to` counted in letters.
fn add(read: &mut Json, answer: &Json) {
    let (Some(rows), Some(sounds)) = (read["lines"].as_array_mut(), answer["lines"].as_array()) else { return };
    if rows.len() != sounds.len() {
        return;
    }
    for (row, sound) in rows.iter_mut().zip(sounds).filter(|(row, _)| is_silent(row)) {
        let parts: Vec<(usize, usize, &str)> = sound.as_array().into_iter().flatten().filter_map(|part| Some((part[0].as_u64()? as usize, part[1].as_u64()? as usize, part[2].as_str()?))).collect();
        let whole = parts.iter().map(|(_, _, text)| *text).collect::<Vec<_>>().join(" ");
        let pieces = moments(row).and_then(|when| {
            let piece = |&(from, to, text): &(usize, usize, &str)| {
                let mut sung = when.get(from..to)?.iter().flatten();
                let first = sung.next()?;
                Some(Piece { at: first.0, end: sung.next_back().unwrap_or(first).1, text: text.to_string(), space: true })
            };
            parts.iter().map(piece).collect::<Option<Vec<_>>>()
        });
        // The row's times are shifted already.
        put(row, &whole, &pieces.unwrap_or_default(), 0);
    }
}

/// When each letter of a line is sung, by the times of its words. None when it has no times, or its words are not made of
/// its letters.
fn moments(row: &Json) -> Option<Vec<Option<(i64, i64)>>> {
    let letters: Vec<char> = row["text"].as_str()?.chars().collect();
    let (mut when, mut at) = (vec![None; letters.len()], 0);
    for word in row["words"].as_array()? {
        let own: Vec<char> = word["text"].as_str()?.chars().filter(|letter| !letter.is_whitespace()).collect();
        let (starts, ends) = (word["at"].as_i64()?, word["end"].as_i64()?);
        let moment = |nth: usize| starts + (ends - starts) * nth as i64 / own.len() as i64;
        for (nth, letter) in own.iter().enumerate() {
            while letters.get(at)?.is_whitespace() {
                at += 1;
            }
            if letters[at] != *letter {
                return None;
            }
            when[at] = Some((moment(nth), moment(nth + 1)));
            at += 1;
        }
    }
    Some(when)
}
