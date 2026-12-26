//! Finding a song by a line of its words.
//!
//! Atlas looks through the lyrics that are in the files (`GET /api/lyrics/search?by=nd&english=1`): as they are written, as
//! they sound in our letters, and, in a list of its own, what they mean in English where that was made. Here the songs it
//! names are fetched from Navidrome, whole, as a queue takes them, and the words that were looked for are marked in the line.
//! A song starts a moment before its line.

use std::ops::Range;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::atlas::Who;
use crate::browse::{self, Json};
use crate::subsonic::Server;

const PATIENCE: Duration = Duration::from_secs(8);
/// How many songs of a list are shown at first, and how many Navidrome is asked for at once.
const FIRST: usize = 6;
const AT_ONCE: usize = 8;
/// How long before the line a song starts, in seconds.
const BEFORE: f64 = 2.0;

/// The songs with these words in them: `{words, why, sung, english}`. `sung` has the ones where they are sung, `english` the
/// ones that mean it in another language; a song is in one of them. Each is `{total, more, songs: [{song, line, sound,
/// english, from}]}`. `line`, `sound` and `english` are cut into pieces, `[[text, whether it is what was looked for], ...]`,
/// and `sound` and `english` are only there when that is what was found. `from` is where the song starts, in seconds. `more`
/// says that there are more than these. With `all`, "sung" or "english", that list comes as long as Atlas has it, and the
/// other one is null. `why` says that nobody could look.
pub fn found(server: &Server, words: &str, all: Option<&str>) -> Json {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let answer = |why: &str, lists: &Value| {
        let list = |name: &str, of: &Value| if all.is_none_or(|all| all == name) { a_list(server, of, &words, all.is_some()) } else { Value::Null };
        json!({"words": words, "why": why, "sung": list("sung", lists), "english": list("english", &lists["english"])})
    };
    match Who::Atlas.asked(server, &format!("/api/lyrics/search?by=nd&english=1&q={}", in_an_address(&words)), PATIENCE) {
        Ok((200, lists)) => answer("", &lists),
        // Too little to look for. The other lists of a search say nothing of it either.
        Ok((400, _)) => answer("", &Value::Null),
        Ok((status, said)) => answer(&Who::Atlas.refused(status, &said), &Value::Null),
        Err(why) => answer(&why, &Value::Null),
    }
}

/// One of the lists, of what Atlas names in it.
fn a_list(server: &Server, of: &Value, words: &str, all: bool) -> Json {
    let mut lines: Vec<&Value> = Vec::new();
    for one in of["results"].as_array().into_iter().flatten() {
        // The same song on two albums is found once.
        let is = |other: &&&Value| ["title", "artist", "line"].iter().all(|name| other[name] == one[name]);
        if !lines.iter().any(|other| is(&other)) {
            lines.push(one);
        }
    }
    let same = of["results"].as_array().map_or(0, Vec::len) - lines.len();
    let total = (of["total"].as_u64().unwrap_or(0) as usize).saturating_sub(same);
    let shown = if all { lines.len() } else { FIRST.min(lines.len()) };
    let mut songs = Vec::new();
    for some in lines[..shown].chunks(AT_ONCE) {
        let whole: Vec<Option<Json>> = thread::scope(|scope| {
            let asked: Vec<_> = some.iter().map(|one| scope.spawn(|| browse::song(server, one["id"].as_str().unwrap_or_default()).ok())).collect();
            asked.into_iter().map(|one| one.join().unwrap_or_default()).collect()
        });
        // One that Navidrome does not have any more is left out.
        songs.extend(some.iter().zip(whole).filter_map(|(one, song)| Some(a_line(one, song?, words))));
    }
    json!({"total": total, "more": lines.len() > shown, "songs": songs})
}

fn a_line(one: &Value, song: Json, words: &str) -> Json {
    let text = |name: &str| one[name].as_str().unwrap_or_default();
    let by = |how: &str| one["how"] == how && !text(how).is_empty();
    let (by_sound, in_english) = (by("sound"), by("english"));
    let line = pieces(text("line"), if by_sound || in_english { "" } else { words }, false);
    let sound = by_sound.then(|| pieces(text("sound"), words, true));
    let english = in_english.then(|| pieces(text("english"), words, false));
    json!({"song": song, "line": line, "sound": sound, "english": english, "from": one["at"].as_f64().map(|at| (at - BEFORE).max(0.0))})
}

/// Text as it can stand in an address after `=`.
fn in_an_address(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect()
}

// ---- What was looked for, in the line

/// The text in pieces: `[text, whether it is what was looked for]`.
fn pieces(text: &str, words: &str, by_sound: bool) -> Json {
    let letters: Vec<char> = text.chars().collect();
    let mut out: Vec<Json> = Vec::new();
    let mut put = |range: Range<usize>, hit: bool| {
        if !range.is_empty() {
            out.push(json!([letters[range].iter().collect::<String>(), hit]));
        }
    };
    let mut at = 0;
    for hit in hits(text, words, by_sound) {
        put(at..hit.start, false);
        at = hit.end;
        put(hit, true);
    }
    put(at..letters.len(), false);
    out.into()
}

/// Where the words stand in the text, counted in letters: all of them in a row, or else each by itself.
fn hits(text: &str, words: &str, by_sound: bool) -> Vec<Range<usize>> {
    // Signs are written without spaces, and a sound is looked for without them.
    let joined = by_sound || words.chars().any(is_a_sign);
    let (line, wanted) = (letters(text, joined, by_sound), letters(words, joined, by_sound));
    let wanted: Vec<char> = wanted.into_iter().map(|(letter, _)| letter).collect();
    let mut found = places(&line, &wanted);
    if found.is_empty() {
        found = wanted.split(|letter| *letter == ' ').flat_map(|word| places(&line, word)).collect();
        found.sort_by_key(|hit| hit.start);
    }
    let mut apart: Vec<Range<usize>> = Vec::new();
    for hit in found {
        match apart.last_mut().filter(|last| hit.start <= last.end) {
            Some(last) => last.end = last.end.max(hit.end),
            None => apart.push(hit),
        }
    }
    apart
}

/// Where a run of letters stands in the line. Where it begins a word it counts more than within one.
fn places(line: &[(char, usize)], wanted: &[char]) -> Vec<Range<usize>> {
    if wanted.is_empty() || line.len() < wanted.len() {
        return Vec::new();
    }
    let is_here = |at: &usize| line[*at..*at + wanted.len()].iter().map(|(letter, _)| letter).eq(wanted);
    let all: Vec<usize> = (0..=line.len() - wanted.len()).filter(is_here).collect();
    let begins = |at: &usize| *at == 0 || line[*at - 1].0 == ' ' || line[*at].1 > line[*at - 1].1 + 1;
    let first: Vec<usize> = all.iter().copied().filter(begins).collect();
    (if first.is_empty() { all } else { first }).into_iter().map(|at| line[at].1..line[at + wanted.len() - 1].1 + 1).collect()
}

/// A Japanese, Chinese or Korean letter.
fn is_a_sign(letter: char) -> bool {
    matches!(letter, '\u{2e80}'..='\u{2fdf}' | '\u{3005}'..='\u{3007}' | '\u{3041}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
}

/// The letters that count, each with its place in the text: small, without accents, one space between words or none. Of a
/// sound a long vowel counts as a short one.
fn letters(text: &str, joined: bool, by_sound: bool) -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = Vec::new();
    for (at, letter) in text.chars().enumerate() {
        if matches!(letter, '‘' | '’' | 'ʼ' | '`' | '\'') {
            continue;
        }
        for small in letter.to_lowercase() {
            let small = bare(small);
            let last = out.last().map(|(letter, _)| *letter);
            if !small.is_alphanumeric() {
                if !joined && !matches!(last, None | Some(' ')) {
                    out.push((' ', at));
                }
            } else if !(by_sound && (last == Some('o') && small == 'u' || last == Some(small) && "aeiou".contains(small))) {
                out.push((small, at));
            }
        }
    }
    if out.last().is_some_and(|(letter, _)| *letter == ' ') {
        out.pop();
    }
    out
}

/// A small letter without its accent. Katakana becomes hiragana.
fn bare(letter: char) -> char {
    match letter {
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
        'ğ' => 'g',
        'ì'..='ï' | 'ī' | 'į' | 'ı' | 'ǐ' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' | 'ǒ' => 'o',
        'ř' => 'r',
        'ś' | 'ş' | 'š' | 'ș' => 's',
        'ţ' | 'ť' | 'ț' => 't',
        'ù'..='ü' | 'ū' | 'ů' | 'ű' | 'ǔ' | 'ǚ' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        'ё' => 'е',
        'ァ'..='ヶ' => char::from_u32(letter as u32 - 0x60).unwrap_or(letter),
        _ => letter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line with what was found in square brackets.
    fn marked(text: &str, words: &str, by_sound: bool) -> String {
        let cut = pieces(text, words, by_sound);
        cut.as_array().unwrap().iter().map(|one| if one[1] == true { format!("[{}]", one[0].as_str().unwrap()) } else { one[0].as_str().unwrap().to_string() }).collect()
    }

    #[test]
    fn what_was_looked_for_is_marked_in_the_line() {
        assert_eq!(marked("Oh, heart of mine", "Heart OF", false), "Oh, [heart of] mine");
        // Signs between the words and apostrophes do not count, and neither do accents.
        assert_eq!(marked("I don’t know, why", "dont know why", false), "I [don’t know, why]");
        assert_eq!(marked("Voilà l'été", "voila lete", false), "[Voilà l'été]");
        // At the start of a word first, and else within one.
        assert_eq!(marked("Sad, sadder, unsad", "sad", false), "[Sad], [sad]der, unsad");
        assert_eq!(marked("Understand", "stand", false), "Under[stand]");
        // Not in a row: each by itself.
        assert_eq!(marked("I love you, my love", "you love", false), "I [love] [you], my [love]");
        assert_eq!(marked("Nothing of it", "else", false), "Nothing of it");
        assert_eq!(marked("Anything", "", false), "Anything");
    }

    #[test]
    fn a_line_in_another_script_is_marked_in_its_signs_or_in_its_sound() {
        assert_eq!(marked("ああ きみの期待", "キミの期", false), "ああ [きみの期]待");
        assert_eq!(marked("kimi no me ni utsuru", "kimi no", true), "[kimi no] me ni utsuru");
        assert_eq!(marked("Tōkyō no yoru", "toukyou", true), "[Tōkyō] no yoru");
        assert_eq!(marked("я люблю тебя", "ЛЮБЛЮ", false), "я [люблю] тебя");
    }

    #[test]
    fn words_are_put_into_an_address() {
        assert_eq!(in_an_address("a b&c=é"), "a%20b%26c%3D%C3%A9");
    }
}
