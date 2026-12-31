//! How well one song fits after another, and the choice of a next song by it.
//!
//! This is the one rule under autoplay, smart shuffle and smart playlists (Phase 3). It goes by three
//! things known of a song: its tempo (BPM), its genres and its key. Each of them may be missing: what is
//! not known is left out, and never counts against a song.
//!
//! The key counts half as much as the tempo or the genres. A key is worked out by a program from the
//! sound, and the program is often a little off: on Joey's library its key was the tagged one about 6 times
//! in 10, and that or a near one 8 times in 10 (TODO.md, Dec 16). So the key is a hint.
//!
//! `fit` gives a number from 0 (nothing in common) to 1 (they go together). `next` picks a song from those
//! on offer. How much the fit counts is the listener's to say, from 0 (none: any song, by chance alone) to
//! 100 (almost always one of the best fits). Chance always has a part, so the same songs do not come in
//! the same order every time.
//!
//! Nothing here asks Navidrome or plays anything. Whoever calls it brings the songs' facts.

/// What is known of a song for fitting it to others.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Facts {
    /// Beats in a minute. None when not known, or not a number above 0.
    pub bpm: Option<f64>,
    /// The genres, as the tags name them.
    pub genres: Vec<String>,
    pub key: Option<Key>,
}

/// A musical key, as a place on the wheel that DJs go by (the Camelot wheel): a number from 1 to 12, and
/// minor or major. Neighbours on the wheel sound well one after the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub number: u8,
    pub minor: bool,
}

impl Key {
    /// Reads a key as tags write it: `Am`, `A minor`, `F#`, `Bb major`, `C#m`, `Dbmaj`, or the wheel's own
    /// names, `8A` (minor) and `8B` (major). None for anything else.
    pub fn read(text: &str) -> Option<Key> {
        let text = text.trim();
        if let Some(key) = wheel(text) {
            return Some(key);
        }
        let mut letters = text.chars();
        let mut pitch: i32 = match letters.next()?.to_ascii_uppercase() {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => return None,
        };
        let mut rest = letters.as_str();
        if let Some(after) = rest.strip_prefix(['#', '\u{266f}']) {
            (pitch, rest) = (pitch + 1, after);
        } else if let Some(after) = rest.strip_prefix(['b', '\u{266d}']) {
            (pitch, rest) = (pitch - 1, after);
        }
        let minor = match rest.trim().to_lowercase().as_str() {
            "" | "maj" | "major" => false,
            "m" | "min" | "minor" => true,
            _ => return None,
        };
        // A minor key sits where the major key three half-steps up does.
        let major = (pitch + if minor { 3 } else { 0 }).rem_euclid(12);
        Some(Key { number: ((major * 7 + 7) % 12 + 1) as u8, minor })
    }
}

impl Key {
    /// True when songs in the two can sound at once: the same key, a neighbour on the wheel, or the major and the minor
    /// that share a place.
    pub fn goes_with(self, other: Key) -> bool {
        keys(Some(self), Some(other)).is_some_and(|how| how >= 0.8)
    }
}

/// A key written as the wheel names it: `8A`, `12b`.
fn wheel(text: &str) -> Option<Key> {
    let side = text.chars().last()?.to_ascii_uppercase();
    let number: u8 = text[..text.len() - side.len_utf8().min(text.len())].parse().ok()?;
    ((1..=12).contains(&number) && (side == 'A' || side == 'B')).then_some(Key { number, minor: side == 'A' })
}

/// How much the key counts, beside 1 for the tempo and 1 for the genres.
const KEY_COUNTS: f64 = 0.5;

/// How well `after` fits when it follows `before`: 0 to 1. The mean of what can be compared (tempo,
/// genres, key), with the key counting half. With nothing to compare it is 0.5: neither for the song nor
/// against it.
pub fn fit(before: &Facts, after: &Facts) -> f64 {
    let parts = [
        (tempo(before.bpm, after.bpm), 1.0),
        (genres(&before.genres, &after.genres), 1.0),
        (keys(before.key, after.key), KEY_COUNTS),
    ];
    let (mut sum, mut counts) = (0.0, 0.0);
    for (part, count) in parts {
        if let Some(part) = part {
            sum += part * count;
            counts += count;
        }
    }
    if counts == 0.0 { 0.5 } else { sum / counts }
}

/// How close two tempos are. Within 4 in 100 of each other is 1, and it falls to 0 at 25 in 100 apart.
/// Half and double time count as the same tempo: 70 goes with 140.
fn tempo(before: Option<f64>, after: Option<f64>) -> Option<f64> {
    let (before, after) = (before.filter(|bpm| *bpm > 0.0)?, after.filter(|bpm| *bpm > 0.0)?);
    let apart = [0.5, 1.0, 2.0].into_iter().map(|times| ((after * times - before) / before).abs()).fold(f64::INFINITY, f64::min);
    Some((1.0 - (apart - 0.04) / 0.21).clamp(0.0, 1.0))
}

/// How many genres two songs share, out of all the genres either has. Capitals count for nothing.
fn genres(before: &[String], after: &[String]) -> Option<f64> {
    let tidy = |genres: &[String]| {
        let mut tidy: Vec<String> = genres.iter().map(|genre| genre.trim().to_lowercase()).filter(|genre| !genre.is_empty()).collect();
        tidy.sort();
        tidy.dedup();
        tidy
    };
    let (before, after) = (tidy(before), tidy(after));
    if before.is_empty() || after.is_empty() {
        return None;
    }
    let shared = before.iter().filter(|genre| after.contains(genre)).count();
    Some(shared as f64 / (before.len() + after.len() - shared) as f64)
}

/// How well two keys go together. The same key is 1. A neighbour on the wheel, or the major and minor that
/// share a place, is 0.8. Anything else is 0.2: no two keys are unplayable after each other.
fn keys(before: Option<Key>, after: Option<Key>) -> Option<f64> {
    let (before, after) = (before?, after?);
    let around = (i32::from(before.number) - i32::from(after.number)).rem_euclid(12);
    let steps = around.min(12 - around);
    Some(match (steps, before.minor == after.minor) {
        (0, true) => 1.0,
        (0, false) | (1, true) => 0.8,
        _ => 0.2,
    })
}

/// How far the tempos of two songs that are mixed may lie apart: 8 in 100. Half and double time are one tempo.
pub const MIXED_APART: f64 = 0.08;
/// While songs are mixed into each other, one that mixes with the song before it is picked this much sooner.
const MIXES_COUNTS: f64 = 8.0;

/// True when one song can go over into the other on the beat, as far as their tempo and key say: both are known, the
/// tempos lie close and the keys go together.
pub fn mixes(before: &Facts, after: &Facts) -> bool {
    let (Some(one), Some(other)) = (before.bpm.filter(|bpm| *bpm > 0.0), after.bpm.filter(|bpm| *bpm > 0.0)) else { return false };
    let close = [0.5, 1.0, 2.0].into_iter().any(|times| (other * times / one - 1.0).abs() <= MIXED_APART);
    close && before.key.zip(after.key).is_some_and(|(one, other)| one.goes_with(other))
}

/// How well a song fits after the songs heard last. `recent` has the newest last. The newest counts most,
/// the one before it half as much, and so on, three songs back at most.
pub fn fit_after(recent: &[Facts], song: &Facts) -> f64 {
    let (mut sum, mut weights, mut weight) = (0.0, 0.0, 1.0);
    for before in recent.iter().rev().take(3) {
        sum += weight * fit(before, song);
        weights += weight;
        weight /= 2.0;
    }
    if weights == 0.0 { 0.5 } else { sum / weights }
}

/// Picks the song to play next from those on offer, and gives its place among them. None when none is on
/// offer.
///
/// `strength` is how much the fit counts, 0 to 100. At 0 every song is as likely as any other. The higher
/// it is, the more a good fit is favoured over a poor one. A poor fit can still come, less and less often.
/// `luck` is where the run of chance has got to (not 0). It is moved on, so that the next pick differs.
pub fn next(offered: &[Facts], recent: &[Facts], strength: u32, luck: &mut u64) -> Option<usize> {
    pick(offered, recent, strength, 1.0, luck)
}

/// The same while songs are mixed into each other: those that mix with the song heard last come sooner. At a
/// strength of 0 it is all chance still.
pub fn next_to_mix(offered: &[Facts], recent: &[Facts], strength: u32, luck: &mut u64) -> Option<usize> {
    pick(offered, recent, strength, if strength > 0 { MIXES_COUNTS } else { 1.0 }, luck)
}

/// The key of a song by what Atlas says of it: "F#m 11A", the name first.
pub fn key_of(said: Option<&String>) -> Option<Key> {
    Key::read(said?.split(' ').next()?)
}

/// The next number in the run that luck goes by (xorshift).
pub(crate) fn roll(luck: &mut u64) -> u64 {
    *luck ^= *luck << 13;
    *luck ^= *luck >> 7;
    *luck ^= *luck << 17;
    *luck
}

fn pick(offered: &[Facts], recent: &[Facts], strength: u32, mixed: f64, luck: &mut u64) -> Option<usize> {
    if offered.is_empty() {
        return None;
    }
    let power = f64::from(strength.min(100)) / 100.0 * 8.0;
    // A fit of 0 still gets a sliver, so that no song is shut out for good.
    let sooner = |song: &Facts| if mixed > 1.0 && recent.last().is_some_and(|last| mixes(last, song)) { mixed } else { 1.0 };
    let shares: Vec<f64> = offered.iter().map(|song| fit_after(recent, song).max(0.02).powf(power) * sooner(song)).collect();
    let all: f64 = shares.iter().sum();
    let mut drawn = (roll(luck) >> 11) as f64 / (1u64 << 53) as f64 * all;
    for (at, share) in shares.iter().enumerate() {
        if drawn < *share {
            return Some(at);
        }
        drawn -= share;
    }
    Some(offered.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(bpm: Option<f64>, genres: &[&str], key: Option<&str>) -> Facts {
        Facts { bpm, genres: genres.iter().map(|genre| genre.to_string()).collect(), key: key.and_then(Key::read) }
    }

    #[test]
    fn keys_are_read_as_tags_write_them() {
        let key = |text: &str| Key::read(text).map(|key| (key.number, key.minor));
        assert_eq!((key("C"), key("Am"), key("G"), key("Em")), (Some((8, false)), Some((8, true)), Some((9, false)), Some((9, true))));
        assert_eq!((key("F"), key("Dm"), key("B"), key("G#m")), (Some((7, false)), Some((7, true)), Some((1, false)), Some((1, true))));
        assert_eq!((key("F#"), key("Gb"), key("C#m"), key("Dbm")), (Some((2, false)), Some((2, false)), Some((12, true)), Some((12, true))));
        assert_eq!((key("Bb major"), key("a minor"), key(" Ebmaj "), key("F\u{266f}min")), (Some((6, false)), Some((8, true)), Some((5, false)), Some((11, true))));
        assert_eq!((key("Cb"), key("B#")), (key("B"), key("C")));
        assert_eq!((key("8A"), key("12b"), key("1B")), (Some((8, true)), Some((12, false)), Some((1, false))));
        for not in ["", "H", "13A", "0B", "8C", "Am7", "loud", "A"] {
            assert_eq!(key(not).is_none(), not != "A", "{not}");
        }
    }

    #[test]
    fn tempos_fit_when_they_are_close_and_half_time_is_the_same_tempo() {
        let pair = |before: f64, after: f64| tempo(Some(before), Some(after)).unwrap();
        assert_eq!((pair(120.0, 120.0), pair(120.0, 124.0), pair(120.0, 116.0)), (1.0, 1.0, 1.0));
        assert_eq!((pair(70.0, 140.0), pair(140.0, 70.0), pair(120.0, 61.0)), (1.0, 1.0, 1.0));
        assert_eq!((pair(100.0, 125.0), pair(100.0, 130.0)), (0.0, 0.0));
        let part = pair(100.0, 114.5);
        assert!((part - 0.5).abs() < 0.001, "{part}");
        assert!(pair(120.0, 126.0) > pair(120.0, 132.0));
        assert_eq!((tempo(None, Some(120.0)), tempo(Some(120.0), None), tempo(Some(0.0), Some(120.0)), tempo(Some(120.0), Some(-3.0))), (None, None, None, None));
    }

    #[test]
    fn genres_fit_by_how_many_are_shared() {
        let pair = |before: &[&str], after: &[&str]| genres(&song(None, before, None).genres, &song(None, after, None).genres);
        assert_eq!(pair(&["Rock", "Indie Rock"], &["indie rock", " ROCK "]), Some(1.0));
        assert_eq!(pair(&["Rock", "Indie"], &["Rock", "Jazz"]), Some(1.0 / 3.0));
        assert_eq!(pair(&["Rock", "Rock"], &["Rock"]), Some(1.0), "a genre named twice is one");
        assert_eq!(pair(&["Rock"], &["Jazz"]), Some(0.0));
        assert_eq!((pair(&[], &["Jazz"]), pair(&["Jazz"], &[""])), (None, None));
    }

    #[test]
    fn keys_fit_when_they_are_the_same_or_neighbours_on_the_wheel() {
        let pair = |before: &str, after: &str| keys(Key::read(before), Key::read(after)).unwrap();
        assert_eq!(pair("Am", "Am"), 1.0);
        assert_eq!((pair("Am", "C"), pair("Am", "Em"), pair("Am", "Dm"), pair("12A", "1A"), pair("1B", "12B")), (0.8, 0.8, 0.8, 0.8, 0.8));
        assert_eq!((pair("Am", "G"), pair("Am", "Bm"), pair("Am", "D#m"), pair("8A", "2A")), (0.2, 0.2, 0.2, 0.2));
        assert_eq!((keys(None, Key::read("Am")), keys(Key::read("Am"), None)), (None, None));
    }

    #[test]
    fn songs_mix_when_tempo_and_key_are_known_and_close() {
        let one = song(Some(120.0), &["Rock"], Some("Am"));
        let with = |bpm: Option<f64>, key: Option<&str>| mixes(&one, &song(bpm, &[], key));
        assert_eq!((with(Some(124.0), Some("C")), with(Some(129.0), Some("Em")), with(Some(62.0), Some("Am")), with(Some(240.0), Some("Am"))), (true, true, true, true));
        assert_eq!((with(Some(131.0), Some("Am")), with(Some(120.0), Some("G")), with(None, Some("Am")), with(Some(120.0), None), with(Some(0.0), Some("Am"))), (false, false, false, false, false));
        // One that mixes comes sooner, and not always. With no strength it is chance.
        let offered = [song(Some(122.0), &["Jazz"], Some("C")), song(Some(122.0), &["Rock"], Some("G#"))];
        let first = |mixed: bool, strength: u32| {
            let mut luck = 77;
            (0..2000).filter(|_| if mixed { next_to_mix(&offered, std::slice::from_ref(&one), strength, &mut luck) } else { next(&offered, std::slice::from_ref(&one), strength, &mut luck) } == Some(0)).count()
        };
        assert!(first(true, 70) > first(false, 70) * 2 && first(true, 70) < 1600, "{} {}", first(true, 70), first(false, 70));
        assert_eq!(first(true, 0), first(false, 0));
    }

    #[test]
    fn what_is_not_known_is_left_out_and_never_counts_against_a_song() {
        let whole = song(Some(120.0), &["Rock"], Some("Am"));
        assert_eq!(fit(&whole, &whole), 1.0);
        assert_eq!(fit(&whole, &song(Some(121.0), &[], None)), 1.0);
        assert_eq!(fit(&whole, &song(None, &["Jazz"], None)), 0.0);
        assert_eq!(fit(&whole, &song(Some(120.0), &["Jazz"], None)), 0.5);
        assert_eq!(fit(&whole, &song(Some(120.0), &["Rock"], Some("G"))), (1.0 + 1.0 + 0.2 * 0.5) / 2.5);
        assert_eq!((fit(&whole, &Facts::default()), fit(&Facts::default(), &whole)), (0.5, 0.5));
    }

    #[test]
    fn the_key_counts_half_as_much_as_the_tempo_or_the_genres() {
        let whole = song(Some(120.0), &["Rock"], Some("Am"));
        // The wrong key costs less than the wrong tempo or the wrong genre does.
        let (off_key, off_tempo, off_genre) = (song(Some(120.0), &["Rock"], Some("D#m")), song(Some(90.0), &["Rock"], Some("Am")), song(Some(120.0), &["Jazz"], Some("Am")));
        assert_eq!(fit(&whole, &off_key), (1.0 + 1.0 + 0.2 * 0.5) / 2.5);
        assert_eq!((fit(&whole, &off_tempo), fit(&whole, &off_genre)), (1.5 / 2.5, 1.5 / 2.5));
        assert!(fit(&whole, &off_key) > fit(&whole, &off_tempo));
        // Alone, the key still says all there is to say.
        let (a_minor, far) = (song(None, &[], Some("Am")), song(None, &[], Some("D#m")));
        assert_eq!((fit(&a_minor, &a_minor), fit(&a_minor, &far)), (1.0, 0.2));
        // With one other thing known, the key is a third of the whole.
        assert_eq!(fit(&song(Some(120.0), &[], Some("Am")), &song(Some(120.0), &[], Some("D#m"))), (1.0 + 0.2 * 0.5) / 1.5);
        assert_eq!(fit(&song(None, &["Rock"], Some("Am")), &song(None, &["Jazz"], Some("Am"))), 0.5 / 1.5);
    }

    #[test]
    fn the_song_heard_last_counts_most() {
        let (rock, jazz) = (song(None, &["Rock"], None), song(None, &["Jazz"], None));
        assert_eq!(fit_after(&[], &rock), 0.5);
        assert_eq!(fit_after(std::slice::from_ref(&rock), &rock), 1.0);
        assert_eq!(fit_after(&[jazz.clone(), rock.clone()], &rock), 2.0 / 3.0);
        assert_eq!(fit_after(&[rock.clone(), jazz.clone()], &rock), 1.0 / 3.0);
        assert_eq!(fit_after(&[rock.clone(), jazz.clone(), jazz.clone()], &rock), 0.25 / 1.75);
        // Four back is not looked at.
        assert_eq!(fit_after(&[rock.clone(), jazz.clone(), jazz.clone(), jazz.clone()], &rock), 0.0);
    }

    /// How often each of the songs on offer is picked in 4000 picks.
    fn picks(offered: &[Facts], recent: &[Facts], strength: u32) -> Vec<usize> {
        let mut luck = 0x9E37_79B9_7F4A_7C15;
        let mut counts = vec![0; offered.len()];
        for _ in 0..4000 {
            counts[next(offered, recent, strength, &mut luck).unwrap()] += 1;
        }
        counts
    }

    #[test]
    fn the_next_song_is_picked_by_fit_as_much_as_the_listener_says() {
        let recent = [song(Some(120.0), &["Rock"], None)];
        let offered = [song(Some(121.0), &["Rock"], None), song(Some(121.0), &["Rock", "Indie"], None), song(Some(95.0), &["Jazz"], None), Facts::default()];
        // None: every song about as often as any other.
        let even = picks(&offered, &recent, 0);
        assert!(even.iter().all(|count| (850..=1150).contains(count)), "{even:?}");
        // Half way: the better the fit, the more often.
        let half = picks(&offered, &recent, 50);
        assert!(half[0] > half[1] && half[1] > half[3] && half[3] > half[2], "{half:?}");
        assert!(half[2] > 0 || half[3] > 0);
        // All the way: nearly always the best fit, and the misfit almost never.
        let full = picks(&offered, &recent, 100);
        assert!(full[0] > 3200 && full[2] < 5, "{full:?}");
        assert_eq!(picks(&offered, &recent, 100), picks(&offered, &recent, 900), "more than 100 is 100");
        // Songs with nothing in common with the last one are still all on offer, each as likely.
        let misfits = [song(None, &["Jazz"], None), song(None, &["Folk"], None)];
        let none_fit = picks(&misfits, &recent, 100);
        assert!(none_fit.iter().all(|count| (1700..=2300).contains(count)), "{none_fit:?}");
        // With nothing heard yet there is nothing to fit: chance alone, whatever the strength.
        let first = picks(&offered, &[], 100);
        assert!(first.iter().all(|count| (850..=1150).contains(count)), "{first:?}");
    }

    #[test]
    fn a_pick_moves_the_luck_on_and_none_on_offer_is_no_pick() {
        let offered = [Facts::default(), Facts::default(), Facts::default()];
        let mut luck = 7;
        assert_eq!(next(&[], &[], 50, &mut luck), None);
        assert_eq!(luck, 7);
        let first = next(&offered, &[], 50, &mut luck);
        assert_ne!(luck, 7);
        let mut again = 7;
        assert_eq!(next(&offered, &[], 50, &mut again), first, "the same luck, the same pick");
        assert_eq!(next(&offered[..1], &[], 100, &mut luck), Some(0));
    }
}
