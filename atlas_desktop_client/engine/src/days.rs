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

/// The moment a time such as "2026-12-27T22:41:09.123Z" or "2026-12-27T17:41:09-05:00" stands for, in milliseconds since
/// 1970. None for anything else, and for what was before.
pub fn moment(words: &str) -> Option<u64> {
    let number = |from: usize, to: usize| words.get(from..to).filter(|part| part.bytes().all(|byte| byte.is_ascii_digit()))?.parse::<i64>().ok();
    let marks: String = [4, 7, 10, 13, 16].iter().filter_map(|at| words.as_bytes().get(*at)).map(|byte| char::from(*byte)).collect();
    let (year, month, of_month) = (number(0, 4)?, number(5, 7)? - 1, number(8, 10)?);
    if marks != "--T::" || !is_real(year, month, of_month) {
        return None;
    }
    let (time, rest) = (number(11, 13)? * 3600 + number(14, 16)? * 60 + number(17, 19)?, words.get(19..)?);
    let part = rest.strip_prefix('.').map_or("", |rest| &rest[..rest.bytes().take_while(u8::is_ascii_digit).count()]);
    let thousandths = format!("{part:0<3}").get(..3)?.parse::<i64>().ok()?;
    let zone = &rest[if part.is_empty() { 0 } else { part.len() + 1 }..];
    let ahead = match zone.split_at_checked(1)? {
        ("Z", "") => 0,
        (sign @ ("+" | "-"), hours) => {
            let (hours, minutes) = hours.split_once(':')?;
            (hours.parse::<i64>().ok()? * 3600 + minutes.parse::<i64>().ok()? * 60) * if sign == "-" { -1 } else { 1 }
        }
        _ => return None,
    };
    u64::try_from((day(year, month, of_month) * 86_400 + time - ahead) * 1000 + thousandths).ok()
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

    /// When it is this many minutes into a day.
    pub fn at(&self, day: i64, minute: i64) -> i64 {
        let here = day * 86_400 + minute * 60;
        let near = here - self.ahead(here - self.ahead(here));
        here - self.ahead(near)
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
    fn a_moment_is_read_in_any_zone() {
        for words in ["2025-12-12T00:40:00.123Z", "2025-12-11T19:40:00.123456789-05:00", "2025-12-12T06:10:00.123+05:30"] {
            assert_eq!(moment(words), Some(1_765_500_000_123), "{words}");
        }
        assert_eq!((moment("2025-12-12T00:40:00Z"), moment("2025-12-12T00:40:00.5Z")), (Some(1_765_500_000_000), Some(1_765_500_000_500)));
        for words in ["", "Z", "2025-12-12", "2025-13-12T00:40:00Z", "2025-12-12T00:40:00", "2025-12-12 00:40:00Z", "0001-01-01T00:00:00Z", "2025-12-12T00:40:00.é", "2025-12-1éT00:40:00Z"] {
            assert_eq!(moment(words), None, "{words}");
        }
    }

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
}
