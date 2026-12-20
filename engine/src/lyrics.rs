//! A song's lyrics, as a page shows them: lines, each with the moment it is sung where that is known.
//!
//! They come from Navidrome's `getLyricsBySongId` (OpenSubsonic), which hands over whatever it has for a
//! song: from the nd-lyrics plugin or from the file's own tags. One answer can hold several sets, plain and
//! timed, the lead and translations. This picks the lead with the finest timing and turns it into lines.
//!
//! Timing is by the line for now. Where Navidrome times each word (`cueLine`), the line's own start and end
//! are used, and the words' times are left for a later step.

use serde_json::{Value, json};

use crate::browse::{Json, in_words};
use crate::subsonic::Server;

/// The most lines kept of one song, and the longest line.
const MOST_LINES: usize = 2000;
const LONGEST_LINE: usize = 500;
/// A timed line with no end and no line after it is taken to last this long, in milliseconds.
const LAST_LINE: i64 = 5000;

fn whole(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_f64().filter(|number| number.is_finite()).map(|number| number as i64))
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().trim().chars().take(LONGEST_LINE).collect()
}

fn rows<'a>(set: &'a Value, name: &str) -> &'a [Value] {
    set[name].as_array().map_or(&[], Vec::as_slice)
}

/// How finely a set is timed: 3 by the word, 2 by the line, 1 not at all, 0 when it holds no words.
fn rank(set: &Value) -> u8 {
    if rows(set, "cueLine").iter().any(|line| !text_of(&line["value"]).is_empty() && whole(&line["start"]).is_some()) {
        3
    } else if set["synced"] == true && rows(set, "line").iter().any(|line| whole(&line["start"]).is_some()) {
        2
    } else if rows(set, "line").iter().any(|line| !text_of(&line["value"]).is_empty()) {
        1
    } else {
        0
    }
}

/// The lead's timed lines as (start, end when given, words), in milliseconds, in the order they are sung.
fn timed(set: &Value, by_word: bool) -> Vec<(i64, Option<i64>, String)> {
    let mut lines: Vec<(i64, Option<i64>, String)> = if by_word {
        // A backing voice has a line of its own beside the lead's. The lead's is the line to show. A place
        // in the song where only the backing voice sings keeps that line.
        let backing: Vec<&str> = rows(set, "agents").iter().filter(|agent| agent["role"] == "bg").filter_map(|agent| agent["id"].as_str()).collect();
        let is_backing = |line: &Value| line["agentId"].as_str().is_some_and(|id| backing.contains(&id));
        let led: Vec<i64> = rows(set, "cueLine").iter().filter(|line| !is_backing(line)).filter_map(|line| whole(&line["index"])).collect();
        rows(set, "cueLine")
            .iter()
            .filter(|line| !is_backing(line) || !whole(&line["index"]).is_some_and(|index| led.contains(&index)))
            .filter_map(|line| Some((whole(&line["start"])?, whole(&line["end"]), text_of(&line["value"]))))
            .collect()
    } else {
        rows(set, "line").iter().filter_map(|line| Some((whole(&line["start"])?, whole(&line["end"]), text_of(&line["value"])))).collect()
    };
    lines.sort_by_key(|line| line.0);
    lines
}

/// What a page is told of a song's lyrics, from the `structuredLyrics` of Navidrome's answer:
/// `{timing, lang, lines: [{at, end, text}]}`. `timing` is "lines" when each line has its moment, "plain"
/// when the words come with no times, "none" when there are no words. `at` and `end` are milliseconds into
/// the song, and null in plain lyrics. Lines with no words in them are left out: a gap in the singing shows
/// as the time between two lines. `lang` is the language as the source names it, or "".
pub fn read(sets: &Value) -> Json {
    let lead = |set: &&Value| set["kind"].as_str().unwrap_or("main") == "main";
    let all = sets.as_array().map_or(&[][..], Vec::as_slice);
    // The first of the finest: Navidrome puts the set it prefers first.
    let best = all.iter().filter(lead).map(|set| (rank(set), set)).fold(None, |best: Option<(u8, &Value)>, (rank, set)| match best {
        Some((most, _)) if most >= rank => best,
        _ => Some((rank, set)),
    });
    let Some((rank, set)) = best.filter(|(rank, _)| *rank > 0) else {
        return json!({"timing": "none", "lang": "", "lines": []});
    };
    let lang = set["lang"].as_str().filter(|lang| lang.len() <= 20 && !["xxx", "und"].contains(&lang.to_lowercase().as_str())).unwrap_or_default();
    let plain = |set: &Value| -> Vec<Json> {
        rows(set, "line").iter().map(|line| text_of(&line["value"])).filter(|text| !text.is_empty()).take(MOST_LINES).map(|text| json!({"at": null, "end": null, "text": text})).collect()
    };
    if rank == 1 {
        return json!({"timing": "plain", "lang": lang, "lines": plain(set)});
    }
    // A set that is ahead of or behind its song says by how much: with more than 0 the words come sooner.
    let shift = whole(&set["offset"]).unwrap_or(0);
    let lines = timed(set, rank == 3);
    let mut told = Vec::new();
    for (place, (start, end, text)) in lines.iter().enumerate() {
        if text.is_empty() || told.len() >= MOST_LINES {
            continue;
        }
        // A line with no end of its own lasts until the next one starts.
        let end = end.filter(|end| end >= start).or_else(|| lines.get(place + 1).map(|next| next.0)).unwrap_or(start + LAST_LINE);
        told.push(json!({"at": (start - shift).max(0), "end": (end - shift).max(0), "text": text}));
    }
    if told.is_empty() {
        let lines = plain(set);
        return json!({"timing": if lines.is_empty() { "none" } else { "plain" }, "lang": lang, "lines": lines});
    }
    json!({"timing": "lines", "lang": lang, "lines": told})
}

/// A song's lyrics, asked of Navidrome: as `read` tells them. A song Navidrome has no words for is not an
/// error: `timing` is "none".
pub fn page(server: &Server, id: &str) -> Result<Json, String> {
    server.lyrics(id).map(|sets| read(&sets)).map_err(in_words)
}
