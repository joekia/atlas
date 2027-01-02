//! A search for how songs are stored: "24/96", "96 kHz", "radiohead flac". The words that say so are told from the others here, so
//! that every app understands the same, and the songs come out of the list, which has it of each of them.
//!
//! - A plain number stays a word of a title: "96", "1999". It says something of a file beside another one ("24/96") or with its unit
//!   ("96 kHz", "320 kbps") only. What stands in quotes is a name, all of it.
//! - It is exact: "24/96" is neither 24/192 nor 16/96.
//! - What is found by its name is found as ever. This comes behind it, in `form` (`Known::add_form`), and takes nothing away.

use std::cmp::Reverse;
use std::collections::HashSet;

use serde_json::json;

use super::finding::Stands;
use super::pages::Here;
use super::*;
use crate::browse::{self, FOUND_ALBUMS, FOUND_ARTISTS, FOUND_SONGS, Json, PAGE, SONGS_PAGE, counted};
use crate::grouped;

/// Which bit depths are one, as they are typed.
const DEPTHS: [(&str, u32); 3] = [("16", 16), ("24", 24), ("32", 32)];
/// Which sample rates are one, in Hz. Some are typed short: "16/44" is 16/44.1.
const RATES: [(&str, u32); 12] = [
    ("44.1", 44_100), ("44", 44_100), ("48", 48_000), ("88.2", 88_200), ("88", 88_200), ("96", 96_000),
    ("176.4", 176_400), ("176", 176_400), ("192", 192_000), ("352.8", 352_800), ("352", 352_800), ("384", 384_000),
];
/// Which bitrates are one without a "bps" behind them: "320k", "MP3 320". The ones that are a sample rate too are that before a "k".
const BIT_RATES: [&str; 10] = ["64", "80", "96", "112", "128", "160", "192", "224", "256", "320"];
/// A rate that is typed in Hz is one from here on: "432 Hz" is a name.
const LOWEST_RATE: u32 = 8000;
/// More than a CD has.
const CD_DEPTH: u32 = 16;
const CD_RATE: u32 = 48_000;
/// An m4a has sound that was cut down (AAC) or all of it (ALAC), and Navidrome's list does not say which. AAC stays under this, in
/// kbps.
const MOST_OF_AAC: u32 = 400;
/// Endings of files that have all of the sound.
const LOSSLESS: [&str; 10] = ["flac", "wav", "aif", "aiff", "alac", "ape", "wv", "dsf", "dff", "tta"];

/// A kind of file: how it is typed, how it is shown, and the endings it has.
struct Kind(&'static str, &'static str, &'static [&'static str]);

const KINDS: [Kind; 10] = [
    Kind("flac", "FLAC", &["flac"]),
    Kind("mp3", "MP3", &["mp3"]),
    Kind("m4a", "M4A", &["m4a"]),
    Kind("aac", "AAC", &["aac", "m4a"]),
    Kind("alac", "ALAC", &["alac", "m4a"]),
    Kind("opus", "Opus", &["opus"]),
    Kind("ogg", "Ogg", &["ogg", "oga"]),
    Kind("wav", "WAV", &["wav"]),
    Kind("aiff", "AIFF", &["aiff", "aif"]),
    Kind("aif", "AIFF", &["aiff", "aif"]),
];
/// The kinds a number behind them is the bitrate of: "MP3 320" is how the app writes it. "Opus 64" is by Chopin.
const WITH_A_NUMBER: [&str; 3] = ["mp3", "m4a", "aac"];

impl Kind {
    fn of(typed: &str) -> Option<&'static Kind> {
        KINDS.iter().find(|kind| kind.0 == typed)
    }

    fn is_it(&self, suffix: &str, bit_rate: u32) -> bool {
        self.2.contains(&suffix)
            && match (self.0, suffix) {
                ("aac", "m4a") => bit_rate <= MOST_OF_AAC,
                ("alac", "m4a") => bit_rate > MOST_OF_AAC,
                _ => true,
            }
    }
}

/// What a search says of the files. All of it has to be so.
#[derive(Clone, Default)]
pub(super) struct Form {
    kind: Option<&'static Kind>,
    lossless: bool,
    /// Over 16 bits, or over 48 kHz.
    high: bool,
    depth: Option<u32>,
    rate: Option<u32>,
    bit_rate: Option<u32>,
}

/// One thing it says.
enum Says {
    Kind(&'static Kind),
    Lossless,
    High,
    Depth(u32),
    Rate(u32),
    Both(u32, u32),
    BitRate(u32),
    /// "MP3 320", "MP3 44.1".
    Of(&'static Kind, Box<Says>),
}

impl Form {
    /// Adds this, or says that something else was said of the same.
    fn takes(&mut self, says: Says) -> bool {
        match says {
            Says::Kind(kind) => self.kind.get_or_insert(kind).1 == kind.1,
            Says::Lossless => !std::mem::replace(&mut self.lossless, true),
            Says::High => !std::mem::replace(&mut self.high, true),
            Says::Depth(depth) => *self.depth.get_or_insert(depth) == depth,
            Says::Rate(rate) => *self.rate.get_or_insert(rate) == rate,
            Says::Both(depth, rate) => self.takes(Says::Depth(depth)) && self.takes(Says::Rate(rate)),
            Says::BitRate(rate) => *self.bit_rate.get_or_insert(rate) == rate,
            Says::Of(kind, number) => self.takes(Says::Kind(kind)) && self.takes(*number),
        }
    }

    /// "FLAC, 24 bit, 96 kHz".
    fn told(&self) -> String {
        let all = [
            self.kind.map(|kind| kind.1.to_string()),
            self.lossless.then(|| "lossless".to_string()),
            self.high.then(|| "hi-res".to_string()),
            self.depth.map(|depth| format!("{depth} bit")),
            self.rate.map(|rate| format!("{} kHz", crate::decode::khz(rate))),
            self.bit_rate.map(|rate| format!("{} kbps", grouped(rate.into()))),
        ];
        let told = all.into_iter().flatten().collect::<Vec<_>>().join(", ");
        told[..1].to_uppercase() + &told[1..]
    }

    fn is_it(&self, song: &Track, suffix: &str) -> bool {
        self.depth.is_none_or(|depth| song.depth == depth)
            && self.rate.is_none_or(|rate| song.rate == rate)
            && self.bit_rate.is_none_or(|rate| song.bit_rate == rate)
            && self.kind.is_none_or(|kind| kind.is_it(suffix, song.bit_rate))
            && (!self.lossless || LOSSLESS.contains(&suffix) || (suffix == "m4a" && song.bit_rate > MOST_OF_AAC))
            && (!self.high || song.depth > CD_DEPTH || song.rate > CD_RATE)
    }
}

// ---- What was typed

/// A word as it is read here: "24-bit/96kHz" is `24`, `-`, `bit`, `/`, `96`, `khz`.
#[derive(PartialEq)]
enum Piece {
    Number(String),
    Word(String),
    Mark(char),
}

use Piece::{Mark, Number, Word};

/// The pieces of one word, without the marks round it. Every dash is the plain one.
fn pieces(word: &str) -> Vec<Piece> {
    let word = word.to_lowercase();
    let word = word.trim_matches(|mark: char| matches!(mark, '(' | ')' | '[' | ']' | ',' | ';' | ':' | '.'));
    let (mut all, letters) = (Vec::new(), word.chars().collect::<Vec<char>>());
    let mut at = 0;
    while at < letters.len() {
        let is_point = |at: usize| matches!(letters[at], '.' | ',') && letters.get(at + 1).is_some_and(char::is_ascii_digit);
        let run = |from: usize, is: &dyn Fn(usize) -> bool| letters[from..].iter().enumerate().take_while(|(far, _)| is(from + far)).count();
        let whole: String = letters[at..at + run(at, &|at| letters[at].is_alphanumeric())].iter().collect();
        let (piece, long) = if Kind::of(&whole).is_some() {
            // "mp3" and "m4a" have a number in them.
            let long = whole.chars().count();
            (Word(whole), long)
        } else if letters[at].is_ascii_digit() {
            let long = run(at, &|there| letters[there].is_ascii_digit() || (there > at && is_point(there)));
            (Number(letters[at..at + long].iter().collect()), long)
        } else if letters[at].is_alphanumeric() {
            let long = run(at, &|there| letters[there].is_alphanumeric() && !letters[there].is_ascii_digit());
            let word: String = letters[at..at + long].iter().collect();
            // The "k" of "k-pop" and "k.d. lang" is no unit.
            let goes_on = word == "k" && letters.get(at + 1).is_some_and(|next| *next != '/');
            (if goes_on { Mark('k') } else { Word(word) }, long)
        } else {
            (Mark(if matches!(letters[at], '‐' | '‑' | '–' | '—' | '−') { '-' } else { letters[at] }), 1)
        };
        all.push(piece);
        at += long;
    }
    all
}

fn in_hz(number: &str) -> Option<u32> {
    let number = number.replace(',', ".");
    let typed = RATES.iter().find(|(typed, _)| *typed == number).map(|(_, rate)| *rate);
    typed.or_else(|| number.parse().ok().filter(|rate| RATES.iter().any(|(_, known)| known == rate)))
}

fn in_bits(number: &str) -> Option<u32> {
    DEPTHS.iter().find(|(typed, _)| *typed == number).map(|(_, depth)| *depth)
}

/// What a unit is the unit of, as far as it is typed, and how many pieces it is. A "-" may stand before it.
#[derive(Clone, Copy, PartialEq)]
enum Unit {
    Bits,
    KiloHertz,
    Hertz,
    /// A "k" alone is that of a sample rate or of a bitrate.
    Kilo,
    KiloBits,
}

fn unit(pieces: &[Piece]) -> Option<(Unit, usize)> {
    let (dash, word, rest) = match pieces {
        [Mark('-'), Word(word), rest @ ..] => (1, word.as_str(), rest),
        [Word(word), rest @ ..] => (0, word.as_str(), rest),
        _ => return None,
    };
    let unit = match word {
        "bit" | "bits" => Unit::Bits,
        "kh" | "khz" => Unit::KiloHertz,
        "hz" => Unit::Hertz,
        "k" if dash == 0 => Unit::Kilo,
        "kb" | "kbp" | "kbps" | "kbit" | "kbits" => Unit::KiloBits,
        _ => return None,
    };
    // "320 kbit/s".
    let a_second = unit == Unit::KiloBits && matches!(rest, [Mark('/'), Word(second), ..] if second == "s");
    Some((unit, dash + 1 + if a_second { 2 } else { 0 }))
}

/// How many pieces the unit of a sample rate is here, if there is one.
fn hertz(pieces: &[Piece]) -> usize {
    unit(pieces).filter(|(unit, _)| matches!(unit, Unit::KiloHertz | Unit::Kilo)).map_or(0, |(_, long)| long)
}

fn is_between(piece: Option<&Piece>) -> bool {
    matches!(piece, Some(Mark('/' | '-' | ',' | '+' | '&' | '·' | '|')))
}

/// The one thing that is said of files at the beginning of these, and how many pieces it is: as much of them as can be.
fn says(all: &[Piece]) -> Option<(Says, usize)> {
    if let [Number(number), rest @ ..] = all {
        if let Some(depth) = in_bits(number) {
            // "24 bit", and "24 bit 96", "24-bit/96 kHz".
            if let Some((Unit::Bits, long)) = unit(rest) {
                let between = usize::from(is_between(rest.get(long)));
                if let Some(Number(rate)) = rest.get(long + between)
                    && let Some(rate) = in_hz(rate)
                    && unit(&rest[long + between + 1..]).is_none_or(|(unit, _)| matches!(unit, Unit::KiloHertz | Unit::Kilo))
                {
                    let long = 1 + long + between + 1;
                    return Some((Says::Both(depth, rate), long + hertz(&all[long..])));
                }
                return Some((Says::Depth(depth), 1 + long));
            }
            // "24/96", and "24 96 kHz".
            let between = usize::from(matches!(rest.first(), Some(Mark('/' | '-'))));
            if let Some(Number(rate)) = rest.get(between)
                && let Some(rate) = in_hz(rate)
            {
                let long = between + 2;
                let has_unit = hertz(&all[long..]);
                if between + has_unit > 0 {
                    return Some((Says::Both(depth, rate), long + has_unit));
                }
            }
        }
        let whole = || number.replace(',', "").parse::<u32>().ok();
        return match unit(rest) {
            Some((Unit::KiloHertz, long)) => {
                let any = || number.replace(',', ".").parse::<f64>().ok().map(|rate| (rate * 1000.0).round() as u32).filter(|rate| *rate >= LOWEST_RATE);
                in_hz(number).or_else(any).map(|rate| (Says::Rate(rate), 1 + long))
            }
            Some((Unit::Hertz, long)) => whole().filter(|rate| *rate >= LOWEST_RATE).map(|rate| (Says::Rate(rate), 1 + long)),
            Some((Unit::Kilo, long)) => {
                let bits = || whole().filter(|_| BIT_RATES.contains(&number.as_str())).map(Says::BitRate);
                in_hz(number).map(Says::Rate).or_else(bits).map(|says| (says, 1 + long))
            }
            Some((Unit::KiloBits, long)) => whole().map(|rate| (Says::BitRate(rate), 1 + long)),
            // "320 MP3".
            None => match rest {
                [Word(kind), ..] if WITH_A_NUMBER.contains(&kind.as_str()) => Some((Says::Of(Kind::of(kind)?, Box::new(beside_a_kind(number)?)), 2)),
                _ => None,
            },
            Some((Unit::Bits, _)) => None,
        };
    }
    match all {
        [Word(hi), Mark('-'), Word(res), ..] if hi == "hi" && res == "res" => Some((Says::High, 3)),
        [Word(hi), Word(res), ..] if hi == "hi" && res == "res" => Some((Says::High, 2)),
        [Word(high), ..] if high == "hires" => Some((Says::High, 1)),
        [Word(whole), ..] if whole == "lossless" => Some((Says::Lossless, 1)),
        [Word(kind), rest @ ..] => {
            let found = Kind::of(kind)?;
            if let [Number(number), rest @ ..] = rest
                && WITH_A_NUMBER.contains(&kind.as_str())
                && unit(rest).is_none()
                && let Some(number) = beside_a_kind(number)
            {
                return Some((Says::Of(found, Box::new(number)), 2));
            }
            Some((Says::Kind(found), 1))
        }
        _ => None,
    }
}

/// What a number beside "MP3" is: its bitrate, or its rate as the app writes that, "MP3 44.1".
fn beside_a_kind(number: &str) -> Option<Says> {
    match number {
        "44.1" => Some(Says::Rate(44_100)),
        "48" => Some(Says::Rate(48_000)),
        _ => BIT_RATES.contains(&number).then(|| number.parse().ok().map(Says::BitRate))?,
    }
}

/// What a search says of files, and its other words as they were typed. None when it says nothing of them.
fn read(words: &str) -> Option<(Form, String)> {
    if plain(words).contains('"') {
        return None;
    }
    let typed: Vec<&str> = words.split_whitespace().collect();
    // All pieces in a row, and after how many of them each word ends.
    let (mut all, mut ends) = (Vec::new(), Vec::new());
    for word in &typed {
        all.extend(pieces(word));
        ends.push(all.len());
    }
    let (mut form, mut others, mut word) = (None::<Form>, Vec::new(), 0);
    while word < typed.len() {
        let (mut at, mut now) = (if word == 0 { 0 } else { ends[word - 1] }, form.clone().unwrap_or_default());
        // It is taken as far as it ends where a word does: "24/96/12" is no form, and neither is "24bits2".
        let mut best = None;
        while let Some((says, long)) = says(&all[at..]) {
            if !now.takes(says) {
                break;
            }
            at += long;
            if let Some(last) = ends.iter().position(|end| *end == at) {
                best = Some((now.clone(), last));
            }
            at += usize::from(is_between(all.get(at)));
        }
        match best {
            Some((found, last)) => (form, word) = (Some(found), last + 1),
            None => {
                others.push(typed[word]);
                word += 1;
            }
        }
    }
    // "flac + 24 bit": a mark that stood between them is no word.
    if others.iter().all(|word| word.chars().all(|mark| is_between(Some(&Mark(mark))))) {
        others.clear();
    }
    Some((form?, others.join(" ")))
}

/// What a search says of the files, in words: "24 bit, 96 kHz". None when it says nothing of them.
pub fn asks_for(words: &str) -> Option<String> {
    read(words).map(|(form, _)| form.told())
}

/// The form of an answer to a search while the list is not there yet.
pub fn not_yet(words: &str) -> Option<Json> {
    let (form, others) = read(words)?;
    Some(told(&form, &others, &format!("{}: your library is still being read. Try again in a minute.", form.told()), vec![], json!({"albums": [], "next": null, "total": 0}), json!({"songs": [], "next": null, "total": 0})))
}

/// `name` is what a queue of these songs is called.
fn told(form: &Form, others: &str, line: &str, artists: Vec<Json>, albums: Json, songs: Json) -> Json {
    let says = form.told();
    let name = if others.is_empty() { says.clone() } else { format!("{others} · {says}") };
    json!({"says": says, "words": others, "name": name, "line": line, "artists": artists, "albums": albums, "songs": songs})
}

// ---- What is found

/// What the answer goes by besides the list: what can be played now, without a connection, and what is loved, with one.
#[derive(Default)]
pub struct Beside<'a> {
    pub(super) here: Option<Arc<Here>>,
    /// The ids (`loved::ids`). None: as the list has it.
    pub(super) loved: Option<&'a HashSet<String>>,
}

impl<'a> Beside<'a> {
    pub fn loved(loved: Option<&'a HashSet<String>>) -> Beside<'a> {
        Beside { here: None, loved }
    }
}

/// The songs of a form, and the albums that have some, by place.
struct Found {
    songs: Vec<usize>,
    /// With how many of its songs are so, and how many it has.
    albums: Vec<(usize, usize, usize)>,
    artists: Vec<usize>,
}

impl Known {
    fn of_form(&self, form: &Form, others: &str) -> Found {
        let list = &self.list;
        let stands = (!others.is_empty()).then(|| self.stands(others));
        let fits = |is_it: &dyn Fn(&Stands) -> bool| stands.as_ref().is_none_or(is_it);
        let mut on = vec![(0, 0); list.albums.len()];
        let mut made = vec![false; list.people.len()];
        let mut songs = Vec::new();
        for (at, song) in list.songs.iter().enumerate() {
            let is_it = form.is_it(song, self.name(song.suffix));
            if let Some((some, all)) = song.album.and_then(|album| on.get_mut(album as usize)) {
                (*some, *all) = (*some + usize::from(is_it), *all + 1);
            }
            if is_it {
                let albums = song.album.and_then(|album| list.albums.get(album as usize)).map_or(&[][..], |album| &album.by);
                song.by.iter().chain(albums).for_each(|one| made[*one as usize] = true);
                if fits(&|stands| self.is_song(stands, at)) {
                    songs.push(at);
                }
            }
        }
        // As the albums stand by artist, and on each of them by number: played in a row, an album stays whole.
        let filed = |album: usize| {
            let album = &list.albums[album];
            (album.compilation, album.by.first().copied().unwrap_or(u32::MAX), album.place)
        };
        songs.sort_by_key(|at| {
            let song = &list.songs[*at];
            let album = song.album.filter(|album| (*album as usize) < list.albums.len());
            (album.map_or((false, song.by.first().copied().unwrap_or(u32::MAX), u32::MAX), |album| filed(album as usize)), song.disc, song.track, *at)
        });
        let mut albums: Vec<(usize, usize, usize)> = on.iter().enumerate().filter(|(at, (some, _))| *some > 0 && fits(&|stands| self.is_album(stands, *at))).map(|(at, (some, all))| (at, *some, *all)).collect();
        albums.sort_by_key(|(at, _, _)| filed(*at));
        // Nobody is an artist "in 24/96": they are found by their name.
        let mut artists: Vec<(u8, Reverse<u32>, usize)> = Vec::new();
        if let Some(stands) = &stands {
            artists.extend((0..list.people.len()).filter(|at| made[*at] && self.is_artist(stands, *at)).map(|at| (stands.artist(at), Reverse(list.people[at].albums), at)));
            artists.sort_unstable();
            artists.truncate(FOUND_ARTISTS);
        }
        Found { songs, albums, artists: artists.into_iter().map(|(_, _, at)| at).collect() }
    }

    fn form_songs(&self, found: &[usize], from: usize, most: usize, beside: &Beside) -> Json {
        let songs = found.iter().skip(from).take(most).map(|at| {
            let mut song = self.song_at(*at);
            song.starred = beside.loved.map_or(song.starred, |loved| loved.contains(&song.id));
            let mut told = browse::a_song(&song);
            if let Some(here) = &beside.here {
                told["here"] = here.songs[*at].into();
            }
            told
        });
        json!({"songs": songs.collect::<Vec<_>>(), "next": next(found.len(), from, most), "total": found.len()})
    }

    /// An album of which not all songs are so has `some`: "3 of 12 songs".
    fn form_albums(&self, found: &[(usize, usize, usize)], from: usize, most: usize, beside: &Beside) -> Json {
        let albums = found.iter().skip(from).take(most).map(|(at, some, all)| {
            let mut album = self.album_at(*at);
            album.starred = beside.loved.map_or(album.starred, |loved| loved.contains(&album.id));
            let mut told = browse::an_album(&album);
            told["some"] = (some < all).then(|| format!("{some} of {all} songs")).into();
            if let Some(here) = &beside.here {
                told["here"] = here.albums[*at].into();
            }
            told
        });
        json!({"albums": albums.collect::<Vec<_>>(), "next": next(found.len(), from, most), "total": found.len()})
    }

    /// Puts what the words say of files in the answer to a search, as its `form`: `{says, words, name, line, artists, albums, songs}`.
    /// `albums` and `songs` are the first part of each list, as `form_part` tells the next ones. The answer stays as it is when the
    /// words say nothing of files, and when no song is so but something was found by its name.
    pub fn add_form(&self, answer: &mut Json, words: &str, beside: &Beside) {
        let Some((form, others)) = read(words) else { return };
        let found = self.of_form(&form, &others);
        let has_names = ["artists", "albums", "songs"].iter().any(|kind| answer[kind].as_array().is_some_and(|all| !all.is_empty()));
        if found.songs.is_empty() && found.albums.is_empty() && has_names {
            return;
        }
        let count = |count: usize, one: &str, many: &str| counted(count as u64, one, many).replacen(&count.to_string(), &grouped(count as u64), 1);
        let many = match (found.songs.len(), found.albums.len()) {
            (0, 0) => "no songs".to_string(),
            (songs, 0) => count(songs, "song", "songs"),
            (songs, albums) => format!("{}, {}", count(songs, "song", "songs"), count(albums, "album", "albums")),
        };
        let artists = found.artists.iter().map(|at| {
            let mut told = browse::an_artist(&self.artist_at(*at));
            if let Some(here) = &beside.here {
                told["here"] = here.people[*at].into();
            }
            told
        });
        let (albums, songs) = (self.form_albums(&found.albums, 0, FOUND_ALBUMS, beside), self.form_songs(&found.songs, 0, FOUND_SONGS, beside));
        answer["form"] = told(&form, &others, &format!("{}: {many}", form.told()), artists.collect(), albums, songs);
    }

    /// More of one of the two lists of a form, leaving out the first `from`: `{songs, next, total}` or `{albums, next, total}`. With
    /// `all` everything there is, for a queue.
    pub fn form_part(&self, words: &str, list: &str, from: usize, all: bool, beside: &Beside) -> Result<Json, String> {
        let (form, others) = read(&browse::asked_for(words)?).ok_or("These words say nothing of how a song is stored.")?;
        let found = self.of_form(&form, &others);
        let most = |part: usize| if all { usize::MAX } else { part };
        match list {
            "songs" => Ok(self.form_songs(&found.songs, from, most(SONGS_PAGE), beside)),
            "albums" => Ok(self.form_albums(&found.albums, from, most(PAGE), beside)),
            _ => Err("That is not a list a search has.".to_string()),
        }
    }

    /// For an answer without a connection: each says whether it can be played now.
    pub fn beside(&self, desk: &Desk, server: &Server) -> Beside<'static> {
        Beside { here: Some(self.here(desk, server)), loved: None }
    }
}

/// What to leave out for the ones after these, or none at the end.
fn next(all: usize, from: usize, most: usize) -> Option<usize> {
    from.checked_add(most).filter(|next| *next < all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(typed: &str) -> String {
        read(typed).map_or("-".to_string(), |(form, others)| if others.is_empty() { form.told() } else { format!("{} < {others}", form.told()) })
    }

    #[test]
    fn what_is_said_of_files_is_understood_however_it_is_typed() {
        for (typed, says) in [
            ("24/96|24-96|24 / 96|24–96|24/96 kHz|24/96khz|24-96 KHZ|24/96k|24 bit 96|24bit96|24 BIT 96 khz|24bit/96khz|24bit/96kHz|24-bit 96 kHz|24-bit/96 kHz|24 bits / 96|24 96 khz|(24/96)|[24/96]|96khz/24bit|96 kHz 24 bit|24/96000", "24 bit, 96 kHz"),
            ("16/44.1|16/44|16-44|16 bit 44.1|16/44,1|16bit/44.1khz|16/44100", "16 bit, 44.1 kHz"),
            ("24/44.1|24/44", "24 bit, 44.1 kHz"),
            ("24/48", "24 bit, 48 kHz"),
            ("24/88|24/88.2", "24 bit, 88.2 kHz"),
            ("24/176|24/176.4", "24 bit, 176.4 kHz"),
            ("24/192", "24 bit, 192 kHz"),
            ("32/352|32/352.8", "32 bit, 352.8 kHz"),
            ("32/384", "32 bit, 384 kHz"),
            ("24 bit|24-bit|24bit|24 Bits|24BIT", "24 bit"),
            ("16 bit", "16 bit"),
            ("96 khz|96khz|96 kHz|96k|96 K|96-khz|96 kh|96000 Hz|96000hz", "96 kHz"),
            ("44.1 khz|44.1k|44 khz|44100 hz", "44.1 kHz"),
            ("192 khz|192k", "192 kHz"),
            ("22.05 khz", "22.05 kHz"),
            ("320 kbps|320kbps|320k|320 K|320 kbit/s|320 kb/s|320-kbps", "320 kbps"),
            ("1,411 kbps|1411 kbps", "1,411 kbps"),
            ("192 kbps", "192 kbps"),
            ("flac|FLAC", "FLAC"),
            ("mp3", "MP3"),
            ("mp3 320|320 mp3|MP3 320 kbps|mp3 320k", "MP3, 320 kbps"),
            ("MP3 44.1|mp3 44.1 khz", "MP3, 44.1 kHz"),
            ("aac 256", "AAC, 256 kbps"),
            ("opus", "Opus"),
            ("alac", "ALAC"),
            ("m4a", "M4A"),
            ("lossless", "Lossless"),
            ("hi-res|hires|hi res|Hi-Res", "Hi-res"),
            ("FLAC 24/96|24/96 flac|flac, 24 bit, 96 khz|flac + 24/96", "FLAC, 24 bit, 96 kHz"),
            ("radiohead 24/96|24/96 radiohead|24 bit radiohead 96 khz|radiohead, 24/96", "24 bit, 96 kHz < radiohead"),
            ("24/96 In Rainbows", "24 bit, 96 kHz < In Rainbows"),
            ("24/96 k-pop", "24 bit, 96 kHz < k-pop"),
            ("k.d. lang 24 bit", "24 bit < k.d. lang"),
            ("!!! flac", "FLAC < !!!"),
            ("blink 182 192 khz", "192 kHz < blink 182"),
            ("1999 24 bit", "24 bit < 1999"),
            ("24 bit 1999", "24 bit < 1999"),
            ("opus 64", "Opus < 64"),
        ] {
            for typed in typed.split('|') {
                let (said, wanted) = (is(typed), says);
                assert_eq!(said.replace("radiohead,", "radiohead"), wanted, "{typed}");
            }
        }
    }

    #[test]
    fn what_may_be_a_name_stays_one() {
        for typed in [
            "96", "24", "16", "320", "1999", "44.1", "192", "24K Magic", "24k", "320 days", "320 Days 24", "96 Tears", "99 Problems", "24/7", "24-7", "24 7", "24 96", "24 hours", "16 tons", "48 hours", "7/11", "9/11", "1/24/96", "24/96/12",
            "12-24-96", "96/24", "18/96", "20/96", "24/95", "8 bit", "8-bit love", "808s & heartbreak", "a bit", "bit", "khz", "kbps", "432 hz", "440 Hz", "24 bitter", "hi", "res", "high and dry", "wave", "magic", "mp 3", "100k", "k", "2k", "24/", "/96", "24 b", "", "  ", "!!!",
            "\"24/96\"", "“24 bit”", "96 \"khz\"", "opus27", "flaccid", "24bit/16bit",
        ] {
            assert_eq!(is(typed), "-", "{typed}");
        }
    }
}
