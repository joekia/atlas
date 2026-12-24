//! How two artists are connected: the shortest chain of people between them, with a song for every step.
//!
//! Two are linked when one of them is on a song of the other's, or when an album is by both. A chain goes over who made
//! the music (they played, sang, wrote, arranged or produced). Somebody who only recorded, mixed or mastered is in it
//! where there is no other way: a studio's engineer connects everyone.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};

use serde_json::{Value, json};

use super::{Book, COUNTS, Credits, a_person, close, is_nobody, letters, sentence, words};
use crate::browse::{Json, songs_in};
use crate::subsonic::Server;

/// What a step costs. The numbers are large so that they can be whole.
const STEP: u64 = 1_000_000;
/// Between chains of one length, the one with the closer people is better by this much a step at most. Even the longest
/// chain does not make up for one step more with it.
const CLOSER: f64 = 40_000.0;
/// Over somebody who only recorded or mixed, and over somebody who only mastered it or lent a hand.
const DESK: u64 = 100 * STEP;
const LAST: u64 = 130 * STEP;
/// What it costs to go over somebody who was in a chain that has been on show.
const AGAIN: u64 = STEP * 6 / 5;
/// Another way may be this much longer than the shortest.
const LONGER: usize = 4;
/// Two artists that are drawn have this many between them, when there are such.
const DRAWN: std::ops::RangeInclusive<usize> = 2..=5;
/// The song for a step is looked for on this many albums. More are not asked for.
const ALBUMS: usize = 4;

/// What a page asks for.
pub struct Ask {
    /// Navidrome's ids of the two artists. One that is not given is drawn.
    pub from: Option<String>,
    pub to: Option<String>,
    /// The chains that were on show (`through` of each), when it asks for another way.
    pub seen: Vec<Vec<String>>,
    /// What the drawing goes by: the same words draw the same two.
    pub luck: String,
    /// False when it is enough to know who the two are, and how many are between them.
    pub whole: bool,
}

/// A song that links two.
struct Proof<'a> {
    song: &'a str,
    /// Whose credit it is. None when the album is by both.
    who: Option<usize>,
    weight: f64,
}

/// Everyone, by their place: the people of the book first, and after them the artists nobody names on a song.
struct Web<'a> {
    book: &'a Book,
    ids: Vec<&'a str>,
    at: HashMap<&'a str, usize>,
    links: Vec<Vec<Proof<'a>>>,
    /// Whom each is linked with, and by which of the links.
    near: Vec<BTreeMap<usize, usize>>,
}

/// An artist of the library who has a page.
struct Artist<'a> {
    id: &'a str,
    name: &'a str,
    /// Their place in the web, when Atlas knows them.
    node: Option<usize>,
    told: &'a Json,
}

/// The way to everyone from one of them: what it costs, how many steps it is, and who is before them.
type Ways = Vec<Option<(u64, usize, usize)>>;

impl<'a> Web<'a> {
    fn new(book: &'a Book) -> Web<'a> {
        let mut ids: Vec<&str> = book.people.iter().map(|person| person.id.as_str()).collect();
        let mut at: HashMap<&str, usize> = book.at.iter().map(|(id, at)| (id.as_str(), *at)).collect();
        let mut others: Vec<&str> = book.artists.keys().map(String::as_str).filter(|id| !book.at.contains_key(*id)).collect();
        others.sort_unstable();
        for id in others {
            at.insert(id, ids.len());
            ids.push(id);
        }
        let near = vec![BTreeMap::new(); ids.len()];
        let mut web = Web { book, ids, at, links: Vec::new(), near };
        // In one order, so that the same question has the same answer.
        let mut songs: Vec<&String> = book.songs.keys().collect();
        songs.sort_unstable();
        for song in songs {
            let (album, named) = &book.songs[song];
            let own: Vec<usize> = book.albums[*album].1.iter().filter(|artist| book.artists.contains_key(*artist)).filter_map(|artist| web.at.get(artist.as_str()).copied()).collect();
            let mut did: BTreeMap<usize, f64> = BTreeMap::new();
            for (who, what) in named {
                let most = did.entry(*who).or_default();
                *most = most.max(book.what[*what].weight);
            }
            did.retain(|who, _| !own.contains(who) && !is_nobody(&book.people[*who].name));
            for (nth, artist) in own.iter().enumerate() {
                for (who, weight) in &did {
                    web.link(*artist, *who, Proof { song, who: Some(*who), weight: *weight });
                }
                for other in own[nth + 1..].iter().filter(|other| *other != artist) {
                    web.link(*artist, *other, Proof { song, who: None, weight: 3.0 });
                }
            }
        }
        web
    }

    fn link(&mut self, one: usize, other: usize, proof: Proof<'a>) {
        let at = *self.near[one].entry(other).or_insert(self.links.len());
        if at == self.links.len() {
            self.links.push(Vec::new());
            self.near[other].insert(one, at);
        }
        self.links[at].push(proof);
    }

    /// The most that was done on any of a link's songs.
    fn weight(&self, link: usize) -> f64 {
        self.links[link].iter().map(|proof| proof.weight).fold(0.0, f64::max)
    }

    fn cost(&self, link: usize) -> u64 {
        let weight = self.weight(link);
        let near = close(weight, self.links[link].len()) / 20.0;
        let far = (CLOSER * (1.0 - near.min(1.0))) as u64;
        far + if weight >= COUNTS { STEP } else if weight > 0.0 { DESK } else { LAST }
    }

    /// The best way from here to everyone. `worn` is what it costs beside that to go over somebody.
    fn ways(&self, from: usize, worn: &HashMap<usize, u64>) -> Ways {
        let mut ways: Ways = vec![None; self.ids.len()];
        let mut done = vec![false; self.ids.len()];
        ways[from] = Some((0, 0, from));
        let mut next = BinaryHeap::from([Reverse((0, 0, from))]);
        while let Some(Reverse((cost, steps, here))) = next.pop() {
            if std::mem::replace(&mut done[here], true) {
                continue;
            }
            for (there, link) in &self.near[here] {
                let way = (cost + self.cost(*link) + worn.get(there).copied().unwrap_or(0), steps + 1, here);
                if !done[*there] && ways[*there].is_none_or(|known| way < known) {
                    ways[*there] = Some(way);
                    next.push(Reverse((way.0, way.1, *there)));
                }
            }
        }
        ways
    }

    /// The best chain that was not on show yet, the two at its ends included. None when nobody links them, or every way
    /// was on show that is not much longer than the shortest.
    fn chain(&self, from: usize, to: usize, seen: &[Vec<String>]) -> Option<Vec<usize>> {
        let shortest = self.ways(from, &HashMap::new())[to]?.1;
        let mut worn: HashMap<usize, u64> = HashMap::new();
        for one in seen.iter().flatten().filter_map(|id| self.at.get(id.as_str())) {
            *worn.entry(*one).or_default() += AGAIN;
        }
        let ways = self.ways(from, &worn);
        let mut chain = vec![to];
        while let Some(one) = chain.last().copied().filter(|one| *one != from) {
            chain.push(ways[one]?.2);
        }
        chain.reverse();
        let known = seen.iter().any(|through| *through == self.through(&chain));
        (!known && chain.len() - 1 <= shortest + LONGER).then_some(chain)
    }

    /// The ids of those between the two, which is what a chain is known by.
    fn through(&self, chain: &[usize]) -> Vec<String> {
        chain[1..chain.len() - 1].iter().map(|one| self.ids[*one].to_string()).collect()
    }
}

impl Credits {
    /// The library's artists, with how many people are between each of them and the one with the id `other`:
    /// `[{id, name, between}]`. `between` is null for whom nothing links with that one. Without `other` it is true or
    /// false: whether anything links them with anyone. `artists` are the library's, filed by letter (`browse::artists`).
    pub fn chain_ends(&self, server: &Server, artists: &Json, other: Option<&str>) -> Result<Json, String> {
        let (_, book) = self.book(server)?;
        let web = Web::new(&book);
        let all = known(&web, artists);
        let ways = other.and_then(|id| all.iter().find(|one| one.id == id)).and_then(|one| one.node).map(|from| web.ways(from, &HashMap::new()));
        Ok(all
            .iter()
            .map(|one| {
                let between = match (&ways, other) {
                    (Some(ways), _) => json!(one.node.and_then(|at| ways[at]).filter(|(_, steps, _)| *steps > 0).map(|(_, steps, _)| steps - 1)),
                    (None, Some(_)) => Value::Null,
                    (None, None) => json!(one.node.is_some_and(|at| links_to_others(&web, at))),
                };
                json!({"id": one.id, "name": one.name, "between": between})
            })
            .collect())
    }

    /// The chain between two artists: `{from, to, between, people, links, through, more}`. `from` and `to` are the two as
    /// the library lists them. `between` is null when nobody links them, and the rest is empty then. `people` is everyone
    /// from the one to the other, `{id, name, photo, songs, artist}`: `id` leads to their songs (null for who is named on
    /// none), and `artist` to their own page when they have one. `links` is what is between each two of them, `{song, who,
    /// did, desk}`: the song, whose credit on it (a place in `people`) and what they did, or that it is an album of both.
    /// `desk` is true when they only recorded or mixed. `through` is what the page sends back as one of `seen`, and
    /// `more` says that there is another way. `album` hands over an album's page.
    pub fn chain(&self, server: &Server, artists: &Json, ask: &Ask, album: &(dyn Fn(&str) -> Result<Json, String> + Sync)) -> Result<Json, String> {
        let (_, book) = self.book(server)?;
        let web = Web::new(&book);
        let all = known(&web, artists);
        let find = |id: &Option<String>| match id {
            Some(id) => all.iter().find(|one| one.id == id).map(Some).ok_or("That artist is not in the library any more."),
            None => Ok(None),
        };
        let (from, to) = match (find(&ask.from)?, find(&ask.to)?) {
            (Some(from), Some(to)) => (from, to),
            (Some(from), None) => (from, draw_to(&web, &all, from, &ask.luck).ok_or("Nobody links that artist with another one in the library yet.")?),
            (None, Some(to)) => (draw_to(&web, &all, to, &ask.luck).ok_or("Nobody links that artist with another one in the library yet.")?, to),
            (None, None) => draw_two(&web, &all, &ask.luck).ok_or("Nobody links two of your artists yet. That changes once Atlas knows who made more of your songs.")?,
        };
        // The library can have one artist twice, under names that are only written differently.
        if from.id == to.id || (from.node.is_some() && from.node == to.node) {
            return Err("Pick two different artists.".to_string());
        }
        let nothing = json!({"from": from.told, "to": to.told, "between": null, "people": [], "links": [], "through": [], "more": false});
        let (Some(one), Some(other)) = (from.node, to.node) else { return Ok(nothing) };
        // Once every way was on show, it starts from the first again.
        let mut seen = ask.seen.clone();
        let chain = match web.chain(one, other, &seen) {
            None if !seen.is_empty() => {
                seen.clear();
                web.chain(one, other, &[])
            }
            chain => chain,
        };
        let Some(chain) = chain else { return Ok(nothing) };
        let mut told = nothing;
        told["between"] = json!(chain.len() - 2);
        if !ask.whole {
            return Ok(told);
        }
        let through = web.through(&chain);
        let pages: HashMap<usize, &str> = all.iter().filter_map(|artist| Some((artist.node?, artist.id))).collect();
        told["people"] = chain
            .iter()
            .map(|at| {
                let artist = json!({"artist": pages.get(at)});
                if *at < book.people.len() {
                    return a_person(&book, *at, artist);
                }
                json!({"id": null, "name": book.artists[web.ids[*at]], "photo": null, "songs": 0, "artist": artist["artist"]})
            })
            .collect();
        let links: Vec<usize> = chain.windows(2).map(|two| web.near[two[0]][&two[1]]).collect();
        told["links"] = songs_for(&web, &links, album)
            .into_iter()
            .zip(chain.windows(2))
            .zip(&links)
            .map(|(((song, who, did), two), link)| json!({"song": song, "who": two.iter().position(|one| Some(*one) == who), "did": did, "desk": web.weight(*link) < COUNTS}))
            .collect();
        // As the page would ask for the next one.
        seen.push(through.clone());
        told["more"] = json!(web.chain(one, other, &seen).is_some());
        told["through"] = json!(through);
        Ok(told)
    }
}

/// The library's artists, each with their place in the web.
fn known<'a>(web: &Web, artists: &'a Json) -> Vec<Artist<'a>> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut named: Vec<_> = web.book.artists.iter().collect();
    named.sort_unstable();
    for (id, name) in named {
        at.entry(letters(name)).or_insert(web.at[id.as_str()]);
    }
    let all = artists.as_array().into_iter().flatten().flat_map(|letter| letter["artists"].as_array().into_iter().flatten());
    all.filter_map(|told| {
        let (id, name) = (told["id"].as_str()?, told["name"].as_str().unwrap_or_default());
        Some(Artist { id, name, node: at.get(&letters(name)).copied(), told })
    })
    .collect()
}

/// Whether anything links this one with another artist of the library.
fn links_to_others(web: &Web, at: usize) -> bool {
    web.ways(at, &HashMap::new()).iter().enumerate().any(|(other, way)| other != at && way.is_some() && web.book.artists.contains_key(web.ids[other]))
}

/// A number out of some words, the same for the same ones (FNV-1a).
fn number(words: &str) -> usize {
    let mixed = words.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |all, byte| (all ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    // Its high half is the better mixed one.
    (mixed >> 32) as usize
}

/// Whom this artist can be put with: everyone with some people between them, or, when `any` will do, everyone linked.
fn others<'a, 'b>(web: &Web, all: &'b [Artist<'a>], from: &Artist, any: bool) -> Vec<&'b Artist<'a>> {
    let Some(node) = from.node else { return Vec::new() };
    let ways = web.ways(node, &HashMap::new());
    let steps = |one: &Artist| one.node.filter(|_| one.id != from.id).and_then(|at| ways[at]).map_or(0, |(_, steps, _)| steps);
    all.iter().filter(|one| if any { steps(one) > 0 } else { DRAWN.contains(&steps(one).saturating_sub(1)) }).collect()
}

fn drawn<'a, 'b>(from: &[&'b Artist<'a>], luck: &str) -> Option<&'b Artist<'a>> {
    from.get(number(luck).checked_rem(from.len())?).copied()
}

/// Another artist for this one: with some people between them when there is such a one.
fn draw_to<'a, 'b>(web: &Web, all: &'b [Artist<'a>], from: &Artist, luck: &str) -> Option<&'b Artist<'a>> {
    [false, true].into_iter().find_map(|any| drawn(&others(web, all, from, any), &format!("to {luck}")))
}

fn draw_two<'a, 'b>(web: &Web, all: &'b [Artist<'a>], luck: &str) -> Option<(&'b Artist<'a>, &'b Artist<'a>)> {
    [false, true].into_iter().find_map(|any| {
        let some: Vec<&Artist> = all.iter().filter(|one| !others(web, all, one, any).is_empty()).collect();
        let from = drawn(&some, &format!("from {luck}"))?;
        Some((from, draw_to(web, all, from, luck)?))
    })
}

/// A song for each of the links, whose credit it is and what they did: one where they did the most, and of those the
/// one that is loved or was played most. No song is taken twice while there is another.
fn songs_for(web: &Web, links: &[usize], album: &(dyn Fn(&str) -> Result<Json, String> + Sync)) -> Vec<(Json, Option<usize>, String)> {
    let book = web.book;
    let best: Vec<Vec<&Proof>> = links
        .iter()
        .map(|link| {
            let most = web.weight(*link);
            web.links[*link].iter().filter(|proof| proof.weight >= most).collect()
        })
        .collect();
    let mut ids: Vec<&str> = Vec::new();
    for proofs in &best {
        let mut on: BTreeMap<usize, usize> = BTreeMap::new();
        for proof in proofs {
            *on.entry(book.songs[proof.song].0).or_default() += 1;
        }
        let mut on: Vec<(usize, usize)> = on.into_iter().collect();
        on.sort_by_key(|(_, count)| Reverse(*count));
        for (at, _) in on.into_iter().take(ALBUMS) {
            let id = book.albums[at].0.as_str();
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    // Without a connection, or an album, the chain is still one. It has no song at that step then.
    let (songs, _) = songs_in(&ids, album);
    let mut taken: HashSet<&str> = HashSet::new();
    best.into_iter()
        .map(|proofs| {
            let found = proofs.iter().filter_map(|proof| Some((*proof, songs.get(proof.song)?)));
            let found = found.max_by_key(|(proof, song)| {
                let plays: u64 = song["facts"]["plays"].as_str().and_then(|plays| plays.split(' ').next()?.parse().ok()).unwrap_or(0);
                (!taken.contains(proof.song), song["loved"] == json!(true), plays, Reverse(proof.song))
            });
            let (proof, song) = found.map_or_else(|| (proofs[0], Value::Null), |(proof, song)| (proof, song.clone()));
            taken.insert(proof.song);
            let did = match proof.who {
                Some(who) => sentence(&words(book.songs[proof.song].1.iter().filter(|(one, _)| *one == who).map(|(_, what)| &book.what[*what]))),
                None => "An album of both".to_string(),
            };
            (song, proof.who, did)
        })
        .collect()
}
