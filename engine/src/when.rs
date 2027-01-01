//! What is typed to look for something that was listened to: names, dates and times of the day, in any order. "radiohead
//! last summer at night" is one word, a stretch of time and a part of the day.
//!
//! It reads what Atlas's own History page reads, by the same rules (`readQuery` in its `app/js/history.js`, and the cases
//! in its `tests/history_search.js` are here as well), and a few more ways to say when. Whatever was understood is told
//! with where it stands, so that a page can show it and take it for plain words after all. In quotes it always is.

use crate::days::{Zone, date, day, is_real, weekday};

pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
/// The seasons and the month each begins with, counted from 0.
const SEASONS: [(&str, i64); 5] = [("spring", 2), ("summer", 5), ("fall", 8), ("autumn", 8), ("winter", 11)];
/// The parts of a day, in minutes.
const PARTS: [(&str, i64, i64); 4] = [("morning", 5 * 60, 12 * 60), ("afternoon", 12 * 60, 17 * 60), ("evening", 17 * 60, 21 * 60), ("night", 21 * 60, 5 * 60)];

/// What a search asks for. All of it has to be so.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    /// Small, each to be found in the song's names.
    pub words: Vec<String>,
    /// From this time on, and before that one, in seconds since 1970.
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub every: Vec<Every>,
    /// Of each of these, one of the stretches of the day: from this minute on, and before that one, past midnight when
    /// that one is not later.
    pub times: Vec<Vec<(i64, i64)>>,
    pub read: Vec<Read>,
}

/// A day of every year, a month of every year, or a day of every week (0 is Sunday).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Every {
    Day(i64, i64),
    Month(i64),
    Weekday(i64),
}

/// Something that was understood: in words, and from where to where it was typed, counted as a page counts letters. To
/// take it out, it goes from `lead` on: the "in" of "in 2024" goes with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    pub label: String,
    pub lead: usize,
    pub from: usize,
    pub to: usize,
    pub kind: What,
}

/// What was understood: some days, a day of every week, or a time of the day. All three go together, two of one hardly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    Date,
    Weekday,
    Time,
}

impl Asked {
    /// Whether something at this day and minute is at one of the times asked for. The stretch from `from` to `to` is
    /// another matter.
    pub fn is_then(&self, day_of: i64, minute: i64) -> bool {
        self.times.iter().all(|some| some.iter().any(|(from, to)| if from <= to { (*from..*to).contains(&minute) } else { minute >= *from || minute < *to }))
            && self.every.iter().all(|every| match *every {
                Every::Weekday(one) => weekday(day_of) == one,
                Every::Month(month) => date(day_of).1 == month,
                Every::Day(month, of_month) => {
                    let (_, its_month, its_day) = date(day_of);
                    (its_month, its_day) == (month, of_month)
                }
            })
    }
}

/// "9 PM", "9:30 PM".
pub fn clock(minute: i64) -> String {
    let minute = minute.rem_euclid(1440);
    let (hour, rest) = (minute / 60, minute % 60);
    let half = if hour < 12 { "AM" } else { "PM" };
    let hour = if hour % 12 == 0 { 12 } else { hour % 12 };
    if rest == 0 { format!("{hour} {half}") } else { format!("{hour}:{rest:02} {half}") }
}

/// "Dec 9".
pub fn short(one: i64) -> String {
    let (_, month, of_month) = date(one);
    format!("{} {of_month}", &MONTHS[month as usize][..3])
}

/// Letters small, and without their accents: "Björk" is found by "bjork".
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars().flat_map(char::to_lowercase) {
        let without = match letter {
            'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' => "a",
            'æ' => "ae",
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
            'ď' | 'đ' | 'ð' => "d",
            'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
            'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
            'ł' | 'ĺ' | 'ļ' | 'ľ' => "l",
            'ñ' | 'ń' | 'ņ' | 'ň' => "n",
            'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ǒ' => "o",
            'œ' => "oe",
            'ŕ' | 'ř' => "r",
            'ß' => "ss",
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
            'ţ' | 'ť' | 'ț' => "t",
            'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
            'ý' | 'ÿ' => "y",
            'ź' | 'ż' | 'ž' => "z",
            '\u{300}'..='\u{36f}' => "",
            // The marks a phone or a tag writes in place of the plain ones.
            '‘' | '’' | 'ʼ' => "'",
            '“' | '”' => "\"",
            '‐'..='―' => "-",
            _ => {
                out.push(letter);
                continue;
            }
        };
        out.push_str(without);
    }
    out
}

struct Token {
    /// As it was typed, without its quotes.
    text: String,
    /// Small, or nothing when it is in quotes.
    low: String,
    quoted: bool,
    from: usize,
    to: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Word,
    Date,
    Time,
}

#[derive(Clone)]
struct Item {
    kind: Kind,
    /// A word as it was typed.
    text: String,
    quoted: bool,
    from: Option<i64>,
    to: Option<i64>,
    every: Option<Every>,
    /// The minute of the day a time names.
    at: Option<i64>,
    win: Vec<(i64, i64)>,
    label: String,
    /// Where it stands, and where the small words before it begin.
    lead: usize,
    a: usize,
    b: usize,
    joined: bool,
}

impl Item {
    fn new(kind: Kind, label: String) -> Item {
        Item { kind, text: String::new(), quoted: false, from: None, to: None, every: None, at: None, win: Vec::new(), label, lead: 0, a: 0, b: 0, joined: false }
    }

    fn is_dated(&self) -> bool {
        self.from.is_some() && self.to.is_some()
    }

    /// A date with no year: a day or a month of every year.
    fn has_no_year(&self) -> bool {
        matches!(self.every, Some(Every::Day(..) | Every::Month(_)))
    }
}

/// A time as it was typed: the minute, whether it names a whole hour, and whether it may be either half of the day.
struct Clock {
    at: i64,
    hour: bool,
    either: bool,
}

struct Reader<'a> {
    tokens: Vec<Token>,
    zone: &'a Zone,
    /// The day it is.
    today: i64,
    /// The first and the last year there are listens for.
    years: (i64, i64),
}

/// Reads what was typed, as of `now`. `years` are the first and the last year there are listens for: another number is
/// a word.
pub fn read(typed: &str, now: i64, zone: &Zone, years: (i64, i64)) -> Asked {
    let reader = Reader { tokens: tokens(typed), zone, today: zone.of(now).0, years };
    let mut items = Vec::new();
    let mut at = 0;
    while at < reader.tokens.len() {
        let token = &reader.tokens[at];
        let hit = if token.quoted { None } else { reader.date_at(at).or_else(|| reader.time_at(at)) };
        let taken = hit.as_ref().map_or(1, |(taken, _)| *taken);
        let mut item = hit.map_or_else(|| Item { text: token.text.clone(), quoted: token.quoted, ..Item::new(Kind::Word, String::new()) }, |(_, item)| item);
        (item.lead, item.a, item.b) = (token.from, token.from, reader.tokens[at + taken - 1].to);
        items.push(item);
        at += taken;
    }
    let mut asked = Asked::default();
    for item in reader.joined(items) {
        if item.kind == Kind::Word {
            let word = plain(&item.text).trim().to_string();
            if !word.is_empty() {
                asked.words.push(word);
            }
            continue;
        }
        let kind = match (item.kind, item.every) {
            (Kind::Time, _) => What::Time,
            (_, Some(Every::Weekday(_))) => What::Weekday,
            _ => What::Date,
        };
        asked.read.push(Read { label: item.label, lead: item.lead, from: item.a, to: item.b, kind });
        if item.kind == Kind::Time {
            asked.times.push(item.win);
        } else if let Some(every) = item.every {
            asked.every.push(every);
        } else {
            asked.from = asked.from.max(item.from);
            asked.to = match (asked.to, item.to) {
                (Some(one), Some(other)) => Some(one.min(other)),
                (one, other) => one.or(other),
            };
        }
    }
    asked
}

/// The words, and what is in quotes as one. Where they stand is counted in the units a page's own text has.
fn tokens(typed: &str) -> Vec<Token> {
    let mut all = Vec::new();
    let mut letters = typed.chars().peekable();
    let mut place = 0;
    while let Some(&letter) = letters.peek() {
        let from = place;
        let mut text = String::new();
        let quoted = letter == '"';
        if quoted {
            letters.next();
            place += 1;
            for letter in letters.by_ref() {
                place += letter.len_utf16();
                if letter == '"' {
                    break;
                }
                text.push(letter);
            }
        } else {
            while let Some(&letter) = letters.peek().filter(|letter| !letter.is_whitespace() && !matches!(letter, '"' | ',')) {
                letters.next();
                place += letter.len_utf16();
                text.push(letter);
            }
            if text.is_empty() {
                letters.next();
                place += letter.len_utf16();
                continue;
            }
        }
        let low = if quoted { String::new() } else { text.to_lowercase() };
        all.push(Token { text, low, quoted, from, to: place });
    }
    all
}

/// A number of so many digits.
fn number(text: &str, digits: std::ops::RangeInclusive<usize>) -> Option<i64> {
    (digits.contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())).then(|| text.parse().ok()).flatten()
}

/// The day of a month, or its last one when it is not that long: there is no February 29 in most years.
fn this_day_in(year: i64, month: i64, of_month: i64) -> i64 {
    day(year, month, of_month).min(day(year, month + 1, 0))
}

/// "9", "9th".
fn a_day(text: &str) -> Option<i64> {
    let bare = ["st", "nd", "rd", "th"].iter().find_map(|end| text.strip_suffix(end)).unwrap_or(text);
    number(bare, 1..=2).filter(|day| (1..=31).contains(day))
}

fn a_year(text: &str) -> Option<i64> {
    number(text, 4..=4).filter(|year| (1900..2100).contains(year))
}

/// "december", and unless it has to be whole "dec" and "sept".
fn a_month(text: &str, whole: bool) -> Option<i64> {
    MONTHS.iter().position(|name| {
        let name = name.to_lowercase();
        name == text || (!whole && (name[..3] == *text || (text == "sept" && name == "september")))
    }).map(|at| at as i64)
}

/// "lead vocals" as it stands at the start of a line.
pub(crate) fn capital(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// "On its way" as it stands inside a sentence.
pub(crate) fn small(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| first.to_lowercase().chain(letters).collect())
}

/// "9", "9:30", "21:30", with "am", "pm" or nothing after it.
fn a_clock(text: &str, half: &str) -> Option<Clock> {
    let (hour, minute) = match text.split_once(':') {
        Some((hour, minute)) => (hour, Some(number(minute, 2..=2).filter(|minute| *minute < 60)?)),
        None => (text, None),
    };
    let mut hour = number(hour, 1..=2)?;
    if !half.is_empty() {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + if half == "pm" { 12 } else { 0 };
    } else if minute.is_none() || hour > 23 {
        // A bare number is not a time.
        return None;
    }
    Some(Clock { at: hour * 60 + minute.unwrap_or(0), hour: minute.is_none(), either: half.is_empty() && (1..=12).contains(&hour) })
}

/// "9pm" as "9" and "pm".
fn halves(text: &str) -> (&str, &str) {
    ["am", "pm"].iter().find_map(|half| text.strip_suffix(half).map(|time| (time, *half))).unwrap_or((text, ""))
}

fn stretch(from: i64, to: i64) -> Item {
    Item { win: vec![(from, to)], ..Item::new(Kind::Time, format!("{} – {}", clock(from), clock(to))) }
}

/// The first hour of "9 to 11pm" and of "10 to 2am", where only the second says which half of the day it is in: the same
/// half, unless it would come after the second one there.
fn before(hour: i64, end: i64) -> i64 {
    if hour < end { hour } else { (hour + 720) % 1440 }
}

/// A whole hour is that hour. A minute is ten minutes either side of it.
fn point(clock_: &Clock) -> Item {
    let at = clock_.at;
    if clock_.hour {
        return Item { at: Some(at), win: vec![(at, (at + 60) % 1440)], ..stretch(at, at + 60) };
    }
    let near = |at: i64| ((at + 1430) % 1440, (at + 11) % 1440);
    if clock_.either {
        let label = format!("Around {}, AM or PM", clock(at).trim_end_matches(" AM").trim_end_matches(" PM"));
        return Item { at: Some(at), win: vec![near(at), near((at + 720) % 1440)], ..Item::new(Kind::Time, label) };
    }
    Item { at: Some(at), win: vec![near(at)], ..Item::new(Kind::Time, format!("Around {}", clock(at))) }
}

impl Reader<'_> {
    fn low(&self, at: usize) -> &str {
        self.tokens.get(at).map_or("", |token| &token.low)
    }

    /// From the start of one day to the end of another.
    fn days(&self, first: i64, last: i64, label: String) -> Item {
        Item { from: Some(self.zone.starts(first)), to: Some(self.zone.starts(last + 1)), ..Item::new(Kind::Date, label) }
    }

    fn one_day(&self, one: i64, before: &str) -> Item {
        self.days(one, one, format!("{before}{}, {}", short(one), date(one).0))
    }

    fn one_month(&self, year: i64, month: i64, before: &str) -> Item {
        let (first, last) = (day(year, month, 1), day(year, month + 1, 0));
        let (year, month, _) = date(first);
        self.days(first, last, format!("{before}{} {year}", MONTHS[month as usize]))
    }

    fn one_year(&self, year: i64, before: &str) -> Item {
        self.days(day(year, 0, 1), day(year, 11, 31), format!("{before}{year}"))
    }

    /// Two days, with their years when those differ or are not this one.
    fn both(&self, first: i64, last: i64) -> String {
        let (one, other, now) = (date(first).0, date(last).0, date(self.today).0);
        if one != other {
            format!("{}, {one} – {}, {other}", short(first), short(last))
        } else if one != now {
            format!("{} – {}, {one}", short(first), short(last))
        } else {
            format!("{} – {}", short(first), short(last))
        }
    }

    /// The season that begins in a year.
    fn season(&self, year: i64, month: i64, before: &str) -> Item {
        let (first, last) = (day(year, month, 1), day(year, month + 3, 0));
        let ((from, one, _), (to, other, _)) = (date(first), date(last));
        let (one, other) = (&MONTHS[one as usize][..3], &MONTHS[other as usize][..3]);
        let label = if from == to { format!("{before} · {one} – {other} {to}") } else { format!("{before} · {one} {from} – {other} {to}") };
        self.days(first, last, label)
    }

    fn every(every: Every) -> Item {
        let label = match every {
            Every::Day(month, of_month) => format!("{} {of_month}, every year", &MONTHS[month as usize][..3]),
            Every::Month(month) => format!("{}, every year", MONTHS[month as usize]),
            Every::Weekday(one) => format!("{}s", DAYS[one as usize]),
        };
        Item { every: Some(every), ..Item::new(Kind::Date, label) }
    }

    /// The date that begins at this word: how many words it takes, and what it is.
    fn date_at(&self, at: usize) -> Option<(usize, Item)> {
        let (one, two, three) = (self.low(at), self.low(at + 1), self.low(at + 2));
        let (year, month, of_month) = date(self.today);
        // 2024-12-09, 2024-12
        let dashed: Vec<&str> = one.split('-').collect();
        if let [its_year, its_month, rest @ ..] = &dashed[..]
            && let (Some(its_year), Some(its_month)) = (number(its_year, 4..=4), number(its_month, 1..=2))
            && rest.len() < 2
        {
            let its_month = Some(its_month - 1).filter(|month| (0..12).contains(month))?;
            let Some(its_day) = rest.first() else { return Some((1, self.one_month(its_year, its_month, ""))) };
            if let Some(its_day) = number(its_day, 1..=2) {
                return is_real(its_year, its_month, its_day).then(|| (1, self.one_day(day(its_year, its_month, its_day), "")));
            }
        }
        // 12/9, 12/9/2024: the month first.
        let slashed: Vec<&str> = one.split('/').collect();
        if let [its_month, its_day, rest @ ..] = &slashed[..]
            && let (Some(its_month), Some(its_day)) = (number(its_month, 1..=2), number(its_day, 1..=2))
            && rest.len() < 2
        {
            let its_year = match rest.first() {
                Some(text) => Some(number(text, 2..=2).map(|short| short + 2000).or_else(|| number(text, 4..=4))?),
                None => None,
            };
            let its_month = its_month - 1;
            if !(0..12).contains(&its_month) || !is_real(its_year.unwrap_or(2024), its_month, its_day) {
                return None;
            }
            return Some((1, its_year.map_or_else(|| Reader::every(Every::Day(its_month, its_day)), |its_year| self.one_day(day(its_year, its_month, its_day), ""))));
        }
        match one {
            "today" => return Some((1, self.one_day(self.today, "Today · "))),
            "yesterday" => return Some((1, self.one_day(self.today - 1, "Yesterday · "))),
            // "the last 7 days", "the summer of 2024"
            "the" if matches!(two, "last" | "past") || SEASONS.iter().any(|(name, _)| *name == two) => return self.date_at(at + 1).map(|(taken, item)| (taken + 1, item)),
            "last" | "past" if number(two, 1..=3).is_some_and(|many| many > 0) => {
                let many = number(two, 1..=3)?;
                let unit = three.strip_suffix('s').unwrap_or(three);
                let first = match unit {
                    "day" => self.today - many + 1,
                    "week" => self.today - many * 7 + 1,
                    "month" => this_day_in(year, month - many, of_month) + 1,
                    "year" => this_day_in(year - many, month, of_month) + 1,
                    _ => return None,
                };
                let label = format!("Last {many} {unit}{} · {}", if many == 1 { "" } else { "s" }, self.both(first, self.today));
                return Some((3, self.days(first, self.today, label)));
            }
            // The seven days that end today, and not the week on the calendar.
            "past" => {
                let first = match two {
                    "week" => self.today - 6,
                    "month" => this_day_in(year, month - 1, of_month) + 1,
                    "year" => this_day_in(year - 1, month, of_month) + 1,
                    _ => return None,
                };
                return Some((2, self.days(first, self.today, format!("Past {two} · {}", self.both(first, self.today)))));
            }
            "last" | "this" => return self.beside(one == "last", two).map(|item| (2, item)),
            _ => {}
        }
        // summer 2024, summer of 2024
        if let Some((name, begins)) = SEASONS.iter().find(|(name, _)| *name == one) {
            let (its_year, taken) = if two == "of" { (a_year(three), 3) } else { (a_year(two), 2) };
            return its_year.map(|its_year| (taken, self.season(its_year, *begins, &format!("{} {its_year}", capital(name)))));
        }
        // dec 9 2024, dec 9, dec 2024, december
        if let Some(its_month) = a_month(one, false) {
            if let Some(its_day) = a_day(two).filter(|its_day| is_real(2024, its_month, *its_day)) {
                return Some(match a_year(three).filter(|its_year| is_real(*its_year, its_month, its_day)) {
                    Some(its_year) => (3, self.one_day(day(its_year, its_month, its_day), "")),
                    None => (2, Reader::every(Every::Day(its_month, its_day))),
                });
            }
            if let Some(its_year) = a_year(two) {
                return Some((2, self.one_month(its_year, its_month, "")));
            }
            return a_month(one, true).map(|its_month| (1, Reader::every(Every::Month(its_month))));
        }
        // 9 dec, 9 dec 2024
        if let Some((its_day, its_month)) = a_day(one).zip(a_month(two, false)).filter(|(its_day, its_month)| is_real(2024, *its_month, *its_day)) {
            return Some(match a_year(three).filter(|its_year| is_real(*its_year, its_month, its_day)) {
                Some(its_year) => (3, self.one_day(day(its_year, its_month, its_day), "")),
                None => (2, Reader::every(Every::Day(its_month, its_day))),
            });
        }
        if let Some(one) = DAYS.iter().position(|name| name.to_lowercase() == one) {
            return Some((1, Reader::every(Every::Weekday(one as i64))));
        }
        a_year(one).filter(|one| (self.years.0..=self.years.1).contains(one)).map(|one| (1, self.one_year(one, "")))
    }

    /// "last week", "this month", "last friday", "last december", "last summer", "last night", "this morning".
    fn beside(&self, last: bool, what: &str) -> Option<Item> {
        let (year, month, _) = date(self.today);
        let on = weekday(self.today);
        let back = i64::from(last);
        let before = format!("{} {} · ", if last { "Last" } else { "This" }, if DAYS.iter().any(|name| name.to_lowercase() == what) { capital(what) } else { what.to_string() });
        match what {
            // Sunday to Saturday, as on the calendar.
            "week" => {
                let first = self.today - on - back * 7;
                return Some(self.days(first, first + 6, format!("{before}{}", self.both(first, first + 6))));
            }
            "month" => return Some(self.one_month(year, month - back, &before)),
            "year" => return Some(self.one_year(year - back, &before)),
            "weekend" => {
                let saturday = self.today - (on + 1) % 7;
                let first = match (last, matches!(on, 0 | 6)) {
                    (true, true) => saturday - 7,
                    (true, false) | (false, true) => saturday,
                    (false, false) => saturday + 7,
                };
                return Some(self.days(first, first + 1, format!("{before}{}", self.both(first, first + 1))));
            }
            // From six in the evening to six in the morning.
            "night" if last => {
                let (from, to) = (self.zone.at(self.today - 1, 18 * 60), self.zone.at(self.today, 6 * 60));
                return Some(Item { from: Some(from), to: Some(to), ..Item::new(Kind::Date, format!("{before}{}", short(self.today - 1))) });
            }
            _ => {}
        }
        // The last one that is over, and the one of this year.
        if let Some(its_month) = a_month(what, false) {
            return Some(self.one_month(year - i64::from(last && its_month >= month), its_month, ""));
        }
        if let Some((_, from, to)) = PARTS.iter().find(|(name, _, _)| *name == what && *name != "night" && !last) {
            let item = Item::new(Kind::Date, format!("{before}{}", short(self.today)));
            return Some(Item { from: Some(self.zone.at(self.today, *from)), to: Some(self.zone.at(self.today, *to)), ..item });
        }
        if let Some((_, begins)) = SEASONS.iter().find(|(name, _)| *name == what) {
            let name = before.trim_end_matches(" · ");
            // The one it is in now, when it is in one. A winter begins the year before.
            let now = [year, year - 1].into_iter().find(|year| (day(*year, *begins, 1)..day(*year, begins + 3, 1)).contains(&self.today));
            let its_year = match (last, now) {
                (false, now) => now.unwrap_or(year),
                (true, Some(now)) => now - 1,
                (true, None) => if day(year, begins + 3, 1) <= self.today { year } else { year - 1 },
            };
            return Some(self.season(its_year, *begins, name));
        }
        // The last one before today.
        let wanted = DAYS.iter().position(|name| name.to_lowercase() == what).filter(|_| last)? as i64;
        Some(self.one_day(self.today - ((on - wanted + 6).rem_euclid(7) + 1), &before))
    }

    /// The time of the day that begins at this word.
    fn time_at(&self, at: usize) -> Option<(usize, Item)> {
        let (one, two, three) = (self.low(at), self.low(at + 1), self.low(at + 2));
        // "at night", "in the morning"
        let part = match (one, two) {
            ("at", "night") => Some((2, "night")),
            ("in", "the") if three != "night" => Some((3, three)),
            _ => None,
        };
        if let Some((taken, part)) = part
            && let Some((name, from, to)) = PARTS.iter().find(|(name, _, _)| *name == part)
        {
            let said = if *name == "night" { "At night".to_string() } else { format!("In the {name}") };
            return Some((taken, Item { win: vec![(*from, *to)], ..Item::new(Kind::Time, format!("{said} · {} – {}", clock(*from), clock(*to))) }));
        }
        // 9-11pm, 21:00-23:30
        if let Some((from, to)) = one.split_once(['-', '–']) {
            let ((from, its_half), (to, half)) = (halves(from), halves(to));
            if !half.is_empty() || (from.contains(':') && to.contains(':')) {
                let said = !its_half.is_empty() || half.is_empty();
                if let Some((from, to)) = a_clock(from, if said { its_half } else { half }).zip(a_clock(to, half)) {
                    return Some((1, stretch(if said { from.at } else { before(from.at, to.at) }, to.at)));
                }
            }
        }
        let (time, half) = halves(one);
        if !half.is_empty() {
            return a_clock(time, half).map(|clock| (1, point(&clock)));
        }
        if matches!(two, "am" | "pm")
            && let Some(clock) = a_clock(one, two)
        {
            return Some((2, point(&clock)));
        }
        a_clock(one, "").map(|clock| (1, point(&clock)))
    }

    /// A date with no year, in this one.
    fn in_year(&self, item: &Item, year: i64) -> Option<Item> {
        match item.every? {
            Every::Day(month, of_month) => Some(self.one_day(this_day_in(year, month, of_month), "")),
            Every::Month(month) => Some(self.one_month(year, month, "")),
            Every::Weekday(_) => None,
        }
    }

    fn year_of(&self, item: &Item) -> i64 {
        date(self.zone.of(item.from.unwrap_or_default()).0).0
    }

    /// A date with its year. One without is its latest that isn't after today.
    fn pinned(&self, item: &Item) -> Option<Item> {
        if item.is_dated() {
            return Some(item.clone());
        }
        if let Some(Every::Weekday(one)) = item.every {
            return Some(self.one_day(self.today - (weekday(self.today) - one).rem_euclid(7), ""));
        }
        let year = date(self.today).0;
        self.in_year(item, year).filter(|one| one.from <= Some(self.zone.starts(self.today))).or_else(|| self.in_year(item, year - 1))
    }

    /// "dec 1 to dec 9", "nov 2024 to jan": a side with no year takes it from the other.
    fn between(&self, one: &Item, other: &Item) -> Option<Item> {
        let fits = |item: &Item| item.is_dated() || item.has_no_year();
        if !fits(one) || !fits(other) {
            return None;
        }
        let mut first = match (one.is_dated(), other.is_dated()) {
            (true, _) => one.clone(),
            (false, true) => self.in_year(one, self.year_of(other))?,
            (false, false) => self.pinned(one)?,
        };
        if !one.is_dated() && other.is_dated() && first.from >= other.to {
            first = self.in_year(one, self.year_of(other) - 1)?;
        }
        let mut last = if other.is_dated() { other.clone() } else { self.in_year(other, self.year_of(&first))? };
        if last.to <= first.from {
            if other.is_dated() {
                return None;
            }
            last = self.in_year(other, self.year_of(&first) + 1)?;
        }
        Some(Item { from: first.from, to: last.to, ..Item::new(Kind::Date, format!("{} – {}", first.label, last.label)) })
    }

    /// Takes the small words between dates and times into them: "since june", "9 to 11pm".
    fn joined(&self, items: Vec<Item>) -> Vec<Item> {
        let mut out: Vec<Item> = Vec::new();
        let mut at = 0;
        // Where the small words begin that were just left out.
        let mut lead = None;
        while at < items.len() {
            let mut item = items[at].clone();
            item.lead = lead.take().unwrap_or(item.lead);
            at += 1;
            let word = if item.kind == Kind::Word && !item.quoted { item.text.to_lowercase() } else { String::new() };
            let next = items.get(at).filter(|next| next.kind != Kind::Word);
            let Some(next) = next.filter(|_| !word.is_empty()) else {
                out.push(item);
                continue;
            };
            match word.as_str() {
                "on" | "at" | "in" | "around" | "from" | "during" => {
                    lead = Some(item.lead);
                    continue;
                }
                "since" | "after" | "before" | "until" => {
                    let early = matches!(word.as_str(), "before" | "until");
                    if next.kind == Kind::Date {
                        if let Some(pin) = self.pinned(next) {
                            let (from, to) = match word.as_str() {
                                "before" => (None, pin.from),
                                "until" => (None, pin.to),
                                "after" => (pin.to, None),
                                _ => (pin.from, None),
                            };
                            out.push(Item { from, to, lead: item.lead, a: item.a, b: next.b, ..Item::new(Kind::Date, format!("{} {}", capital(&word), pin.label)) });
                            at += 1;
                            continue;
                        }
                    } else if let Some(time) = next.at {
                        // Midnight is the end of a day here, and not its beginning.
                        let all = if early { stretch(0, if time == 0 { 1440 } else { time }) } else { stretch(time, 1440) };
                        out.push(Item { lead: item.lead, a: item.a, b: next.b, label: format!("{} {}", if early { "Before" } else { "After" }, clock(time)), ..all });
                        at += 1;
                        continue;
                    }
                }
                "to" | "through" | "-" | "–" => {
                    if let Some(before) = out.last().filter(|before| !before.joined) {
                        // "9 to 11pm": only the second says which half of the day it is.
                        let hour = number(&before.text, 1..=2).filter(|hour| before.kind == Kind::Word && !before.quoted && !before.text.starts_with('0') && (1..=12).contains(hour));
                        let both = match (hour, next.at) {
                            (Some(hour), Some(time)) => Some(stretch(self::before(hour % 12 * 60 + if time >= 720 { 720 } else { 0 }, time), time)),
                            _ if before.kind != next.kind => None,
                            _ if before.kind == Kind::Date => self.between(before, next),
                            _ => before.at.zip(next.at).map(|(from, to)| stretch(from, to)),
                        };
                        if let Some(both) = both {
                            let (lead, a) = (before.lead, before.a);
                            out.pop();
                            out.push(Item { lead, a, b: next.b, joined: true, ..both });
                            at += 1;
                            continue;
                        }
                    }
                }
                _ => {}
            }
            out.push(item);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::days::new_york;

    /// When a day begins, or an hour of it.
    fn sec(year: i64, month: i64, of_month: i64) -> i64 {
        new_york().starts(day(year, month - 1, of_month))
    }

    /// Thursday, December 10, 2026, 3 pm.
    fn read(typed: &str) -> Asked {
        super::read(typed, sec(2026, 12, 10) + 15 * 3600, &new_york(), (2018, 2026))
    }

    fn labels(typed: &str) -> Vec<String> {
        read(typed).read.into_iter().map(|one| one.label).collect()
    }

    fn span(typed: &str) -> (Option<i64>, Option<i64>) {
        let asked = read(typed);
        (asked.from, asked.to)
    }

    fn days(from: i64, to: i64) -> (Option<i64>, Option<i64>) {
        (Some(from), Some(to))
    }

    fn at(typed: &str, hour: i64, minute: i64) -> bool {
        let asked = read(typed);
        !asked.times.is_empty() && asked.is_then(0, hour * 60 + minute)
    }

    #[test]
    fn plain_words_are_words() {
        let asked = read("ok computer");
        assert_eq!(asked, Asked { words: vec!["ok".into(), "computer".into()], ..Asked::default() });
        for (typed, words) in [
            ("\"ok computer\" radiohead", vec!["ok computer", "radiohead"]),
            ("1979", vec!["1979"]),
            ("2112 rush", vec!["2112", "rush"]),
            ("dec sun mon", vec!["dec", "sun", "mon"]),
            ("last christmas", vec!["last", "christmas"]),
            ("this charming man", vec!["this", "charming", "man"]),
            ("how to disappear", vec!["how", "to", "disappear"]),
            ("in rainbows", vec!["in", "rainbows"]),
            ("Björk, Jóga", vec!["bjork", "joga"]),
            // A season is a word unless it says which one, and so is a part of the day.
            ("summer", vec!["summer"]),
            ("cruel summer", vec!["cruel", "summer"]),
            ("nights", vec!["nights"]),
            ("the night we met", vec!["the", "night", "we", "met"]),
            ("this night", vec!["this", "night"]),
            ("last 5", vec!["last", "5"]),
            ("the last dinner party", vec!["the", "last", "dinner", "party"]),
            ("in the end", vec!["in", "the", "end"]),
        ] {
            let asked = read(typed);
            assert_eq!((asked.words.iter().map(String::as_str).collect::<Vec<_>>(), asked.read.len()), (words, 0), "{typed}");
        }
        assert_eq!(read("   "), Asked::default());
    }

    #[test]
    fn dates_are_read_the_ways_they_are_written() {
        for typed in ["dec 9 2024", "december 9th, 2024", "9 dec 2024", "2024-12-09", "12/9/2024", "12/9/24", "on dec 9 2024"] {
            assert_eq!((span(typed), labels(typed), read(typed).words.len()), (days(sec(2024, 12, 9), sec(2024, 12, 10)), vec!["Dec 9, 2024".to_string()], 0), "{typed}");
        }
        assert_eq!((span("dec 2024"), span("2024-12"), labels("dec 2024")), (days(sec(2024, 12, 1), sec(2025, 1, 1)), span("december 2024"), vec!["December 2024".to_string()]));
        assert_eq!((span("2024"), labels("2024"), read("2024").words.len()), (days(sec(2024, 1, 1), sec(2025, 1, 1)), vec!["2024".to_string()], 0));
        for (typed, every, label) in [
            ("dec 9", Every::Day(11, 9), "Dec 9, every year"),
            ("12/9", Every::Day(11, 9), "Dec 9, every year"),
            ("9 dec", Every::Day(11, 9), "Dec 9, every year"),
            ("december", Every::Month(11), "December, every year"),
            ("may", Every::Month(4), "May, every year"),
            ("friday", Every::Weekday(5), "Fridays"),
        ] {
            assert_eq!((read(typed).every, labels(typed)), (vec![every], vec![label.to_string()]), "{typed}");
        }
        assert_eq!((span("today"), span("yesterday"), labels("yesterday")), (days(sec(2026, 12, 10), sec(2026, 12, 11)), days(sec(2026, 12, 9), sec(2026, 12, 10)), vec!["Yesterday · Dec 9, 2026".to_string()]));
        assert_eq!((span("last friday"), span("last thursday")), (days(sec(2026, 12, 4), sec(2026, 12, 5)), days(sec(2026, 12, 3), sec(2026, 12, 4))));
        assert_eq!((span("this week"), span("last week"), labels("last week")), (days(sec(2026, 12, 6), sec(2026, 12, 13)), days(sec(2026, 11, 29), sec(2026, 12, 6)), vec!["Last week · Nov 29 – Dec 5".to_string()]));
        assert_eq!((span("this month"), span("last month"), span("last year")), (days(sec(2026, 12, 1), sec(2027, 1, 1)), days(sec(2026, 11, 1), sec(2026, 12, 1)), days(sec(2025, 1, 1), sec(2026, 1, 1))));
        assert_eq!(labels("last month"), ["Last month · November 2026"]);
        assert_eq!(super::read("last month", sec(2026, 1, 15), &new_york(), (2018, 2026)).read[0].label, "Last month · December 2025");
        for typed in ["feb 30", "2024-13-01", "13/40", "2024-1-2-3", "1/2/3/4", "12/9/123"] {
            assert!(read(typed).read.is_empty(), "{typed}");
        }
        assert_eq!(read("radiohead in 2024").words, ["radiohead"]);
    }

    #[test]
    fn stretches_of_time_have_an_end_or_two() {
        assert_eq!((span("since june 2024"), span("after june 2024"), labels("since june 2024")), ((Some(sec(2024, 6, 1)), None), (Some(sec(2024, 7, 1)), None), vec!["Since June 2024".to_string()]));
        assert_eq!((span("before 2020"), span("until 2020")), ((None, Some(sec(2020, 1, 1))), (None, Some(sec(2021, 1, 1)))));
        assert_eq!((span("since dec 1"), span("since dec 20")), ((Some(sec(2026, 12, 1)), None), (Some(sec(2025, 12, 20)), None)));
        assert_eq!((span("dec 1 2024 to dec 9 2024"), span("from 2023 to 2024")), (days(sec(2024, 12, 1), sec(2024, 12, 10)), days(sec(2023, 1, 1), sec(2025, 1, 1))));
        assert_eq!((labels("dec 1 2024 to dec 9 2024"), read("from 2023 to 2024").words.len()), (vec!["Dec 1, 2024 – Dec 9, 2024".to_string()], 0));
        assert_eq!((span("dec 1 to dec 9"), span("dec 1 to dec 20")), (days(sec(2026, 12, 1), sec(2026, 12, 10)), days(sec(2026, 12, 1), sec(2026, 12, 21))));
        assert_eq!((span("november to january"), span("nov 2024 to january"), span("november to jan 2025")), (days(sec(2026, 11, 1), sec(2027, 2, 1)), days(sec(2024, 11, 1), sec(2025, 2, 1)), days(sec(2024, 11, 1), sec(2025, 2, 1))));
        assert_eq!((span("2024 december"), read("2024 december").every, read("friday december").every), (days(sec(2024, 1, 1), sec(2025, 1, 1)), vec![Every::Month(11)], vec![Every::Weekday(5), Every::Month(11)]));
    }

    #[test]
    fn the_last_so_many_of_something_end_today() {
        for (typed, from, label) in [
            ("last 7 days", sec(2026, 12, 4), "Last 7 days · Dec 4 – Dec 10"),
            ("the last 7 days", sec(2026, 12, 4), "Last 7 days · Dec 4 – Dec 10"),
            ("in the past 2 weeks", sec(2026, 11, 27), "Last 2 weeks · Nov 27 – Dec 10"),
            ("last 6 months", sec(2026, 6, 11), "Last 6 months · Jun 11 – Dec 10"),
            ("last 2 years", sec(2024, 12, 11), "Last 2 years · Dec 11, 2024 – Dec 10, 2026"),
            ("last 1 day", sec(2026, 12, 10), "Last 1 day · Dec 10 – Dec 10"),
        ] {
            assert_eq!((span(typed), labels(typed), read(typed).words.len()), (days(from, sec(2026, 12, 11)), vec![label.to_string()], 0), "{typed}");
        }
        assert_eq!((span("last weekend"), span("this weekend"), labels("last weekend")), (days(sec(2026, 12, 5), sec(2026, 12, 7)), days(sec(2026, 12, 12), sec(2026, 12, 14)), vec!["Last weekend · Dec 5 – Dec 6".to_string()]));
        let on_sunday = |typed| {
            let asked = super::read(typed, sec(2026, 12, 13) + 3600, &new_york(), (2018, 2026));
            (asked.from, asked.to)
        };
        assert_eq!((on_sunday("last weekend"), on_sunday("this weekend")), (days(sec(2026, 12, 5), sec(2026, 12, 7)), days(sec(2026, 12, 12), sec(2026, 12, 14))));
        assert_eq!((span("last night"), labels("last night")), (days(sec(2026, 12, 9) + 18 * 3600, sec(2026, 12, 10) + 6 * 3600), vec!["Last night · Dec 9".to_string()]));
    }

    #[test]
    fn a_season_is_the_one_that_is_meant() {
        for (typed, from, to, label) in [
            ("last summer", sec(2026, 6, 1), sec(2026, 9, 1), "Last summer · Jun – Aug 2026"),
            ("this summer", sec(2026, 6, 1), sec(2026, 9, 1), "This summer · Jun – Aug 2026"),
            ("last winter", sec(2025, 12, 1), sec(2026, 3, 1), "Last winter · Dec 2025 – Feb 2026"),
            ("this winter", sec(2026, 12, 1), sec(2027, 3, 1), "This winter · Dec 2026 – Feb 2027"),
            ("last fall", sec(2026, 9, 1), sec(2026, 12, 1), "Last fall · Sep – Nov 2026"),
            ("autumn 2024", sec(2024, 9, 1), sec(2024, 12, 1), "Autumn 2024 · Sep – Nov 2024"),
            ("the summer of 2021", sec(2021, 6, 1), sec(2021, 9, 1), "Summer 2021 · Jun – Aug 2021"),
            ("winter 2023", sec(2023, 12, 1), sec(2024, 3, 1), "Winter 2023 · Dec 2023 – Feb 2024"),
        ] {
            assert_eq!((span(typed), labels(typed), read(typed).words.len()), (days(from, to), vec![label.to_string()], 0), "{typed}");
        }
        let when = |typed, now| {
            let asked = super::read(typed, now, &new_york(), (2018, 2027));
            (asked.from, asked.to)
        };
        assert_eq!(when("last summer", sec(2026, 7, 4)), days(sec(2025, 6, 1), sec(2025, 9, 1)), "in a summer, the last one is the one before");
        assert_eq!(when("last summer", sec(2026, 3, 4)), days(sec(2025, 6, 1), sec(2025, 9, 1)));
        assert_eq!(when("this winter", sec(2027, 1, 4)), days(sec(2026, 12, 1), sec(2027, 3, 1)), "a winter began last year");
        assert_eq!(when("last winter", sec(2027, 1, 4)), days(sec(2025, 12, 1), sec(2026, 3, 1)));
    }

    #[test]
    fn a_month_by_its_name_is_the_last_one_or_this_years() {
        let when = |typed, now| {
            let asked = super::read(typed, now, &new_york(), (2018, 2027));
            (asked.from, asked.to, asked.read.first().map(|one| one.label.clone()).unwrap_or_default(), asked.words.len())
        };
        let december = (Some(sec(2026, 12, 1)), Some(sec(2027, 1, 1)), "December 2026".to_string(), 0);
        for now in [sec(2027, 1, 1), sec(2027, 1, 31), sec(2027, 11, 30)] {
            assert_eq!(when("last december", now), december);
        }
        assert_eq!((when("last dec", sec(2027, 1, 1)), when("this december", sec(2026, 12, 10))), (december.clone(), december));
        assert_eq!((span("last december"), span("last june"), span("this june")), (days(sec(2025, 12, 1), sec(2026, 1, 1)), days(sec(2026, 6, 1), sec(2026, 7, 1)), days(sec(2026, 6, 1), sec(2026, 7, 1))));
        assert_eq!(read("radiohead last december").words, ["radiohead"]);
    }

    #[test]
    fn more_ways_to_say_when() {
        assert_eq!((span("past week"), labels("the past week")), (days(sec(2026, 12, 4), sec(2026, 12, 11)), vec!["Past week · Dec 4 – Dec 10".to_string()]));
        assert_eq!((span("past month"), span("past year")), (days(sec(2026, 11, 11), sec(2026, 12, 11)), days(sec(2025, 12, 11), sec(2026, 12, 11))));
        assert_eq!((span("this morning"), labels("this morning")), (days(sec(2026, 12, 10) + 5 * 3600, sec(2026, 12, 10) + 12 * 3600), vec!["This morning · Dec 10".to_string()]));
        // December 10 is a Thursday.
        assert_eq!((span("since friday"), span("since thursday"), labels("since friday")), ((Some(sec(2026, 12, 4)), None), (Some(sec(2026, 12, 10)), None), vec!["Since Dec 4, 2026".to_string()]));
        assert_eq!((read("last morning").words.len(), read("past lives").words.len()), (2, 2));
        // A month that is shorter than today's date is long, and a day that most years do not have.
        let on = |typed, now| super::read(typed, now, &new_york(), (2018, 2027)).from;
        assert_eq!((on("last 1 month", sec(2027, 3, 31)), on("since feb 29", sec(2027, 3, 31)), on("past month", sec(2027, 3, 31))), (Some(sec(2027, 3, 1)), Some(sec(2027, 2, 28)), Some(sec(2027, 3, 1))));
    }

    #[test]
    fn times_of_the_day() {
        assert!(at("9pm", 21, 0) && at("9pm", 21, 59) && !at("9pm", 22, 0) && !at("9pm", 20, 59) && !at("9pm", 9, 30));
        assert_eq!((labels("9pm"), labels("9 pm")), (vec!["9 PM – 10 PM".to_string()], vec!["9 PM – 10 PM".to_string()]));
        assert!(at("12am", 0, 30) && !at("12am", 12, 30) && at("12pm", 12, 30) && at("11pm", 23, 59) && !at("11pm", 0, 0));
        assert!(at("9:30pm", 21, 20) && at("9:30pm", 21, 40) && !at("9:30pm", 21, 41) && !at("9:30pm", 21, 19));
        assert!(at("21:30", 21, 30) && !at("21:30", 9, 30) && at("9:30", 9, 30) && at("9:30", 21, 30));
        assert_eq!((labels("9:30 pm"), labels("9:30")), (vec!["Around 9:30 PM".to_string()], vec!["Around 9:30, AM or PM".to_string()]));
        assert!(at("0:05", 23, 56) && at("0:05", 0, 15) && !at("0:05", 0, 16));
        for typed in ["9pm to 11pm", "9pm-11pm", "9-11pm", "21:00-23:00", "9 to 11pm", "from 9pm to 11pm"] {
            assert!(at(typed, 21, 0) && at(typed, 22, 59) && !at(typed, 23, 0) && !at(typed, 20, 59) && labels(typed) == ["9 PM – 11 PM"] && read(typed).words.is_empty(), "{typed}");
        }
        assert!(at("10pm to 2am", 23, 30) && at("10pm to 2am", 1, 59) && !at("10pm to 2am", 2, 0) && !at("10pm to 2am", 12, 0));
        assert!(at("after 9pm", 23, 59) && at("after 9pm", 21, 0) && !at("after 9pm", 20, 59) && at("before 6am", 5, 59) && !at("before 6am", 6, 0) && labels("after 9pm") == ["After 9 PM"]);
        for (typed, label, inside, outside) in [("10 to 2am", "10 PM – 2 AM", 23, 11), ("10-2am", "10 PM – 2 AM", 1, 15), ("11-1pm", "11 AM – 1 PM", 12, 23), ("11 to 1pm", "11 AM – 1 PM", 11, 0), ("12 to 2am", "12 AM – 2 AM", 1, 12)] {
            assert!(labels(typed) == [label] && at(typed, inside, 30) && !at(typed, outside, 30), "{typed}: {:?}", labels(typed));
        }
        assert!(at("after 12am", 0, 0) && at("after 12am", 23, 59) && at("before 12am", 23, 59) && at("before 12am", 0, 0));
        assert!(["9", "25:00", "9:75", "13pm", "am"].iter().all(|typed| read(typed).read.is_empty()));
        assert!(at("at night", 23, 0) && at("at night", 4, 59) && !at("at night", 5, 0) && !at("at night", 20, 59) && at("in the morning", 5, 0) && !at("in the morning", 12, 0));
        assert_eq!((labels("at night"), labels("in the evening")), (vec!["At night · 9 PM – 5 AM".to_string()], vec!["In the evening · 5 PM – 9 PM".to_string()]));
    }

    #[test]
    fn a_date_is_taken_out_with_the_small_words_before_it() {
        for (typed, without) in [("radiohead in 2024", "radiohead "), ("from 2023 to 2024 radiohead", " radiohead"), ("in the last 7 days joji", " joji"), ("live in the evening in 2024", "live in the evening "), ("joji since june", "joji "), ("in rainbows 2024", "in rainbows ")] {
            let date = read(typed).read.into_iter().find(|one| one.kind == What::Date).unwrap();
            assert_eq!(format!("{}{}", &typed[..date.lead], &typed[date.to..]), without, "{typed}");
        }
        assert_eq!(read("in the evening in 2024 on friday").read.iter().map(|one| (one.lead, one.from, one.kind)).collect::<Vec<_>>(), [(0, 0, What::Time), (15, 18, What::Date), (23, 26, What::Weekday)]);
    }

    #[test]
    fn all_of_it_together() {
        let asked = read("radiohead dec 9 2024 at 9pm");
        assert_eq!((asked.words, asked.from, asked.to, asked.times.len()), (vec!["radiohead".to_string()], Some(sec(2024, 12, 9)), Some(sec(2024, 12, 10)), 1));
        assert_eq!(labels("radiohead dec 9 2024 at 9pm"), ["Dec 9, 2024", "9 PM – 10 PM"]);
        let asked = read("last summer at night");
        assert_eq!((asked.words.len(), asked.from, asked.times), (0, Some(sec(2026, 6, 1)), vec![vec![(1260, 300)]]));
        // Where it stands is counted as a page counts: 草 is one letter, 🌙 is two.
        for (typed, parts) in [("creep last friday 9pm", ["last friday", "9pm"]), ("草 last friday 🌙 9pm", ["last friday", "9pm"])] {
            let units: Vec<u16> = typed.encode_utf16().collect();
            let read: Vec<String> = read(typed).read.iter().map(|one| String::from_utf16(&units[one.from..one.to]).unwrap()).collect();
            assert_eq!(read, parts);
        }
        for (typed, words) in [("\"may\"", vec!["may"]), ("\"last friday\" night", vec!["last friday", "night"]), ("\"2024\"", vec!["2024"]), ("\"ok comp", vec!["ok comp"]), ("\"at night\"", vec!["at night"])] {
            assert_eq!((read(typed).words, read(typed).read.len()), (words.iter().map(|word| word.to_string()).collect(), 0), "{typed}");
        }
    }
}
