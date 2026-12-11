//! Where the bytes come from: a local file or a Navidrome stream.
//!
//! Both are read front to back, once. Every byte is counted and hashed on the way through, so a file on disk and
//! the same song streamed from Navidrome can be compared: equal counts and equal hashes mean Navidrome sent the
//! file untouched.
//!
//! One thing is kept from the decoder: whatever sits on the end of a file after its audio (see `bounds`). To do
//! that, the last part of a source is held back until its end is known. The extra bytes are still counted and
//! hashed: they are part of the file.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use md5::{Digest, Md5};
use symphonia::core::io::{MediaSource, ReadOnlySource};

use crate::bounds::{self, StartOfAudio};

/// How much of the end is held back until the end is known. It has to hold the last block of audio and whatever
/// follows it. A block of 24-bit 192 kHz stereo is about 50 KB, and the most that follows one in Joey's library
/// is 6 KB.
const HELD: usize = 256 * 1024;

/// What passed through a counted source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bytes {
    pub count: u64,
    /// MD5 of the bytes, as 32 hex digits. The same thing `md5 <file>` prints on a Mac.
    pub md5: String,
    /// True once the source was read to its end and no read failed on the way. Until then the count and the
    /// hash cover only part of it. A connection that drops leaves this false.
    pub complete: bool,
    /// True when a read failed: a dropped connection, or a disk that could not be read.
    pub read_failed: bool,
    /// How many bytes after the audio were counted but kept from the decoder. Zero for a clean file.
    pub skipped_at_end: u64,
    /// How many zero bytes the source ended with.
    pub zeros_at_end: u64,
    /// Where the audio starts, for a FLAC file. None for other kinds, or when not yet known.
    pub audio_start: Option<u64>,
}

impl Bytes {
    /// How many bytes between the start and the end of the audio the decoder was never given as a block, when
    /// it was given `block_bytes` in blocks. Zero for a clean file. None when it can't be told.
    ///
    /// The decoder skips what it can't read as a block of audio and says nothing. This is how to tell.
    pub fn outside_blocks(&self, block_bytes: u64) -> Option<u64> {
        let audio = (self.count - self.skipped_at_end).checked_sub(self.audio_start?)?;
        audio.checked_sub(block_bytes)
    }
}

/// Lets the caller ask what passed through, after the decoder has taken the source itself.
#[derive(Clone)]
pub struct Tally(Arc<Mutex<Inner>>);

impl Tally {
    pub fn bytes(&self) -> Bytes {
        let inner = lock(&self.0);
        Bytes {
            count: inner.count,
            md5: hex(&inner.md5.clone().finalize()),
            complete: inner.at_end && !inner.failed,
            read_failed: inner.failed,
            skipped_at_end: inner.skipped_at_end,
            zeros_at_end: inner.zeros_at_end,
            audio_start: inner.start.found(),
        }
    }
}

struct Inner {
    reader: Box<dyn Read + Send>,
    md5: Md5,
    count: u64,
    /// The source said it has no more.
    at_end: bool,
    /// A read failed. What a source says after that can't be trusted, an "end" least of all, so it is not
    /// read again.
    failed: bool,
    /// The failure itself, kept until the bytes that arrived before it have been handed on.
    failure: Option<io::Error>,
    /// The first bytes of the source, kept because they say what kind of file it is and how long.
    head: Vec<u8>,
    /// Bytes read, counted and hashed, but not handed on yet. The last `HELD` wait here until the end is known.
    pending: VecDeque<u8>,
    skipped_at_end: u64,
    zeros_at_end: u64,
    start: StartOfAudio,
    scratch: Vec<u8>,
}

impl Inner {
    /// Reads from the source until there is something to hand on, or the source has ended or failed.
    fn fill(&mut self) {
        while !self.at_end && !self.failed && self.pending.len() <= HELD {
            let n = match self.reader.read(&mut self.scratch) {
                Ok(n) => n,
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(err) => {
                    self.failed = true;
                    self.failure = Some(err);
                    return;
                }
            };
            if n == 0 {
                self.at_end = true;
                self.skip_what_follows_the_audio();
            } else {
                let fresh = &self.scratch[..n];
                self.md5.update(fresh);
                self.count += n as u64;
                let wanted = bounds::HEAD_LEN.saturating_sub(self.head.len()).min(n);
                self.head.extend_from_slice(&fresh[..wanted]);
                self.start.feed(fresh);
                let zeros = fresh.iter().rev().take_while(|byte| **byte == 0).count();
                self.zeros_at_end = if zeros == n { self.zeros_at_end + n as u64 } else { zeros as u64 };
                self.pending.extend(fresh);
            }
        }
    }

    /// Called once, when the source has ended: cuts off anything after the audio.
    fn skip_what_follows_the_audio(&mut self) {
        let held: &[u8] = self.pending.make_contiguous();
        if let Some(end) = bounds::end_of_audio(&self.head, held) {
            self.skipped_at_end = (held.len() - end) as u64;
            self.pending.truncate(end);
        }
    }

    fn hand_on(&mut self, buf: &mut [u8]) -> usize {
        let known = self.at_end || self.failed;
        let ready = if known { self.pending.len() } else { self.pending.len().saturating_sub(HELD) };
        let n = ready.min(buf.len());
        let (front, back) = self.pending.as_slices();
        let from_front = n.min(front.len());
        buf[..from_front].copy_from_slice(&front[..from_front]);
        buf[from_front..n].copy_from_slice(&back[..n - from_front]);
        self.pending.drain(..n);
        n
    }
}

struct Counted(Arc<Mutex<Inner>>);

impl Read for Counted {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut inner = lock(&self.0);
        inner.fill();
        // What arrived before a failure is handed on first. Then the failure is told, once.
        match inner.hand_on(buf) {
            0 => inner.failure.take().map_or(Ok(0), Err),
            n => Ok(n),
        }
    }
}

/// Wraps any reader as a source for the decoder, plus the tally of what it reads.
pub fn counted(reader: Box<dyn Read + Send>) -> (Box<dyn MediaSource>, Tally) {
    let inner = Arc::new(Mutex::new(Inner {
        reader,
        md5: Md5::new(),
        count: 0,
        at_end: false,
        failed: false,
        failure: None,
        head: Vec::with_capacity(bounds::HEAD_LEN),
        pending: VecDeque::new(),
        skipped_at_end: 0,
        zeros_at_end: 0,
        start: StartOfAudio::default(),
        scratch: vec![0; 64 * 1024],
    }));
    (Box::new(ReadOnlySource::new(Counted(inner.clone()))), Tally(inner))
}

/// Opens a local file as a counted source. Also gives its extension, lower-cased, as a hint for the decoder.
pub fn open_file(path: &Path) -> io::Result<(Box<dyn MediaSource>, Tally, Option<String>)> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "it is not a file"));
    }
    let extension = path.extension().and_then(|ext| ext.to_str()).map(|ext| ext.to_lowercase());
    let (source, tally) = counted(Box::new(file));
    Ok((source, tally, extension))
}

/// Bytes as lower-case hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn lock(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// How long an ID3v1 tag is.
    const TAG_LEN: usize = 128;
    const FLAC: &[u8] = include_bytes!("../tests/fixtures/tone-16-44.flac");

    /// A reader that gives `good` and then fails once, the way a dropped connection does. After the failure it
    /// says "no more", which is what ureq's reader does too. Then it gives `late`, which nobody should read.
    struct Drops {
        good: Cursor<Vec<u8>>,
        failed: bool,
        late: Cursor<Vec<u8>>,
        reads_after_failure: Arc<Mutex<u32>>,
    }

    impl Read for Drops {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.failed {
                *self.reads_after_failure.lock().unwrap() += 1;
                return self.late.read(buf);
            }
            let n = self.good.read(buf)?;
            if n == 0 {
                self.failed = true;
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Peer disconnected"));
            }
            Ok(n)
        }
    }

    fn read_all(source: &mut dyn Read) -> (Vec<u8>, bool) {
        let (mut out, mut buf, mut failed) = (Vec::new(), [0u8; 700], false);
        loop {
            match source.read(&mut buf) {
                Ok(0) => return (out, failed),
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(_) => failed = true,
            }
        }
    }

    /// What reaches the decoder from `file`, and what the tally says.
    fn pass_through(file: &[u8]) -> (Vec<u8>, Bytes) {
        let (mut source, tally) = counted(Box::new(Cursor::new(file.to_vec())));
        let (got, failed) = read_all(&mut source);
        assert!(!failed);
        (got, tally.bytes())
    }

    /// Bytes that look like nothing in particular, the same every run.
    fn noise(len: usize, seed: u32) -> Vec<u8> {
        let mut state = seed;
        (0..len)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 24) as u8
            })
            .collect()
    }

    /// A reader that says "interrupted" every other time it is asked. Asking again is all it needs.
    struct Stutters {
        inner: Cursor<Vec<u8>>,
        interrupt: bool,
    }

    impl Read for Stutters {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.interrupt = !self.interrupt;
            if self.interrupt {
                return Err(io::Error::from(io::ErrorKind::Interrupted));
            }
            let most = buf.len().min(900);
            self.inner.read(&mut buf[..most])
        }
    }

    /// Symphonia does not ask again after an interrupted read: it loses a block. So the asking again is done here.
    #[test]
    fn an_interrupted_read_is_just_tried_again() {
        let (mut source, tally) = counted(Box::new(Stutters { inner: Cursor::new(FLAC.to_vec()), interrupt: false }));
        let (got, failed) = read_all(&mut source);
        assert!(!failed, "an interrupted read must not reach the decoder");
        assert!(got == FLAC);
        let seen = tally.bytes();
        assert_eq!((seen.count, seen.complete, seen.read_failed), (FLAC.len() as u64, true, false));
    }

    #[test]
    fn hex_is_lower_case_and_two_digits_a_byte() {
        assert_eq!(hex(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
    }

    #[test]
    fn every_byte_is_handed_on_in_order_whatever_the_size() {
        for len in [0usize, 1, 127, 128, 129, 5_000, HELD - 1, HELD, HELD + 1, 3 * HELD + 17] {
            let data: Vec<u8> = (0..len).map(|i| (i * 7 % 251) as u8).collect();
            let (got, seen) = pass_through(&data);
            assert!(got == data, "{len} bytes went in and something else came out");
            assert_eq!((seen.count, seen.complete, seen.skipped_at_end), (len as u64, true, 0), "{len} bytes");
            assert_eq!(seen.md5, hex(&Md5::digest(&data)));
        }
    }

    #[test]
    fn a_clean_flac_file_is_handed_on_whole() {
        let (got, seen) = pass_through(FLAC);
        assert!(got == FLAC);
        assert_eq!((seen.count, seen.complete, seen.skipped_at_end), (FLAC.len() as u64, true, 0));
    }

    /// The real case: a few bytes to a few thousand after the last block, and the audio whole.
    #[test]
    fn what_follows_the_last_flac_block_is_counted_but_not_handed_on() {
        for (len, seed) in [(1usize, 1u32), (12, 2), (300, 3), (3_071, 4), (6_085, 5), (70_000, 6)] {
            let mut file = FLAC.to_vec();
            file.extend(noise(len, seed));
            let (got, seen) = pass_through(&file);
            assert!(got.starts_with(FLAC), "{len} stray bytes: the audio did not come through whole");
            assert!(got.len() < file.len(), "{len} stray bytes: nothing was skipped");
            assert_eq!(seen.skipped_at_end, (file.len() - got.len()) as u64);
            assert_eq!((seen.count, seen.complete), (file.len() as u64, true));
            assert_eq!(seen.md5, hex(&Md5::digest(&file)), "the hash is of the whole file, stray bytes and all");
        }
    }

    #[test]
    fn a_tag_after_a_flac_file_is_skipped_exactly() {
        for stray in [0usize, 1] {
            let mut file = FLAC.to_vec();
            file.extend_from_slice(b"TAGTest Tone");
            file.resize(FLAC.len() + TAG_LEN, 0);
            file.resize(file.len() + stray, 0xff);
            let (got, seen) = pass_through(&file);
            assert!(got == FLAC, "a tag with {stray} stray bytes after it");
            assert_eq!(seen.skipped_at_end, (TAG_LEN + stray) as u64);
        }
    }

    /// Zero bytes after the audio are padding the decoder copes with by itself. They are left alone, and counted.
    #[test]
    fn zeros_after_the_audio_are_left_to_the_decoder_and_counted() {
        for zeros in [0usize, 1, 4_096, 300_000, 1_300_000] {
            let mut file = FLAC.to_vec();
            file.resize(FLAC.len() + zeros, 0);
            let (got, seen) = pass_through(&file);
            assert!(got == file, "{zeros} zero bytes");
            assert_eq!((seen.skipped_at_end, seen.zeros_at_end), (0, zeros as u64));
        }
    }

    #[test]
    fn the_start_of_the_audio_is_told_for_flac_and_nothing_else() {
        let (_, seen) = pass_through(FLAC);
        let start = seen.audio_start.expect("a FLAC file's audio start");
        assert_eq!(FLAC[start as usize], 0xff, "a block of audio starts there");
        assert_eq!(seen.outside_blocks(FLAC.len() as u64 - start), Some(0));
        assert_eq!(seen.outside_blocks(FLAC.len() as u64 - start - 700), Some(700));
        assert_eq!(seen.outside_blocks(FLAC.len() as u64), None, "more than there is can't be right");
        let (_, seen) = pass_through(b"RIFF and so on, not FLAC");
        assert_eq!((seen.audio_start, seen.outside_blocks(10)), (None, None));
    }

    #[test]
    fn a_tag_on_the_end_of_something_that_is_not_flac_is_skipped_too() {
        for (audio_len, stray) in [(3_000usize, 0usize), (3_000, 1), (3_000, 2), (0, 0), (1, 1), (2 * HELD, 1)] {
            let audio: Vec<u8> = (0..audio_len).map(|i| (i % 200) as u8).collect();
            let mut file = audio.clone();
            file.extend_from_slice(b"TAG");
            file.resize(audio.len() + TAG_LEN, b' ');
            file.resize(file.len() + stray, 0xff);
            let (got, seen) = pass_through(&file);
            assert!(got == audio, "{audio_len} bytes of audio, {stray} stray: only the audio should reach the decoder");
            assert_eq!((seen.count, seen.complete, seen.skipped_at_end), (file.len() as u64, true, (TAG_LEN + stray) as u64));
            assert_eq!(seen.md5, hex(&Md5::digest(&file)));
        }
    }

    #[test]
    fn the_letters_tag_anywhere_else_are_just_bytes() {
        for at in [0usize, 500, 3_000 - 127, 3_000 - 131, 3_000 - 3] {
            let mut data = vec![7u8; 3_000];
            data[at..at + 3].copy_from_slice(b"TAG");
            let (got, seen) = pass_through(&data);
            assert!(got == data, "TAG at {at} of 3,000 was taken for a tag");
            assert_eq!(seen.skipped_at_end, 0);
        }
    }

    #[test]
    fn a_source_that_fails_part_way_is_never_complete() {
        for len in [0usize, 5_000, HELD + 5_000] {
            let data: Vec<u8> = (0..len).map(|i| (i % 250) as u8).collect();
            let reads_after_failure = Arc::new(Mutex::new(0));
            let drops = Drops {
                good: Cursor::new(data.clone()),
                failed: false,
                late: Cursor::new(vec![9; 300]),
                reads_after_failure: reads_after_failure.clone(),
            };
            let (mut source, tally) = counted(Box::new(drops));
            let (mut got, mut buf) = (Vec::new(), [0u8; 700]);
            let failure = loop {
                match source.read(&mut buf) {
                    Ok(0) => break None,
                    Ok(n) => got.extend_from_slice(&buf[..n]),
                    Err(err) => break Some(err),
                }
            };
            assert!(got == data, "{len} bytes: what arrived before the failure is handed on first, whole");
            assert_eq!(failure.map(|err| err.kind()), Some(io::ErrorKind::UnexpectedEof), "{len} bytes: then the failure");
            assert_eq!(source.read(&mut buf).ok(), Some(0), "{len} bytes: and after it, nothing");
            assert_eq!(*reads_after_failure.lock().unwrap(), 0, "{len} bytes: a source that failed is not read again");
            let seen = tally.bytes();
            assert_eq!((seen.count, seen.read_failed), (len as u64, true));
            assert!(!seen.complete, "a dropped connection must not count as the end of the file");
        }
    }

    /// A file whose end never arrived can't be told from one with leftover bytes. Nothing is cut from it.
    #[test]
    fn nothing_is_skipped_when_the_source_failed() {
        let mut file = FLAC.to_vec();
        file.extend(noise(3_000, 7));
        let drops = Drops { good: Cursor::new(file.clone()), failed: false, late: Cursor::new(Vec::new()), reads_after_failure: Arc::default() };
        let (mut source, tally) = counted(Box::new(drops));
        let (got, failed) = read_all(&mut source);
        assert!(failed);
        assert!(got == file);
        assert_eq!(tally.bytes().skipped_at_end, 0);
    }

}
