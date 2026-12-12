//! A song's file as far as it has arrived: which bytes are here, and what to fetch next.

mod common;

use audio_probe::ahead::Held;
use common::noise;

#[test]
fn a_new_file_has_nothing_and_its_first_gap_is_all_of_it() {
    let held = Held::new(1000);
    assert_eq!((held.total(), held.here(), held.whole()), (1000, 0, false));
    assert_eq!(held.gap(0), Some((0, 1000)));
    assert_eq!(held.gap(400), Some((400, 600)));
    assert_eq!(held.gap(999), Some((999, 1)));
    // Past the end there is nothing to fetch, so the start is next.
    for past in [1000, 1001, u64::MAX] {
        assert_eq!(held.gap(past), Some((0, 1000)), "{past}");
    }
    for from in [0, 1, 999, 1000, u64::MAX] {
        assert!(held.read(from, 100).is_empty(), "{from}");
    }
}

#[test]
fn bytes_are_read_back_from_where_they_were_put() {
    let file = noise(1000, 7);
    let mut held = Held::new(1000);
    held.put(100, &file[100..300]);
    assert_eq!(held.here(), 200);
    assert_eq!(held.read(100, 1000), &file[100..300]);
    assert_eq!(held.read(100, 50), &file[100..150]);
    assert_eq!(held.read(250, 1000), &file[250..300], "from the middle of a stretch");
    assert_eq!(held.read(299, 1000), &file[299..300]);
    assert_eq!(held.read(299, u64::MAX), &file[299..300], "the most can be anything");
    assert!(held.read(100, 0).is_empty());
    // The bytes either side are not here.
    for from in [0, 99, 300, 301, 999] {
        assert!(held.read(from, 10).is_empty(), "{from}");
    }
}

#[test]
fn stretches_that_meet_become_one() {
    let file = noise(1000, 8);
    let mut held = Held::new(1000);
    held.put(100, &file[100..200]);
    held.put(300, &file[300..400]);
    assert_eq!(held.read(100, 1000).len(), 100, "two stretches with a gap between");
    assert_eq!(held.here(), 200);
    // One that ends where the next starts: touching is enough.
    held.put(200, &file[200..300]);
    assert_eq!(held.read(100, 1000), &file[100..400]);
    assert_eq!(held.here(), 300);
    // One that lies over what is here, and past both ends of it.
    held.put(50, &file[50..450]);
    assert_eq!(held.read(50, 1000), &file[50..450]);
    assert_eq!(held.here(), 400);
    // The same bytes again change nothing.
    held.put(60, &file[60..70]);
    assert_eq!((held.here(), held.read(50, 1000)), (400, &file[50..450]));
    // Stretches put out of order stay in order: the gaps come out right.
    held.put(900, &file[900..950]);
    held.put(600, &file[600..700]);
    assert_eq!(held.gap(0), Some((0, 50)));
    assert_eq!(held.gap(50), Some((450, 150)));
    assert_eq!(held.gap(450), Some((450, 150)));
    assert_eq!(held.gap(599), Some((599, 1)));
    assert_eq!(held.gap(600), Some((700, 200)));
    assert_eq!(held.gap(920), Some((950, 50)));
    assert_eq!(held.gap(950), Some((950, 50)));
}

#[test]
fn what_is_fetched_next_starts_where_the_player_is_and_then_goes_back_for_the_rest() {
    let file = noise(1000, 9);
    let mut held = Held::new(1000);
    // The player jumped to 600. From there to the end comes first.
    held.put(600, &file[600..1000]);
    assert_eq!(held.gap(600), Some((0, 600)), "nothing is missing after 600, so the start is next");
    assert_eq!(held.gap(1000), Some((0, 600)));
    held.put(0, &file[..250]);
    assert_eq!(held.gap(0), Some((250, 350)));
    assert_eq!(held.gap(700), Some((250, 350)));
    assert!(!held.whole());
    held.put(250, &file[250..600]);
    assert!(held.whole());
    assert_eq!(held.here(), 1000);
    for wanted in [0, 1, 599, 600, 999, 1000, u64::MAX] {
        assert_eq!(held.gap(wanted), None, "{wanted}");
    }
    assert_eq!(held.read(0, u64::MAX), &file[..]);
}

#[test]
fn nothing_is_put_past_the_end_of_the_file() {
    let file = noise(100, 10);
    let mut held = Held::new(100);
    // More bytes than the file has left: the ones that fit are kept.
    let mut long = file[90..].to_vec();
    long.extend_from_slice(&[9; 50]);
    held.put(90, &long);
    assert_eq!((held.here(), held.read(90, 1000)), (10, &file[90..]));
    // At the end, past it, and nothing at all: nothing changes, and nothing breaks.
    held.put(100, &[1, 2, 3]);
    held.put(5000, &[1, 2, 3]);
    held.put(u64::MAX, &[1, 2, 3]);
    held.put(10, &[]);
    assert_eq!(held.here(), 10);
    assert_eq!(held.gap(0), Some((0, 90)));

    // A file with nothing in it is whole from the start.
    let mut empty = Held::new(0);
    empty.put(0, &[1]);
    assert_eq!((empty.whole(), empty.here(), empty.gap(0)), (true, 0, None));
    assert!(empty.read(0, 10).is_empty());
}

#[test]
fn any_order_of_parts_ends_with_the_whole_file() {
    let file = noise(5000, 11);
    // Parts of uneven sizes at places picked by a simple sum, many of them over one another.
    let mut held = Held::new(5000);
    let mut at = 0u64;
    for step in 0..400u64 {
        at = (at * 31 + 977 + step) % 5000;
        let len = (1 + (step * 37) % 211).min(5000 - at);
        held.put(at, &file[at as usize..(at + len) as usize]);
        // What can be read is always the file's own bytes.
        let got = held.read(at, u64::MAX);
        assert_eq!(got, &file[at as usize..at as usize + got.len()], "step {step}");
        assert!(got.len() as u64 >= len);
    }
    // Fill what is left the way the fetching does: gap after gap.
    let mut rounds = 0;
    while let Some((from, len)) = held.gap(2500) {
        assert!(len > 0 && from + len <= 5000);
        assert!(held.read(from, 1).is_empty(), "a gap starts at a byte that is not here");
        held.put(from, &file[from as usize..(from + len) as usize]);
        rounds += 1;
        assert!(rounds < 5000);
    }
    assert!(held.whole());
    assert_eq!(held.read(0, u64::MAX), &file[..]);
}
