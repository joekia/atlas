//! A song's lyrics, as a page shows them: lines, each with the moment it is sung where that is known.
//!
//! They come from Navidrome's `getLyricsBySongId` (OpenSubsonic), which hands over whatever it has for a
//! song: from the nd-lyrics plugin or from the file's own tags. One answer can hold several sets, plain and
//! timed, the lead and translations. This picks the lead with the finest timing and turns it into lines. How a line in
//! another script sounds is put under it (`sounds.rs`), and what one in another language means (`english.rs`).
//!
//! Where Navidrome times each word (`cueLine`), a line also has its words, each with its own moment. A word
//! can come in pieces, one for each syllable. A backing voice's words go with the lead's line beside them.

use std::thread;

use serde_json::{Value, json};

use crate::browse::{Json, in_words};
use crate::english;
use crate::offline::Snapshots;
use crate::sounds::{self, Theirs};
use crate::subsonic::Server;

/// The most lines kept of one song, and the longest line.
const MOST_LINES: usize = 2000;
const LONGEST_LINE: usize = 500;
/// A timed line with no end and no line after it is taken to last this long, in milliseconds.
const LAST_LINE: i64 = 5000;
/// The most pieces kept of one line.
const MOST_PIECES: usize = 300;
/// A line comes forward this long before it is sung, in milliseconds, when what was sung before it is over by then.
const COMES_EARLY: i64 = 220;
/// A gap in the singing that is at least this long has a row of its own, in milliseconds.
const LONG_BREAK: i64 = 5000;

fn whole(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_f64().filter(|number| number.is_finite()).map(|number| number as i64))
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().trim().chars().take(LONGEST_LINE).collect()
}

fn rows<'a>(set: &'a Value, name: &str) -> &'a [Value] {
    set[name].as_array().map_or(&[], Vec::as_slice)
}

/// The lines of a set that have words in them, without their times.
pub(crate) fn texts(set: &Value) -> Vec<String> {
    rows(set, "line").iter().map(|line| text_of(&line["value"])).filter(|text| !text.is_empty()).take(MOST_LINES).collect()
}

/// How finely a set is timed: 3 by the word, 2 by the line, 1 not at all, 0 when it holds no words.
pub(crate) fn rank(set: &Value) -> u8 {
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

/// A piece of a line with its own moment: a word, or a syllable of one. `space` is true when a word ends with it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    pub at: i64,
    pub end: i64,
    pub text: String,
    pub space: bool,
}

/// One line on its way to a page. Times are as the source gives them, before any shift.
#[derive(Debug, Default)]
pub(crate) struct Line {
    pub at: i64,
    end: Option<i64>,
    pub text: String,
    pub words: Vec<Piece>,
    /// What a backing voice sings beside this line.
    back: Vec<Piece>,
    /// Who sings: 1 is the lead, 2 and up the other singers. 0 when the source does not say.
    voice: usize,
}

/// A line's words with their times. The source gives each as a span of bytes in the line, both ends included.
/// Text between two of them that has no time of its own is kept: it goes with the word it touches, or is timed
/// across the gap when it stands alone. Spans that do not fit the line are passed over, and the words' own
/// text is used. Empty when nothing in the line is timed.
fn pieces(line: &Value, begin: i64, end: i64) -> Vec<Piece> {
    let whole_line = line["value"].as_str().unwrap_or_default();
    let mut cues: Vec<(&Value, i64)> = rows(line, "cue").iter().filter_map(|cue| Some((cue, whole(&cue["start"])?))).take(MOST_PIECES).collect();
    if cues.is_empty() {
        return Vec::new();
    }
    cues.sort_by_key(|(cue, start)| (whole(&cue["byteStart"]).unwrap_or(0), *start));
    let place = |cue: &Value, name: &str| whole(&cue[name]).and_then(|at| usize::try_from(at).ok());
    // (text, start, end), with no start for text that has no time of its own.
    let spans = || -> Option<Vec<(String, Option<i64>, Option<i64>)>> {
        let (mut parts, mut at) = (Vec::new(), 0);
        for (cue, start) in &cues {
            let (from, to) = (place(cue, "byteStart")?, place(cue, "byteEnd")?.checked_add(1)?);
            if from < at || to <= from {
                return None;
            }
            if from > at {
                parts.push((whole_line.get(at..from)?.to_string(), None, None));
            }
            parts.push((whole_line.get(from..to)?.to_string(), Some(*start), whole(&cue["end"])));
            at = to;
        }
        if at < whole_line.len() {
            parts.push((whole_line.get(at..)?.to_string(), None, None));
        }
        Some(parts)
    };
    let parts = spans().unwrap_or_else(|| {
        let own = |cue: &Value| cue["value"].as_str().unwrap_or_default().to_string();
        // Words that do not make up the line when they are put together had spaces between them.
        let apart = if cues.iter().map(|(cue, _)| own(cue)).collect::<String>() == whole_line { "" } else { " " };
        cues.iter().map(|(cue, start)| (own(cue) + apart, Some(*start), whole(&cue["end"]))).collect()
    });
    // Ends are filled in last: a piece with none lasts until the next one starts.
    let mut out: Vec<(Piece, bool)> = Vec::new();
    let mut before = String::new();
    for (nth, (text, start, stop)) in parts.iter().enumerate() {
        let next = parts[nth + 1..].iter().find_map(|part| part.1);
        let body = text.trim();
        if let Some(start) = *start {
            if text.starts_with(char::is_whitespace) && let Some(last) = out.last_mut() {
                last.0.space = true;
            }
            if !body.is_empty() {
                let piece = Piece { at: start, end: stop.unwrap_or(start), text: std::mem::take(&mut before) + body, space: text.ends_with(char::is_whitespace) };
                out.push((piece, stop.is_some()));
            } else if let Some(last) = out.last_mut() {
                last.0.space = true;
            }
            continue;
        }
        // "Hello" and then ",": it belongs to the word before. " (" and then "ooh": to the word after.
        let mut rest = text.as_str();
        if let Some(last) = out.last_mut() {
            let touching = rest.find(char::is_whitespace).unwrap_or(rest.len());
            last.0.text.push_str(&rest[..touching]);
            rest = &rest[touching..];
            if !rest.is_empty() {
                last.0.space = true;
            }
        }
        if next.is_some() {
            let touching = rest.char_indices().rev().find(|(_, letter)| letter.is_whitespace()).map_or(0, |(at, letter)| at + letter.len_utf8());
            before = rest[touching..].to_string();
            rest = &rest[..touching];
        }
        if !rest.trim().is_empty() {
            let from = out.last().map_or(begin, |(last, _)| last.end);
            out.push((Piece { at: from, end: next.unwrap_or(end).max(from), text: rest.trim().to_string(), space: true }, true));
        }
    }
    for nth in 0..out.len() {
        let next = out.get(nth + 1).map_or(end, |(next, _)| next.at);
        let (piece, ends) = &mut out[nth];
        piece.end = if *ends { piece.end } else { next }.max(piece.at);
    }
    out.into_iter().map(|(piece, _)| piece).collect()
}

/// One timed line of a set by the word. None when nothing says when it starts.
fn cue_line(line: &Value, voice: usize) -> Option<Line> {
    let cues = || rows(line, "cue").iter();
    let at = whole(&line["start"]).or_else(|| cues().filter_map(|cue| whole(&cue["start"])).min())?;
    let end = whole(&line["end"]).or_else(|| cues().filter_map(|cue| whole(&cue["end"])).max()).filter(|end| *end >= at);
    let text = text_of(&line["value"]);
    // A line that was cut is shown whole or not at all: its words would run past the cut.
    let cut = line["value"].as_str().is_some_and(|whole_line| whole_line.trim().chars().count() > LONGEST_LINE);
    let words = if cut { Vec::new() } else { pieces(line, at, end.unwrap_or(at + LAST_LINE)) };
    Some(Line { at, end, text, words, back: Vec::new(), voice })
}

/// The lead's timed lines, in the order they are sung.
pub(crate) fn timed(set: &Value, by_word: bool) -> Vec<Line> {
    let mut lines: Vec<Line> = if by_word {
        let agents = rows(set, "agents");
        let id_of = |role: &[&str]| -> Vec<&str> { agents.iter().filter(|agent| role.contains(&agent["role"].as_str().unwrap_or("main"))).filter_map(|agent| agent["id"].as_str()).collect() };
        let backing = id_of(&["bg"]);
        let singers = [id_of(&["main"]), id_of(&["voice", "group"])].concat();
        let is_backing = |line: &&Value| line["agentId"].as_str().is_some_and(|id| backing.contains(&id));
        let voice = |line: &Value| line["agentId"].as_str().and_then(|id| singers.iter().position(|one| *one == id)).map_or(0, |at| at + 1);
        // Each with the number the source gives it: a backing voice's line has the number of the lead's.
        let mut led: Vec<(Option<i64>, Line)> = rows(set, "cueLine").iter().filter(|line| !is_backing(line)).filter_map(|line| Some((whole(&line["index"]), cue_line(line, voice(line))?))).collect();
        for line in rows(set, "cueLine").iter().filter(is_backing) {
            let Some(sung) = cue_line(line, 0) else { continue };
            let index = whole(&line["index"]);
            match led.iter_mut().find(|(one, lead)| index.is_some() && *one == index && !lead.text.is_empty()) {
                Some((_, lead)) => {
                    if let Some(last) = lead.back.last_mut() {
                        last.space = true;
                    }
                    let room = MOST_PIECES.saturating_sub(lead.back.len());
                    if sung.words.is_empty() && !sung.text.is_empty() {
                        lead.back.push(Piece { at: sung.at, end: sung.end.unwrap_or(sung.at + LAST_LINE), text: sung.text, space: false });
                    } else {
                        lead.back.extend(sung.words.into_iter().take(room));
                    }
                }
                // Where only the backing voice sings, its line stands by itself.
                None => led.push((None, sung)),
            }
        }
        led.into_iter().map(|(_, line)| line).collect()
    } else {
        rows(set, "line").iter().filter_map(|line| Some(Line { at: whole(&line["start"])?, end: whole(&line["end"]), text: text_of(&line["value"]), ..Line::default() })).collect()
    };
    lines.sort_by_key(|line| line.at);
    lines
}

/// Pieces as a page is told them: `[{at, end, text}]`. The text of a piece that ends a word ends with a space.
pub(crate) fn told_pieces(pieces: &[Piece], shift: i64) -> Json {
    let last = pieces.len().saturating_sub(1);
    pieces
        .iter()
        .enumerate()
        .map(|(nth, piece)| {
            let space = if piece.space && nth < last { " " } else { "" };
            json!({"at": (piece.at - shift).max(0), "end": (piece.end - shift).max(0), "text": format!("{}{space}", piece.text)})
        })
        .collect()
}

/// What a page is told of a song's lyrics, from the `structuredLyrics` of Navidrome's answer:
/// `{timing, lang, lines: [{at, end, text}]}`. `timing` is "lines" when each line has its moment, "plain"
/// when the words come with no times, "none" when there are no words. `at` and `end` are milliseconds into
/// the song, and null in plain lyrics. Lines with no words in them are left out: a gap in the singing shows
/// as the time between two lines. `lang` is the language as the source names it, or "".
///
/// A line whose words are timed one by one also has `words`, and one with a backing voice beside it has `back`:
/// both are `[{at, end, text}]`, the pieces in the order they are read. A line sung by another singer than the
/// lead has `voice`, 2 or more. One in another script has `sound`, and `sounds` for its words, where Navidrome has them. One
/// in another language has `english` where it has that, and the whole then has `english_by`.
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
    let (theirs, in_english) = (Theirs::of(all), english::theirs(all));
    let plain = |set: &Value| -> Vec<Json> {
        let mut lines: Vec<Json> = texts(set).into_iter().map(|text| json!({"at": null, "end": null, "text": text})).collect();
        theirs.under_all(&mut lines);
        let meant = in_english.by_place(lines.len());
        lines.iter_mut().zip(meant).for_each(|(row, english)| english::put(row, english));
        lines
    };
    let whole_of = |timing: &str, lines: Vec<Json>| {
        let mut told = json!({"timing": timing, "lang": lang, "lines": lines});
        if english::is_there(&told) {
            told["english_by"] = "theirs".into();
        }
        told
    };
    if rank == 1 {
        return whole_of("plain", plain(set));
    }
    // A set that is ahead of or behind its song says by how much: with more than 0 the words come sooner.
    let shift = whole(&set["offset"]).unwrap_or(0);
    let lines = timed(set, rank == 3);
    let mut told = Vec::new();
    for (place, line) in lines.iter().enumerate() {
        if line.text.is_empty() || told.len() >= MOST_LINES {
            continue;
        }
        // A line with no end of its own lasts until the next one starts.
        let end = line.end.filter(|end| *end >= line.at).or_else(|| lines.get(place + 1).map(|next| next.at)).unwrap_or(line.at + LAST_LINE);
        let mut row = json!({"at": (line.at - shift).max(0), "end": (end - shift).max(0), "text": line.text});
        if !line.words.is_empty() {
            row["words"] = told_pieces(&line.words, shift);
        }
        if !line.back.is_empty() {
            row["back"] = told_pieces(&line.back, shift);
        }
        if line.voice > 1 {
            row["voice"] = line.voice.into();
        }
        theirs.under(&mut row, line.at, shift);
        if let Some(meant) = in_english.beside(line.at) {
            english::put(&mut row, &meant.text);
        }
        told.push(row);
    }
    if told.is_empty() {
        let lines = plain(set);
        return whole_of(if lines.is_empty() { "none" } else { "plain" }, lines);
    }
    whole_of("lines", told)
}

/// A song's words, asked of Navidrome: as `read` tells them. A song Navidrome has no words for is not an
/// error: `timing` is "none".
pub(crate) fn words(server: &Server, id: &str) -> Result<Json, String> {
    server.lyrics(id).map(|sets| read(&sets)).map_err(in_words)
}

/// A song's lyrics for a page: its words, how they sound where they are in another script, and what they mean where they are
/// in another language. What Navidrome does not have of that, Atlas is asked for, both at once.
pub fn page(server: &Server, id: &str) -> Result<Json, String> {
    let mut read = words(server, id)?;
    let as_read = read.clone();
    let meant = thread::scope(|scope| {
        let asked = scope.spawn(|| english::ask(server, id, &as_read));
        sounds::ask(server, &mut read);
        asked.join().unwrap_or_default()
    });
    english::add(&mut read, meant);
    Ok(read)
}

/// The same, with what was saved of it for a time without Navidrome. An Atlas that could not be asked this once takes nothing
/// away: how the lines sound and what they mean is then what it was the last time.
pub fn kept(pages: &Snapshots, server: &Server, id: &str) -> Result<Json, String> {
    let name = format!("lyrics/{id}");
    pages.page(server, &name, || {
        let mut read = page(server, id)?;
        if read.get("no_sound").is_some() || read.get("no_english").is_some() {
            pages.saved(server, &name).into_iter().for_each(|before| fill(&mut read, &before));
        }
        Ok(read)
    })
}

/// Puts what `before` knew under the same lines, where Atlas could not be asked.
fn fill(read: &mut Json, before: &Json) {
    let texts = |read: &Json| -> Vec<Json> { read["lines"].as_array().into_iter().flatten().map(|line| line["text"].clone()).collect() };
    if texts(read) != texts(before) {
        return;
    }
    for (why, is_of) in [("no_sound", ["sound", "sounds"].as_slice()), ("no_english", &["english"])] {
        let is_known = before["lines"].as_array().into_iter().flatten().any(|line| line.get(is_of[0]).is_some());
        if read.get(why).is_none() || !is_known {
            continue;
        }
        for (row, was) in read["lines"].as_array_mut().into_iter().flatten().zip(before["lines"].as_array().into_iter().flatten()) {
            for part in is_of.iter().filter(|part| was.get(**part).is_some()) {
                row[*part] = was[*part].clone();
            }
        }
        if why == "no_english" {
            read["english_by"] = before["english_by"].clone();
        }
        read.as_object_mut().map(|all| all.remove(why));
    }
}

/// The lyrics as they are shown: what `read` told, with what there is to say in place of words, or beside them (`says`), and
/// timed lines as the rows of a list that moves with the song:
///
/// - `from`: when the row comes forward, in milliseconds. It is the one to look at until the next one's `from`. A row before
///   it whose `end` is still to come stays lit with it: two can sing over each other
/// - `end`: when all of it is over, the backing voice too
/// - `other`: true for the singers that stand at the other side
/// - `spoken`: the whole of it for a screen reader, when that is more than its text
/// - `rest`: true for a row that is no line: nobody sings for so long that this is shown
///
/// `sound` of the whole is true when a line has one, and `english` too.
pub fn shown(read: &Json) -> Json {
    let mut told = read.clone();
    told["says"] = match read["timing"].as_str() {
        Some("lines") => "",
        Some("plain") => "These lyrics have no times, so they do not follow the song.",
        _ => "Navidrome has no lyrics for this song.",
    }
    .into();
    if read["lines"].as_array().into_iter().flatten().any(|line| line.get("sound").is_some()) {
        told["sound"] = true.into();
    }
    if english::is_there(read) {
        told["english"] = true.into();
    }
    if read["timing"] != "lines" {
        return told;
    }
    let time = |value: &Json| value.as_i64().unwrap_or(0);
    let mut rows: Vec<Json> = Vec::new();
    // When the lead has sung all of the lines so far.
    let mut over = 0;
    for line in read["lines"].as_array().into_iter().flatten() {
        let at = time(&line["at"]);
        if at - over >= LONG_BREAK {
            rows.push(json!({"at": over, "end": at, "text": "", "rest": true}));
        }
        let mut row = line.clone();
        let pieces = ["words", "back"].iter().flat_map(|part| line[part].as_array().into_iter().flatten());
        let end = pieces.map(|piece| time(&piece["end"])).fold(time(&line["end"]), i64::max);
        row["end"] = end.into();
        if line["voice"].as_u64().is_some_and(|voice| voice > 0 && voice % 2 == 0) {
            row["other"] = true.into();
        }
        if let Some(back) = line["back"].as_array() {
            let sung: String = back.iter().filter_map(|piece| piece["text"].as_str()).collect();
            row["spoken"] = format!("{} ({sung})", line["text"].as_str().unwrap_or("")).into();
        }
        // The gap is the lead's. A backing voice can still sing in its first moments.
        over = over.max(time(&line["end"]));
        rows.push(row);
    }
    let mut before = 0;
    for row in &mut rows {
        let at = time(&row["at"]);
        row["from"] = at.min(before.max(at - COMES_EARLY)).into();
        before = time(&row["end"]);
    }
    told["lines"] = rows.into();
    told
}
