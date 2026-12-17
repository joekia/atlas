//! The source the app's player reads a song through: one the decoder can move about in. What it hands on
//! is compared with the file byte for byte.

mod common;

use std::io::{Cursor, Read, Seek, SeekFrom};

use audio_probe::source::jumpable;
use common::*;

/// A FLAC file of more than a megabyte, and the same with a tag after its audio.
fn files() -> (Vec<u8>, Vec<u8>) {
    let (plain, _) = plain_flac(&signal(16, 2, 300_000), 2, 4096);
    let mut tagged = plain.clone();
    tagged.extend(id3v1_tag());
    assert!(plain.len() > 1024 * 1024);
    (plain, tagged)
}

fn open(file: &[u8]) -> Box<dyn symphonia::core::io::MediaSource> {
    jumpable(Box::new(Cursor::new(file.to_vec()))).ok().expect("a file in memory says how long it is")
}

/// Reads to the end, asking for `most` bytes at a time.
fn rest(source: &mut dyn Read, most: usize) -> Vec<u8> {
    let (mut all, mut some) = (Vec::new(), vec![0; most]);
    loop {
        match source.read(&mut some).unwrap() {
            0 => return all,
            n => all.extend(&some[..n]),
        }
    }
}

#[test]
fn a_file_comes_through_whole_and_what_follows_its_audio_does_not() {
    let (plain, tagged) = files();
    // However much is asked for at a time: also more than the part that is held back.
    for most in [1, 4_096, 65_536, 4 * 1024 * 1024] {
        if most > 1 {
            assert!(rest(&mut open(&plain), most) == plain, "{most} bytes at a time");
        }
        // One byte at a time is slow: only the tagged file's last part is read that way.
        let mut source = open(&tagged);
        let from = if most == 1 { plain.len() as u64 - 2_000 } else { 0 };
        // The file is read from its first byte once, as a decoder does, so that the start of its audio is known.
        let mut head = vec![0; 65_536];
        source.read_exact(&mut head).unwrap();
        source.seek(SeekFrom::Start(from)).unwrap();
        assert!(rest(&mut source, most) == plain[from as usize..], "{most} bytes at a time: the tag came through, or audio did not");
    }
}

#[test]
fn a_place_counted_from_the_end_is_counted_from_the_end_of_the_audio() {
    let (plain, tagged) = files();
    let mut source = open(&tagged);
    let mut head = vec![0; 65_536];
    source.read_exact(&mut head).unwrap();
    assert_eq!(source.seek(SeekFrom::End(0)).unwrap(), plain.len() as u64);
    assert_eq!(source.seek(SeekFrom::End(-10)).unwrap(), plain.len() as u64 - 10);
    assert!(rest(&mut source, 100) == plain[plain.len() - 10..]);
    // From the start, from where it is, and past the end.
    assert_eq!(source.seek(SeekFrom::Start(500_000)).unwrap(), 500_000);
    assert_eq!(source.seek(SeekFrom::Current(-1_000)).unwrap(), 499_000);
    let mut some = [0; 3_000];
    source.read_exact(&mut some).unwrap();
    assert!(some[..] == plain[499_000..502_000]);
    assert_eq!(source.seek(SeekFrom::Current(0)).unwrap(), 502_000);
    source.seek(SeekFrom::Start(plain.len() as u64 + 50)).unwrap();
    assert_eq!(source.read(&mut some).unwrap(), 0);
    assert!(source.seek(SeekFrom::Current(-(plain.len() as i64) - 100)).is_err(), "a place before the first byte");
}

#[test]
fn a_file_that_is_not_flac_and_a_short_one_come_through_as_they_are() {
    let other = noise(700_000, 7);
    assert!(rest(&mut open(&other), 50_000) == other);
    // Shorter than the part that is held back, with a tag: all of it is that part.
    let short = fixture_bytes("tone-16-44.flac");
    let mut tagged = short.clone();
    tagged.extend(id3v1_tag());
    assert!(rest(&mut open(&tagged), 1_000) == short);
    assert!(rest(&mut open(&[]), 10).is_empty());
}

#[test]
fn it_does_not_say_how_long_it_is_and_can_be_moved_in() {
    let (plain, _) = files();
    let source = open(&plain);
    // Symphonia looks for tags at the end of a source that says its length, before it reads the start.
    assert_eq!((source.is_seekable(), source.byte_len()), (true, None));
}

/// A reader that will not say where its end is.
struct NoEnd(Cursor<Vec<u8>>);

impl Read for NoEnd {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(out)
    }
}

impl Seek for NoEnd {
    fn seek(&mut self, _: SeekFrom) -> std::io::Result<u64> {
        Err(std::io::Error::other("no length"))
    }
}

#[test]
fn a_song_whose_length_cant_be_had_is_handed_back_untouched() {
    let Err((why, mut song)) = jumpable(Box::new(NoEnd(Cursor::new(vec![1, 2, 3])))) else { panic!("it was taken") };
    assert_eq!(why.to_string(), "no length");
    assert_eq!(rest(&mut song, 10), [1, 2, 3]);
}
