//! Finding a song by a line of its words without a connection: in the lyrics that are kept on this device, as they are sung, as
//! they sound in our letters, and what they mean in English. With a connection Atlas looks through all of them (`lines`).

use std::cmp::Reverse;

use serde_json::{Value, json};

use super::pages::Known;
use super::*;
use crate::browse::Json;
use crate::lines::{self, is_a_sign, letters};
use crate::offline::Snapshots;

/// The most songs of a list, as Atlas has it.
const MOST: usize = 40;
/// How the three ways a line is written are called in a page of lyrics, and which of them is a sound.
const WAYS: [(&str, bool); 3] = [("text", false), ("sound", true), ("english", false)];

/// The lyrics that are kept, as they are looked through: for each song its place, and its lines in each of the ways.
pub(super) struct Sung(Vec<(usize, [String; 3])>);

fn spelled(text: &str, joined: bool, by_sound: bool) -> String {
    letters(text, joined, by_sound).into_iter().map(|(letter, _)| letter).collect()
}

/// One line. Signs are looked for without the spaces between them, so a line in them is there without any too.
fn a_line(text: &str, by_sound: bool) -> String {
    let apart = spelled(text, by_sound, by_sound);
    if text.chars().any(is_a_sign) { format!("{apart}\t{}", spelled(text, true, by_sound)) } else { apart }
}

fn page_of(pages: &Snapshots, server: &Server, song: &str) -> Option<Json> {
    pages.kept(server, &format!("lyrics/{song}"))
}

/// Where these words stand in the lines of a song: how well, the best first, and in which line.
fn place_in(text: &str, wanted: &str, by_sound: bool) -> Option<(u8, usize)> {
    let line = |at: usize| text[..at].matches('\n').count();
    let begins = |at: &usize| text[..*at].chars().next_back().is_none_or(|letter| letter.is_ascii_whitespace() || is_a_sign(letter));
    let all = || text.match_indices(wanted).map(|(at, _)| at);
    if let Some(at) = all().find(begins) {
        return Some((if by_sound { 2 } else { 0 }, line(at)));
    }
    if let Some(at) = all().next() {
        return Some((if by_sound { 2 } else { 1 }, line(at)));
    }
    // Not in a row: all of them in one line.
    let has = |line: &str, word: &str| line.match_indices(word).any(|(at, _)| at == 0 || line.as_bytes()[at - 1].is_ascii_whitespace());
    let one = (wanted.contains(' ')).then(|| text.split('\n').position(|line| wanted.split(' ').all(|word| has(line, word))))??;
    Some((3, one))
}

impl Known {
    fn sung(&self, pages: &Snapshots, server: &Server) -> &Sung {
        self.sung.get_or_init(|| {
            let songs = self.list.songs.iter().enumerate().filter_map(|(at, song)| {
                let page = page_of(pages, server, &song.id)?;
                let lines = page["lines"].as_array()?;
                Some((at, WAYS.map(|(way, by_sound)| lines.iter().map(|line| a_line(line[way].as_str().unwrap_or_default(), by_sound)).collect::<Vec<_>>().join("\n"))))
            });
            Sung(songs.collect())
        })
    }

    /// As `lines::found` tells it, with `offline`, and `here` for each song. What is here comes first.
    pub fn lines(&self, desk: &Desk, server: &Server, pages: &Snapshots, words: &str, all: Option<&str>) -> Json {
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        let signs = words.chars().any(is_a_sign);
        let wanted = WAYS.map(|(_, by_sound)| spelled(&words, signs || by_sound, by_sound));
        let here = self.here(desk, server);
        // As little as Atlas looks for: three letters, or two signs.
        let enough = wanted[0].chars().count() >= if signs { 2 } else { 3 };
        let (mut sung, mut english) = (Vec::new(), Vec::new());
        for (at, texts) in self.sung(pages, server).0.iter().filter(|_| enough) {
            let find = |way: usize| place_in(&texts[way], &wanted[way], WAYS[way].1).map(|(worth, line)| (!here.songs[*at], worth, Reverse(self.list.songs[*at].plays), *at, line, way));
            // A song is in one of the two.
            match [find(0), find(1)].into_iter().flatten().min() {
                Some(found) => sung.push(found),
                None => english.extend(find(2)),
            }
        }
        let list = |mut found: Vec<(bool, u8, Reverse<u32>, usize, usize, usize)>| {
            found.sort_unstable();
            let results = found.iter().take(MOST).filter_map(|(_, _, _, at, line, way)| {
                let song = &self.list.songs[*at];
                let line = page_of(pages, server, &song.id)?["lines"].get_mut(*line)?.take();
                let how = ["words", "sound", "english"][*way];
                let seconds = line["at"].as_f64().map(|at| at / 1000.0);
                Some(json!({"id": *song.id, "title": *song.title, "artist": self.song_at(*at).artist, "line": line["text"], "sound": line["sound"], "english": line["english"], "how": how, "at": seconds}))
            });
            json!({"total": found.len(), "results": results.collect::<Vec<Value>>()})
        };
        let mut answer = list(sung);
        answer["english"] = list(english);
        let song = |id: &str| {
            let at = self.list.songs.iter().position(|song| *song.id == *id)?;
            let mut song = crate::browse::a_song(&self.song_at(at));
            song["here"] = here.songs[at].into();
            Some(song)
        };
        let mut told = lines::told(&song, &words, all, "", &answer);
        told["offline"] = true.into();
        told
    }
}
