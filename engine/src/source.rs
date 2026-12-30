//! Where the bytes come from: a local file or a Navidrome stream.
//!
//! For checking and for the command line's player, both are read front to back, once (`counted`). Every byte is counted and hashed on the way through, so a file on disk and
//! the same song streamed from Navidrome can be compared: equal counts and equal hashes mean Navidrome sent the
//! file untouched.
//!
//! One thing is kept from the decoder: whatever sits on the end of a FLAC file after its audio (see `bounds`).
//! To do that, the last part of a source is held back until its end is known. The extra bytes are still counted
//! and hashed: they are part of the file.
//!
//! The app's player has to jump within a song, so it reads through `jumpable`: a source the decoder can
//! move about in. It keeps the same thing from the decoder, in its own way: before any byte of a file's
//! last part is handed on, all of that part is read and its true end found.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use md5::{Digest, Md5};
use symphonia::core::io::{MediaSource, ReadOnlySource};

use crate::bounds::{self, StartOfAudio};

/// How much of the end is held back until the end is known. It has to hold the last block of audio and whatever
/// follows it, or the end is not looked for. The biggest block in the test files is 13 KB, and the most leftover
/// bytes after one in Joey's library is 6 KB. Zero bytes run longer there, up to 1.3 MB: more than this, so in
/// that file they go to the decoder, which copes with zeros, and `decode` counts them.
const HELD: usize = 256 * 1024;

/// How far ahead of the decoder a source is read, at most, when it is read ahead: 32 MB. It is the most
/// memory one song's bytes can take while they wait. A FLAC file at 24 bits and 48 kHz takes about 0.2 MB for
/// each second of music, so this is over two minutes of it. At 192 kHz it is well under a minute.
const AHEAD: usize = 32 * 1024 * 1024;
/// A source that is read ahead is handed on in pieces of this size. Each is filled before it is handed on,
/// however little the source gives at a time, so the pieces held ready add up to `AHEAD` bytes and no less.
const PIECE: usize = 64 * 1024;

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
    /// Where the audio starts, for a FLAC file. None for other kinds, when not yet known, and for a FLAC file
    /// with something in front of it that is not a tag.
    pub audio_start: Option<u64>,
}

impl Bytes {
    /// How many bytes between the start of the audio and the end of what the decoder was given are in no block
    /// of audio, when `block_bytes` of them are in blocks. Zero for a clean file. None when it can't be told.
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

    /// How long the decoder was kept waiting for bytes: the longest wait, and all the waits together.
    /// A file on a network share, or a stream, can keep a reader waiting: this is how to tell.
    ///
    /// For a source that is read ahead, these are waits for the bytes held ready, so they are short unless
    /// the source fell behind the decoder. `slowest_at_source` then says how the source itself did.
    pub fn read_times(&self) -> (Duration, Duration) {
        let inner = lock(&self.0);
        (inner.slowest_read, inner.read_time)
    }

    /// For a source that is read ahead: the longest the source itself took to answer one request for bytes.
    /// None for a source that is read as the decoder asks, where `read_times` says the same thing.
    pub fn slowest_at_source(&self) -> Option<Duration> {
        let inner = lock(&self.0);
        inner.at_source.as_ref().map(|slowest| *slowest.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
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
    /// Bytes read, counted and hashed, but not handed on yet. The last `HELD` wait here until the end is known.
    pending: VecDeque<u8>,
    skipped_at_end: u64,
    zeros_at_end: u64,
    start: StartOfAudio,
    scratch: Vec<u8>,
    /// How long the slowest read from `reader` took.
    slowest_read: Duration,
    /// How long all the reads from `reader` took together.
    read_time: Duration,
    /// When `reader` reads ahead: the longest the source behind it took to answer.
    at_source: Option<Arc<Mutex<Duration>>>,
}

impl Inner {
    /// Reads from the source until there is something to hand on, or the source has ended or failed.
    fn fill(&mut self) {
        while !self.at_end && !self.failed && self.pending.len() <= HELD {
            let asked = Instant::now();
            let read = self.reader.read(&mut self.scratch);
            let took = asked.elapsed();
            self.slowest_read = self.slowest_read.max(took);
            self.read_time += took;
            let n = match read {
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
                self.start.feed(fresh);
                let zeros = fresh.iter().rev().take_while(|byte| **byte == 0).count();
                self.zeros_at_end = if zeros == n { self.zeros_at_end + n as u64 } else { zeros as u64 };
                self.pending.extend(fresh);
            }
        }
    }

    /// Called once, when the source has ended: cuts off anything after the audio of a FLAC file.
    ///
    /// Other kinds are left alone. Symphonia's WAV reader stops where the file says its audio ends.
    fn skip_what_follows_the_audio(&mut self) {
        let (Some(shape), Some(audio_start)) = (self.start.shape(), self.start.found()) else { return };
        let held: &[u8] = self.pending.make_contiguous();
        // Look only at audio: in a short file, what is held back starts before it.
        let held_from = self.count - held.len() as u64;
        let Ok(skip) = usize::try_from(audio_start.saturating_sub(held_from)) else { return };
        let Some(audio) = held.get(skip..) else { return };
        if let Some(end) = bounds::end_of_audio(&shape, audio) {
            self.skipped_at_end = (audio.len() - end) as u64;
            self.pending.truncate(skip + end);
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

/// One answer from a source that is read ahead.
enum Piece {
    Bytes(Vec<u8>),
    /// The source said it has no more.
    End,
    Failed(io::Error),
}

/// The decoder's end of a source that is read ahead.
///
/// A thread of its own asks the source for bytes as fast as they come and holds up to `AHEAD` of them ready.
/// So a share or a stream that stalls for a while does not keep the decoder waiting, as long as enough was
/// read before the stall. Every byte comes out once and in order, a failure after the bytes before it, and
/// the end only when the source itself said so.
struct Ahead {
    pieces: Receiver<Piece>,
    /// The piece being handed out, and how much of it has been.
    piece: Vec<u8>,
    taken: usize,
    ended: bool,
}

/// Starts reading `reader` ahead. Also gives the place where the longest time `reader` took to answer is kept.
fn read_ahead(mut reader: Box<dyn Read + Send>) -> (Ahead, Arc<Mutex<Duration>>) {
    let (send, pieces) = mpsc::sync_channel(AHEAD / PIECE);
    let slowest = Arc::new(Mutex::new(Duration::ZERO));
    let kept = slowest.clone();
    std::thread::spawn(move || {
        loop {
            // Fill one piece. `last` is how the source stopped, if it did.
            let (mut piece, mut filled) = (vec![0; PIECE], 0);
            let last = loop {
                if filled == PIECE {
                    break None;
                }
                let asked = Instant::now();
                let read = reader.read(&mut piece[filled..]);
                let took = asked.elapsed();
                {
                    let mut slowest = kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    *slowest = (*slowest).max(took);
                }
                match read {
                    Ok(0) => break Some(Piece::End),
                    Ok(n) => filled += n,
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
                    Err(err) => break Some(Piece::Failed(err)),
                }
            };
            piece.truncate(filled);
            // A send waits while `AHEAD` bytes are held ready. It fails once the song has been let go of:
            // then there is nobody to read for. What came before an end or a failure is handed on first,
            // and a source that ended or failed is not asked again.
            if filled > 0 && send.send(Piece::Bytes(piece)).is_err() {
                return;
            }
            if let Some(last) = last {
                let _ = send.send(last);
                return;
            }
        }
    });
    (Ahead { pieces, piece: Vec::new(), taken: 0, ended: false }, slowest)
}

impl Read for Ahead {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        while self.taken == self.piece.len() {
            if self.ended {
                return Ok(0);
            }
            match self.pieces.recv() {
                Ok(Piece::Bytes(piece)) => (self.piece, self.taken) = (piece, 0),
                Ok(Piece::End) => self.ended = true,
                Ok(Piece::Failed(err)) => {
                    self.ended = true;
                    return Err(err);
                }
                // The thread is gone and never said the source had ended. That must not pass for an end.
                Err(_) => {
                    self.ended = true;
                    return Err(io::Error::other("the reading of this source stopped before its end"));
                }
            }
        }
        let n = out.len().min(self.piece.len() - self.taken);
        out[..n].copy_from_slice(&self.piece[self.taken..self.taken + n]);
        self.taken += n;
        Ok(n)
    }
}

/// A song that can be read from any place in it: what a jump needs.
pub trait Song: Read + Seek + Send {}

impl<T: Read + Seek + Send> Song for T {}

/// A source the decoder can jump in. See `jumpable`.
struct Jumpable {
    // Only the Ogg reader needs the physical end to seek. Recognise the
    // capture pattern even when the first four bytes arrive separately.
    magic: [u8; 4],
    /// The song. Behind a lock only because Symphonia wants a source that threads could share: it is
    /// never shared, and the lock is never waited for.
    reader: Mutex<Box<dyn Song>>,
    /// How long the file is.
    len: u64,
    /// Where the decoder is in the file.
    at: u64,
    /// Where `reader` is, or None when a read or a move of its own failed and that is not known.
    reader_at: Option<u64>,
    /// Finds where the audio starts, from the file's first bytes as the decoder reads them.
    start: StartOfAudio,
    /// How many of the file's bytes, counted from its first, `start` has been given.
    fed: u64,
    /// The file's last part, once it has been read: its bytes, and where in the file the audio truly ends.
    tail: Option<(Vec<u8>, u64)>,
}

impl Jumpable {
    fn song(&mut self) -> &mut Box<dyn Song> {
        self.reader.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Where the file's last part starts: `HELD` bytes before its end, or at its start when it is shorter.
    fn tail_from(&self) -> u64 {
        self.len.saturating_sub(HELD as u64)
    }

    /// Reads from the song at this place. An interrupted read is asked again: Symphonia does not, and
    /// would lose a block.
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> io::Result<usize> {
        if self.reader_at != Some(at) {
            self.reader_at = None;
            self.song().seek(SeekFrom::Start(at))?;
            self.reader_at = Some(at);
        }
        loop {
            match self.song().read(out) {
                Ok(n) => {
                    if at == self.fed {
                        if at < 4 {
                            let end = (at as usize + n).min(4);
                            self.magic[at as usize..end].copy_from_slice(&out[..end - at as usize]);
                        }
                        self.start.feed(&out[..n]);
                        self.fed += n as u64;
                    }
                    self.reader_at = Some(at + n as u64);
                    return Ok(n);
                }
                Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
                Err(err) => {
                    self.reader_at = None;
                    return Err(err);
                }
            }
        }
    }

    /// Where the audio ends. Reads the file's last part the first time it is asked.
    fn end(&mut self) -> io::Result<u64> {
        if let Some((_, end)) = &self.tail {
            return Ok(*end);
        }
        let from = self.tail_from();
        let mut bytes = vec![0; (self.len - from) as usize];
        let mut filled = 0;
        while filled < bytes.len() {
            match self.read_at(from + filled as u64, &mut bytes[filled..])? {
                0 => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the song's file ends before the length it was said to have")),
                n => filled += n,
            }
        }
        // As for a source read front to back: only what follows the last block of a FLAC file is cut off,
        // and only when that block is found for certain.
        let mut end = self.len;
        if let (Some(shape), Some(audio_start)) = (self.start.shape(), self.start.found()) {
            let skip = usize::try_from(audio_start.saturating_sub(from)).unwrap_or(usize::MAX);
            if let Some(audio) = bytes.get(skip..) && let Some(audio_end) = bounds::end_of_audio(&shape, audio) {
                end = from + (skip + audio_end) as u64;
            }
        }
        self.tail = Some((bytes, end));
        Ok(end)
    }
}

impl Read for Jumpable {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let tail_from = self.tail_from();
        if self.at < tail_from {
            // Before the last part: straight from the song, and never into the last part.
            let most = (tail_from - self.at).min(out.len() as u64) as usize;
            let n = self.read_at(self.at, &mut out[..most])?;
            self.at += n as u64;
            return Ok(n);
        }
        let end = self.end()?;
        if self.at >= end {
            return Ok(0);
        }
        let Some((bytes, _)) = &self.tail else { return Ok(0) };
        let from = (self.at - tail_from) as usize;
        let n = out.len().min((end - self.at) as usize);
        out[..n].copy_from_slice(&bytes[from..from + n]);
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Jumpable {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let place = match to {
            SeekFrom::Start(place) => Some(place),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
            SeekFrom::End(by) => self.end()?.checked_add_signed(by),
        };
        self.at = place.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "that place is before the song's first byte"))?;
        Ok(self.at)
    }
}

impl MediaSource for Jumpable {
    fn is_seekable(&self) -> bool {
        true
    }

    /// Keep the length private until we recognise Ogg. Otherwise the probe
    /// would fetch the end of every streaming song before its first byte.
    fn byte_len(&self) -> Option<u64> {
        (self.magic == *b"OggS").then_some(self.len)
    }
}

/// Wraps a song that can be read from any place as a source the decoder can jump in. The song is read
/// only where the decoder asks, so a song that is still arriving is fetched in the order it plays.
///
/// What sits after the audio of a FLAC file is kept from the decoder here too: the file's last `HELD`
/// bytes are never handed on until all of them are read and the true end of the audio is found in them.
///
/// The song's length has to be known. When it can't be had, the song is handed back with the reason.
pub fn jumpable(mut reader: Box<dyn Song>) -> Result<Box<dyn MediaSource>, (io::Error, Box<dyn Song>)> {
    let len = match reader.seek(SeekFrom::End(0)) {
        Ok(len) => len,
        Err(why) => return Err((why, reader)),
    };
    Ok(Box::new(Jumpable { magic: [0; 4], reader: Mutex::new(reader), len, at: 0, reader_at: None, start: StartOfAudio::default(), fed: 0, tail: None }))
}

/// Wraps any reader as a source for the decoder, plus the tally of what it reads. The reader is asked for
/// bytes as the decoder needs them: enough for checking a file.
pub fn counted(reader: Box<dyn Read + Send>) -> (Box<dyn MediaSource>, Tally) {
    counted_with(reader, None)
}

/// As `counted`, but the reader is read ahead, in a thread of its own: for playing, where a share or a stream
/// that stalls must not stop the music. What comes out, and what the tally says of it, is the same.
pub fn counted_ahead(reader: Box<dyn Read + Send>) -> (Box<dyn MediaSource>, Tally) {
    let (ahead, at_source) = read_ahead(reader);
    counted_with(Box::new(ahead), Some(at_source))
}

fn counted_with(reader: Box<dyn Read + Send>, at_source: Option<Arc<Mutex<Duration>>>) -> (Box<dyn MediaSource>, Tally) {
    let inner = Arc::new(Mutex::new(Inner {
        reader,
        md5: Md5::new(),
        count: 0,
        at_end: false,
        failed: false,
        failure: None,
        pending: VecDeque::new(),
        skipped_at_end: 0,
        zeros_at_end: 0,
        start: StartOfAudio::default(),
        scratch: vec![0; 64 * 1024],
        slowest_read: Duration::ZERO,
        read_time: Duration::ZERO,
        at_source,
    }));
    (Box::new(ReadOnlySource::new(Counted(inner.clone()))), Tally(inner))
}

/// Opens a local file as a counted source. Also gives its extension, lower-cased, as a hint for the decoder.
pub fn open_file(path: &Path) -> io::Result<(Box<dyn MediaSource>, Tally, Option<String>)> {
    open_file_with(path, counted)
}

/// As `open_file`, but the file is read ahead: for playing. A "local" file can be on a network share.
pub fn open_file_ahead(path: &Path) -> io::Result<(Box<dyn MediaSource>, Tally, Option<String>)> {
    open_file_with(path, counted_ahead)
}

fn open_file_with(
    path: &Path,
    wrap: fn(Box<dyn Read + Send>) -> (Box<dyn MediaSource>, Tally),
) -> io::Result<(Box<dyn MediaSource>, Tally, Option<String>)> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "it is not a file"));
    }
    let extension = path.extension().and_then(|ext| ext.to_str()).map(|ext| ext.to_lowercase());
    let (source, tally) = wrap(Box::new(file));
    Ok((source, tally, extension))
}

/// Bytes as lower-case hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Opens a lock, also one that a thread broke off with in its hand.
pub(crate) fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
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

    /// A reader that keeps its caller waiting once, as a network share can.
    struct Lags {
        inner: Cursor<Vec<u8>>,
        lag: Option<Duration>,
    }

    impl Read for Lags {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if let Some(lag) = self.lag.take() {
                std::thread::sleep(lag);
            }
            self.inner.read(buf)
        }
    }

    #[test]
    fn how_long_a_source_keeps_its_reader_waiting_is_kept() {
        let lag = Duration::from_millis(40);
        let (mut source, tally) = counted(Box::new(Lags { inner: Cursor::new(noise(300_000, 7)), lag: Some(lag) }));
        assert_eq!(tally.read_times(), (Duration::ZERO, Duration::ZERO), "nothing has been read yet");
        let (got, failed) = read_all(&mut source);
        assert!(!failed && got.len() == 300_000);
        let (slowest, all) = tally.read_times();
        assert!(slowest >= lag, "the slowest read is the one that was kept waiting: {slowest:?}");
        assert!(all >= slowest, "{all:?} for all of them, {slowest:?} for one");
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
        for (way, wrap) in BOTH_WAYS {
            let (mut source, tally) = wrap(Box::new(Stutters { inner: Cursor::new(FLAC.to_vec()), interrupt: false }));
            let (got, failed) = read_all(&mut source);
            assert!(!failed, "read {way}: an interrupted read must not reach the decoder");
            assert!(got == FLAC, "read {way}");
            let seen = tally.bytes();
            assert_eq!((seen.count, seen.complete, seen.read_failed), (FLAC.len() as u64, true, false), "read {way}");
        }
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

    /// Zero bytes after the audio are cut off like anything else, and counted as zeros. When there are more of
    /// them than are held back, the end of the audio is long gone by the time the file ends: then they are left
    /// to the decoder, which copes with zeros by itself.
    #[test]
    fn zeros_after_the_audio_are_skipped_when_the_end_is_in_sight_and_always_counted() {
        for zeros in [0usize, 1, 2, 4_096, 200_000] {
            let mut file = FLAC.to_vec();
            file.resize(FLAC.len() + zeros, 0);
            let (got, seen) = pass_through(&file);
            assert!(got == FLAC, "{zeros} zero bytes");
            assert_eq!((seen.skipped_at_end, seen.zeros_at_end), (zeros as u64, zeros as u64));
        }
        for zeros in [300_000usize, 1_300_000] {
            let mut file = FLAC.to_vec();
            file.resize(FLAC.len() + zeros, 0);
            let (got, seen) = pass_through(&file);
            assert!(got == file, "{zeros} zero bytes");
            assert_eq!((seen.skipped_at_end, seen.zeros_at_end), (0, zeros as u64));
        }
    }

    /// An ID3v2 tag in front of the file changes nothing: the start of the audio is found behind it, and what
    /// follows the audio is still cut off.
    #[test]
    fn a_tag_in_front_changes_nothing() {
        let mut tag = b"ID3\x04\x00\x00\x00\x00\x0f\x20".to_vec();
        tag.resize(10 + 0x7a0, 0x41);
        let plain_start = pass_through(FLAC).1.audio_start.unwrap();
        for tags in [1usize, 2] {
            let front = tag.repeat(tags);
            let mut file = front.clone();
            file.extend(FLAC);
            let clean = file.clone();
            file.extend(noise(3_071, 8));
            let (got, seen) = pass_through(&file);
            assert!(got == clean, "{tags} tags in front: the leftover bytes were not cut off exactly");
            assert_eq!((seen.skipped_at_end, seen.audio_start), (3_071, Some(front.len() as u64 + plain_start)));
            assert_eq!(seen.outside_blocks(FLAC.len() as u64 - plain_start), Some(0), "the tag is not counted as stray");
        }
    }

    /// Something in front of the file that is not a tag: Symphonia searches past it and decodes the file, but
    /// there is no telling here where the audio starts. Nothing is cut, and the tally says it can't tell.
    #[test]
    fn something_else_in_front_means_nothing_is_cut_and_nothing_is_claimed() {
        let mut file = b"junk".repeat(16);
        file.extend(FLAC);
        file.extend(noise(3_071, 8));
        let (got, seen) = pass_through(&file);
        assert!(got == file);
        assert_eq!((seen.skipped_at_end, seen.audio_start, seen.outside_blocks(0)), (0, None, None));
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

    /// The bug a reviewer found in the first version of this: a damaged last block with bytes after it was cut
    /// to where its check came out right by chance, and then passed for whole. Nothing may be cut from it.
    #[test]
    fn a_file_whose_last_block_is_damaged_is_handed_on_as_it_is() {
        for seed in 0..200u32 {
            let mut file = FLAC.to_vec();
            let at = FLAC.len() - 20 - (seed as usize * 3) % 600;
            file[at] ^= 0x04;
            file.extend(noise(3_071, seed));
            let (got, seen) = pass_through(&file);
            assert!(got == file, "noise {seed}: a damaged file was cut");
            assert_eq!(seen.skipped_at_end, 0);
        }
    }

    /// Only a FLAC file is cut. In a WAV the last 128 bytes can be samples that happen to spell TAG, and
    /// Symphonia's WAV reader stops where the file says its audio ends, so a real tag there does no harm.
    #[test]
    fn nothing_is_cut_from_what_is_not_flac() {
        for (audio_len, stray) in [(3_000usize, 0usize), (3_000, 1), (3_000, 2), (0, 0), (2 * HELD, 1)] {
            let mut file: Vec<u8> = (0..audio_len).map(|i| (i % 200) as u8).collect();
            file.extend_from_slice(b"TAG");
            file.resize(audio_len + TAG_LEN, b' ');
            file.resize(file.len() + stray, 0xff);
            let (got, seen) = pass_through(&file);
            assert!(got == file, "{audio_len} bytes, a tag, {stray} stray");
            assert_eq!((seen.count, seen.complete, seen.skipped_at_end), (file.len() as u64, true, 0));
        }
    }

    /// In a FLAC file, the letters TAG where a tag would start are not a tag unless the audio ends right there.
    #[test]
    fn the_letters_tag_inside_the_audio_are_just_bytes() {
        for back in [TAG_LEN, TAG_LEN + 1, TAG_LEN + 2] {
            let mut file = FLAC.to_vec();
            let at = file.len() - back;
            file[at..at + 3].copy_from_slice(b"TAG");
            let (got, seen) = pass_through(&file);
            assert!(got == file, "TAG {back} bytes from the end was taken for a tag");
            assert_eq!(seen.skipped_at_end, 0);
        }
    }

    /// The two ways to wrap a reader: read as needed, and read ahead.
    type Wrap = fn(Box<dyn Read + Send>) -> (Box<dyn MediaSource>, Tally);
    const BOTH_WAYS: [(&str, Wrap); 2] = [("as needed", counted), ("ahead", counted_ahead)];

    #[test]
    fn a_source_read_ahead_gives_the_same_bytes_and_the_same_tally() {
        // A FLAC file with leftover bytes after its audio, noise longer than what is held back, and nothing.
        let mut flac = FLAC.to_vec();
        flac.extend(noise(3_000, 7));
        for file in [flac, noise(HELD * 3 + 12_345, 3), Vec::new()] {
            let (mut plain, plain_tally) = counted(Box::new(Cursor::new(file.clone())));
            let (mut ahead, ahead_tally) = counted_ahead(Box::new(Cursor::new(file.clone())));
            let (plain_got, ahead_got) = (read_all(&mut plain), read_all(&mut ahead));
            assert!(plain_got == ahead_got, "{} bytes: what reaches the decoder differs", file.len());
            assert_eq!(plain_tally.bytes(), ahead_tally.bytes(), "{} bytes", file.len());
            assert!(ahead_tally.bytes().complete);
            assert_eq!(plain_tally.slowest_at_source(), None);
            assert!(ahead_tally.slowest_at_source().is_some());
        }
    }

    /// A reader with no end, which gives at most `most` bytes at a time and counts what it has handed out.
    struct Endless {
        handed: Arc<Mutex<usize>>,
        most: usize,
    }

    impl Read for Endless {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(self.most);
            buf[..n].fill(0);
            *self.handed.lock().unwrap() += n;
            Ok(n)
        }
    }

    /// A reader that gives at most 1,000 bytes at a time, and counts what it has handed out.
    struct Trickles {
        inner: Cursor<Vec<u8>>,
        handed: Arc<Mutex<usize>>,
    }

    impl Read for Trickles {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let most = buf.len().min(1_000);
            let n = self.inner.read(&mut buf[..most])?;
            *self.handed.lock().unwrap() += n;
            Ok(n)
        }
    }

    #[test]
    fn reading_ahead_goes_on_with_nobody_asking_and_stops_at_its_limit() {
        // A source that fills whatever it is given, and one that gives 1,000 bytes at a time as a stream may.
        for most in [usize::MAX, 1_000] {
            let handed = Arc::new(Mutex::new(0));
            let (source, _tally) = counted_ahead(Box::new(Endless { handed: handed.clone(), most }));
            // Nothing asks the source for a byte. The thread fills what it may hold, has one more piece in
            // hand, and waits there.
            let limit = AHEAD + PIECE;
            let started = Instant::now();
            while *handed.lock().unwrap() < limit && started.elapsed() < Duration::from_secs(30) {
                std::thread::yield_now();
            }
            std::thread::sleep(Duration::from_millis(100));
            assert_eq!(*handed.lock().unwrap(), limit, "{most} at a time: it reads ahead by {AHEAD} bytes, one piece more in hand, and no further");
            drop(source);
        }
    }

    /// The counted source asks for a whole piece at a time. Anything else that reads may ask for less.
    #[test]
    fn what_is_read_ahead_comes_out_whole_however_little_is_asked_for() {
        let data = noise(PIECE * 2 + 777, 13);
        for size in [1_usize, 700, PIECE - 1, PIECE + 1] {
            let (mut ahead, _) = read_ahead(Box::new(Cursor::new(data.clone())));
            let (mut got, mut buf) = (Vec::new(), vec![0u8; size]);
            // One byte at a time is slow, so only the first 3,000 bytes are read that way.
            let want = if size == 1 { 3_000 } else { data.len() };
            while got.len() < want {
                match ahead.read(&mut buf).unwrap() {
                    0 => break,
                    n => got.extend_from_slice(&buf[..n]),
                }
            }
            assert!(got == data[..want], "{size} bytes at a time");
            if size > 1 {
                assert_eq!(ahead.read(&mut buf).unwrap(), 0, "{size} bytes at a time: then the end, and it stays the end");
            }
            assert_eq!(ahead.read(&mut []).unwrap(), 0);
        }
    }

    #[test]
    fn a_source_that_gives_a_little_at_a_time_comes_out_whole_when_read_ahead() {
        // 1,000 bytes at a time, and a length that is no whole number of pieces.
        let data = noise(PIECE * 3 + 777, 11);
        let handed = Arc::new(Mutex::new(0));
        let (mut source, tally) = counted_ahead(Box::new(Trickles { inner: Cursor::new(data.clone()), handed: handed.clone() }));
        let (got, failed) = read_all(&mut source);
        assert!(!failed && got == data);
        assert_eq!(*handed.lock().unwrap(), data.len());
        let seen = tally.bytes();
        assert!(seen.complete && seen.count == data.len() as u64);
    }

    /// A reader that gives its bytes and then says "no more", and counts how often it is asked after that.
    struct Ends {
        inner: Cursor<Vec<u8>>,
        asked_after_the_end: Arc<Mutex<u32>>,
        ended: bool,
    }

    impl Read for Ends {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.ended {
                *self.asked_after_the_end.lock().unwrap() += 1;
            }
            let n = self.inner.read(buf)?;
            self.ended = n == 0;
            Ok(n)
        }
    }

    #[test]
    fn a_source_that_has_ended_is_not_asked_again() {
        for (way, wrap) in BOTH_WAYS {
            let asked_after_the_end = Arc::new(Mutex::new(0));
            let ends = Ends { inner: Cursor::new(noise(200_000, 5)), asked_after_the_end: asked_after_the_end.clone(), ended: false };
            let (mut source, tally) = wrap(Box::new(ends));
            let (got, failed) = read_all(&mut source);
            assert!(!failed && got.len() == 200_000 && tally.bytes().complete, "read {way}");
            // Time for a thread that reads ahead to ask again, if it were going to.
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(*asked_after_the_end.lock().unwrap(), 0, "read {way}");
        }
    }

    /// A reader that gives some bytes and then stops its thread dead, with no word of an end or a failure.
    struct Dies(Cursor<Vec<u8>>);

    impl Read for Dies {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.0.read(buf)? {
                // Stops the thread the way a crash does, without printing the crash into the test's output.
                0 => std::panic::resume_unwind(Box::new("the reader died")),
                n => Ok(n),
            }
        }
    }

    #[test]
    fn a_thread_that_dies_while_reading_ahead_is_a_failure_not_an_end() {
        let data = noise(100_000, 9);
        let (mut source, tally) = counted_ahead(Box::new(Dies(Cursor::new(data.clone()))));
        let (got, failed) = read_all(&mut source);
        // The piece it was filling when it died is lost with it. That is why this must be a failure.
        assert!(got == data[..PIECE], "the whole pieces read before it died are handed on");
        assert!(failed, "and then a failure");
        let seen = tally.bytes();
        assert!(seen.read_failed && !seen.complete, "a source that stopped dead must not count as read to its end");
    }

    #[test]
    fn a_source_that_keeps_its_reader_waiting_is_timed_at_the_source_when_read_ahead() {
        let lag = Duration::from_millis(40);
        let (mut source, tally) = counted_ahead(Box::new(Lags { inner: Cursor::new(noise(300_000, 7)), lag: Some(lag) }));
        let (got, failed) = read_all(&mut source);
        assert!(!failed && got.len() == 300_000);
        let at_source = tally.slowest_at_source().unwrap();
        assert!(at_source >= lag, "{at_source:?}");
    }

    #[test]
    fn a_source_that_fails_part_way_is_never_complete() {
        for (way, wrap) in BOTH_WAYS {
            a_source_that_fails_part_way_is_never_complete_read(way, wrap);
        }
    }

    fn a_source_that_fails_part_way_is_never_complete_read(way: &str, wrap: Wrap) {
        for len in [0usize, 5_000, HELD + 5_000] {
            let data: Vec<u8> = (0..len).map(|i| (i % 250) as u8).collect();
            let reads_after_failure = Arc::new(Mutex::new(0));
            let drops = Drops {
                good: Cursor::new(data.clone()),
                failed: false,
                late: Cursor::new(vec![9; 300]),
                reads_after_failure: reads_after_failure.clone(),
            };
            let (mut source, tally) = wrap(Box::new(drops));
            let (mut got, mut buf) = (Vec::new(), [0u8; 700]);
            let failure = loop {
                match source.read(&mut buf) {
                    Ok(0) => break None,
                    Ok(n) => got.extend_from_slice(&buf[..n]),
                    Err(err) => break Some(err),
                }
            };
            assert!(got == data, "{len} bytes, read {way}: what arrived before the failure is handed on first, whole");
            assert_eq!(failure.map(|err| err.kind()), Some(io::ErrorKind::UnexpectedEof), "{len} bytes, read {way}: then the failure");
            assert_eq!(source.read(&mut buf).ok(), Some(0), "{len} bytes, read {way}: and after it, nothing");
            assert_eq!(*reads_after_failure.lock().unwrap(), 0, "{len} bytes, read {way}: a source that failed is not read again");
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
        for (way, wrap) in BOTH_WAYS {
            let drops = Drops { good: Cursor::new(file.clone()), failed: false, late: Cursor::new(Vec::new()), reads_after_failure: Arc::default() };
            let (mut source, tally) = wrap(Box::new(drops));
            let (got, failed) = read_all(&mut source);
            assert!(failed, "read {way}");
            assert!(got == file, "read {way}");
            assert_eq!(tally.bytes().skipped_at_end, 0, "read {way}");
        }
    }
}
