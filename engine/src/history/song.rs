//! One song in all of that: the day it was first heard, how often since, the week it was heard most, how much in each
//! stretch of time from then until now, and what often comes right after it.
//!
//! The count is History's own: it goes by the same row of the list (`Past::items`), the same days and the same sittings.

use std::cmp::Reverse;
use std::collections::HashMap;

use serde_json::{Value, json};

use super::{History, Past, day_told, known, without_guests};
use crate::browse::Json;
use crate::days::{Zone, date, day, weekday};
use crate::shelf::letters;
use crate::subsonic::Server;
use crate::when::{MONTHS, short};

/// More bars than this are too thin to read.
const BARS: i64 = 52;
/// What comes after a song is only told when it came after it this many times,
const OFTEN: u32 = 3;
/// and one in so many of the times that anything did.
const ONE_IN: u32 = 10;
/// How many songs are told at most.
const NEXT: usize = 3;

/// A song, as a queue has it.
#[derive(Debug, Clone, Default)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
}

/// How long a bar stands for. Each numbers its stretches one after the other.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stretch {
    Day,
    Week,
    Month,
    Quarter,
    Year,
}

impl Stretch {
    /// The shortest one that needs no more than so many bars from one day to another.
    fn for_days(from: i64, to: i64) -> Stretch {
        [Stretch::Day, Stretch::Week, Stretch::Month, Stretch::Quarter].into_iter().find(|one| one.of(to) - one.of(from) < BARS).unwrap_or(Stretch::Year)
    }

    /// The number of the stretch a day is in.
    fn of(self, one: i64) -> i64 {
        let (year, month, _) = date(one);
        match self {
            Stretch::Day => one,
            Stretch::Week => (one - weekday(one)).div_euclid(7),
            Stretch::Month => year * 12 + month,
            Stretch::Quarter => year * 4 + month / 3,
            Stretch::Year => year,
        }
    }

    /// The first day of a stretch.
    fn starts(self, nth: i64) -> i64 {
        match self {
            Stretch::Day => nth,
            // The days are counted from a Thursday, and a week begins on a Sunday.
            Stretch::Week => nth * 7 + 3,
            Stretch::Month => day(0, nth, 1),
            Stretch::Quarter => day(0, nth * 3, 1),
            Stretch::Year => day(nth, 0, 1),
        }
    }

    /// Its name: "Yesterday", "Nov 3 – 9, 2019", "March 2019", "Jan – Mar 2019" or "2019".
    fn told(self, nth: i64, today: i64) -> String {
        let (first, last) = (self.starts(nth), self.starts(nth + 1) - 1);
        let ((year, month, _), (_, until, _)) = (date(first), date(last));
        match self {
            Stretch::Day => day_told(first, today),
            Stretch::Week => days_told(first, last),
            Stretch::Month => format!("{} {year}", MONTHS[month as usize]),
            Stretch::Quarter => format!("{} – {} {year}", &MONTHS[month as usize][..3], &MONTHS[until as usize][..3]),
            Stretch::Year => year.to_string(),
        }
    }
}

/// "Nov 3 – 9, 2019", "Oct 27 – Nov 2, 2019" or "Dec 29, 2019 – Jan 4, 2020".
fn days_told(first: i64, last: i64) -> String {
    let ((year, month, _), (until, other, of_month)) = (date(first), date(last));
    if year != until {
        format!("{}, {year} – {}, {until}", short(first), short(last))
    } else if month != other {
        format!("{} – {}, {year}", short(first), short(last))
    } else {
        format!("{} – {of_month}, {year}", short(first))
    }
}

/// "Today", "Yesterday" or "Mar 9, 2019": always with its year, for it may be long ago.
fn day_with_year(one: i64, today: i64) -> String {
    match today - one {
        0 | 1 => day_told(one, today),
        _ => format!("{}, {}", short(one), date(one).0),
    }
}

impl History {
    /// What there is to say about one song:
    ///
    /// - `times`: how often it was heard, as on the page. The play that is going on is not among them yet.
    /// - `first`: the day of the first time, or null when there was none.
    /// - `week`: `{times, told}`, the calendar week it was heard most, or null when there is nothing to tell apart.
    /// - `bars`: `[{told, times}]`, from the first time until now, or none when it was all on one day.
    /// - `next`: what often comes right after it, as the page has its songs, each with its `times`.
    /// - `lately`: with no times, the day it was heard after all. `before` is when that was, from who knows it
    ///   (`Listens::before`): it takes a while until a listen comes back from Atlas.
    /// - `until`: the day of the last listen there is of anything.
    pub fn song(&self, server: &Server, song: &Song, now: i64, zone: &Zone, before: Option<i64>) -> Result<Json, String> {
        Ok(self.past(server)?.song(song, now, zone, before))
    }
}

impl Past {
    /// Its place in the list. A song Atlas knows no id for is there by its names alone: the one on the same album, or
    /// else the one that was heard the most.
    fn place_of(&self, song: &Song) -> Option<usize> {
        if let Some(at) = known(&song.id).and_then(|id| self.items.iter().position(|item| item.id == id)) {
            return Some(at);
        }
        let [title, artist, album] = [&song.title, without_guests(&song.artist), &song.album].map(letters);
        if title.is_empty() || artist.is_empty() {
            return None;
        }
        let same: Vec<usize> = (0..self.items.len()).filter(|at| self.items[*at].id.is_empty() && letters(&self.items[*at].title) == title && letters(&self.who[self.items[*at].who]) == artist).collect();
        let on_it = |at: &usize| self.items[*at].album.is_some_and(|one| letters(&self.albums[one].title) == album);
        same.iter().copied().find(on_it).or_else(|| same.into_iter().max_by_key(|at| self.of.iter().filter(|one| *one == at).count()))
    }

    fn song(&self, song: &Song, now: i64, zone: &Zone, before: Option<i64>) -> Json {
        let today = zone.of(now).0;
        let hits: Vec<usize> = self.place_of(song).map_or_else(Vec::new, |place| (0..self.of.len()).filter(|one| self.of[*one] == place).collect());
        let mut days: Vec<i64> = hits.iter().map(|one| zone.of(self.at[*one]).0).collect();
        // Where the clocks go back at midnight, a later listen can be on the day before.
        days.sort_unstable();
        json!({
            "mark": self.mark, "times": hits.len(),
            "first": days.first().map(|one| day_with_year(*one, today)),
            "week": most_in_a_week(&days, today), "bars": bars(&days, today), "next": self.next_of(&hits),
            "lately": before.filter(|_| hits.is_empty()).map(|time| day_with_year(zone.of(time).0, today)),
            "until": self.at.last().map(|time| day_with_year(zone.of(*time).0, today)),
        })
    }

    /// What often came right after these listens of a song, most first, in the same sitting.
    fn next_of(&self, hits: &[usize]) -> Vec<Json> {
        let Some(its) = hits.first().map(|one| self.of[*one]) else { return Vec::new() };
        // Another copy of the song is the song as well. Asked once of each that came after.
        let is_it = |at: usize| at == its || (self.items[at].who == self.items[its].who && letters(&self.items[at].title) == letters(&self.items[its].title));
        let (mut after, mut all): (HashMap<usize, (u32, usize, bool)>, u32) = Default::default();
        for one in hits.iter().map(|one| one + 1).filter(|one| *one < self.of.len() && self.sittings.binary_search(one).is_err()) {
            let (times, last, same) = after.entry(self.of[one]).or_insert_with(|| (0, 0, is_it(self.of[one])));
            (*times, *last) = (*times + 1, one);
            all += u32::from(!*same);
        }
        let mut often: Vec<_> = after.into_iter().filter(|(_, (times, _, same))| !same && *times >= OFTEN && *times * ONE_IN >= all).collect();
        // The others can't be played, so they only stand in where none of the library's does.
        if often.iter().any(|(at, _)| !self.items[*at].id.is_empty()) {
            often.retain(|(at, _)| !self.items[*at].id.is_empty());
        }
        often.sort_unstable_by_key(|(_, (times, last, _))| Reverse((*times, *last)));
        often.into_iter().take(NEXT).map(|(at, (times, _, _))| {
            let mut song = self.a_row(at);
            song["times"] = json!(times);
            song
        }).collect()
    }
}

/// How many days there are of each stretch. The days come oldest first.
fn counted(days: &[i64], stretch: Stretch) -> Vec<(i64, usize)> {
    days.chunk_by(|one, other| stretch.of(*one) == stretch.of(*other)).map(|some| (stretch.of(some[0]), some.len())).collect()
}

/// The week with the most, and of two with as many the later one. Nothing when all of them were in one week, or when no
/// week had two: that is said already.
fn most_in_a_week(days: &[i64], today: i64) -> Value {
    let weeks = counted(days, Stretch::Week);
    match weeks.iter().max_by_key(|(nth, times)| (*times, *nth)) {
        Some((nth, times)) if weeks.len() > 1 && *times > 1 => json!({"times": times, "told": Stretch::Week.told(*nth, today)}),
        _ => Value::Null,
    }
}

/// A bar for each stretch from the first of the days until now, those with nothing in them too.
fn bars(days: &[i64], today: i64) -> Vec<Json> {
    let (Some(first), Some(last)) = (days.first(), days.last()) else { return Vec::new() };
    if first == last {
        return Vec::new();
    }
    // A clock that was put back does not lose a listen.
    let until = today.max(*last);
    let stretch = Stretch::for_days(*first, until);
    let mut some = counted(days, stretch).into_iter().peekable();
    (stretch.of(*first)..=stretch.of(until)).map(|nth| {
        let times = some.next_if(|(one, _)| *one == nth).map_or(0, |(_, times)| times);
        json!({"told": stretch.told(nth, today), "times": times})
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_is_in_the_stretch_that_says_so() {
        for stretch in [Stretch::Day, Stretch::Week, Stretch::Month, Stretch::Quarter, Stretch::Year] {
            for one in day(1999, 11, 1)..day(2029, 1, 1) {
                let nth = stretch.of(one);
                assert!(stretch.starts(nth) <= one && one < stretch.starts(nth + 1), "{stretch:?} {:?}", date(one));
            }
        }
        for one in day(1999, 11, 1)..day(2029, 1, 1) {
            assert_eq!(Stretch::Week.starts(Stretch::Week.of(one)), one - weekday(one), "a week begins on a Sunday");
        }
    }

    #[test]
    fn there_are_never_too_many_bars_and_never_longer_ones_than_needed() {
        let from = day(2018, 7, 29);
        let mut before = Stretch::Day;
        for long in 0..9000 {
            let one = Stretch::for_days(from, from + long);
            let many = one.of(from + long) - one.of(from) + 1;
            assert!(many <= BARS, "{long} days are {many} bars");
            assert!(one as u8 >= before as u8 && one as u8 - before as u8 <= 1);
            before = one;
        }
        assert_eq!(before, Stretch::Year);
        assert_eq!([51, 52, 7 * 51, 380, 1500, 1600, 4600].map(|long| Stretch::for_days(from, from + long)), [Stretch::Day, Stretch::Week, Stretch::Week, Stretch::Month, Stretch::Month, Stretch::Quarter, Stretch::Quarter]);
    }

    #[test]
    fn stretches_have_their_names() {
        let today = day(2026, 11, 23);
        let told = |stretch: Stretch, year, month, of_month| stretch.told(stretch.of(day(year, month, of_month)), today);
        assert_eq!([told(Stretch::Day, 2026, 11, 23), told(Stretch::Day, 2026, 11, 22), told(Stretch::Day, 2026, 11, 1)], ["Today", "Yesterday", "Tuesday, Dec 1"]);
        assert_eq!([told(Stretch::Week, 2019, 10, 9), told(Stretch::Week, 2019, 9, 31), told(Stretch::Week, 2020, 0, 4)], ["Nov 3 – 9, 2019", "Oct 27 – Nov 2, 2019", "Dec 29, 2019 – Jan 4, 2020"]);
        assert_eq!([told(Stretch::Month, 2019, 2, 9), told(Stretch::Quarter, 2019, 2, 31), told(Stretch::Quarter, 2019, 11, 31), told(Stretch::Year, 2019, 2, 9)], ["March 2019", "Jan – Mar 2019", "Oct – Dec 2019", "2019"]);
    }
}
