//! Today's date in other years: which of them have listens on it, how many, who it was mostly and some of the covers. And
//! one such day whole, to be heard again.
//!
//! A day is History's own: what it finds when that date is typed. It goes from midnight to midnight where the page is, by
//! the clock as it was on that date. A listen belongs to the day it began on, so a sitting that runs over midnight is cut
//! there, and what is counted is what is played.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use serde_json::json;

use super::{Heard, History, Item, Past, date_typed, known};
use crate::browse::Json;
use crate::days::{Zone, date, day, is_real};
use crate::subsonic::Server;
use crate::when::short;

/// How many covers a day has at most.
const COVERS: usize = 4;
/// How many artists are named at most.
const NAMES: usize = 3;

impl History {
    /// Today's date in the years before this one:
    ///
    /// - `today`: the date it is about, as "2026-12-23".
    /// - `years`: newest first, only the ones that have listens then:
    ///   `[{day, year, date, name, listens, here, songs, missing, who, mostly, others, covers}]`. `day` names it to
    ///   `day_again`, `date` is the day as it is typed, `name` what a queue calls it. `here` is how many of the listens can be
    ///   played, and `songs` how many different songs those are. `missing` is how many different songs are not in the library.
    ///   `who` has the artists heard most then, or only the first when more than half of it was theirs (`mostly`), and
    ///   `others` is how many there were besides. `covers` are ids of the library's albums, the most played first.
    /// - `dots`: what the cover is drawn from (docs/DIAL.md), `[{year, cover, heard}]`: every year from the first one with
    ///   listens to last year, oldest first. `cover` is that day's most played album, when any of it is in the library.
    /// - `behind`: true when the list ends before last year's day does, so that Atlas may know more of it.
    pub fn this_day(&self, server: &Server, now: i64, zone: &Zone) -> Result<Json, String> {
        Ok(self.past(server)?.this_day(now, zone))
    }

    /// The songs of a day, whole, in the order they were heard, as `sitting` has them. With `once` a song that was heard
    /// again stands there only the first time, as in a playlist. With `missing` the ones that are not in the library stand
    /// among them, each in its place, as `{id, title, artist, album, nth}` with an `id` that is null.
    pub fn day_again(&self, server: &Server, one: i64, zone: &Zone, once: bool, missing: bool, album: &(dyn Fn(&str) -> Result<Json, String> + Sync)) -> Result<Json, String> {
        let past = self.past(server)?;
        let mut seen = HashSet::new();
        let heard: Vec<(usize, usize)> = past.on(one, zone).map(|at| past.of[at]).enumerate().filter(|(_, item)| !once || seen.insert(*item)).collect();
        let mut songs = past.whole(heard.iter().copied().filter(|(_, item)| past.album_here(*item).is_some()).collect(), album)?;
        if let (true, Some(songs)) = (missing, songs.as_array_mut()) {
            songs.extend(heard.iter().filter(|(_, item)| past.is_missing(*item)).map(|(nth, item)| {
                let Item { title, artist, album, .. } = &past.items[*item];
                json!({"id": null, "title": title, "artist": artist, "album": album.map_or("", |album| &past.albums[album].title), "nth": nth})
            }));
            songs.sort_by_key(|song| song["nth"].as_u64());
        }
        Ok(songs)
    }
}

impl Past {
    /// The listens of a day. They stand in the order of time.
    fn on(&self, one: i64, zone: &Zone) -> Range<usize> {
        let before = |time: i64| self.at.partition_point(|at| *at < time);
        before(zone.starts(one))..before(zone.starts(one + 1))
    }

    /// The album a song is played from, or nothing when it can't be played: it is not in the library.
    fn album_here(&self, item: usize) -> Option<usize> {
        known(&self.items[item].id).and(self.items[item].album).filter(|album| known(&self.albums[*album].id).is_some())
    }

    /// Whether a song is not in the library, as History shows it. One that is there but whose album nobody knows is not missing:
    /// it can't be played either, but there is nothing to get.
    fn is_missing(&self, item: usize) -> bool {
        known(&self.items[item].id).is_none()
    }

    fn this_day(&self, now: i64, zone: &Zone) -> Json {
        let (year, month, of_month) = date(zone.of(now).0);
        let first = self.years(zone).map_or(year, |(first, _)| first);
        // There is no February 29 in most years, and no other day stands in for it.
        let years: Vec<Json> = (first..year).rev().filter(|year| is_real(*year, month, of_month)).filter_map(|year| self.a_day(day(year, month, of_month), zone)).collect();
        let last_year = zone.starts(day(year - 1, month, of_month) + 1);
        let dots: Vec<Json> = (first..year).map(|year| {
            let its = years.iter().find(|one| one["year"] == year);
            json!({"year": year, "cover": its.map(|one| &one["covers"][0]), "heard": its.is_some()})
        }).collect();
        json!({"today": format!("{year}-{:02}-{of_month:02}", month + 1), "years": years, "dots": dots, "behind": self.at.last().is_none_or(|time| *time < last_year)})
    }

    /// What there is to say of a day, or nothing when nothing was heard.
    fn a_day(&self, one: i64, zone: &Zone) -> Option<Json> {
        let all = self.on(one, zone);
        if all.is_empty() {
            return None;
        }
        let (mut artists, mut albums): (HashMap<usize, Heard>, HashMap<usize, Heard>) = Default::default();
        let (mut here, mut songs, mut missing) = (0, HashSet::new(), HashSet::new());
        for at in all.clone() {
            if self.album_here(self.of[at]).is_some() {
                here += 1;
                songs.insert(self.of[at]);
            } else if self.is_missing(self.of[at]) {
                missing.insert(self.of[at]);
            }
            let item = &self.items[self.of[at]];
            let album = item.album.filter(|album| known(&self.albums[*album].id).is_some());
            for heard in [Some(artists.entry(item.who).or_default()), album.map(|album| albums.entry(album).or_default())].into_iter().flatten() {
                (heard.times, heard.last) = (heard.times + 1, at);
            }
        }
        let artists = most_first(artists);
        let named: Vec<&str> = artists.iter().filter_map(|(who, _)| known(&self.who[*who])).collect();
        let mostly = named.len() > 1 && artists[0].1.times as usize * 2 > all.len() && known(&self.who[artists[0].0]).is_some();
        let who = &named[..named.len().min(if mostly { 1 } else { NAMES })];
        let year = date(one).0;
        Some(json!({
            "day": one, "year": year, "date": date_typed(one), "name": format!("{}, {year}", short(one)),
            "listens": all.len(), "here": here, "songs": songs.len(), "missing": missing.len(), "who": who, "mostly": mostly, "others": named.len() - who.len(),
            "covers": most_first(albums).iter().take(COVERS).map(|(at, _)| &self.albums[*at].id).collect::<Vec<_>>(),
        }))
    }
}

/// Most first; of two heard as often, the one heard last, as on the page.
fn most_first(all: HashMap<usize, Heard>) -> Vec<(usize, Heard)> {
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_unstable_by_key(|(_, heard)| Reverse((heard.times, heard.last)));
    all
}
