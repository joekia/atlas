//! The rules of a smart playlist: what the editor shows of them, and what Navidrome is sent.
//!
//! A smart playlist is Navidrome's own. It keeps the rules and fills the playlist again whenever somebody opens it, in
//! any player. Rules are written as JSON there, and `read` and `written` go between that and the rows of the editor. A
//! rule the editor has no row for (made in another program, or by hand) is kept as it is and shown in words.
//!
//! Navidrome can't be asked what a set of rules would find without making a playlist of it. So while rules are changed
//! they are tried here, on the library as Navidrome tells it (`Library`), the way `criteria_sql.go` of Navidrome 0.65
//! does. `tools/nas-navidrome.sh` holds the two against each other on a real one.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::browse::{Json, a_song, in_words};
use crate::days::date;
use crate::playlists::named;
use crate::subsonic::{Playlist, Server, Song, SubsonicError};
use crate::when::plain;

// ---- What a rule can be about

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Words, typed.
    Text,
    /// A name that is in the library, or a part of one.
    Name,
    /// One of the few things there are.
    Pick,
    Number,
    /// Minutes and seconds.
    Length,
    Day,
    Loved,
    List,
}

struct Field {
    /// Navidrome's name for it.
    id: &'static str,
    words: &'static str,
    kind: Kind,
}

const fn about(id: &'static str, words: &'static str, kind: Kind) -> Field {
    Field { id, words, kind }
}

const FIELDS: [(&str, &[Field]); 4] = [
    ("The song", &[
        about("genre", "Genre", Kind::Name),
        about("artist", "Artist", Kind::Name),
        about("album", "Album", Kind::Name),
        about("title", "Title", Kind::Text),
        about("year", "Year", Kind::Number),
        about("bpm", "BPM", Kind::Number),
        about("key", "Key", Kind::Pick),
        about("duration", "Length", Kind::Length),
    ]),
    ("Your listening", &[
        about("loved", "Loved", Kind::Loved),
        about("playcount", "Plays", Kind::Number),
        about("lastplayed", "Last played", Kind::Day),
        about("dateloved", "Loved on", Kind::Day),
        about("albumloved", "Its album is loved", Kind::Loved),
        about("artistloved", "Its artist is loved", Kind::Loved),
    ]),
    ("The library", &[
        about("dateadded", "Added", Kind::Day),
        about("playlist", "Playlist", Kind::List),
        about("releasetype", "Release", Kind::Pick),
    ]),
    ("The file", &[
        about("samplerate", "Sample rate", Kind::Pick),
        about("bitdepth", "Bit depth", Kind::Pick),
        about("filetype", "File type", Kind::Pick),
    ]),
];

/// How a rule goes about it: its name here (Navidrome's in small letters), its words, and what stands behind it.
/// "some" is a few things out of a list or typed, "one" and "two" are numbers, "ago" is a number and a unit.
type Way = (&'static str, &'static str, &'static str);

fn ways(field: &Field) -> &'static [Way] {
    match (field.id, field.kind) {
        (_, Kind::Text) => &[("contains", "contains", "some"), ("notcontains", "doesn't contain", "some"), ("startswith", "starts with", "some"), ("endswith", "ends with", "some")],
        (_, Kind::Name) => &[("is", "is", "some"), ("isnot", "isn't", "some"), ("contains", "contains", "some"), ("notcontains", "doesn't contain", "some")],
        (_, Kind::Pick) => &[("is", "is", "some"), ("isnot", "isn't", "some")],
        ("year", _) => &[("intherange", "from", "two"), ("is", "is", "one"), ("gt", "after", "one"), ("lt", "before", "one")],
        ("bpm", _) => &[("intherange", "from", "two"), ("gt", "over", "one"), ("lt", "under", "one")],
        (_, Kind::Number) => &[("gt", "more than", "one"), ("lt", "fewer than", "one"), ("is", "exactly", "one"), ("intherange", "from", "two")],
        (_, Kind::Length) => &[("lt", "shorter than", "one"), ("gt", "longer than", "one"), ("intherange", "from", "two")],
        (_, Kind::Day) => &[("inthelast", "in the last", "ago"), ("notinthelast", "not in the last", "ago"), ("after", "since", "day"), ("before", "before", "day")],
        (_, Kind::Loved) => &[("yes", "yes", ""), ("no", "no", "")],
        (_, Kind::List) => &[("inplaylist", "is in", "some"), ("notinplaylist", "isn't in", "some")],
    }
}

fn field(id: &str) -> Option<&'static Field> {
    FIELDS.iter().flat_map(|(_, fields)| fields.iter()).find(|field| field.id == id)
}

const UNITS: [(&str, u64); 4] = [("years", 365), ("months", 30), ("weeks", 7), ("days", 1)];

/// The orders a playlist can come in: Navidrome's words for one, and ours. The first is what a new one gets.
const ORDERS: [(&str, &str); 14] = [
    ("random", "Shuffled"),
    ("-dateadded", "Newest in the library first"),
    ("-playcount", "Most played first"),
    ("playcount", "Least played first"),
    ("-lastplayed", "Heard last first"),
    ("lastplayed", "Not heard for longest first"),
    ("-dateloved", "Loved last first"),
    ("sortartist,year,album,discnumber,tracknumber", "By artist"),
    ("album,discnumber,tracknumber", "By album"),
    ("title", "By title"),
    ("-year,album,discnumber,tracknumber", "Newest year first"),
    ("year,album,discnumber,tracknumber", "Oldest year first"),
    ("bpm", "Slow to fast"),
    ("-bpm", "Fast to slow"),
];

/// What the editor offers: `{groups: [{words, fields: [{id, words, ways: [{id, words, takes}]}]}], orders: [{id, words}]}`.
pub fn offered() -> Json {
    let groups: Vec<Json> = FIELDS
        .iter()
        .map(|(words, fields)| {
            let fields: Vec<Json> = fields
                .iter()
                .map(|field| {
                    let ways: Vec<Json> = ways(field).iter().map(|(id, words, takes)| json!({"id": id, "words": words, "takes": takes})).collect();
                    json!({"id": field.id, "words": field.words, "from_list": matches!(field.kind, Kind::Name | Kind::Pick | Kind::List), "ways": ways})
                })
                .collect();
            json!({"words": words, "fields": fields})
        })
        .collect();
    let orders: Vec<Json> = ORDERS.iter().map(|(id, words)| json!({"id": id, "words": words})).collect();
    json!({"groups": groups, "orders": orders})
}

// ---- From Navidrome to the editor

/// Navidrome's rules as the editor has them: `{any, rules, sort, limit, percent, rest}`.
///
/// A rule is `{field, way, values, words}`, all texts, `words` being what stands for each value. One the editor has no
/// row for is `{kept, words}`. `any` is true when one rule that holds is enough. `limit` is a text, empty for no limit.
/// `names` are the playlists by id.
pub fn read(raw: &Value, names: &HashMap<String, String>) -> Json {
    let any = raw["any"].as_array().is_some_and(|rules| !rules.is_empty());
    let mut rules = Vec::new();
    for one in raw[if any { "any" } else { "all" }].as_array().into_iter().flatten() {
        // Navidrome takes several in one pair of brackets as so many rules.
        for (way, what) in one.as_object().into_iter().flatten() {
            let mut only = Map::new();
            only.insert(way.clone(), what.clone());
            let only = Value::Object(only);
            rules.push(match a_row(&only) {
                Some((field, way, values)) => row_told(field, way, values, names),
                None => json!({"kept": only, "words": kept_words(&only, names)}),
            });
        }
    }
    let percent = raw["limit"].as_u64().unwrap_or(0) == 0 && raw["limitPercent"].as_u64().is_some_and(|share| (1..100).contains(&share));
    let limit = if percent { raw["limitPercent"].as_u64() } else { raw["limit"].as_u64().filter(|most| *most > 0) };
    let mut rest = Map::new();
    for what in ["offset", "refreshDelay"] {
        if let Some(value) = raw.get(what) {
            rest.insert(what.to_string(), value.clone());
        }
    }
    json!({"any": any, "rules": rules, "sort": order_of(raw), "limit": limit.map_or(String::new(), |most| most.to_string()), "percent": percent, "rest": rest})
}

fn row_told(field: &Field, way: &str, values: Vec<String>, names: &HashMap<String, String>) -> Json {
    let words: Vec<String> = values.iter().map(|value| value_words(field.id, value, names)).collect();
    json!({"field": field.id, "way": way, "values": values, "words": words})
}

/// The one thing in a rule such as `{"is": {"genre": "Rock"}}`: ("is", "genre", "Rock").
fn taken_apart(rule: &Value) -> Option<(String, String, &Value)> {
    let (way, what) = rule.as_object().filter(|rule| rule.len() == 1)?.iter().next()?;
    let (field, value) = what.as_object().filter(|what| what.len() == 1)?.iter().next()?;
    Some((way.to_lowercase(), field.to_lowercase(), value))
}

/// A rule of Navidrome's as a row of the editor, when there is one for it.
fn a_row(rule: &Value) -> Option<(&'static Field, &'static str, Vec<String>)> {
    if let Some((group, rules)) = rule.as_object().filter(|rule| rule.len() == 1).and_then(|rule| rule.iter().next()).filter(|(_, what)| what.is_array()) {
        // Several values stand in a group of their own: this genre or that one, neither this one nor that.
        let rows: Vec<_> = rules.as_array()?.iter().map(a_row).collect::<Option<_>>()?;
        let (field, way, _) = rows.first()?;
        let not = matches!(*way, "isnot" | "notcontains" | "notinplaylist");
        let (field, way) = (*field, *way);
        let alike = rows.len() > 1 && not == group.eq_ignore_ascii_case("all") && takes(field, way) == "some";
        return (alike && rows.iter().all(|(other, its, values)| other.id == field.id && *its == way && values.len() == 1)).then(|| (field, way, rows.into_iter().flat_map(|(_, _, values)| values).collect()));
    }
    let (way, name, value) = taken_apart(rule)?;
    if matches!(way.as_str(), "inplaylist" | "notinplaylist") {
        let field = field("playlist")?;
        let way = ways(field).iter().find(|(id, ..)| *id == way)?.0;
        return value.as_str().filter(|id| name == "id" && !id.is_empty()).map(|id| (field, way, vec![id.to_string()]));
    }
    let field = field(if name == "albumtype" { "releasetype" } else { &name }).filter(|field| field.kind != Kind::List)?;
    let whole = |value: &Value| value.as_u64().or_else(|| value.as_f64().filter(|n| *n >= 0.0 && n.fract() == 0.0).map(|n| n as u64)).or_else(|| value.as_str()?.trim().parse().ok());
    let shown = |value: &Value| match field.kind {
        Kind::Length => whole(value).map(clock),
        Kind::Number => whole(value).map(|n| n.to_string()),
        _ => None,
    };
    if field.kind == Kind::Loved {
        let on = as_bool(value)?;
        return match way.as_str() {
            "is" => Some((field, if on { "yes" } else { "no" }, Vec::new())),
            "isnot" => Some((field, if on { "no" } else { "yes" }, Vec::new())),
            _ => None,
        };
    }
    // Two pairs of names for the same.
    let way = match (field.kind, way.as_str()) {
        (Kind::Day, "gt") => "after",
        (Kind::Day, "lt") => "before",
        (Kind::Number | Kind::Length, "after") => "gt",
        (Kind::Number | Kind::Length, "before") => "lt",
        (_, way) => way,
    };
    let (way, _, takes) = *ways(field).iter().find(|(id, ..)| *id == way)?;
    let values = match takes {
        "two" => {
            let (low, high) = value.as_array().filter(|both| both.len() == 2).and_then(|both| Some((whole(&both[0])?, whole(&both[1])?)))?;
            if field.id == "year" && low == 1 {
                // How `written` puts "before".
                return Some((field, "lt", vec![(high + 1).to_string()]));
            }
            vec![shown(&json!(low))?, shown(&json!(high))?]
        }
        "one" => vec![shown(value)?],
        "ago" => {
            let days = whole(value).filter(|days| *days > 0)?;
            let (unit, long) = *UNITS.iter().find(|(_, long)| days % long == 0)?;
            vec![(days / long).to_string(), unit.to_string()]
        }
        "day" => {
            let day = value.as_str().and_then(a_day)?;
            vec![day.strip_suffix("-01-01").unwrap_or(day).to_string()]
        }
        _ => vec![match value {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            _ => return None,
        }],
    };
    Some((field, way, values))
}

fn takes(field: &Field, way: &str) -> &'static str {
    ways(field).iter().find(|(id, ..)| *id == way).map_or("", |(_, _, takes)| takes)
}

/// The order in one way of writing it: Navidrome knows several for the same.
fn order_of(raw: &Value) -> String {
    let down = raw["order"].as_str().is_some_and(|order| order.trim().eq_ignore_ascii_case("desc"));
    let parts: Vec<String> = raw["sort"]
        .as_str()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (minus, name) = match part.strip_prefix('-') {
                Some(name) => (true, name),
                None => (false, part.strip_prefix('+').unwrap_or(part)),
            };
            format!("{}{}", if minus != down { "-" } else { "" }, name.trim().to_lowercase())
        })
        .collect();
    let order = parts.join(",");
    match order.as_str() {
        "" => "title".to_string(),
        "-random" => "random".to_string(),
        // The songs of an album were in no order there.
        "album" | "year" | "-year" => ORDERS.iter().find(|(id, _)| id.split(',').next() == Some(&order)).map_or(order.clone(), |(id, _)| id.to_string()),
        "artist" | "sortartist" => "sortartist,year,album,discnumber,tracknumber".to_string(),
        _ => order,
    }
}

/// The words for an order. One that is not offered is told by what it goes by.
fn order_words(order: &str) -> String {
    ORDERS.iter().find(|(id, _)| *id == order).map_or_else(|| format!("By {}", order.replace("-", "").replace(',', ", ")), |(_, words)| words.to_string())
}

/// "3:30", or "3" when it is whole minutes.
fn clock(seconds: u64) -> String {
    if seconds % 60 == 0 { (seconds / 60).to_string() } else { format!("{}:{:02}", seconds / 60, seconds % 60) }
}

/// A day as Navidrome compares them, letter by letter: "2025", "2025-06" or "2025-06-24".
fn a_day(day: &str) -> Option<&str> {
    let parts: Vec<&str> = day.split('-').collect();
    let number = |part: &str, long: usize| (part.len() == long && part.bytes().all(|b| b.is_ascii_digit())).then(|| part.parse::<u32>().ok()).flatten();
    let right = number(parts[0], 4).is_some_and(|year| year >= 1900)
        && parts.get(1).is_none_or(|month| number(month, 2).is_some_and(|month| (1..=12).contains(&month)))
        && parts.get(2).is_none_or(|day| number(day, 2).is_some_and(|day| (1..=31).contains(&day)));
    (right && parts.len() <= 3).then_some(day)
}

fn as_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(on) => Some(*on),
        Value::String(text) => match text.as_str() {
            "1" | "t" | "T" | "TRUE" | "true" | "True" => Some(true),
            "0" | "f" | "F" | "FALSE" | "false" | "False" => Some(false),
            _ => None,
        },
        Value::Number(number) => match number.as_f64() {
            Some(1.0) => Some(true),
            Some(0.0) => Some(false),
            _ => None,
        },
        _ => None,
    }
}

// ---- From the editor to Navidrome

/// What there is to say about one row before it can be sent.
#[derive(Debug, PartialEq)]
enum Row {
    Rule(Value),
    /// Nothing stands in it yet.
    Open,
    Wrong(String),
}

/// A number somebody typed. None when it is empty.
fn a_number(typed: &str, most: u64) -> Option<Result<u64, String>> {
    let typed = typed.trim();
    (!typed.is_empty()).then(|| typed.parse::<u64>().ok().filter(|n| *n <= most).ok_or_else(|| "That isn't a number it can go by.".to_string()))
}

/// A length somebody typed, in seconds: "3", "3:30", "3.5".
fn a_length(typed: &str) -> Option<Result<u64, String>> {
    let typed = typed.trim().replace(',', ".");
    if typed.is_empty() {
        return None;
    }
    let seconds = match typed.split_once(':') {
        Some((minutes, seconds)) => minutes.parse::<u64>().ok().zip(seconds.parse::<u64>().ok().filter(|n| *n < 60 && seconds.len() == 2)).and_then(|(minutes, seconds)| minutes.checked_mul(60)?.checked_add(seconds)),
        None => typed.parse::<f64>().ok().filter(|minutes| minutes.is_finite() && *minutes >= 0.0).map(|minutes| (minutes * 60.0).round() as u64),
    };
    Some(seconds.filter(|seconds| *seconds <= 360_000).ok_or_else(|| "Write the length in minutes, like 3 or 3:30.".to_string()))
}

fn a_rule(row: &Json) -> Row {
    if let Some(kept) = row.get("kept") {
        return Row::Rule(kept.clone());
    }
    let wrong = |why: &str| Row::Wrong(why.to_string());
    let Some(field) = row["field"].as_str().and_then(field) else {
        return wrong("There is no such rule.");
    };
    let Some((way, _, takes)) = ways(field).iter().find(|(id, ..)| row["way"] == *id).copied() else {
        return wrong("There is no such rule.");
    };
    let mut seen = HashSet::new();
    let given: Vec<&str> = row["values"].as_array().into_iter().flatten().filter_map(Json::as_str).map(str::trim).collect();
    let one = |way: &str, value: Value| {
        let mut what = Map::new();
        what.insert(field.id.to_string(), value);
        let mut rule = Map::new();
        rule.insert(way.to_string(), Value::Object(what));
        Value::Object(rule)
    };
    let number = |at: usize| {
        let typed = given.get(at).copied().unwrap_or_default();
        if field.kind == Kind::Length { a_length(typed) } else { a_number(typed, 1_000_000) }
    };
    match takes {
        "some" => {
            let values: Vec<&str> = given.into_iter().filter(|value| !value.is_empty() && seen.insert(*value)).collect();
            if values.iter().any(|value| value.chars().count() > 300) {
                return wrong("That is too long.");
            }
            let mut rules: Vec<Value> = Vec::new();
            for value in values {
                rules.push(match (field.kind, way) {
                    (Kind::List, "inplaylist") => json!({"inPlaylist": {"id": value}}),
                    (Kind::List, _) => json!({"notInPlaylist": {"id": value}}),
                    _ => {
                        let value = match field.id {
                            "samplerate" | "bitdepth" => match value.parse::<u64>() {
                                Ok(number) => json!(number),
                                Err(_) => return wrong("That isn't a number it can go by."),
                            },
                            _ => json!(value),
                        };
                        one(match way { "isnot" => "isNot", "notcontains" => "notContains", "startswith" => "startsWith", "endswith" => "endsWith", way => way }, value)
                    }
                });
            }
            match rules.len() {
                0 => Row::Open,
                1 => Row::Rule(rules.remove(0)),
                // Any of them will do, and none of them may be.
                _ if matches!(way, "isnot" | "notcontains" | "notinplaylist") => Row::Rule(json!({"all": rules})),
                _ => Row::Rule(json!({"any": rules})),
            }
        }
        "one" => match number(0) {
            None => Row::Open,
            Some(Err(why)) => Row::Wrong(why),
            // A song without a year has the year 0 at Navidrome. It is not from before anything.
            Some(Ok(year)) if field.id == "year" && way == "lt" => if year > 1 { Row::Rule(one("inTheRange", json!([1, year - 1]))) } else { wrong("There is nothing before that.") },
            Some(Ok(value)) => Row::Rule(one(way, json!(value))),
        },
        "two" => match (number(0), number(1)) {
            (Some(Err(why)), _) | (_, Some(Err(why))) => Row::Wrong(why),
            (Some(Ok(low)), Some(Ok(high))) => Row::Rule(one("inTheRange", json!([low.min(high), low.max(high)]))),
            _ => Row::Open,
        },
        "ago" => {
            let long = UNITS.iter().find(|(unit, _)| given.get(1) == Some(unit)).map_or(1, |(_, long)| *long);
            match a_number(given.first().copied().unwrap_or_default(), 1000) {
                None => Row::Open,
                Some(Err(why)) => Row::Wrong(why),
                Some(Ok(0)) => wrong("Make that 1 or more."),
                Some(Ok(count)) => Row::Rule(one(if way == "inthelast" { "inTheLast" } else { "notInTheLast" }, json!(count * long))),
            }
        }
        "day" => match given.first().copied().unwrap_or_default() {
            "" => Row::Open,
            day => match a_day(day) {
                // SQLite takes a year alone for a number, and every date is more than any number.
                Some(day) => Row::Rule(one(way, json!(if day.len() == 4 { format!("{day}-01-01") } else { day.to_string() }))),
                None => wrong("Write the day like 2025-06-24, or only 2025-06 or 2025."),
            },
        },
        _ => Row::Rule(one("is", json!(way == "yes"))),
    }
}

/// The rules of the editor as Navidrome takes them, without the rows that are not finished. And those rows: which are
/// still open, and what is wrong with the others.
fn put_together(draft: &Json) -> (Value, Vec<usize>, Vec<(usize, String)>) {
    let (mut rules, mut open, mut wrong) = (Vec::new(), Vec::new(), Vec::new());
    for (at, row) in draft["rules"].as_array().into_iter().flatten().enumerate() {
        match a_rule(row) {
            Row::Rule(rule) => rules.push(rule),
            Row::Open => open.push(at),
            Row::Wrong(why) => wrong.push((at, why)),
        }
    }
    let mut raw = Map::new();
    raw.insert(if draft["any"] == true { "any" } else { "all" }.to_string(), Value::Array(rules));
    raw.insert("sort".to_string(), json!(draft["sort"].as_str().filter(|sort| !sort.is_empty()).unwrap_or("title")));
    match a_number(draft["limit"].as_str().unwrap_or_default(), 1_000_000) {
        Some(Ok(most)) if most > 0 && draft["percent"] == true => {
            raw.insert("limitPercent".to_string(), json!(most.min(100)));
        }
        Some(Ok(most)) if most > 0 => {
            raw.insert("limit".to_string(), json!(most));
        }
        Some(Err(why)) => wrong.push((usize::MAX, why)),
        _ => {}
    }
    for (what, value) in draft["rest"].as_object().into_iter().flatten() {
        if ["offset", "refreshDelay"].contains(&what.as_str()) {
            raw.insert(what.clone(), value.clone());
        }
    }
    (Value::Object(raw), open, wrong)
}

/// The rules of the editor as Navidrome takes them, or what is still in the way, in a sentence.
pub fn written(draft: &Json) -> Result<Value, String> {
    let (raw, open, wrong) = put_together(draft);
    if let Some((at, why)) = wrong.first() {
        return Err(if *at == usize::MAX { "Write how many songs there may be as a number, or leave it empty.".to_string() } else { format!("Rule {}: {why}", at + 1) });
    }
    if let Some(at) = open.first() {
        return Err(format!("Rule {} isn't finished. Fill it in or take it out.", at + 1));
    }
    if !["any", "all"].iter().any(|group| raw[group].as_array().is_some_and(|rules| !rules.is_empty())) {
        return Err("Add a rule first.".to_string());
    }
    Ok(raw)
}

// ---- In words

/// What stands for a value: "192 kHz", "EP", a playlist's name.
fn value_words(field: &str, value: &str, names: &HashMap<String, String>) -> String {
    match field {
        "playlist" => names.get(value).cloned().unwrap_or_else(|| "a playlist that is gone".to_string()),
        "samplerate" => value.parse::<f64>().map_or(value.to_string(), |rate| format!("{} kHz", rate / 1000.0)),
        "bitdepth" => format!("{value}-bit"),
        "filetype" => value.to_uppercase(),
        "releasetype" if value.eq_ignore_ascii_case("ep") => "EP".to_string(),
        "releasetype" => {
            let mut letters = value.chars();
            letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
        }
        _ => value.to_string(),
    }
}

/// "a", "a or b", "a, b or c".
fn one_of(words: &[String]) -> String {
    match words.split_last() {
        Some((last, before)) if !before.is_empty() => format!("{} or {last}", before.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

fn rule_words(rule: &Value, names: &HashMap<String, String>) -> String {
    let Some((field, way, values)) = a_row(rule) else {
        return kept_words(rule, names);
    };
    let words: Vec<String> = values.iter().map(|value| value_words(field.id, value, names)).collect();
    let some = one_of(&words);
    let at = |n: usize| values.get(n).cloned().unwrap_or_default();
    let ago = || {
        let unit = at(1);
        if at(0) == "1" { format!("last {}", unit.trim_end_matches('s')) } else { format!("last {} {unit}", at(0)) }
    };
    let minutes = |n: usize| if at(n).contains(':') { at(n) } else { format!("{} min", at(n)) };
    match (field.id, way) {
        ("playcount", "is") if at(0) == "0" => "Never played".to_string(),
        ("playcount", "lt") if at(0) == "1" => "Never played".to_string(),
        ("playcount", "is") => format!("{} plays", at(0)),
        ("playcount", "gt") if at(0) == "0" => "Played".to_string(),
        ("playcount", "gt") => format!("More than {} plays", at(0)),
        ("playcount", "lt") => format!("Fewer than {} plays", at(0)),
        ("playcount", _) => format!("{} to {} plays", at(0), at(1)),
        ("year", "is") => format!("Year {}", at(0)),
        ("year", "gt") => format!("After {}", at(0)),
        ("year", "lt") => format!("Before {}", at(0)),
        ("year", _) => format!("{} to {}", at(0), at(1)),
        ("bpm", "gt") => format!("Over {} BPM", at(0)),
        ("bpm", "lt") => format!("Under {} BPM", at(0)),
        ("bpm", _) => format!("{} to {} BPM", at(0), at(1)),
        ("duration", "gt") => format!("Longer than {}", minutes(0)),
        ("duration", "lt") => format!("Shorter than {}", minutes(0)),
        ("duration", _) => format!("{} to {}", at(0), minutes(1)),
        ("loved", "yes") => "Loved".to_string(),
        ("loved", _) => "Not loved".to_string(),
        ("albumloved", way) => format!("Its album {} loved", if way == "yes" { "is" } else { "isn't" }),
        ("artistloved", way) => format!("Its artist {} loved", if way == "yes" { "is" } else { "isn't" }),
        ("dateadded" | "lastplayed" | "dateloved", way) => {
            let done = match field.id {
                "dateadded" => "Added",
                "lastplayed" => "Played",
                _ => "Loved",
            };
            match way {
                "inthelast" => format!("{done} in the {}", ago()),
                "notinthelast" => format!("Not {} in the {}", done.to_lowercase(), ago()),
                "after" => format!("{done} since {}", at(0)),
                _ if field.id == "lastplayed" => format!("Last played before {}", at(0)),
                _ => format!("{done} before {}", at(0)),
            }
        }
        ("playlist", way) => format!("{} {some}", if way == "inplaylist" { "In" } else { "Not in" }),
        ("samplerate" | "bitdepth" | "filetype", "is") => some,
        ("samplerate" | "bitdepth" | "filetype", _) => format!("Not {some}"),
        (_, way) => format!("{} {} {some}", field.words, ways(field).iter().find(|(id, ..)| *id == way).map_or("", |(_, words, _)| words)),
    }
}

/// A rule the editor has no row for, as well as it can be told.
fn kept_words(rule: &Value, names: &HashMap<String, String>) -> String {
    let Some((way, what)) = rule.as_object().and_then(|rule| rule.iter().next()) else {
        return "A rule made elsewhere".to_string();
    };
    if let Some(rules) = what.as_array() {
        let words: Vec<String> = rules.iter().map(|rule| rule_words(rule, names)).collect();
        return words.join(if way.eq_ignore_ascii_case("any") { ", or " } else { ", and " });
    }
    let (field, value) = what.as_object().and_then(|what| what.iter().next()).map_or(("", &Value::Null), |(field, value)| (field.as_str(), value));
    let value = match value {
        Value::String(text) => text.clone(),
        Value::Array(both) if both.len() == 2 => format!("{} to {}", both[0], both[1]).replace('"', ""),
        other => other.to_string(),
    };
    let way = match way.to_lowercase().as_str() {
        "is" => "is",
        "isnot" => "isn't",
        "gt" | "after" => "over",
        "lt" | "before" => "under",
        "contains" => "contains",
        "notcontains" => "doesn't contain",
        "startswith" => "starts with",
        "endswith" => "ends with",
        "intherange" => "from",
        "inthelast" => "in the last days:",
        "notinthelast" => "not in the last days:",
        "ismissing" => "missing:",
        "ispresent" => "there:",
        _ => "",
    };
    format!("{field} {way} {value}").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Rules in words for a playlist's page: `{any, parts, order}`.
pub fn told(raw: &Value, names: &HashMap<String, String>) -> Json {
    let draft = read(raw, names);
    let any = draft["any"] == true;
    let parts: Vec<String> = raw[if any { "any" } else { "all" }].as_array().into_iter().flatten().map(|rule| rule_words(rule, names)).collect();
    let order = order_words(draft["sort"].as_str().unwrap_or_default());
    let limit = draft["limit"].as_str().unwrap_or_default();
    let most = match (limit, draft["percent"] == true) {
        ("", _) => String::new(),
        (share, true) => format!(", {share} % of them"),
        ("1", _) => ", 1 song".to_string(),
        (most, _) => format!(", at most {most} songs"),
    };
    json!({"any": any, "parts": parts, "order": format!("{order}{most}")})
}

// ---- The library the rules are tried on

/// One song, with what a rule can ask about it that a `Song` doesn't have.
struct One {
    song: Song,
    artists: Vec<String>,
    genres: Vec<String>,
    keys: Vec<String>,
    types: Vec<String>,
    sort_artist: String,
    seconds: f64,
    /// Written so that a later one is a larger text. Empty when there is none.
    added: String,
    played: String,
    loved: String,
}

/// Every song that can be played, and the albums and artists that are loved.
pub struct Library {
    songs: Vec<One>,
    albums: HashSet<String>,
    artists: HashSet<String>,
}

const AT_ONCE: usize = 500;
/// How many of Navidrome's answers are waited for at the same time.
const SIDE_BY_SIDE: usize = 3;

fn one(song: Song, row: &Value) -> One {
    let tags = |name: &str| row["tags"][name].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>();
    // "2026-12-24T20:36:57.57Z". Navidrome keeps it with a space in the middle, and compares that.
    let when = |name: &str| row[name].as_str().filter(|when| !when.starts_with("0001")).map(|when| when.replacen('T', " ", 1)).unwrap_or_default();
    One {
        artists: row["participants"]["artist"].as_array().into_iter().flatten().filter_map(|who| who["name"].as_str()).map(str::to_string).collect(),
        genres: tags("genre"),
        keys: tags("key"),
        types: tags("releasetype"),
        sort_artist: row["sortArtistName"].as_str().unwrap_or_default().to_lowercase(),
        seconds: row["duration"].as_f64().unwrap_or(0.0),
        added: when("createdAt"),
        played: when("playDate"),
        loved: when("starredAt"),
        song,
    }
}

impl Library {
    pub fn read(server: &Server) -> Result<Library, String> {
        let (first, total) = server.whole_songs(AT_ONCE, 0).map_err(in_words)?;
        let total = total.unwrap_or(first.len() as u64) as usize;
        let mut songs: Vec<One> = first.iter().map(|(song, row)| one(song.clone(), row)).collect();
        let starts: Vec<usize> = (AT_ONCE..total).step_by(AT_ONCE).collect();
        for some in starts.chunks(SIDE_BY_SIDE) {
            let came: Vec<Result<Vec<One>, SubsonicError>> = std::thread::scope(|scope| {
                // Each answer is several megabytes. Only what is needed of it is held on to.
                let asked: Vec<_> = some.iter().map(|from| scope.spawn(move || server.whole_songs(AT_ONCE, *from).map(|(rows, _)| rows.into_iter().map(|(song, row)| one(song, &row)).collect()))).collect();
                asked.into_iter().map(|one| one.join().unwrap_or_else(|_| Err(SubsonicError::BadAnswer("asking for it broke off".into())))).collect()
            });
            for part in came {
                songs.extend(part.map_err(in_words)?);
            }
        }
        let mut seen = HashSet::new();
        songs.retain(|one| seen.insert(one.song.id.clone()));
        let loved = server.starred().map_err(in_words)?;
        Ok(Library { songs, albums: loved.albums.into_iter().map(|album| album.id).collect(), artists: loved.artists.into_iter().map(|artist| artist.id).collect() })
    }
}

/// The library, kept while the editor is in use, so that a change to a rule is answered at once.
#[derive(Default)]
pub struct Shelf {
    kept: Mutex<Option<(String, Instant, Arc<Library>)>>,
    lists: Mutex<HashMap<String, (Instant, Arc<HashSet<String>>)>>,
}

const FRESH: Duration = Duration::from_secs(600);

impl Shelf {
    /// The library. Whoever asks while it is being read waits for that one reading.
    fn library(&self, server: &Server) -> Result<Arc<Library>, String> {
        let who = format!("{}\n{}", server.address(), server.user());
        let mut kept = self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((_, _, library)) = kept.as_ref().filter(|(whose, since, _)| *whose == who && since.elapsed() < FRESH) {
            return Ok(library.clone());
        }
        let library = Arc::new(Library::read(server)?);
        *kept = Some((who, Instant::now(), library.clone()));
        Ok(library)
    }

    /// Lets go of what is kept: somebody opened the editor, and songs may have been played or loved since.
    pub fn forget(&self) {
        *self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        self.lists.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
    }

    /// Reads the library now, so that it is there when the first rule is. When it can't be, the next question says why.
    pub fn warm(&self, server: &Server) {
        let _ = self.library(server);
    }

    fn list(&self, server: &Server, id: &str) -> Result<Arc<HashSet<String>>, String> {
        if let Some((_, songs)) = self.lists.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(id).filter(|(since, _)| since.elapsed() < FRESH) {
            return Ok(songs.clone());
        }
        let songs = match server.playlist_songs(id) {
            Ok(songs) => songs.into_iter().map(|(_, song)| song.id).collect(),
            // It is gone. Nothing is in it.
            Err(SubsonicError::Refused { code: 70, .. }) => HashSet::new(),
            Err(why) => return Err(in_words(why)),
        };
        let songs = Arc::new(songs);
        self.lists.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(id.to_string(), (Instant::now(), songs.clone()));
        Ok(songs)
    }
}

// ---- Trying rules

/// What a rule looks at.
enum Column<'a> {
    Text(&'a str),
    /// None for one that isn't known: no comparison holds for it.
    Number(Option<f64>),
    Bool(bool),
    /// One of them is enough.
    Tags(&'a [String]),
}

struct Trial<'a> {
    library: &'a Library,
    lists: &'a HashMap<String, Arc<HashSet<String>>>,
    /// Seconds since 1970.
    now: i64,
}

impl Trial<'_> {
    fn column<'a>(&self, one: &'a One, field: &str) -> Option<Column<'a>> {
        let song = &one.song;
        Some(match field {
            "title" => Column::Text(&song.title),
            "album" => Column::Text(song.album.as_deref().unwrap_or_default()),
            "filetype" => Column::Text(song.suffix.as_deref().unwrap_or_default()),
            "dateadded" => Column::Text(&one.added),
            "lastplayed" => Column::Text(&one.played),
            "dateloved" => Column::Text(&one.loved),
            "artist" => Column::Tags(&one.artists),
            "genre" => Column::Tags(&one.genres),
            "key" => Column::Tags(&one.keys),
            "releasetype" | "albumtype" => Column::Tags(&one.types),
            "year" => Column::Number(Some(song.year.unwrap_or(0).into())),
            "bpm" => Column::Number(song.bpm.map(f64::from)),
            "playcount" => Column::Number(Some(song.plays as f64)),
            "duration" => Column::Number(Some(one.seconds)),
            "samplerate" => Column::Number(Some(song.sampling_rate.unwrap_or(0).into())),
            "bitdepth" => Column::Number(song.bit_depth.filter(|bits| *bits > 0).map(f64::from)),
            "bitrate" => Column::Number(Some(song.bit_rate.unwrap_or(0).into())),
            "loved" => Column::Bool(song.starred),
            "albumloved" => Column::Bool(song.album_id.as_ref().is_some_and(|id| self.library.albums.contains(id))),
            "artistloved" => Column::Bool(song.artist_id.as_ref().is_some_and(|id| self.library.artists.contains(id))),
            _ => return None,
        })
    }

    /// Whether a song fits a rule, or None when that can't be told here.
    fn fits(&self, one: &One, rule: &Value) -> Option<bool> {
        let (way, what) = rule.as_object().filter(|rule| rule.len() == 1)?.iter().next()?;
        let way = way.to_lowercase();
        if let Some(rules) = what.as_array() {
            return match way.as_str() {
                "all" => self.all(one, rules),
                "any" => self.any(one, rules),
                _ => None,
            };
        }
        let (way, field, value) = taken_apart(rule)?;
        if matches!(way.as_str(), "inplaylist" | "notinplaylist") {
            return Some(self.lists.get(value.as_str().filter(|_| field == "id")?)?.contains(&one.song.id) == (way == "inplaylist"));
        }
        let dated = matches!(field.as_str(), "dateadded" | "lastplayed" | "dateloved");
        let text = || match value {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        };
        let number = |value: &Value| value.as_f64().or_else(|| value.as_str()?.trim().parse().ok());
        match (self.column(one, &field)?, way.as_str()) {
            (Column::Text(when), "inthelast" | "notinthelast") if dated => {
                let days = number(value)? as i64;
                let (year, month, day) = date((self.now - days * 86_400).div_euclid(86_400));
                let recent = !when.is_empty() && *when > *format!("{year:04}-{:02}-{day:02}", month + 1);
                Some(recent == (way == "inthelast"))
            }
            // A number is less than any date there.
            (Column::Text(when), "gt" | "after") if dated => Some(!when.is_empty() && (number(value).is_some() || *when > *value.as_str()?)),
            (Column::Text(when), "lt" | "before") if dated => Some(!when.is_empty() && number(value).is_none() && *when < *value.as_str()?),
            (Column::Text(_), _) if dated => None,
            (Column::Text(held), way) => said_of(held, way, &text()?),
            (Column::Tags(held), "isnot") => {
                let not = text()?;
                Some(!held.contains(&not))
            }
            (Column::Tags(held), "notcontains") => {
                let not = text()?;
                Some(!held.iter().any(|one| like(one, &format!("%{not}%"))))
            }
            (Column::Tags(held), way @ ("is" | "contains" | "startswith" | "endswith")) => {
                let text = text()?;
                Some(held.iter().any(|one| said_of(one, way, &text) == Some(true)))
            }
            (Column::Tags(_), _) => None,
            (Column::Bool(held), "is") => Some(held == as_bool(value)?),
            (Column::Bool(held), "isnot") => Some(held != as_bool(value)?),
            (Column::Bool(_), _) => None,
            (Column::Number(held), "intherange") => {
                let both = value.as_array().filter(|both| both.len() == 2)?;
                let (low, high) = (number(&both[0])?, number(&both[1])?);
                Some(held.is_some_and(|held| low <= held && held <= high))
            }
            (Column::Number(held), way @ ("is" | "isnot" | "gt" | "lt" | "after" | "before")) => {
                let value = number(value)?;
                Some(held.is_some_and(|held| match way {
                    "is" => held == value,
                    "isnot" => held != value,
                    "gt" | "after" => held > value,
                    _ => held < value,
                }))
            }
            (Column::Number(_), _) => None,
        }
    }

    // Every rule is looked at, also once it is clear: one that can't be told here must not hide behind another.
    fn all(&self, one: &One, rules: &[Value]) -> Option<bool> {
        rules.iter().try_fold(true, |so_far, rule| Some(self.fits(one, rule)? && so_far))
    }

    fn any(&self, one: &One, rules: &[Value]) -> Option<bool> {
        rules.iter().try_fold(false, |so_far, rule| Some(self.fits(one, rule)? || so_far))
    }

    /// Two songs in the order that these fields give.
    fn order(&self, by: &[(bool, String)], one: &One, other: &One) -> Ordering {
        for (down, field) in by {
            let which = match (self.column(one, field), self.column(other, field)) {
                _ if field == "random" => shuffled(&one.song.id).cmp(&shuffled(&other.song.id)),
                _ if field == "sortartist" => one.sort_artist.cmp(&other.sort_artist),
                _ if field == "discnumber" => one.song.disc.unwrap_or(0).cmp(&other.song.disc.unwrap_or(0)),
                _ if field == "tracknumber" => one.song.track.unwrap_or(0).cmp(&other.song.track.unwrap_or(0)),
                (Some(Column::Text(one)), Some(Column::Text(other))) => one.cmp(other),
                (Some(Column::Tags(one)), Some(Column::Tags(other))) => one.first().cmp(&other.first()),
                (Some(Column::Number(one)), Some(Column::Number(other))) => one.partial_cmp(&other).unwrap_or(Ordering::Equal),
                (Some(Column::Bool(one)), Some(Column::Bool(other))) => one.cmp(&other),
                _ => Ordering::Equal,
            };
            if which != Ordering::Equal {
                return if *down { which.reverse() } else { which };
            }
        }
        Ordering::Equal
    }
}

/// Whether what somebody asked of a text holds.
fn said_of(held: &str, way: &str, asked: &str) -> Option<bool> {
    Some(match way {
        "is" => held == asked,
        "isnot" => held != asked,
        "contains" => like(held, &format!("%{asked}%")),
        "notcontains" => !like(held, &format!("%{asked}%")),
        "startswith" => like(held, &format!("{asked}%")),
        "endswith" => like(held, &format!("%{asked}")),
        _ => return None,
    })
}

/// SQLite's LIKE: capitals and small letters of the English alphabet are the same, % is any letters and _ is any one.
fn like(text: &str, pattern: &str) -> bool {
    let (text, pattern): (Vec<char>, Vec<char>) = (text.chars().collect(), pattern.chars().collect());
    let (mut at, mut on) = (0, 0);
    // The last % that was met, and how much of the text it stands for so far.
    let mut back: Option<(usize, usize)> = None;
    while at < text.len() {
        if pattern.get(on) == Some(&'%') {
            back = Some((on, at));
            on += 1;
        } else if pattern.get(on).is_some_and(|letter| *letter == '_' || letter.eq_ignore_ascii_case(&text[at])) {
            on += 1;
            at += 1;
        } else if let Some((sign, from)) = back {
            back = Some((sign, from + 1));
            on = sign + 1;
            at = from + 1;
        } else {
            return false;
        }
    }
    pattern[on..].iter().all(|letter| *letter == '%')
}

/// A number that has nothing to do with the song, but is the same each time: the songs on show don't jump about while
/// a rule is changed.
fn shuffled(id: &str) -> u64 {
    let mixed = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3));
    (mixed ^ (mixed >> 31)).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// The playlists that are named in rules.
fn lists_in(rule: &Value, into: &mut HashSet<String>) {
    match rule {
        Value::Array(rules) => rules.iter().for_each(|rule| lists_in(rule, into)),
        Value::Object(rule) => rule.iter().for_each(|(way, what)| {
            if way.to_lowercase().ends_with("inplaylist") {
                into.extend(what["id"].as_str().map(str::to_string));
            } else if what.is_array() {
                lists_in(what, into);
            }
        }),
        _ => {}
    }
}

/// The ids of the songs that rules find, in order, as far as that can be told here. For `tried`, and for the test
/// against a real Navidrome.
pub fn found(server: &Server, shelf: &Shelf, raw: &Value, now: i64) -> Result<Option<Vec<String>>, String> {
    let library = shelf.library(server)?;
    Ok(sift(server, shelf, &library, raw, now)?.map(|songs| songs.into_iter().map(|one| one.song.id.clone()).collect()))
}

fn sift<'a>(server: &Server, shelf: &Shelf, library: &'a Library, raw: &Value, now: i64) -> Result<Option<Vec<&'a One>>, String> {
    let mut wanted = HashSet::new();
    lists_in(&raw["any"], &mut wanted);
    lists_in(&raw["all"], &mut wanted);
    let mut lists = HashMap::new();
    for id in wanted {
        let songs = shelf.list(server, &id)?;
        lists.insert(id, songs);
    }
    let trial = Trial { library, lists: &lists, now };
    let any = raw["any"].as_array().filter(|rules| !rules.is_empty());
    let mut fitting = Vec::new();
    for one in &library.songs {
        let fits = match any {
            Some(rules) => trial.any(one, rules),
            None => trial.all(one, raw["all"].as_array().map_or(&[], Vec::as_slice)),
        };
        match fits {
            Some(true) => fitting.push(one),
            Some(false) => {}
            None => return Ok(None),
        }
    }
    let order = order_of(raw);
    let by: Vec<(bool, String)> = order.split(',').map(|part| part.strip_prefix('-').map_or((false, part.to_string()), |name| (true, name.to_string()))).collect();
    fitting.sort_by(|one, other| trial.order(&by, one, other));
    let most = match (raw["limit"].as_u64().unwrap_or(0), raw["limitPercent"].as_u64().unwrap_or(0)) {
        (0, share @ 1..=100) => (fitting.len() * share as usize / 100).max(1),
        (0, _) => usize::MAX,
        (most, _) => most as usize,
    };
    let from = if raw["limit"].as_u64().unwrap_or(0) > 0 || most != usize::MAX { raw["offset"].as_u64().unwrap_or(0) as usize } else { 0 };
    Ok(Some(fitting.into_iter().skip(from).take(most).collect()))
}

/// How many songs are shown of what rules find.
const SHOWN: usize = 100;

/// A name for a playlist out of its rules, for when somebody gives it none: "Loved, Before 1980".
fn name_of(draft: &Json, raw: &Value) -> String {
    let mut names = HashMap::new();
    for row in draft["rules"].as_array().into_iter().flatten().filter(|row| row["field"] == "playlist") {
        for (id, name) in row["values"].as_array().into_iter().flatten().zip(row["words"].as_array().into_iter().flatten()) {
            names.insert(id.as_str().unwrap_or_default().to_string(), name.as_str().unwrap_or_default().to_string());
        }
    }
    let told = told(raw, &names);
    let parts: Vec<&str> = told["parts"].as_array().into_iter().flatten().filter_map(Json::as_str).collect();
    parts.join(if told["any"] == true { " or " } else { ", " }).chars().take(80).collect::<String>().trim().to_string()
}

/// What the rules of the editor find now: `{count, seconds, songs, open, wrong, why, name}`.
///
/// `songs` are the first hundred, whole. Rows that are not finished are left out, and `open` says which they are.
/// `wrong` is `[{at, why}]`, `at` being null for the number of songs. `count` is null when nothing can be told yet, and
/// `why` says so when the rules are ones only Navidrome can go by. `name` is what it could be called.
pub fn tried(server: &Server, shelf: &Shelf, draft: &Json, now: i64) -> Result<Json, String> {
    let (raw, open, wrong) = put_together(draft);
    let wrong: Vec<Json> = wrong.into_iter().map(|(at, why)| json!({"at": if at == usize::MAX { Json::Null } else { json!(at) }, "why": why})).collect();
    let mut told = json!({"count": null, "seconds": 0, "songs": [], "open": open, "wrong": wrong, "why": "", "name": ""});
    if ["any", "all"].iter().all(|group| raw[group].as_array().is_none_or(Vec::is_empty)) {
        return Ok(told);
    }
    told["name"] = json!(name_of(draft, &raw));
    let library = shelf.library(server)?;
    match sift(server, shelf, &library, &raw, now)? {
        Some(songs) => {
            told["count"] = json!(songs.len());
            told["seconds"] = json!(songs.iter().map(|one| one.seconds).sum::<f64>().round() as u64);
            told["songs"] = songs.iter().take(SHOWN).map(|one| a_song(&one.song)).collect();
        }
        None => told["why"] = json!("One of these rules was made elsewhere and only Navidrome can go by it. Its songs come once you save."),
    }
    Ok(told)
}

/// How many are offered at once.
const OFFERED: usize = 60;

/// What there is for a rule about `about`: `[{value, words, count}]`, with what was typed in it, the ones that begin with
/// it first. `count` is how many songs have it. `but` is a playlist that is left out: the one whose rules these are.
pub fn offers(server: &Server, shelf: &Shelf, about: &str, typed: &str, but: Option<&str>) -> Result<Json, String> {
    let mut all: HashMap<String, (String, u64)> = HashMap::new();
    if about == "playlist" {
        for list in server.playlists().map_err(in_words)?.into_iter().filter(|list| Some(list.id.as_str()) != but) {
            all.insert(list.id, (list.name, list.song_count));
        }
    } else {
        let library = shelf.library(server)?;
        let none = HashMap::new();
        for one in &library.songs {
            let number = |n: Option<u32>| n.filter(|n| *n > 0).map(|n| n.to_string()).into_iter().collect::<Vec<_>>();
            let has: Vec<String> = match about {
                "artist" => one.artists.clone(),
                "genre" => one.genres.clone(),
                "key" => one.keys.clone(),
                "releasetype" => one.types.clone(),
                "album" => one.song.album.clone().into_iter().collect(),
                "filetype" => one.song.suffix.clone().into_iter().collect(),
                "samplerate" => number(one.song.sampling_rate),
                "bitdepth" => number(one.song.bit_depth),
                _ => return Err("There is no list of those.".to_string()),
            };
            for value in has.into_iter().collect::<HashSet<_>>() {
                if !value.is_empty() {
                    let words = || value_words(about, &value, &none);
                    all.entry(value.clone()).or_insert_with(|| (words(), 0)).1 += 1;
                }
            }
        }
    }
    let typed = plain(typed.trim());
    let mut rows: Vec<(bool, String, String, u64)> = all
        .into_iter()
        .filter_map(|(value, (words, count))| {
            let told = plain(&words);
            told.contains(&typed).then(|| (told.starts_with(&typed), value, words, count))
        })
        .collect();
    rows.sort_by(|one, other| other.0.cmp(&one.0).then(other.3.cmp(&one.3)).then_with(|| one.2.cmp(&other.2)));
    Ok(rows.into_iter().take(OFFERED).map(|(_, value, words, count)| json!({"value": value, "words": words, "count": count})).collect())
}

// ---- Opening and saving

fn names_of(lists: &[Playlist]) -> HashMap<String, String> {
    lists.iter().map(|list| (list.id.clone(), list.name.clone())).collect()
}

const GONE: &str = "That playlist isn't there any more.";

fn the_ruled(server: &Server, id: &str) -> Result<crate::subsonic::Ruled, String> {
    match server.ruled(id) {
        Ok(Some(list)) => Ok(list),
        Ok(None) => Err("That one is an ordinary playlist. It has no rules.".to_string()),
        Err(SubsonicError::Refused { code: 70, .. }) => Err(GONE.to_string()),
        Err(why) => Err(in_words(why)),
    }
}

/// A smart playlist for the editor, or with no id what a new one starts from: `{id, name, draft, was, offered}`. `was`
/// are Navidrome's own rules, for `save` to see whether somebody else changed them meanwhile.
pub fn open(server: &Server, id: Option<&str>) -> Result<Json, String> {
    let Some(id) = id else {
        let draft = json!({"any": false, "rules": [], "sort": ORDERS[0].0, "limit": "", "percent": false, "rest": {}});
        return Ok(json!({"id": null, "name": "", "draft": draft, "was": null, "offered": offered()}));
    };
    let list = the_ruled(server, id)?;
    let names = names_of(&server.playlists().map_err(in_words)?);
    let draft = read(&list.rules, &names);
    let mut offered = offered();
    let sort = draft["sort"].as_str().unwrap_or_default();
    if !ORDERS.iter().any(|(id, _)| *id == sort) {
        // The order it has, made elsewhere.
        if let Some(orders) = offered["orders"].as_array_mut() {
            orders.push(json!({"id": sort, "words": order_words(sort)}));
        }
    }
    Ok(json!({"id": id, "name": list.name, "draft": draft, "was": list.rules, "offered": offered}))
}

/// The rules of a playlist in words, for its page, or None when it has none.
pub fn on_page(server: &Server, id: &str, lists: &[Playlist]) -> Option<Json> {
    server.ruled(id).ok().flatten().map(|list| told(&list.rules, &names_of(lists)))
}

/// Saves a smart playlist, or makes one when there is no id: `{id, name}`. Navidrome is asked for its songs right away,
/// so that it is filled when a list of playlists says how many are in it.
pub fn save(server: &Server, id: Option<&str>, name: &str, draft: &Json, was: &Value) -> Result<Json, String> {
    let name = named(name)?;
    let rules = written(draft)?;
    let not_taken = |why: SubsonicError| match why {
        SubsonicError::Http(400 | 422) => "Navidrome didn't take these rules. Nothing was changed.".to_string(),
        SubsonicError::Http(403) => "This playlist is somebody else's. Navidrome doesn't let you change it.".to_string(),
        SubsonicError::Refused { code: 70, .. } => GONE.to_string(),
        why => in_words(why),
    };
    let id = match id {
        None => server.new_ruled(&name, &rules).map_err(not_taken)?,
        Some(id) => {
            let now = the_ruled(server, id)?;
            if now.rules != *was {
                return Err("Its rules were changed from somewhere else meanwhile. Nothing was saved. Go back and open them again.".to_string());
            }
            server.change_ruled(id, &name, &rules, now.from_file).map_err(not_taken)?;
            id.to_string()
        }
    };
    let _ = server.playlist_songs(&id);
    Ok(json!({"id": id, "name": name}))
}
