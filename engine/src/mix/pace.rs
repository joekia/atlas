//! A stretch of a song at another tempo, at the same pitch.
//!
//! The song is copied as it is, and now and then a sliver of it, a few hundredths of a second, is left out (to go
//! faster) or played twice (to go slower). Sound repeats itself: a string or a voice swings the same way hundreds of
//! times a second. So a cut from one swing to a like one further on, faded over a hundredth of a second, is not heard.
//! Each cut is made where the two sides are most alike, and not where something starts, so that every stroke of a drum
//! stays whole. Between cuts the samples are the song's own.

/// The least and the most that is left out or repeated at a time, in seconds, and how far the copy may be from where it
/// should be before a cut has to be made.
const LEAST: f64 = 0.0025;
const FARTHEST: f64 = 0.012;
/// How long the two sides of a cut are faded into each other.
const SEAM: f64 = 0.012;
/// How far ahead the best place for a cut is looked for.
const AHEAD: f64 = 0.045;

/// Copies a song to another tempo. `song` has each channel by itself. `place` says which frame of the song belongs at
/// a frame of the copy, `frames` how many the copy has, and `starts` how strongly something starts at a frame of the
/// song: 0 for not at all, 1 and more for a stroke.
pub fn paced(song: &[Vec<f32>], rate: u32, frames: usize, place: impl Fn(usize) -> f64, starts: impl Fn(usize) -> f32) -> Vec<Vec<f32>> {
    let seconds = |seconds: f64| (seconds * f64::from(rate)).round() as i64;
    let (seam, ahead, least, farthest) = (seconds(SEAM), seconds(AHEAD), seconds(LEAST), seconds(FARTHEST));
    let have = song.first().map_or(0, Vec::len) as i64;
    // Likeness is judged on one channel, thinned, so that it costs little.
    let every = (rate / 11_025).max(1) as i64;
    let thin: Vec<f32> = (0..have / every).map(|at| song.iter().map(|one| one[(at * every) as usize..((at + 1) * every) as usize].iter().sum::<f32>()).sum()).collect();
    let alike = |one: i64, other: i64| {
        let (one, other, long) = (one / every, other / every, seam / every);
        if one < 0 || other < 0 || one.max(other) + long > thin.len() as i64 {
            return -1.0;
        }
        let pair = thin[one as usize..(one + long) as usize].iter().zip(&thin[other as usize..(other + long) as usize]);
        let (both, first, second) = pair.fold((0.0f32, 1e-9f32, 1e-9f32), |(both, first, second), (a, b)| (both + a * b, first + a * a, second + b * b));
        // As loud as each other counts too.
        f64::from(2.0 * both / (first + second))
    };
    let mut copy: Vec<Vec<f32>> = song.iter().map(|_| Vec::with_capacity(frames)).collect();
    let sample = |channel: &Vec<f32>, at: i64| usize::try_from(at).ok().and_then(|at| channel.get(at)).copied().unwrap_or(0.0);
    let take = |copy: &mut Vec<Vec<f32>>, from: i64, count: i64| {
        for (copy, song) in copy.iter_mut().zip(song) {
            copy.extend((from..from + count).map(|at| sample(song, at)));
        }
    };
    let mut by = place(0).round() as i64;
    while (copy[0].len() as i64) < frames as i64 {
        let at = copy[0].len() as i64;
        let left = frames as i64 - at;
        let off = |at: i64| (place(at.min(frames as i64 - 1) as usize) - (at + by) as f64).round() as i64;
        if off(at + ahead).abs() < least || left <= ahead + seam {
            take(&mut copy, at + by, (ahead / 4).min(left));
            continue;
        }
        // The best cut in what lies ahead: from here to a place so far on.
        let mut best = (f64::MIN, at, 0);
        let try_one = |best: &mut (f64, i64, i64), from: i64, on: i64| {
            let off = off(from + seam / 2);
            if on.abs() < least || (off - on).abs() > farthest {
                return;
            }
            let strokes = [from + by, from + by + on, from + by + seam, from + by + on + seam].map(|at| starts(at.max(0) as usize).max(0.0)).into_iter().fold(0.0f32, f32::max);
            let how = alike(from + by, from + by + on) - 0.25 * (off - on).abs() as f64 / farthest as f64 - 0.2 * f64::from(strokes.min(3.0));
            if how > best.0 {
                *best = (how, from, on);
            }
        };
        for step in 0..10 {
            let from = at + ahead * step / 10;
            let off = off(from + seam / 2);
            for on in ((off - farthest)..=(off + farthest)).step_by(every as usize) {
                try_one(&mut best, from, on);
            }
        }
        // A poor cut waits, as long as the copy is not far off.
        if best.0 < 0.55 && off(at + ahead).abs() < farthest || best.2 == 0 {
            take(&mut copy, at + by, ahead / 2);
            continue;
        }
        let (_, from, thinned) = best;
        // Then to the very sample, on the full sound.
        let fine = |on: i64| {
            let (mut both, mut all) = (0.0f64, 1e-9f64);
            for song in song {
                for nth in 0..seam {
                    let (one, other) = (f64::from(sample(song, from + by + nth)), f64::from(sample(song, from + by + on + nth)));
                    (both, all) = (both + one * other, all + one * one + other * other);
                }
            }
            both / all
        };
        let on = (thinned - every..=thinned + every).filter(|on| *on != 0).map(|on| (on, fine(on))).max_by(|one, other| one.1.total_cmp(&other.1)).map_or(thinned, |(on, _)| on);
        take(&mut copy, at + by, from - at);
        for (copy, song) in copy.iter_mut().zip(song) {
            copy.extend((0..seam).map(|nth| {
                let part = (nth as f32 + 0.5) / seam as f32;
                let part = part * part * (3.0 - 2.0 * part);
                sample(song, from + by + nth) * (1.0 - part) + sample(song, from + by + on + nth) * part
            }));
        }
        by += on;
    }
    copy.iter_mut().for_each(|copy| copy.truncate(frames));
    copy
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn chord(rate: u32, seconds: f64) -> Vec<Vec<f32>> {
        let one = |loud: f64| (0..(seconds * f64::from(rate)) as usize).map(|at| at as f64 / f64::from(rate)).map(|at| (loud * [110.0, 164.8, 277.2].iter().map(|pitch| (TAU * pitch * at).sin()).sum::<f64>() / 3.0) as f32).collect();
        vec![one(0.6), one(0.3)]
    }

    #[test]
    fn at_its_own_tempo_a_song_is_not_touched() {
        let song = chord(48_000, 2.0);
        assert!(paced(&song, 48_000, 90_000, |at| at as f64, |_| 0.0).iter().zip(&song).all(|(copy, song)| *copy == song[..90_000]));
    }

    #[test]
    fn a_chord_keeps_its_pitch_and_its_smoothness_at_another_tempo() {
        let song = chord(44_100, 9.0);
        let steepest = |song: &[f32]| song.windows(2).map(|two| (two[1] - two[0]).abs()).fold(0.0, f32::max);
        for speed in [0.93, 0.99, 1.02, 1.08] {
            let copy = paced(&song, 44_100, 330_750, |at| at as f64 * speed, |_| 0.0);
            assert!(copy[0].len() == 330_750 && copy[1].len() == 330_750);
            // No step in it that the song does not have.
            assert!(steepest(&copy[0]) < steepest(&song[0]) * 1.15, "{speed}: {} {}", steepest(&copy[0]), steepest(&song[0]));
            // Both channels were cut at the same places.
            assert!(copy[0].iter().zip(&copy[1]).all(|(one, other)| (one - 2.0 * other).abs() < 1e-5));
            // As loud as before all along: where the sides of a cut do not fit, it dips.
            for part in copy[0].chunks_exact(4_410) {
                let loud = (part.iter().map(|sample| sample * sample).sum::<f32>() / part.len() as f32).sqrt();
                assert!((0.13..0.36).contains(&loud), "{speed}: {loud}");
            }
        }
    }

    #[test]
    fn a_tone_swings_as_often_in_a_second_at_every_tempo() {
        let song = vec![(0..44_100 * 9).map(|at| (0.5 * (TAU * 440.0 * f64::from(at) / 44_100.0).sin()) as f32).collect::<Vec<f32>>()];
        for speed in [0.93, 1.08] {
            let copy = paced(&song, 44_100, 44_100 * 8, |at| at as f64 * speed, |_| 0.0);
            let swings = copy[0].windows(2).filter(|two| two[0] < 0.0 && two[1] >= 0.0).count();
            assert!((3_516..=3_524).contains(&swings), "{speed}: {swings}");
        }
    }

    #[test]
    fn a_stroke_stays_whole_and_falls_where_it_should() {
        // A click every half second, a hundredth long.
        let rate = 44_100;
        let song = vec![(0..rate * 10).map(|at| if at % 22_050 < 441 { 0.8 * (1.0 - (at % 22_050) as f32 / 441.0) } else { 0.0 }).collect::<Vec<f32>>()];
        let starts = |frame: usize| if (frame + 300) % 22_050 < 900 { 4.0 } else { 0.0 };
        let copy = paced(&song, rate as u32, 350_000, |at| at as f64 * 1.06, starts);
        let clicks: Vec<usize> = (1..copy[0].len()).filter(|at| copy[0][*at] > 0.7 && copy[0][at - 1] < 0.1).collect();
        assert!((15..=17).contains(&clicks.len()), "{clicks:?}");
        for (nth, at) in clicks.iter().enumerate() {
            let should = (nth + 1) as f64 * 22_050.0 / 1.06;
            assert!((*at as f64 - should).abs() < 0.016 * f64::from(rate as u32), "{at} {should}");
        }
    }
}
