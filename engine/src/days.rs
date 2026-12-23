//! Days as a calendar has them, where the page is. A page knows its own time zone, with the days its clocks change; this
//! side has none. So the page says from when on its clock was how far ahead, and the rest is counted here.

/// The day a date is on, as days since January 1, 1970. The month is counted from 0. Both it and the day may lie outside
/// the year or the month: month 12 is the next January, day 0 the last one of the month before.
pub fn day(year: i64, month: i64, day: i64) -> i64 {
    let (year, month) = (year + month.div_euclid(12), month.rem_euclid(12));
    // Counted in years that begin in March, so that a leap day is a year's last.
    let year = if month < 2 { year - 1 } else { year };
    let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let of_year = (153 * ((month + 10) % 12) + 2) / 5;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468 + day - 1
}

/// The year, the month counted from 0, and the day of the month.
pub fn date(day: i64) -> (i64, i64, i64) {
    let days = day + 719_468;
    let (era, of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let march = (5 * of_year + 2) / 153;
    let month = (march + 2) % 12;
    (year + era * 400 + i64::from(month < 2), month, of_year - (153 * march + 2) / 5 + 1)
}

/// 0 is Sunday.
pub fn weekday(day: i64) -> i64 {
    (day + 4).rem_euclid(7)
}

/// Whether there is such a day: not February 30.
pub fn is_real(year: i64, month: i64, of_month: i64) -> bool {
    date(day(year, month, of_month)) == (year, month, of_month)
}

/// How far a page's clock is ahead of UTC: from when on, in seconds since 1970, and by how many minutes.
#[derive(Debug, Clone)]
pub struct Zone(Vec<(i64, i64)>);

impl Zone {
    pub fn new(mut from: Vec<(i64, i64)>) -> Zone {
        from.sort_unstable();
        if from.is_empty() {
            from.push((0, 0));
        }
        Zone(from)
    }

    /// In seconds.
    fn ahead(&self, time: i64) -> i64 {
        let at = self.0.partition_point(|(from, _)| *from <= time);
        self.0[at.max(1) - 1].1 * 60
    }

    /// The day a time is on, and how many minutes of it have gone.
    pub fn of(&self, time: i64) -> (i64, i64) {
        let here = time + self.ahead(time);
        (here.div_euclid(86_400), here.rem_euclid(86_400) / 60)
    }

    /// When it is this many minutes into a day. A time that comes twice is the first one. One that is left out, because the
    /// clocks go forward over it, is when they do.
    pub fn at(&self, day: i64, minute: i64) -> i64 {
        let here = day * 86_400 + minute * 60;
        // By the clock of the day before and by that of the day after: no zone is a whole day from UTC.
        let (before, after) = (here - self.ahead(here - 86_400), here - self.ahead(here + 86_400));
        let is_it = |time: &i64| time + self.ahead(*time) == here;
        [before, after].into_iter().find(is_it).unwrap_or_else(|| self.0[self.0.partition_point(|(from, _)| *from <= before).max(1) - 1].0)
    }

    /// When a day begins.
    pub fn starts(&self, day: i64) -> i64 {
        self.at(day, 0)
    }
}

/// New York, whose clocks change in March and in November, for tests.
#[cfg(test)]
pub(crate) fn new_york() -> Zone {
    let sunday = |year, month, nth: i64| {
        let first = day(year, month, 1);
        first + (7 - weekday(first)) % 7 + (nth - 1) * 7
    };
    Zone::new((2017..2028).flat_map(|year| [(sunday(year, 2, 2) * 86_400 + 7 * 3600, -240), (sunday(year, 10, 1) * 86_400 + 6 * 3600, -300)]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_as_a_calendar_does() {
        assert_eq!((day(1970, 0, 1), day(2026, 11, 10), day(2024, 1, 29)), (0, 20_797, 19_782));
        for one in (-800_000..800_000).step_by(37) {
            let (year, month, of_month) = date(one);
            assert_eq!(day(year, month, of_month), one);
            assert!((0..12).contains(&month) && (1..=31).contains(&of_month));
        }
        assert_eq!((date(day(2026, 12, 1)), date(day(2026, -1, 1)), date(day(2026, 2, 0))), ((2027, 0, 1), (2025, 11, 1), (2026, 1, 28)));
        assert_eq!((weekday(day(2026, 11, 10)), weekday(day(2026, 11, 13))), (4, 0), "a Thursday, and a Sunday");
        assert!(is_real(2024, 1, 29) && !is_real(2023, 1, 29) && !is_real(2024, 3, 31));
    }

    #[test]
    fn a_day_begins_when_it_does_where_the_page_is() {
        let zone = new_york();
        assert_eq!(zone.starts(day(2026, 11, 10)), day(2026, 11, 10) * 86_400 + 5 * 3600);
        assert_eq!(zone.starts(day(2026, 6, 4)), day(2026, 6, 4) * 86_400 + 4 * 3600);
        // The days the clocks change have 23 and 25 hours.
        let long = |year, month, of_month| (zone.starts(day(year, month, of_month) + 1) - zone.starts(day(year, month, of_month))) / 3600;
        assert_eq!((long(2026, 2, 8), long(2026, 10, 1), long(2026, 10, 2)), (23, 25, 24));
        for one in day(2020, 0, 1)..day(2027, 0, 1) {
            assert_eq!((zone.of(zone.starts(one)), zone.of(zone.starts(one) - 1).0), ((one, 0), one - 1));
            assert_eq!(zone.of(zone.at(one, 1290)), (one, 1290));
        }
        assert_eq!(Zone::new(Vec::new()).of(90_061), (1, 61));
    }

    /// Where there is no midnight, because the clocks go from 24:00 to 1:00, the day begins at 1:00. East of Greenwich as
    /// well as west of it. And where midnight comes twice, it begins at the first.
    #[test]
    fn a_day_without_a_midnight_begins_when_the_clocks_go_forward() {
        let utc = |year, month, of_month, hour: i64| day(year, month, of_month) * 86_400 + hour * 3600;
        let zones = [
            ("Amman", Zone::new(vec![(0, 120), (utc(2015, 2, 26, 22), 180), (utc(2015, 9, 29, 22), 120)]), day(2015, 2, 27), utc(2015, 2, 26, 22)),
            ("Beirut", Zone::new(vec![(0, 120), (utc(2026, 2, 28, 22), 180), (utc(2026, 9, 24, 21), 120)]), day(2026, 2, 29), utc(2026, 2, 28, 22)),
            ("Tehran", Zone::new(vec![(0, 210), (utc(2022, 2, 21, 20) + 1800, 270), (utc(2022, 8, 21, 19) + 1800, 210)]), day(2022, 2, 22), utc(2022, 2, 21, 20) + 1800),
            ("Sao Paulo", Zone::new(vec![(0, -120), (utc(2018, 1, 18, 2), -180), (utc(2018, 10, 4, 3), -120)]), day(2018, 10, 4), utc(2018, 10, 4, 3)),
            ("Havana", Zone::new(vec![(0, -300), (utc(2025, 2, 9, 5), -240), (utc(2025, 10, 2, 5), -300)]), day(2025, 2, 9), utc(2025, 2, 9, 5)),
        ];
        for (name, zone, its, begins) in zones {
            assert_eq!(zone.starts(its), begins, "{name}");
            assert_eq!(zone.of(begins), (its, 60), "{name}: the first minute there is");
            for one in its - 400..its + 400 {
                assert_eq!((zone.of(zone.starts(one)).0, zone.of(zone.starts(one) - 1).0), (one, one - 1), "{name}, {:?}", date(one));
            }
        }
        // Samoa went over a whole day. Nothing is on it, and the next one is whole.
        let samoa = Zone::new(vec![(0, -600), (utc(2011, 11, 30, 10), 840)]);
        let on = |of_month| (samoa.starts(day(2011, 11, of_month)) - utc(2011, 11, 30, 10)) / 3600;
        assert_eq!((on(29), on(30), on(31), on(32)), (-24, 0, 0, 24));
    }
}
