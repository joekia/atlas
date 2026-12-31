//! What was listened to in the pretend library, over four and a half years until yesterday: albums from the beginning, songs
//! here and there, and some that are not in the library. The same each time, counted back from today. Today's date in five
//! other years has listens of its own, or none with `PRETEND_THIS_DAY=none`.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value as Json, json};

use audio_probe::days;

use crate::common::{Call, Reply};

const FAMILIES: [(&str, &str); 6] = [("Rock & Alt", "#d96b4b"), ("Electronic", "#9b6cf0"), ("Jazz & Blues", "#d9a441"), ("Folk & Country", "#7fae5a"), ("Ambient", "#4ba3c7"), ("Metal", "#8a8a8a")];
const OUTSIDE: [(&str, &str, &str); 7] = [
    ("Weathervane", "The Tin Harbours", "High Water"), ("Salt", "The Tin Harbours", "High Water"), ("Ferry Song", "Nobody You Know", "Crossings"), ("Anchor", "Nobody You Know feat. Somebody Else", "Crossings"),
    ("Half Light", "Marlowe Street", "Half Light"), ("The Last Bus Home", "Marlowe Street", "Half Light"), ("Untitled", "Okapi", ""),
];
const DAY: u64 = 86_400;
/// How far back it goes.
const DAYS: u64 = 1640;
/// Never listened to.
pub const NEVER: &str = "s-5";

/// A song: id, title, whose, album and how long it is. An album: id, title, whose and year.
pub type Song<'a> = (&'a str, &'a str, &'a str, &'a str, u32);
pub type Album<'a> = (&'a str, &'a str, &'a str, u32);

/// What Navidrome was told of since, and how much of it Atlas knows.
#[derive(Default)]
pub struct Heard {
    told: Vec<(u64, String)>,
    known: usize,
}

struct Dice(u64);
impl Dice {
    fn roll(&mut self, many: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % many
    }
}

/// Today's date where the person is, in the five years before, newest first: each the time it began.
fn this_day() -> Vec<u64> {
    let told = std::process::Command::new("date").arg("+%Y %m %d %z").output().expect("the date").stdout;
    let told: Vec<i64> = String::from_utf8_lossy(&told).split_whitespace().map(|one| one.parse().expect("a number")).collect();
    let ahead = (told[3] / 100 * 60 + told[3] % 100) * 60;
    (1..=5).map(|back| (days::day(told[0] - back, told[1] - 1, told[2]) * DAY as i64 - ahead) as u64).collect()
}

impl Heard {
    pub fn answer(&mut self, call: &Call, songs: &[Song], albums: &[Album]) -> Option<Reply> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        match call.path.as_str() {
            // It is told of the song here too, and answered by somebody else.
            "/rest/scrobble" if call.param("submission") != Some("false") => {
                self.told.push((now, call.param("id")?.to_string()));
                None
            }
            "/atlas/api/listens" if !call.request_line.starts_with("GET") => {
                self.known = self.told.len();
                Some(Reply::json(r#"{"ok":true,"running":false}"#))
            }
            "/atlas/api/listens" if call.param("by") == Some("nd") => {
                let mut reply = Reply::json(&self.list(now, songs, albums).to_string());
                reply.more.push(("ETag", format!("\"h{}-{}\"", now / DAY, self.known)));
                Some(reply)
            }
            _ => None,
        }
    }

    fn list(&self, now: u64, songs: &[Song], albums: &[Album]) -> Json {
        let (mut dice, mut all) = (Dice(7), Vec::<(u64, i64)>::new());
        let on = |album: &str| songs.iter().enumerate().filter(|(_, song)| song.3 == album && song.0 != NEVER).map(|(at, _)| at).collect::<Vec<_>>();
        let today = now / DAY;
        let other_years = this_day();
        for back in (1..=DAYS).rev() {
            let day = today - back;
            // Some weeks have none at all, and the first albums are played the most.
            let is_near = other_years.iter().any(|one| (day * DAY).abs_diff(*one) < 2 * DAY);
            if day / 7 % 9 == 4 || dice.roll(5) < 2 || is_near {
                continue;
            }
            for hour in [[7, 13, 20], [8, 17, 22], [10, 15, 23]][dice.roll(3)].into_iter().take(1 + dice.roll(3)) {
                let mut time = day * DAY + hour * 3600 + dice.roll(3000) as u64;
                for _ in 0..1 + dice.roll(3) {
                    let mut play = |row: i64, seconds: u32| {
                        all.push((time, row));
                        time += u64::from(seconds) + 2;
                    };
                    match dice.roll(10) {
                        0 => play(-1 - dice.roll(OUTSIDE.len()) as i64, 200),
                        1..4 => {
                            let at = dice.roll(songs.len());
                            if songs[at].0 != NEVER {
                                play(at as i64, songs[at].4);
                            }
                        }
                        _ => {
                            let nth = dice.roll(albums.len()) * dice.roll(albums.len()) / albums.len();
                            on(albums[nth].0).into_iter().for_each(|at| play(at as i64, songs[at].4));
                        }
                    }
                }
            }
        }
        if std::env::var("PRETEND_THIS_DAY").as_deref() != Ok("none") {
            // Mostly one artist and two songs that are not here, several artists, nothing that is here, an album, and one song three times.
            let one_of_each = (0..5).map(|nth| on(albums[nth * 2 + 3].0)[0] as i64).collect();
            let whole = |nth: usize| on(albums[nth].0).into_iter().map(|at| at as i64).collect::<Vec<_>>();
            let evenings: [Vec<i64>; 5] = [[whole(0), whole(0), vec![-1, -3]].concat(), one_of_each, vec![-1, -5, -7], whole(4), vec![0; 3]];
            for (began, evening) in other_years.iter().zip(evenings) {
                all.extend(evening.into_iter().zip(0..).map(|(row, nth)| (began + 14 * 3600 + nth * 240, row)));
            }
        }
        all.extend(self.told.iter().take(self.known).filter_map(|(time, id)| Some((*time, songs.iter().position(|song| song.0 == id)? as i64))));
        all.sort_by_key(|one| one.0);
        let mut last = 0;
        let gaps: Vec<u64> = all.iter().map(|(time, _)| time - std::mem::replace(&mut last, *time)).collect();
        let family = |at: usize| at * 5 % 11 % (FAMILIES.len() - 1);
        let own = (0..FAMILIES.len()).map(|one| songs.iter().filter(|song| albums.iter().position(|album| album.0 == song.3).is_some_and(|at| family(at) == one)).count()).collect::<Vec<_>>();
        json!({
            "families": FAMILIES, "artists": [], "own": own, "outside": OUTSIDE, "dt": gaps, "s": all.iter().map(|one| one.1).collect::<Vec<_>>(),
            "albums": albums.iter().enumerate().map(|(at, (id, title, who, year))| json!([id, title, who, year, family(at), ""])).collect::<Vec<_>>(),
            "songs": songs.iter().map(|(id, title, who, album, seconds)| json!([id, title, who, albums.iter().position(|one| one.0 == *album), null, seconds, ""])).collect::<Vec<_>>(),
        })
    }
}
