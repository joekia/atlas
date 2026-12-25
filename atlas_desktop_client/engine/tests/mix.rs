//! Songs that mix into each other, worked out on made-up songs whose beats are known.

mod common;

use std::f64::consts::TAU;
use std::io::Cursor;
use std::sync::atomic::AtomicBool;

use audio_probe::decode::Decoder;
use audio_probe::mix::{Blend, Found, Hints, Kind, Reached, Stream, ear, prepare};
use audio_probe::smart::Key;
use audio_probe::source;
use common::*;

/// A song as the player reads one.
fn stream(samples: &[i32], rate: u32) -> Stream {
    let song = source::jumpable(Box::new(Cursor::new(wav(samples, 24, rate, 2)))).unwrap_or_else(|_| panic!("a song in memory has a length"));
    Stream::new(Decoder::open(song, None).unwrap())
}

fn samples(stream: &mut Stream, from: u64) -> Vec<i32> {
    stream.seek(from).unwrap();
    let (mut all, mut block) = (Vec::new(), Vec::new());
    while stream.next_block(&mut block).unwrap() {
        all.extend_from_slice(&block);
    }
    all
}

fn hints(bpm: (f64, f64), key: (&str, &str)) -> Hints {
    Hints { bpm: (Some(bpm.0), Some(bpm.1)), key: (Key::read(key.0), Key::read(key.1)), sung: (None, None) }
}

/// Works out how the one goes over into the other, and gives what the next song plays right after.
fn mixed(now: (&[i32], u32), next: (&[i32], u32), hints: &Hints) -> Option<(Blend, Vec<i32>)> {
    let (mut one, mut other) = (stream(now.0, now.1), stream(next.0, next.1).at_rate(now.1).unwrap());
    let blend = prepare(&mut one, &mut other, |_| hints.clone(), &Reached::default(), &AtomicBool::new(false)).unwrap().mix()?;
    let (mut rest, mut block) = (Vec::new(), Vec::new());
    while other.next_block(&mut block).unwrap() {
        rest.extend_from_slice(&block);
    }
    Some((blend, rest))
}

fn full(samples: &[i32]) -> Vec<i32> {
    samples.iter().map(|sample| sample << 8).collect()
}

/// When a drum strikes, in seconds: it starts at its loudest, which is a step nothing else in these songs has.
fn drums(samples: &[i32], rate: u32) -> Vec<f64> {
    let left: Vec<f64> = samples.iter().step_by(2).map(|sample| f64::from(*sample) / 2_147_483_648.0).collect();
    let mut found: Vec<f64> = Vec::new();
    for at in 1..left.len() {
        let seconds = at as f64 / f64::from(rate);
        if (left[at] - left[at - 1]).abs() > 0.09 && found.last().is_none_or(|last| seconds - last > 0.12) {
            found.push(seconds);
        }
    }
    found
}

/// How much of a pitch there is in the left channel, 0 to 1, a quarter of a second at a time: a changed tempo moves
/// the swings of a tone, and leaves how many there are to a second.
fn pitch(samples: &[i32], rate: u32, hertz: f64) -> f64 {
    let parts = samples.chunks_exact(rate as usize / 4 * 2);
    let count = parts.len() as f64;
    let one = |part: &[i32]| {
        let (mut sin, mut cos) = (0.0, 0.0);
        for (at, frame) in part.chunks_exact(2).enumerate() {
            let sample = f64::from(frame[0]) / 2_147_483_648.0;
            let turn = TAU * hertz * at as f64 / f64::from(rate);
            (sin, cos) = (sin + sample * turn.sin(), cos + sample * turn.cos());
        }
        2.0 * (sin * sin + cos * cos).sqrt() / (part.len() / 2) as f64
    };
    parts.map(one).sum::<f64>() / count
}

#[test]
fn the_beats_of_a_song_and_the_start_of_its_bars_are_found_without_its_tag_too() {
    for (bpm, first, hint) in [(120.0, 0.31, Some(120.0)), (93.7, 1.2, None), (171.0, 0.0, Some(171.0))] {
        let (song, at) = beating(44_100, bpm, first, 80, 2.0, 220.0);
        let mut thin = ear::Thin::new(44_100, 2);
        thin.add(&full(&song));
        let beats = ear::listen(&thin).beats(hint).expect("there is a beat");
        let inside: Vec<(usize, f64)> = beats.at.iter().copied().enumerate().filter(|(_, beat)| *beat > first - 0.05 && *beat < at[79]).collect();
        assert!(inside.len() >= 76, "{bpm}: {} beats", inside.len());
        for (nth, beat) in &inside {
            let (which, off) = at.iter().enumerate().map(|(which, at)| (which, (at - beat).abs())).min_by(|one, other| one.1.total_cmp(&other.1)).unwrap();
            assert!(off < 0.006, "{bpm}: a beat {:.0} ms aside", off * 1000.0);
            assert_eq!(which % 4 == 0, nth % 4 == beats.bar, "{bpm}: the bar starts elsewhere");
        }
        assert!(beats.sure(8, 70) > 0.95 && beats.uneven(8, 70) < 0.004);
    }
}

#[test]
fn songs_that_fit_are_mixed_beat_on_beat_at_their_own_pitch_and_the_next_one_is_left_as_it_is() {
    let (one, one_at) = beating(44_100, 120.0, 0.2, 120, 1.0, 220.0);
    let (other, other_at) = beating(44_100, 125.0, 0.5, 120, 1.0, 330.0);
    let (blend, rest) = mixed((&one, 44_100), (&other, 44_100), &hints((120.0, 125.0), ("Am", "Em"))).expect("they fit");
    let Kind::Beat { from, to, beats } = blend.kind else { panic!("{:?}", blend.kind) };
    assert!((from - 120.0).abs() < 0.2 && (to - 125.0).abs() < 0.2 && beats == 16, "{from} {to} {beats}");

    // It starts with the very samples that come next in the song that ends.
    let one = full(&one);
    let at = blend.from as usize * 2;
    assert_eq!(blend.samples[..2000], one[at..at + 2000]);
    // Where the mix is over, the next song is on, sample for sample, and stays so.
    let other = full(&other);
    let (_, over) = blend.changed;
    let there = ((blend.turn_at * 44_100.0).round() as usize + over - blend.turn) * 2;
    let after: Vec<i32> = blend.samples[over * 2..].iter().chain(&rest).copied().collect();
    assert!(after == other[there..], "the next song is not the same after the mix");

    // One row of drums, on the next song's beats: nowhere two at once, a little apart.
    let begins = blend.turn as f64 / 44_100.0 - blend.turn_at;
    let strikes = drums(&blend.samples[..over * 2], 44_100);
    let mixing = begins + other_at[0];
    let inside: Vec<f64> = strikes.iter().copied().filter(|at| *at > mixing - 0.05).collect();
    assert!(inside.len() >= 15, "{} drums in the mix", inside.len());
    for strike in inside {
        let off = other_at.iter().map(|at| (begins + at - strike).abs()).fold(1.0, f64::min);
        assert!(off < 0.013, "a drum {:.0} ms beside the beat", off * 1000.0);
    }
    // Before it, the drums come closer to each other little by little.
    let before: Vec<f64> = strikes.iter().copied().filter(|at| *at < mixing + 0.1).collect();
    let gaps: Vec<f64> = before.windows(2).map(|two| two[1] - two[0]).collect();
    assert!(gaps.iter().all(|gap| (0.46..0.52).contains(gap)) && gaps[0] > gaps[gaps.len() - 1], "{gaps:?}");
    // And its place is told as it is: at each drum, the song that ends is at one of its beats.
    for strike in before {
        let frame = (strike * 44_100.0) as usize;
        let nth = blend.course.partition_point(|(at, _)| *at <= frame).clamp(1, blend.course.len() - 1);
        let ((a, from), (b, to)) = (blend.course[nth - 1], blend.course[nth]);
        let place = from + (to - from) * (frame - a) as f64 / (b - a) as f64;
        assert!(one_at.iter().any(|at| (at - place).abs() < 0.02), "told {place:.3}");
    }

    // The song that ends keeps its pitch while its tempo goes up: its bass is there, and not a twentieth higher.
    let eases = &blend.samples[44_100 * 4..44_100 * 12];
    let (own, higher) = (pitch(eases, 44_100, 220.0), pitch(eases, 44_100, 220.0 * 125.0 / 120.0));
    assert!(own > 0.012 && higher < own / 1.5, "{own} {higher}");
    assert!(blend.samples.iter().all(|sample| sample.unsigned_abs() < 2_140_000_000));
}

#[test]
fn a_song_at_another_rate_is_mixed_at_the_rate_that_plays_and_goes_on_at_it() {
    let (one, _) = beating(48_000, 100.0, 0.2, 100, 1.0, 220.0);
    let (other, _) = beating(44_100, 98.0, 0.5, 100, 1.0, 220.0);
    let (blend, rest) = mixed((&one, 48_000), (&other, 44_100), &hints((100.0, 98.0), ("Am", "C"))).expect("they fit");
    assert!(matches!(blend.kind, Kind::Beat { .. }));
    let whole = samples(&mut stream(&other, 44_100).at_rate(48_000).unwrap(), 0);
    assert!(whole[whole.len() - rest.len()..] == rest[..], "the song goes on as it would have been from its start");
    // Of the same songs, but in keys that do not go together, the next one is not taken to another rate.
    let apart = |bound: bool| {
        let (mut now, mut next) = (stream(&one, 48_000), stream(&other, 44_100).at_rate(48_000).unwrap());
        next.bind(bound);
        prepare(&mut now, &mut next, |_| hints((100.0, 98.0), ("Am", "D#m")), &Reached::default(), &AtomicBool::new(false)).unwrap()
    };
    assert!(matches!(apart(false), Found::OtherRate));
    // On a device that doesn't have its own rate it is at another one anyway.
    assert!(apart(true).mix().is_some_and(|blend| blend.kind == Kind::Breath));
}

#[test]
fn songs_that_do_not_fit_meet_as_the_one_rings_out() {
    let (one, _) = beating(44_100, 120.0, 0.2, 100, 5.0, 220.0);
    let (other, _) = beating(44_100, 87.0, 0.5, 80, 1.0, 330.0);
    let fits = [("Am", "Am", 87.0), ("Am", "D#m", 120.0)];
    for (now, next, bpm) in fits {
        let (blend, rest) = mixed((&one, 44_100), (&other, 44_100), &hints((120.0, bpm), (now, next))).expect("there is a quiet end");
        assert_eq!(blend.kind, Kind::Flow);
        // After the last drum, in the quiet: the last beat is at 49.7 seconds, and the chord dies away from 50.2 on.
        let from = blend.from as f64 / 44_100.0;
        assert!((50.2..52.5).contains(&from), "{from}");
        // The next song is there from its first sound, and is itself again once the other has gone.
        let (_, over) = blend.changed;
        let there = ((blend.turn_at * 44_100.0).round() as usize + over - blend.turn) * 2;
        let after: Vec<i32> = blend.samples[over * 2..].iter().chain(&rest).copied().collect();
        assert!(blend.turn_at < 0.5 && after == full(&other)[there..]);
    }
}

#[test]
fn a_cold_end_is_left_a_breath_and_songs_with_nothing_between_them_are_left_alone() {
    let silent = vec![0; 44_100 * 2 * 3];
    let (one, _) = beating(44_100, 120.0, 0.0, 100, 0.0, 220.0);
    let (other, _) = beating(44_100, 87.0, 0.0, 80, 0.0, 330.0);
    let no = hints((120.0, 87.0), ("Am", "D#m"));
    assert!(mixed((&one, 44_100), (&other, 44_100), &no).is_none());
    // Three seconds of nothing at the end are not waited out.
    let long: Vec<i32> = one.iter().chain(&silent).copied().collect();
    let (blend, rest) = mixed((&long, 44_100), (&other, 44_100), &no).expect("there is silence between them");
    assert_eq!(blend.kind, Kind::Breath);
    assert!((blend.from as f64 / 44_100.0 - 50.0).abs() < 0.1 && (blend.turn as f64 / 44_100.0 - 0.3).abs() < 0.01);
    assert!(blend.samples[..blend.turn * 2].iter().all(|sample| *sample == 0));
    let after: Vec<i32> = blend.samples[blend.turn * 2..].iter().chain(&rest).copied().collect();
    assert!(after == full(&other), "the next song is whole");
}

#[test]
fn two_voices_are_never_mixed() {
    let (one, _) = beating(44_100, 120.0, 0.2, 120, 1.0, 220.0);
    let (other, _) = beating(44_100, 121.0, 0.5, 120, 1.0, 220.0);
    let mut sung = hints((120.0, 121.0), ("Am", "Am"));
    let beats = |hints: &Hints| match mixed((&one, 44_100), (&other, 44_100), hints).map(|(blend, _)| blend.kind) {
        Some(Kind::Beat { beats, .. }) => beats,
        _ => 0,
    };
    // Nobody sings at the end of the one or at the start of the other: a long mix.
    sung.sung = (Some(20.0), Some(40.0));
    assert_eq!(beats(&sung), 32);
    // The next one is sung from its start, and this one to its end: none.
    sung.sung = (Some(59.5), Some(0.6));
    assert_eq!(beats(&sung), 0);
    // This one is sung to its end, and the next one from its tenth second on.
    sung.sung = (Some(59.5), Some(10.0));
    assert_eq!(beats(&sung), 16);
}

#[test]
fn what_can_not_be_mixed_is_said_at_once() {
    let (song, _) = beating(44_100, 120.0, 0.0, 100, 1.0, 220.0);
    let (short, _) = beating(44_100, 120.0, 0.0, 40, 1.0, 220.0);
    let fits = hints((120.0, 120.0), ("Am", "Am"));
    assert!(mixed((&song, 44_100), (&short, 44_100), &fits).is_none() && mixed((&short, 44_100), (&song, 44_100), &fits).is_none());
    // Nobody wants it any more.
    let (mut one, mut other) = (stream(&song, 44_100), stream(&song, 44_100));
    assert!(prepare(&mut one, &mut other, |_| fits.clone(), &Reached::default(), &AtomicBool::new(true)).unwrap().mix().is_none());
}

#[test]
fn what_is_left_of_the_song_decides_what_can_still_be_mixed() {
    // Beats up to the 60th second, and a second and a half in which the last chord dies away.
    let (one, _) = beating(44_100, 120.0, 0.0, 120, 1.5, 220.0);
    let (other, _) = beating(44_100, 122.0, 0.5, 120, 1.0, 220.0);
    let mut known = hints((120.0, 122.0), ("Am", "Am"));
    known.sung = (Some(20.0), Some(40.0));
    let at = |seconds: f64| {
        let (mut now, mut next) = (stream(&one, 44_100), stream(&other, 44_100));
        let reached = Reached::with_lead(1.0);
        reached.at((seconds * 44_100.0) as u64);
        let mut told = 0.0;
        let hints = |left: f64| {
            told = left;
            known.clone()
        };
        let found = prepare(&mut now, &mut next, hints, &reached, &AtomicBool::new(false)).unwrap();
        // How long the song still is, is known to whoever asks what is known of it.
        assert!((told - (61.5 - seconds)).abs() < 0.01);
        found
    };
    let mut before = f64::MAX;
    for (seconds, beats) in [(5.0, 32), (45.0, 16), (50.0, 8)] {
        let blend = at(seconds).mix().expect("there is time for it");
        let (from, over) = (blend.from as f64 / 44_100.0, (blend.changed.1 - blend.changed.0) as f64 / 44_100.0);
        assert!(matches!(blend.kind, Kind::Beat { beats: takes, .. } if takes == beats), "{seconds}: {:?}", blend.kind);
        assert!(from >= seconds + 1.0 && over < before, "{seconds}: from {from}, {over} long");
        before = over;
    }
    // The beats are nearly over: the next song can still start right after the last chord, and then not even that.
    assert_eq!(at(56.0).mix().expect("there is a pause to leave out").kind, Kind::Breath);
    assert!(matches!(at(61.0), Found::Late));
}
