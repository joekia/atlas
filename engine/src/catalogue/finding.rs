//! A search in the list. It finds what Navidrome's own search finds, and a little more: every word has to begin a word of the
//! title, the album or anybody who had a part in it, whatever the capitals, the accents and the marks. It is asked with every
//! letter that is typed, so the names are made ready once (`Words`) and then only looked through.

use std::cmp::Reverse;

use super::formats::Beside;
use super::pages::Known;
use super::*;
use crate::browse::{self, FOUND_ALBUMS, FOUND_ARTISTS, FOUND_SONGS, Json};
use crate::lines::is_a_sign;
use crate::subsonic::Found;

/// Names as they are looked through: small, without accents, in one long text. What stands in brackets is a part of its own, and
/// where a mark stands within a word the part is there without it too, so that "dont", "don't" and "don t" are all found.
///
/// "Don't Stop (Live)" is `don t stop⇥dont stop⇥live⏎`.
pub(super) struct Words {
    text: String,
    /// Where each name ends.
    ends: Vec<usize>,
}

/// What was typed, word by word.
struct Typed {
    words: Vec<Word>,
    /// All of it without spaces: "love song" is how "Lovesong" begins.
    joined: String,
}

struct Word {
    /// With a space where a mark was, and without it.
    forms: Vec<String>,
    /// Signs are written without spaces, so a word in them is looked for anywhere.
    anywhere: bool,
}

/// How what was typed stands to each name of one kind.
struct Hits {
    /// For each word, and each name: 0 when it is not in it, 1 when it begins a word there, 2 when it is one.
    words: Vec<Vec<u8>>,
    /// For each name: 0 when it is what was typed, 1 when it begins with that, 2 else.
    stand: Vec<u8>,
}

/// Small letters without accents, as they are compared. A wide letter is as good as a narrow one, and katakana as hiragana.
fn bare(letter: char, mut put: impl FnMut(char)) {
    match letter {
        _ if letter.is_ascii() => put(letter.to_ascii_lowercase()),
        'ァ'..='ヶ' => put(char::from_u32(letter as u32 - 0x60).unwrap_or(letter)),
        _ if is_a_sign(letter) => put(letter),
        '！'..='～' => put(char::from_u32(letter as u32 - 0xfee0).unwrap_or(letter).to_ascii_lowercase()),
        'Ё' | 'ё' => put('е'),
        // Vietnamese has letters of its own.
        'Ơ' | 'ơ' => put('o'),
        'Ư' | 'ư' => put('u'),
        'Ạ'..='ỹ' => put(match letter {
            ..='ặ' => 'a',
            ..='ệ' => 'e',
            ..='ị' => 'i',
            ..='ợ' => 'o',
            ..='ự' => 'u',
            _ => 'y',
        }),
        _ => plain(letter.encode_utf8(&mut [0; 4])).chars().for_each(put),
    }
}

/// Writes the words of a name behind `out`, with one space between them. A mark within a word is a space too when they stand
/// `apart`, and nothing else. Says whether there was one.
fn spell(name: &str, apart: bool, out: &mut String) -> bool {
    let (began, mut within) = (out.len(), false);
    let (mut space, mut mark) = (false, false);
    for letter in name.chars() {
        if letter.is_whitespace() {
            space = true;
            continue;
        }
        bare(letter, |letter| {
            if !letter.is_alphanumeric() {
                mark = true;
                return;
            }
            if out.len() > began {
                within |= mark && !space;
                if space || (mark && apart) {
                    out.push(' ');
                }
            }
            (space, mark) = (false, false);
            out.push(letter);
        });
    }
    within
}

impl Words {
    /// Of some names each: an artist's, and the one it is sorted by.
    pub(super) fn of<'a, const N: usize>(all: impl Iterator<Item = [&'a str; N]>) -> Words {
        let (mut text, mut ends) = (String::new(), Vec::new());
        for names in all {
            for part in names.iter().flat_map(|name| name.split(['(', ')', '[', ']', '（', '）', '【', '】', '「', '」', '『', '』'])) {
                let began = text.len();
                let within = spell(part, true, &mut text);
                if text.len() > began {
                    text.push('\t');
                }
                if within {
                    spell(part, false, &mut text);
                    text.push('\t');
                }
            }
            text.push('\n');
            ends.push(text.len());
        }
        text.shrink_to_fit();
        Words { text, ends }
    }

    fn hits(&self, typed: &Typed) -> Hits {
        let mut began = 0;
        let stand = self.ends.iter().map(|end| stands(&self.text[std::mem::replace(&mut began, *end)..*end], &typed.joined)).collect();
        Hits { words: typed.words.iter().map(|word| self.with(word)).collect(), stand }
    }

    fn with(&self, word: &Word) -> Vec<u8> {
        let mut hits = vec![0; self.ends.len()];
        for form in &word.forms {
            let mut name = 0;
            for (at, _) in self.text.match_indices(form.as_str()) {
                while self.ends[name] <= at {
                    name += 1;
                }
                let before = self.text[..at].chars().next_back();
                let begins = before.is_none_or(|letter| letter.is_ascii_whitespace() || (is_a_sign(letter) && !word.anywhere));
                if begins || word.anywhere {
                    let ends = self.text.as_bytes()[at + form.len()].is_ascii_whitespace();
                    hits[name] = hits[name].max(if begins && ends { 2 } else { 1 });
                }
            }
        }
        hits
    }
}

/// How a name stands to what was typed, spaces aside (`Hits::stand`). The best of its parts counts.
fn stands(name: &str, joined: &str) -> u8 {
    let parts = name.trim_end().split('\t').map(|part| {
        let mut letters = part.bytes().filter(|letter| *letter != b' ');
        let begins = !part.is_empty() && joined.bytes().all(|wanted| letters.next() == Some(wanted));
        if !begins { 2 } else { u8::from(letters.next().is_some()) }
    });
    parts.min().unwrap_or(2)
}

impl Typed {
    fn of(words: &str) -> Typed {
        let mut joined = String::new();
        let words = words.split_whitespace().filter_map(|typed| {
            let (mut apart, mut whole) = (String::new(), String::new());
            if spell(typed, true, &mut apart) {
                spell(typed, false, &mut whole);
            }
            joined.extend(apart.chars().filter(|letter| *letter != ' '));
            let anywhere = apart.chars().any(is_a_sign);
            (!apart.is_empty()).then(|| Word { forms: [apart, whole].into_iter().filter(|form| !form.is_empty()).collect(), anywhere })
        });
        let words = words.collect();
        Typed { words, joined }
    }
}

/// How good a find is, the best first: it is the name, the name begins with it, every word is one of the name, every word begins
/// one, some do, and none: then it was found by who made it or by what it is on.
fn worth(hits: &Hits, at: usize) -> u8 {
    let (mut worst, mut best) = (2, 0);
    for word in &hits.words {
        worst = worst.min(word[at]);
        best = best.max(word[at]);
    }
    match (hits.stand[at], worst, best) {
        (stand @ ..2, _, _) => stand,
        (_, 2, _) => 2,
        (_, 1, _) => 3,
        (_, _, 1..) => 4,
        _ => 5,
    }
}

impl Known {
    /// As `browse::search` tells it, with `offline`, and `here` for each song, album and artist: whether it can be played now. What
    /// is here comes first, and what is not is still shown.
    pub fn search(&self, desk: &Desk, server: &Server, words: &str) -> Result<Json, String> {
        let words = browse::asked_for(words)?;
        let here = self.here(desk, server);
        let places = if words.is_empty() { Default::default() } else { self.find(&words, &here) };
        let [artists, albums, songs] = &places;
        let found = Found {
            artists: artists.iter().map(|at| self.artist_at(*at)).collect(),
            albums: albums.iter().map(|at| self.album_at(*at)).collect(),
            songs: songs.iter().map(|at| self.song_at(*at)).collect(),
        };
        let mut page = browse::found_page(&words, found);
        for (kind, places, here) in [("artists", artists, &here.people), ("albums", albums, &here.albums), ("songs", songs, &here.songs)] {
            for (one, at) in page[kind].as_array_mut().into_iter().flatten().zip(places) {
                one["here"] = here[*at].into();
            }
        }
        page["offline"] = true.into();
        self.add_form(&mut page, &words, &Beside { here: Some(here), loved: None });
        Ok(page)
    }

    /// The places of the artists, albums and songs that were found, the best first, one more of each than is shown.
    fn find(&self, words: &str, here: &super::pages::Here) -> [Vec<usize>; 3] {
        let (list, stands) = (&self.list, self.stands(words));
        let artists = (0..list.people.len()).filter(|at| self.is_artist(&stands, *at));
        let artists = artists.map(|at| (!here.people[at], stands.artist(at), Reverse(list.people[at].albums), at));
        let records = (0..list.albums.len()).filter(|at| self.is_album(&stands, *at));
        let records = records.map(|at| (!here.albums[at], worth(&stands.albums, at), Reverse(0), at));
        // Of two that are as good the one that is played more.
        let tracks = (0..list.songs.len()).filter(|at| self.is_song(&stands, *at));
        let tracks = tracks.map(|at| (!here.songs[at], worth(&stands.songs, at), Reverse(list.songs[at].plays), at));
        [best(artists, FOUND_ARTISTS + 1), best(records, FOUND_ALBUMS + 1), best(tracks, FOUND_SONGS + 1)]
    }

    /// How these words stand to every name there is.
    pub(super) fn stands(&self, words: &str) -> Stands {
        let list = &self.list;
        let typed = Typed::of(words);
        // Of "!!!" nothing is left. Then it is looked for as it was typed.
        let as_typed = |names: &mut dyn Iterator<Item = &str>| {
            let (hits, stand) = names.map(|name| (u8::from(name.contains(words)), if name == words { 0 } else { 2 - u8::from(name.starts_with(words)) })).unzip();
            Hits { words: vec![hits], stand }
        };
        let bare = typed.words.is_empty();
        Stands {
            people: if bare { as_typed(&mut list.people.iter().map(|one| &*one.name)) } else { self.people.hits(&typed) },
            albums: if bare { as_typed(&mut list.albums.iter().map(|one| &*one.name)) } else { self.albums.hits(&typed) },
            songs: if bare { as_typed(&mut list.songs.iter().map(|one| &*one.title)) } else { self.songs.hits(&typed) },
            credits: if bare { as_typed(&mut list.names.iter().map(|name| &**name)) } else { self.credits.hits(&typed) },
        }
    }

    pub(super) fn is_artist(&self, stands: &Stands, at: usize) -> bool {
        stands.people.stand[at] < 2 || stands.people.words.iter().all(|word| word[at] > 0)
    }

    pub(super) fn is_album(&self, stands: &Stands, at: usize) -> bool {
        stands.are_in(&stands.albums, at, self.list.albums[at].artist, &self.on[at], None)
    }

    pub(super) fn is_song(&self, stands: &Stands, at: usize) -> bool {
        let song = &self.list.songs[at];
        stands.are_in(&stands.songs, at, song.artist, &song.by, song.album)
    }
}

/// How what was typed stands to every name in the list.
pub(super) struct Stands {
    people: Hits,
    albums: Hits,
    songs: Hits,
    credits: Hits,
}

impl Stands {
    /// Whether every word is in one of the names: its own, or those that belong to it.
    fn are_in(&self, own: &Hits, at: usize, credit: u32, by: &[u32], album: Option<u32>) -> bool {
        own.stand[at] < 2
            || (0..own.words.len()).all(|word| {
                own.words[word][at] > 0
                    || self.credits.words[word][credit as usize] > 0
                    || by.iter().any(|one| self.people.words[word][*one as usize] > 0)
                    || album.is_some_and(|album| self.albums.words[word][album as usize] > 0)
            })
    }

    /// How good a find an artist is.
    pub(super) fn artist(&self, at: usize) -> u8 {
        worth(&self.people, at)
    }
}

fn best(found: impl Iterator<Item = (bool, u8, Reverse<u32>, usize)>, most: usize) -> Vec<usize> {
    let mut all: Vec<_> = found.collect();
    if all.len() > most {
        all.select_nth_unstable(most);
        all.truncate(most);
    }
    all.sort_unstable();
    all.into_iter().map(|(_, _, _, at)| at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spelled(name: &str) -> String {
        Words::of([[name]].into_iter()).text.replace('\t', "|").trim_end().to_string()
    }

    #[test]
    fn a_name_is_made_ready_to_be_found() {
        assert_eq!(spelled("Don't Stop (Live)"), "don t stop|dont stop|live|");
        assert_eq!(spelled("High & Dry, Pt. 2"), "high dry pt 2|");
        assert_eq!(spelled("Ágætis Øre Straße"), "agaetis ore strasse|");
        assert_eq!(spelled("ラブ・ソング　（Ｌｏｖｅ）"), "らぶ そんぐ|らぶそんぐ|love|");
        assert_eq!(spelled("Người Ấy"), "nguoi ay|");
        assert_eq!(spelled("!!!"), "");
    }

    #[test]
    fn how_a_name_stands_to_what_was_typed() {
        let stand = |name: &str, typed: &str| Words::of([[name]].into_iter()).hits(&Typed::of(typed)).stand[0];
        assert_eq!([stand("Love Song (Live)", "love song"), stand("Lovesong", "Love Song"), stand("Don't", "dont")], [0, 0, 0]);
        assert_eq!([stand("Love Songs", "love song"), stand("My Love Song", "love song"), stand("Love", "love song")], [1, 2, 2]);
    }

    #[test]
    fn a_word_is_found_where_one_begins() {
        let hits = |name: &str, typed: &str| Words::of([[name]].into_iter()).hits(&Typed::of(typed)).words.iter().map(|word| word[0]).collect::<Vec<_>>();
        assert_eq!(hits("Hunting for Witches", "witch hunt"), [1, 1]);
        assert_eq!(hits("Hunting for Witches", "for unting"), [2, 0]);
        assert_eq!([hits("a-ha", "a-ha"), hits("a-ha", "aha"), hits("Aha!", "a-ha")], [[2], [2], [2]]);
        assert_eq!([hits("T.N.T.", "tnt"), hits("TNT", "t.n.t."), hits("AC/DC", "acd")], [[2], [2], [1]]);
        // Signs anywhere, letters beside them where they begin.
        assert_eq!([hits("初恋LOVE", "恋"), hits("初恋LOVE", "love"), hits("初恋LOVE", "ove")], [[1], [2], [0]]);
        assert_eq!(hits("ラブソング", "そんぐ"), [1]);
    }
}
